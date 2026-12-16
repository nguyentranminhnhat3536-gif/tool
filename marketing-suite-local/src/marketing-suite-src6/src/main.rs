mod ext_bridge;
mod profile_import;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::Mutex,
};

// ---------- cấu hình ----------
fn env_or(key: &str, def: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| def.to_string())
}
fn data_dir() -> PathBuf {
    PathBuf::from(env_or("PANEL_DATA", "/home/ethan/marketing-suite/data"))
}
fn crawler_bin() -> String {
    env_or("CRAWLER_BIN", "/home/ethan/fb-group-crawler/fb-group-crawler")
}
fn panel_token_file_path() -> PathBuf {
    PathBuf::from(env_or("PANEL_TOKEN_FILE", "/home/ethan/marketing-suite/.token"))
}
fn read_panel_token_from(path: &std::path::Path) -> Result<String, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Không đọc được tệp token {}: {e}", path.display()))?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        return Err(format!("Tệp token {} đang rỗng", path.display()));
    }
    Ok(trimmed)
}
fn read_panel_token() -> Result<String, String> {
    read_panel_token_from(&panel_token_file_path())
}
fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct PersistErrorRecord {
    subsystem: String,
    path: String,
    error: String,
    at: u64,
}

fn replace_file_atomic(
    path: &std::path::Path,
    body: &[u8],
    private_600: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("state.json");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{fname}.tmp.{}.{seq}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private_600 {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    let written = file.write_all(body).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    #[cfg(unix)]
    {
        let parent = path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."));
        std::fs::File::open(parent)?.sync_all()?;
    }
    Ok(())
}

fn json_backup_path(path: &std::path::Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    path.with_file_name(name)
}

fn persist_json_atomic<T: Serialize + for<'de> Deserialize<'de>>(
    subsystem: &str,
    path: &std::path::Path,
    value: &T,
    private_600: bool,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("[persist:{subsystem}] không tạo được thư mục {}: {e}", parent.display()))?;
    }
    let body = serde_json::to_string_pretty(value)
        .map_err(|e| format!("[persist:{subsystem}] lỗi tuần tự hóa JSON: {e}"))?;
    match std::fs::read(path) {
        Ok(previous) => {
            if previous == body.as_bytes() {
                return Ok(());
            }
            // Chỉ luân chuyển bản sao khi tệp chính đọc được bằng đúng schema.
            if serde_json::from_slice::<T>(&previous).is_ok() {
                let backup = json_backup_path(path);
                replace_file_atomic(&backup, &previous, private_600)
                    .map_err(|e| format!("[persist:{subsystem}] lỗi ghi bản sao {}: {e}", backup.display()))?;
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("[persist:{subsystem}] lỗi đọc tệp chính {}: {e}", path.display())),
    }
    replace_file_atomic(path, body.as_bytes(), private_600)
        .map_err(|e| format!("[persist:{subsystem}] lỗi ghi tệp chính {}: {e}", path.display()))
}

fn load_json_with_backup<T: for<'de> Deserialize<'de> + Default>(
    subsystem: &str,
    path: &std::path::Path,
) -> (T, Option<String>) {
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(val) = serde_json::from_str::<T>(&raw) {
            return (val, None);
        }
        eprintln!("[startup:{subsystem}] tệp chính {} hỏng JSON, thử khôi phục từ .bak", path.display());
    }
    let bak = json_backup_path(path);
    if let Ok(raw_bak) = std::fs::read_to_string(&bak) {
        if let Ok(val) = serde_json::from_str::<T>(&raw_bak) {
            eprintln!("[startup:{subsystem}] đã khôi phục bản hợp lệ gần nhất từ {}", bak.display());
            return (val, Some(format!("recovered_from_bak:{}", bak.display())));
        }
    }
    (T::default(), None)
}

fn harden_sensitive_permissions(data_root: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let private_files = [
            panel_token_file_path(),
            data_root.join("proxies.json"),
            data_root.join("proxy-pool-reserve.json"),
            data_root.join("account-vault.json"),
            data_root.join("chrome-login-jobs.json"),
            data_root.join("heybay-gsheet.json"),
            data_root.join("backlinks.db"),
            data_root.join("seo_drift.db"),
            data_root.join("fanpage").join("fb_marketing.db"),
            data_root.join("fanpage").join("fb_marketing.db-wal"),
            data_root.join("fanpage").join("fb_marketing.db-shm"),
        ];
        for f in &private_files {
            if f.exists() {
                let _ = std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o600));
            }
        }
        let private_dirs = [
            data_root.join("backups"),
            data_root.join("fanpage"),
            data_root.join("extension"),
        ];
        for d in &private_dirs {
            if d.is_dir() {
                let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Profile {
    id: String,
    name: String,
    dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    intended_role: Option<profile_import::ProfileRole>,
}
fn base_profiles() -> Vec<Profile> {
    vec![
        Profile { id: "main".into(), name: "[01] Allinone Crawl (acc chính)".into(), dir: "/home/ethan/fb-crawler/data/fb-profile".into(), intended_role: None },
        Profile { id: "acc02".into(), name: "[02] Nion Ethan".into(), dir: "/home/ethan/fb-crawler/data/fb-profile-acc3".into(), intended_role: None },
        Profile { id: "acc03".into(), name: "[03] Crawl Lloo".into(), dir: "/home/ethan/fb-crawler/data/fb-profile-acc4".into(), intended_role: None },
    ]
}

/// Tài khoản thêm từ giao diện (lưu ở data/profiles.json) — thêm/gỡ không cần sửa code hay deploy lại.
fn dyn_profiles_file() -> PathBuf {
    data_dir().join("profiles.json")
}
fn load_dyn_profiles() -> Vec<Profile> {
    read_dyn_profiles().unwrap_or_default()
}
static PROFILE_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn read_dyn_profiles() -> Result<Vec<Profile>, (StatusCode, String)> {
    let error = || (StatusCode::INTERNAL_SERVER_ERROR, "Không đọc được danh sách hồ sơ hiện tại.".into());
    match std::fs::read_to_string(dyn_profiles_file()) {
        Ok(data) => serde_json::from_str(&data).map_err(|_| error()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(error()),
    }
}
fn save_dyn_profiles(list: &[Profile]) -> Result<(), (StatusCode, String)> {
    ext_bridge::write_json_atomic(&dyn_profiles_file(), list, true)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Không lưu được danh sách hồ sơ.".into()))
}
fn profiles() -> Vec<Profile> {
    let mut v = base_profiles();
    for p in load_dyn_profiles() {
        if !v.iter().any(|b| b.id == p.id) {
            v.push(p);
        }
    }
    v
}
fn is_base_profile(id: &str) -> bool {
    base_profiles().iter().any(|p| p.id == id)
}

// ---------- proxy theo tài khoản ----------
// Lưu ở data/proxies.json (chmod 600): profile_id -> URL proxy đã chuẩn hoá.
// API chỉ trả bản ĐÃ CHE mật khẩu; chuỗi gốc không bao giờ rời máy chủ.
fn proxies_file() -> PathBuf {
    data_dir().join("proxies.json")
}
fn load_proxies() -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(proxies_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn save_proxies(map: &std::collections::HashMap<String, String>) {
    if let Ok(s) = serde_json::to_string_pretty(map) {
        let f = proxies_file();
        let _ = std::fs::write(&f, s);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
        }
    }
}
fn b64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | b2 as u32;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn find_subseq(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Chromium không nhận proxy có user:pass trong --proxy-server (cả HTTP lẫn SOCKS5)
/// → relay TCP nội bộ hỗ trợ CẢ HTTP Basic Auth LẪN SOCKS5 RFC 1928/1929 (remote DNS ATYP=0x03).
async fn start_proxy_relay(proxy: &str) -> Option<String> {
    let (scheme, rest) = proxy.split_once("://")?;
    let is_socks5 = scheme.eq_ignore_ascii_case("socks5") || scheme.eq_ignore_ascii_case("socks5h");
    let (userinfo, hostport) = match rest.rsplit_once('@') {
        Some((u, h)) => (u.to_string(), h.trim_end_matches('/').to_string()),
        None if is_socks5 => (String::new(), rest.trim_end_matches('/').to_string()),
        None => return None,
    };
    let (uname, upass) = userinfo
        .split_once(':')
        .map(|(u, p)| (u.to_string(), p.to_string()))
        .unwrap_or((userinfo.clone(), String::new()));
    let auth = if userinfo.is_empty() {
        String::new()
    } else {
        format!("Basic {}", b64_encode(userinfo.as_bytes()))
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.ok()?;
    let local = listener.local_addr().ok()?;
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((mut client, _)) => {
                    let upstream = hostport.clone();
                    let auth = auth.clone();
                    let u = uname.clone();
                    let p = upass.clone();
                    tokio::spawn(async move {
                        let _ = relay_conn(&mut client, &upstream, &auth, is_socks5, &u, &p).await;
                    });
                }
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(50)).await,
            }
        }
    });
    Some(local.to_string())
}

async fn socks5_handshake(
    upstream: &str,
    target_host: &str,
    target_port: u16,
    uname: &str,
    upass: &str,
) -> std::io::Result<tokio::net::TcpStream> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::net::TcpStream::connect(upstream).await?;
    if !uname.is_empty() || !upass.is_empty() {
        s.write_all(&[0x05, 0x02, 0x00, 0x02]).await?;
    } else {
        s.write_all(&[0x05, 0x01, 0x00]).await?;
    }
    let mut mr = [0u8; 2];
    s.read_exact(&mut mr).await?;
    if mr[1] == 0x02 {
        let ub = uname.as_bytes();
        let pb = upass.as_bytes();
        let mut req = Vec::with_capacity(3 + ub.len() + pb.len());
        req.push(0x01);
        req.push(ub.len() as u8);
        req.extend_from_slice(ub);
        req.push(pb.len() as u8);
        req.extend_from_slice(pb);
        s.write_all(&req).await?;
        let mut ar = [0u8; 2];
        s.read_exact(&mut ar).await?;
        if ar[1] != 0x00 {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "SOCKS5 auth failed"));
        }
    } else if mr[1] != 0x00 {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "SOCKS5 rejected"));
    }
    let hb = target_host.as_bytes();
    let mut creq = Vec::with_capacity(7 + hb.len());
    creq.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, hb.len() as u8]);
    creq.extend_from_slice(hb);
    creq.extend_from_slice(&target_port.to_be_bytes());
    s.write_all(&creq).await?;
    let mut rh = [0u8; 4];
    s.read_exact(&mut rh).await?;
    if rh[1] != 0x00 {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "SOCKS5 CONNECT failed"));
    }
    match rh[3] {
        0x01 => { let mut b = [0u8; 6]; s.read_exact(&mut b).await?; }
        0x03 => { let mut l = [0u8; 1]; s.read_exact(&mut l).await?; let mut b = vec![0u8; l[0] as usize + 2]; s.read_exact(&mut b).await?; }
        0x04 => { let mut b = [0u8; 18]; s.read_exact(&mut b).await?; }
        _ => {}
    }
    Ok(s)
}

async fn relay_conn(
    client: &mut tokio::net::TcpStream,
    upstream: &str,
    auth: &str,
    is_socks5: bool,
    uname: &str,
    upass: &str,
) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    let head_end = loop {
        if let Some(pos) = find_subseq(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        let n = client.read(&mut tmp).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 65536 {
            return Ok(());
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("").to_string();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    if method.eq_ignore_ascii_case("CONNECT") {
        let (thost, tport) = target
            .rsplit_once(':')
            .and_then(|(h, p)| p.parse::<u16>().ok().map(|port| (h.to_string(), port)))
            .unwrap_or((target.clone(), 443));
        let mut server = if is_socks5 {
            match socks5_handshake(upstream, &thost, tport, uname, upass).await {
                Ok(s) => s,
                Err(_) => {
                    let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                    return Ok(());
                }
            }
        } else {
            let mut s = tokio::net::TcpStream::connect(upstream).await?;
            let req = if auth.is_empty() {
                format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Connection: keep-alive\r\n\r\n")
            } else {
                format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Authorization: {auth}\r\nProxy-Connection: keep-alive\r\n\r\n")
            };
            s.write_all(req.as_bytes()).await?;
            let mut rbuf: Vec<u8> = Vec::with_capacity(4096);
            let mut t2 = [0u8; 2048];
            let ok = loop {
                if let Some(pos) = find_subseq(&rbuf, b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&rbuf[..pos]).to_string();
                    break h.contains(" 200");
                }
                match s.read(&mut t2).await {
                    Ok(0) => break false,
                    Ok(n) => {
                        rbuf.extend_from_slice(&t2[..n]);
                        if rbuf.len() > 32768 {
                            break false;
                        }
                    }
                    Err(_) => break false,
                }
            };
            if !ok {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                return Ok(());
            }
            s
        };
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = tokio::io::copy_bidirectional(client, &mut server).await;
    } else if !is_socks5 {
        let mut server = tokio::net::TcpStream::connect(upstream).await?;
        let mut fwd = String::new();
        fwd.push_str(&first);
        fwd.push_str("\r\n");
        for l in lines {
            if l.is_empty() || l.to_ascii_lowercase().starts_with("proxy-authorization:") {
                continue;
            }
            fwd.push_str(l);
            fwd.push_str("\r\n");
        }
        if !auth.is_empty() {
            fwd.push_str(&format!("Proxy-Authorization: {auth}\r\n"));
        }
        fwd.push_str("\r\n");
        server.write_all(fwd.as_bytes()).await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = tokio::io::copy_bidirectional(client, &mut server).await;
    }
    Ok(())
}

/// Đầu cuối proxy cho Chromium của panel: có thông tin đăng nhập → địa chỉ
/// relay nội bộ (mỗi proxy một relay, dùng lại suốt đời tiến trình); không
/// có → giữ nguyên chuỗi gốc.
async fn proxy_endpoint(raw: &str) -> String {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
        std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(c) = cache.lock() {
        if let Some(v) = c.get(raw) {
            return v.clone();
        }
    }
    match start_proxy_relay(raw).await {
        Some(local) => {
            if let Ok(mut c) = cache.lock() {
                c.insert(raw.to_string(), local.clone());
            }
            local
        }
        None => raw.to_string(),
    }
}

fn proxy_for(profile_id: &str) -> String {
    load_proxies().get(profile_id).cloned().unwrap_or_default()
}
/// Chấp nhận: http://user:pass@host:port | user:pass@host:port | host:port:user:pass | host:port
fn normalize_proxy(raw: &str) -> String {
    let r = raw.trim();
    if r.is_empty() {
        return String::new();
    }
    if r.contains("://") {
        return r.to_string();
    }
    if r.contains('@') {
        return format!("http://{r}");
    }
    let parts: Vec<&str> = r.split(':').collect();
    if parts.len() == 4 && !parts[1].is_empty() && parts[1].chars().all(|c| c.is_ascii_digit()) {
        return format!("http://{}:{}@{}:{}", parts[2], parts[3], parts[0], parts[1]);
    }
    format!("http://{r}")
}
fn mask_proxy(url: &str) -> String {
    if let Some(at) = url.rfind('@') {
        let (head, tail) = url.split_at(at);
        if let Some(c) = head.find("://") {
            let auth = &head[c + 3..];
            if let Some(colon) = auth.find(':') {
                return format!("{}://{}:•••{}", &head[..c], &auth[..colon], tail);
            }
        }
    }
    url.to_string()
}

// ---------- dữ liệu job ----------
#[derive(Clone, Serialize, Deserialize, Default)]
struct GroupTask {
    input: String,
    group_ref: String, // url/id truyền cho crawler
    name: String,
    #[serde(default)]
    assigned_profile: String, // acc đã thực sự cào nhóm này (chế độ song song)
    status: String, // pending|resolving|running|done|failed|skipped
    posts: usize,
    members: usize,
    leads: usize,
    #[serde(default)]
    dups_removed: usize,
    out_dir: String,
    error: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Job {
    id: String,
    created: u64,
    profile: String,
    #[serde(default)]
    profiles: Vec<String>, // danh sách acc chạy song song trong cùng 1 job (rỗng -> dùng [profile])
    profile_name: String,
    mode: String,
    max_posts: usize,
    max_members: usize,
    filter: String,
    #[serde(default)]
    fresh: bool,
    #[serde(default = "default_true")]
    dedup: bool,
    #[serde(default)]
    max_age_days: i64,
    status: String, // queued|running|done|stopped|failed|needs_verification
    #[serde(default)]
    verification_state: String, // "" | "needs_post_check" | "verified"
    #[serde(default)]
    interrupted_before_restart: bool,
    groups: Vec<GroupTask>,
    log: Vec<String>,
    #[serde(skip)]
    stop_flag: bool,
    #[serde(skip)]
    child_pid: Option<u32>,
    #[serde(skip)]
    child_pids: Vec<u32>,
}

impl Job {
    fn effective_profiles(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.profiles {
            if !p.is_empty() && !out.contains(p) {
                out.push(p.clone());
            }
        }
        if out.is_empty() && !self.profile.is_empty() {
            out.push(self.profile.clone());
        }
        out
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct ToolJob {
    id: String,
    created: u64,
    kind: String, // web | seo-suggest | seo-audit | seo-audit-site
    title: String,
    status: String, // queued|running|done|stopped|failed|needs_verification
    #[serde(default)]
    verification_state: String, // "" | "needs_post_check" | "verified"
    #[serde(default)]
    interrupted_before_restart: bool,
    out_dir: String,
    params: serde_json::Value,
    log: Vec<String>,
    #[serde(skip)]
    stop_flag: bool,
    #[serde(skip)]
    child_pid: Option<u32>,
}

struct LoginSession {
    browser: Browser,
    page: chromiumoxide::Page,
    handle: tokio::task::JoinHandle<()>,
    session_lock: ProfileSessionGuard,
}

struct AppState {
    data_root: PathBuf,
    jobs: Mutex<Vec<Job>>,
    tools: Mutex<Vec<ToolJob>>,
    seeds: Mutex<Vec<SeedItem>>,
    campaigns: Mutex<Vec<Campaign>>,
    schedules: Mutex<Vec<Schedule>>,
    persist_lock: Mutex<()>,
    persist_errors: Mutex<HashMap<String, PersistErrorRecord>>,
    running: Mutex<bool>,
    logins: Mutex<HashMap<String, LoginSession>>,
    login_start: Mutex<()>,
}

impl AppState {
    fn jobs_file(&self) -> PathBuf {
        self.data_root.join("jobs.json")
    }
    async fn persist_checked(&self) -> Result<(), Vec<String>> {
        let _pg = self.persist_lock.lock().await;
        let jobs_snap: Vec<Job> = { self.jobs.lock().await.iter().cloned().collect() };
        let tools_snap: Vec<ToolJob> = { self.tools.lock().await.iter().cloned().collect() };
        let seeds_snap: Vec<SeedItem> = { self.seeds.lock().await.iter().cloned().collect() };
        let camps_snap: Vec<Campaign> = { self.campaigns.lock().await.iter().cloned().collect() };
        let sched_snap: Vec<Schedule> = { self.schedules.lock().await.iter().cloned().collect() };

        let mut errs: Vec<String> = Vec::new();
        let targets: Vec<(&str, PathBuf, Result<(), String>)> = vec![
            ("jobs", self.jobs_file(), persist_json_atomic("jobs", &self.jobs_file(), &jobs_snap, false)),
            ("tools", self.data_root.join("tools.json"), persist_json_atomic("tools", &self.data_root.join("tools.json"), &tools_snap, false)),
            ("seeds", self.data_root.join("seeds.json"), persist_json_atomic("seeds", &self.data_root.join("seeds.json"), &seeds_snap, false)),
            ("campaigns", self.data_root.join("campaigns.json"), persist_json_atomic("campaigns", &self.data_root.join("campaigns.json"), &camps_snap, false)),
            ("schedules", self.data_root.join("schedules.json"), persist_json_atomic("schedules", &self.data_root.join("schedules.json"), &sched_snap, false)),
        ];

        let mut perr_map = self.persist_errors.lock().await;
        for (subsys, path, res) in targets {
            match res {
                Ok(()) => {
                    perr_map.remove(subsys);
                }
                Err(e) => {
                    eprintln!("{e}");
                    perr_map.insert(
                        subsys.to_string(),
                        PersistErrorRecord {
                            subsystem: subsys.to_string(),
                            path: path.display().to_string(),
                            error: e.clone(),
                            at: now_s(),
                        },
                    );
                    errs.push(e);
                }
            }
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
    async fn persist(&self) {
        let _ = self.persist_checked().await;
    }
}

fn recover_jobs_after_restart(jobs: &mut [Job]) -> usize {
    let mut touched = 0usize;
    for j in jobs.iter_mut() {
        if j.status == "running" {
            j.status = "needs_verification".into();
            j.verification_state = "needs_post_check".into();
            j.interrupted_before_restart = true;
            j.log.push("Panel khởi động lại khi job đang chạy — giữ trạng thái cần hậu kiểm (needs_post_check)".into());
            touched += 1;
        } else if j.status == "queued" {
            j.status = "failed".into();
            j.interrupted_before_restart = true;
            j.log.push("Panel khởi động lại trước khi job kịp chạy".into());
            touched += 1;
        }
    }
    touched
}

fn recover_tools_after_restart(tools: &mut [ToolJob]) -> usize {
    let mut touched = 0usize;
    for j in tools.iter_mut() {
        if j.status == "running" {
            j.status = "needs_verification".into();
            j.verification_state = "needs_post_check".into();
            j.interrupted_before_restart = true;
            j.log.push("Panel khởi động lại khi tool đang chạy — giữ trạng thái cần hậu kiểm (needs_post_check)".into());
            touched += 1;
        } else if j.status == "queued" {
            j.status = "failed".into();
            j.interrupted_before_restart = true;
            j.log.push("Panel khởi động lại trước khi tool kịp chạy".into());
            touched += 1;
        }
    }
    touched
}

async fn push_log(st: &Arc<AppState>, job_id: &str, line: String) {
    let mut jobs = st.jobs.lock().await;
    if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
        j.log.push(line);
        if j.log.len() > 400 {
            let cut = j.log.len() - 400;
            j.log.drain(0..cut);
        }
    }
}

// ---------- auth + CORS cục bộ cho Chrome Extension ----------
fn allowed_ext_origin(headers: &HeaderMap) -> Option<String> {
    let origin = headers.get("origin")?.to_str().ok()?;
    if let Some(id) = origin.strip_prefix("chrome-extension://") {
        return (id.len() == 32 && id.bytes().all(|c| (b'a'..=b'p').contains(&c)))
            .then(|| origin.to_string());
    }
    let authority = origin.strip_prefix("http://")?;
    if authority.contains('@') {
        return None;
    }
    let authority = authority.parse::<axum::http::uri::Authority>().ok()?;
    matches!(authority.host(), "localhost" | "127.0.0.1").then(|| origin.to_string())
}

fn attach_ext_cors(mut resp: Response, origin: Option<&str>) -> Response {
    if let Some(orig) = origin {
        if let Ok(v) = orig.parse() {
            resp.headers_mut().insert("access-control-allow-origin", v);
            resp.headers_mut().insert(
                "access-control-allow-headers",
                "content-type, x-panel-token, authorization".parse().unwrap(),
            );
            resp.headers_mut().insert(
                "access-control-allow-methods",
                "GET, POST, DELETE, OPTIONS".parse().unwrap(),
            );
            resp.headers_mut().insert("vary", "Origin".parse().unwrap());
        }
    }
    resp
}

fn evaluate_panel_auth(
    token_res: Result<String, String>,
    headers: &HeaderMap,
    query: Option<&str>,
) -> Result<Option<String>, (StatusCode, &'static str)> {
    let token = match token_res {
        Ok(t) if !t.is_empty() => t,
        _ => {
            return Err((
                StatusCode::UNAUTHORIZED,
                "<h3>Panel thiếu hoặc không đọc được token xác thực (fail-closed) — vui lòng kiểm tra tệp .token.</h3>",
            ));
        }
    };
    let q_token = query.and_then(|q| {
        q.split('&').find_map(|kv| kv.strip_prefix("token=")).map(|v| v.to_string())
    });
    let header_token = headers
        .get("x-panel-token")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
                .map(|s| s.trim().to_string())
        });
    let cookie_ok = headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .map(|c| c.split(';').any(|p| p.trim() == format!("panel_token={token}")))
        .unwrap_or(false);
    if cookie_ok || header_token.as_deref() == Some(token.as_str()) {
        return Ok(None);
    }
    if let Some(t) = q_token {
        if t == token {
            return Ok(Some(format!("panel_token={token}; Path=/; Max-Age=2592000; SameSite=Lax; HttpOnly")));
        }
    }
    Err((StatusCode::UNAUTHORIZED, "<h3>Cần mở panel bằng link có token.</h3>"))
}

async fn auth(State(_st): State<Arc<AppState>>, req: axum::extract::Request, next: Next) -> Response {
    let headers = req.headers().clone();
    let origin = allowed_ext_origin(&headers);
    let uri = req.uri().clone();

    if req.method() == axum::http::Method::OPTIONS && uri.path().starts_with("/api/ext/") {
        return attach_ext_cors(StatusCode::NO_CONTENT.into_response(), origin.as_deref());
    }

    match evaluate_panel_auth(read_panel_token(), &headers, uri.query()) {
        Ok(set_cookie) => {
            let mut resp = next.run(req).await;
            if let Some(cookie_val) = set_cookie {
                if let Ok(hv) = cookie_val.parse() {
                    resp.headers_mut().insert("set-cookie", hv);
                }
            }
            attach_ext_cors(resp, origin.as_deref())
        }
        Err((status, html)) => attach_ext_cors((status, Html(html)).into_response(), origin.as_deref()),
    }
}

// ---------- resolve link share → nhóm ----------
fn extract_group_ref(url: &str) -> Option<String> {
    let re_part = url.split("/groups/").nth(1)?;
    let seg = re_part.split(['/', '?', '#']).next()?.to_string();
    if seg.is_empty() {
        None
    } else {
        Some(format!("https://www.facebook.com/groups/{seg}"))
    }
}

/// Chuẩn hóa tức thì các link/ID/slug nhóm trực tiếp (không cần mở Chrome giải link);
/// chỉ các link rút gọn (/share/g/, fb.me...) mới cần mở Chrome resolve.
fn try_direct_group_ref(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() || t.contains("/share/") || t.contains("fb.me/") {
        return None;
    }
    if let Some(u) = extract_group_ref(t) {
        return Some(u);
    }
    if t.contains("facebook.com/groups/") {
        return extract_group_ref(&format!("https://{t}"));
    }
    if !t.contains("://") && !t.contains('/') && !t.contains(char::is_whitespace) && !t.contains('.') {
        return Some(format!("https://www.facebook.com/groups/{t}"));
    }
    None
}

static XVFB_DISP_SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(120);
fn next_xvfb_display() -> u32 {
    120 + (XVFB_DISP_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst) % 140)
}

fn ui_prefs_file() -> PathBuf {
    data_dir().join("ui-prefs.json")
}
fn wslg_available() -> bool {
    std::path::Path::new("/tmp/.X11-unix/X0").exists()
}
fn show_browser_enabled() -> bool {
    std::fs::read_to_string(ui_prefs_file())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["show_browser"].as_bool())
        .unwrap_or(true)
}
fn save_show_browser(enabled: bool) {
    let mut obj = std::fs::read_to_string(ui_prefs_file())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    obj["show_browser"] = serde_json::Value::Bool(enabled);
    if let Some(p) = ui_prefs_file().parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(s) = serde_json::to_string_pretty(&obj) {
        let _ = std::fs::write(ui_prefs_file(), s);
    }
}
/// Khởi chạy tool trình duyệt:
/// - Khi bật `show_browser` và WSLg sẵn sàng (`/tmp/.X11-unix/X0`): chạy trực tiếp lên màn hình Windows (`DISPLAY=:0`),
///   xoá `XAUTHORITY` cũ của xvfb-run để Chrome hiển thị cửa sổ trực tiếp cho người dùng quan sát.
/// - Khi tắt hoặc chạy trên VPS không màn hình: bọc qua `xvfb-run -a -n <disp>` để chạy ngầm.
fn browser_command(bin: &str) -> Command {
    if show_browser_enabled() && wslg_available() {
        let xdg = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/user/1000".into());
        let mut cmd = Command::new(bin);
        cmd.env("DISPLAY", ":0")
            .env("WAYLAND_DISPLAY", "wayland-0")
            .env("XDG_RUNTIME_DIR", xdg)
            .env_remove("XAUTHORITY");
        cmd
    } else {
        let disp = next_xvfb_display();
        let mut cmd = Command::new("xvfb-run");
        cmd.arg("-a").arg("-n").arg(disp.to_string()).arg(bin);
        cmd
    }
}

#[derive(Deserialize)]
struct UiPrefsReq {
    show_browser: Option<bool>,
}

async fn api_ui_prefs_get() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "show_browser": show_browser_enabled(),
        "wslg_available": wslg_available(),
    }))
}

async fn api_ui_prefs_save(Json(req): Json<UiPrefsReq>) -> Json<serde_json::Value> {
    if let Some(v) = req.show_browser {
        save_show_browser(v);
    }
    Json(serde_json::json!({
        "ok": true,
        "show_browser": show_browser_enabled(),
        "wslg_available": wslg_available(),
    }))
}


/// Gỡ an toàn các file SingletonLock/SingletonCookie/SingletonSocket chết do Chrome/chromiumoxide để lại.
/// So khớp chính xác theo từng tham số NUL-separated (--user-data-dir=<dir>) để tránh nhầm fb-profile với fb-profile-acc4.
fn find_live_chrome_for_profile(profile_dir: &str) -> Option<u32> {
    let norm = profile_dir.trim_end_matches('/');
    let lock_path = std::path::Path::new(norm).join("SingletonLock");
    if let Ok(target) = std::fs::read_link(&lock_path) {
        let s = target.to_string_lossy();
        if let Some(pid_str) = s.rsplit('-').next() {
            if let Ok(pid) = pid_str.parse::<u32>() {
                if let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) {
                    let cmd = String::from_utf8_lossy(&raw).to_lowercase();
                    if cmd.contains("chrom") {
                        return Some(pid);
                    }
                }
            }
        }
    }
    let eq_flag = format!("--user-data-dir={norm}");
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for ent in entries.flatten() {
            let name = ent.file_name();
            let ns = name.to_string_lossy();
            if !ns.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Ok(raw) = std::fs::read(ent.path().join("cmdline")) {
                let mut is_chrom = false;
                let mut exact_match = false;
                let mut prev_udd = false;
                for part in raw.split(|&b| b == 0) {
                    let s = String::from_utf8_lossy(part);
                    let st = s.trim_end_matches('/');
                    if st.to_lowercase().contains("chrom") {
                        is_chrom = true;
                    }
                    if st == eq_flag || (prev_udd && st == norm) {
                        exact_match = true;
                    }
                    prev_udd = st == "--user-data-dir";
                }
                if is_chrom && exact_match {
                    if let Ok(pid) = ns.parse::<u32>() {
                        return Some(pid);
                    }
                }
            }
        }
    }
    None
}

// ---------- Mục 1: Khóa phiên nguyên tử dùng chung theo thư mục profile chuẩn hóa ----------

#[cfg(unix)]
extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

fn canonical_profile_dir_str(raw: &str) -> String {
    let trimmed = raw.trim();
    let low = trimmed.to_ascii_lowercase();
    let mapped = match low.as_str() {
        "main" | "acc01" | "acc1" => "/home/ethan/fb-crawler/data/fb-profile".to_string(),
        "acc02" | "acc2" | "nion" => "/home/ethan/fb-crawler/data/fb-profile-acc3".to_string(),
        "acc03" | "acc3" => "/home/ethan/fb-crawler/data/fb-profile-acc4".to_string(),
        "acc04" | "acc4" => "/home/ethan/fb-crawler/data/fb-profile-acc8".to_string(),
        "acc05" | "acc5" => "/home/ethan/fb-crawler/data/fb-profile-acc9".to_string(),
        "acc30" => "/home/ethan/fb-crawler/data/fb-profile-acc30".to_string(),
        _ => {
            if low.starts_with("acc") && low.len() >= 4 && low.len() <= 5 && low[3..].chars().all(|c| c.is_ascii_digit()) {
                format!("/home/ethan/fb-crawler/data/fb-profile-{low}")
            } else {
                trimmed.to_string()
            }
        }
    };
    let resolved = std::fs::canonicalize(&mapped)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(mapped);
    let mut norm = resolved.replace('\\', "/");
    while norm.contains("//") && !norm.starts_with("//") {
        norm = norm.replace("//", "/");
    }
    let out = norm.trim_end_matches('/').to_string();
    if out.is_empty() { "/".to_string() } else { out }
}

fn infer_profile_id_from_dir(raw: &str) -> String {
    let cdir = canonical_profile_dir_str(raw);
    match cdir.as_str() {
        "/home/ethan/fb-crawler/data/fb-profile" => "main".to_string(),
        "/home/ethan/fb-crawler/data/fb-profile-acc3" => "acc02".to_string(),
        "/home/ethan/fb-crawler/data/fb-profile-acc4" => "acc03".to_string(),
        "/home/ethan/fb-crawler/data/fb-profile-acc8" => "acc04".to_string(),
        "/home/ethan/fb-crawler/data/fb-profile-acc9" => "acc05".to_string(),
        "/home/ethan/fb-crawler/data/fb-profile-acc30" => "acc30".to_string(),
        _ => {
            let base = cdir.rsplit('/').next().unwrap_or(&cdir).to_ascii_lowercase();
            base.strip_prefix("fb-profile-").unwrap_or(&base).to_string()
        }
    }
}

fn is_pid_alive_os(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let p = PathBuf::from(format!("/proc/{pid}"));
    if !p.exists() {
        return false;
    }
    if let Ok(stat) = std::fs::read_to_string(p.join("stat")) {
        if let Some(rparen) = stat.rfind(')') {
            let state = stat[rparen + 1..].trim_start().chars().next().unwrap_or('?');
            if state == 'Z' {
                return false;
            }
        }
    }
    true
}

fn profile_sessions_path() -> PathBuf {
    data_dir().join("profile-sessions.json")
}

fn with_profile_sessions_locked<T, F>(sessions_path: &std::path::Path, f: F) -> Result<T, String>
where
    F: FnOnce(&mut serde_json::Value) -> T,
{
    if let Some(parent) = sessions_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let lock_path = sessions_path.with_extension("lock");
    let lock_file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("Không mở được file khóa phiên: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { flock(lock_file.as_raw_fd(), 2 /* LOCK_EX */) };
        if rc != 0 {
            return Err("flock LOCK_EX profile-sessions thất bại".into());
        }
    }
    let mut store: serde_json::Value = std::fs::read_to_string(sessions_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &serde_json::Value| v.is_object())
        .unwrap_or_else(|| serde_json::json!({"version": 1, "locks": {}, "waiting": {}}));
    if !store["locks"].is_object() {
        store["locks"] = serde_json::json!({});
    }
    if !store["waiting"].is_object() {
        store["waiting"] = serde_json::json!({});
    }
    let res = f(&mut store);
    store["version"] = serde_json::json!(1);
    store["updated_at"] = serde_json::json!(now_s());
    let tmp = sessions_path.with_extension(format!("json.{}.tmp", std::process::id()));
    if let Ok(payload) = serde_json::to_string_pretty(&store) {
        if std::fs::write(&tmp, payload).is_ok() {
            let _ = std::fs::rename(&tmp, sessions_path);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        unsafe { flock(lock_file.as_raw_fd(), 8 /* LOCK_UN */) };
    }
    Ok(res)
}

fn gen_session_token() -> String {
    let mut r = SimpleRng(rng_seed() ^ (std::process::id() as u64));
    let a = r.next();
    let b = r.next();
    format!("{:08x}{:08x}", (a as u32), (b as u32))
}

struct ProfileSessionGuard {
    sessions_path: PathBuf,
    canonical_dir: String,
    job_id: String,
    token: String,
    released: bool,
}

impl ProfileSessionGuard {
    fn acquire(profile_or_dir: &str, job_id: &str, role: &str, enqueue_if_busy: bool) -> Result<Self, String> {
        let sp = profile_sessions_path();
        Self::acquire_with(
            &sp,
            profile_or_dir,
            job_id,
            role,
            std::process::id(),
            enqueue_if_busy,
            is_pid_alive_os,
            find_live_chrome_for_profile,
        )
    }

    fn acquire_with<FPid, FChr>(
        sessions_path: &std::path::Path,
        profile_or_dir: &str,
        job_id: &str,
        role: &str,
        owner_pid: u32,
        enqueue_if_busy: bool,
        pid_alive: FPid,
        chrome_pid: FChr,
    ) -> Result<Self, String>
    where
        FPid: Fn(u32) -> bool,
        FChr: Fn(&str) -> Option<u32>,
    {
        let cdir = canonical_profile_dir_str(profile_or_dir);
        let pid_lbl = infer_profile_id_from_dir(profile_or_dir);
        let ts = now_s();
        let token = gen_session_token();
        let out = with_profile_sessions_locked(sessions_path, |store| -> Result<String, String> {
            let mut reclaim = false;
            if let Some(cur) = store["locks"].get(&cdir).cloned() {
                let cur_job = cur["job_id"].as_str().unwrap_or("");
                let cur_owner = cur["owner_pid"].as_u64().unwrap_or(0) as u32;
                let cur_browser = cur["browser_pid"].as_u64().unwrap_or(0) as u32;
                let cur_role = cur["role"].as_str().unwrap_or("job");
                if cur_job == job_id && cur_owner == owner_pid {
                    let cur_tok = cur["token"].as_str().unwrap_or(&token).to_string();
                    if let Some(obj) = store["locks"][&cdir].as_object_mut() {
                        obj.insert("updated_at".into(), serde_json::json!(ts));
                    }
                    return Ok(cur_tok);
                }
                let live_chrome = chrome_pid(&cdir);
                let held = (cur_owner > 0 && pid_alive(cur_owner))
                    || (cur_browser > 0 && pid_alive(cur_browser))
                    || live_chrome.is_some();
                if held {
                    if enqueue_if_busy {
                        if let Some(wmap) = store["waiting"].as_object_mut() {
                            let arr = wmap.entry(cdir.clone()).or_insert_with(|| serde_json::json!([]));
                            if let Some(list) = arr.as_array_mut() {
                                if !list.iter().any(|x| x["job_id"].as_str() == Some(job_id)) {
                                    list.push(serde_json::json!({
                                        "job_id": job_id,
                                        "role": role,
                                        "profile_id": pid_lbl,
                                        "requested_at": ts,
                                        "blocked_by_job": cur_job,
                                        "blocked_by_role": cur_role,
                                    }));
                                }
                            }
                        }
                    }
                    return Err(format!(
                        "Hồ sơ {pid_lbl} đang được giữ bởi job '{cur_job}' (vai trò: {cur_role}, PID {cur_owner}) — không thể mở phiên song song."
                    ));
                }
                reclaim = true;
            }
            if reclaim {
                if let Some(lmap) = store["locks"].as_object_mut() {
                    lmap.remove(&cdir);
                }
            }
            if let Some(stray) = chrome_pid(&cdir) {
                return Err(format!(
                    "Hồ sơ {pid_lbl} đang có trình duyệt Chrome ngoài luồng (PID {stray}) hoạt động."
                ));
            }
            store["locks"][&cdir] = serde_json::json!({
                "canonical_dir": cdir,
                "profile_id": pid_lbl,
                "job_id": job_id,
                "token": token,
                "role": role,
                "owner_pid": owner_pid,
                "browser_pid": 0,
                "started_at": ts,
                "updated_at": ts,
                "note": "",
            });
            if let Some(wmap) = store["waiting"].as_object_mut() {
                if let Some(arr) = wmap.get_mut(&cdir).and_then(|v| v.as_array_mut()) {
                    arr.retain(|x| x["job_id"].as_str() != Some(job_id));
                    if arr.is_empty() {
                        wmap.remove(&cdir);
                    }
                }
            }
            Ok(token.clone())
        })??;
        Ok(Self {
            sessions_path: sessions_path.to_path_buf(),
            canonical_dir: cdir,
            job_id: job_id.to_string(),
            token: out,
            released: false,
        })
    }

    fn update_browser_pid(&self, bpid: u32) {
        if self.released || bpid == 0 {
            return;
        }
        let _ = with_profile_sessions_locked(&self.sessions_path, |store| {
            if let Some(cur) = store["locks"].get_mut(&self.canonical_dir) {
                if cur["job_id"].as_str() == Some(self.job_id.as_str())
                    && cur["token"].as_str() == Some(self.token.as_str())
                {
                    cur["browser_pid"] = serde_json::json!(bpid);
                    cur["updated_at"] = serde_json::json!(now_s());
                }
            }
        });
    }

    fn release(&mut self) -> bool {
        if self.released {
            return false;
        }
        self.released = true;
        profile_session_release_explicit(&self.sessions_path, &self.canonical_dir, &self.job_id, &self.token)
    }
}

impl Drop for ProfileSessionGuard {
    fn drop(&mut self) {
        if !self.released && find_live_chrome_for_profile(&self.canonical_dir).is_none() {
            self.release();
        }
    }
}

fn profile_session_release_explicit(sessions_path: &std::path::Path, profile_or_dir: &str, job_id: &str, token: &str) -> bool {
    let cdir = canonical_profile_dir_str(profile_or_dir);
    with_profile_sessions_locked(sessions_path, |store| {
        let matches = store["locks"]
            .get(&cdir)
            .is_some_and(|cur| {
                cur["job_id"].as_str() == Some(job_id) && cur["token"].as_str() == Some(token)
            });
        if matches {
            if let Some(lmap) = store["locks"].as_object_mut() {
                lmap.remove(&cdir);
            }
            true
        } else {
            false
        }
    })
    .unwrap_or(false)
}

fn profile_session_busy_message(profile_or_dir: &str) -> Option<String> {
    let sp = profile_sessions_path();
    let cdir = canonical_profile_dir_str(profile_or_dir);
    let pid_lbl = infer_profile_id_from_dir(profile_or_dir);
    with_profile_sessions_locked(&sp, |store| {
        if let Some(cur) = store["locks"].get(&cdir) {
            let cur_job = cur["job_id"].as_str().unwrap_or("?");
            let cur_owner = cur["owner_pid"].as_u64().unwrap_or(0) as u32;
            let cur_browser = cur["browser_pid"].as_u64().unwrap_or(0) as u32;
            let cur_role = cur["role"].as_str().unwrap_or("job");
            let live_chrome = find_live_chrome_for_profile(&cdir);
            if (cur_owner > 0 && is_pid_alive_os(cur_owner))
                || (cur_browser > 0 && is_pid_alive_os(cur_browser))
                || live_chrome.is_some()
            {
                return Some(format!(
                    "Hồ sơ {pid_lbl} đang được giữ bởi job '{cur_job}' (vai trò: {cur_role}, PID {cur_owner}) — chờ xong rồi thử lại."
                ));
            }
        }
        if let Some(stray) = find_live_chrome_for_profile(&cdir) {
            return Some(format!(
                "Hồ sơ {pid_lbl} đang có trình duyệt Chrome (PID {stray}) hoạt động."
            ));
        }
        None
    })
    .ok()
    .flatten()
}

async fn release_lock_after_chrome_exit(mut guard: ProfileSessionGuard) {
    for _ in 0..12 {
        if find_live_chrome_for_profile(&guard.canonical_dir).is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    if find_live_chrome_for_profile(&guard.canonical_dir).is_none() {
        guard.release();
    }
}

#[cfg(test)]
mod panel_profile_session_lock_tests {
    use super::*;

    #[test]
    fn panel_canonical_alias_busy_stale_release_and_crash_reclaim() {
        assert_eq!(canonical_profile_dir_str("main"), canonical_profile_dir_str("acc01"));
        assert_eq!(canonical_profile_dir_str("nion"), canonical_profile_dir_str("acc02"));

        let dir = std::env::temp_dir().join(format!("panel-psl-{}", now_s()));
        let _ = std::fs::create_dir_all(&dir);
        let sp = dir.join("profile-sessions.json");

        let mut g1 = ProfileSessionGuard::acquire_with(
            &sp, "main", "crawl-job-1", "crawl", 4444, false,
            |p| p == 4444, |_| None,
        ).expect("first lock should succeed");

        // Alias `acc01` collides with `main`
        let err = ProfileSessionGuard::acquire_with(
            &sp, "acc01", "manual-login-1", "manual_login", 5555, true,
            |p| p == 4444, |_| None,
        ).err().expect("manual login on busy alias must be rejected");
        assert!(err.contains("crawl-job-1"));

        // Stale callback from old job does NOT clear active lock
        assert!(!profile_session_release_explicit(&sp, "main", "old-job", "deadbeef"));
        assert!(!profile_session_release_explicit(&sp, "main", "crawl-job-1", "wrongtoken"));

        // Worker crashed while Chrome still alive -> DO NOT reclaim
        assert!(ProfileSessionGuard::acquire_with(
            &sp, "main", "next-job", "crawl", 6666, false,
            |_| false, |_| Some(7777),
        ).is_err());

        // Worker exited AND Chrome closed -> reclaim cleanly
        let mut g2 = ProfileSessionGuard::acquire_with(
            &sp, "main", "next-job", "crawl", 6666, false,
            |_| false, |_| None,
        ).expect("reclaim must succeed once owner and chrome exited");

        // Late release from g1 must NOT clear g2!
        assert!(!g1.release());
        assert!(g2.release());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn make_sample_job(id: &str, status: &str) -> Job {
        Job {
            id: id.to_string(),
            created: 1_796_400_000,
            profile: "main".into(),
            profiles: vec!["main".into()],
            profile_name: "Main".into(),
            mode: "posts".into(),
            max_posts: 10,
            max_members: 10,
            filter: "heybay".into(),
            fresh: true,
            dedup: true,
            max_age_days: 0,
            status: status.into(),
            verification_state: String::new(),
            interrupted_before_restart: false,
            groups: vec![],
            log: vec!["created".into()],
            stop_flag: false,
            child_pid: None,
            child_pids: vec![],
        }
    }

    #[test]
    fn p0_1_atomic_persist_recovers_from_corrupt_primary_and_preserves_verification_on_restart() {
        let dir = std::env::temp_dir().join(format!("panel-p0-atomic-{}", now_s()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let jf = dir.join("jobs.json");

        // Ghi hợp lệ lần 1 -> rồi ghi hợp lệ lần 2 (tạo .bak của lần 1)
        let v1 = vec![make_sample_job("job-1", "done")];
        persist_json_atomic("jobs", &jf, &v1, false).unwrap();
        let v2 = vec![make_sample_job("job-1", "done"), make_sample_job("job-2", "running")];
        persist_json_atomic("jobs", &jf, &v2, false).unwrap();

        // Giả lập crash cắt ngang làm tệp chính hỏng JSON -> phải khôi phục từ .bak hợp lệ!
        std::fs::write(&jf, "{truncated-json").unwrap();
        let (recovered, note) = load_json_with_backup::<Vec<Job>>("jobs", &jf);
        assert!(note.unwrap_or_default().starts_with("recovered_from_bak:"));
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].id, "job-1");

        // Giả lập restart khi có 1 job running và 1 job queued -> giữ needs_post_check cho running!
        let mut after = vec![make_sample_job("job-run", "running"), make_sample_job("job-q", "queued")];
        assert_eq!(recover_jobs_after_restart(&mut after), 2);
        assert_eq!(after[0].status, "needs_verification");
        assert_eq!(after[0].verification_state, "needs_post_check");
        assert!(after[0].interrupted_before_restart);
        assert_eq!(after[1].status, "failed");
        assert_eq!(after[1].verification_state, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn p0_1_concurrent_persist_keeps_both_jobs_and_surfaces_write_errors() {
        let dir = std::env::temp_dir().join(format!("panel-p0-conc-{}", now_s()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let st = Arc::new(AppState {
            data_root: dir.clone(),
            jobs: Mutex::new(vec![]),
            tools: Mutex::new(vec![]),
            seeds: Mutex::new(vec![]),
            campaigns: Mutex::new(vec![]),
            schedules: Mutex::new(vec![]),
            persist_lock: Mutex::new(()),
            persist_errors: Mutex::new(HashMap::new()),
            running: Mutex::new(false),
            logins: Mutex::new(HashMap::new()),
            login_start: Mutex::new(()),
        });

        let st_a = st.clone();
        let st_b = st.clone();
        let (ra, rb) = tokio::join!(
            async move {
                st_a.jobs.lock().await.push(make_sample_job("job-A", "done"));
                st_a.persist_checked().await
            },
            async move {
                st_b.jobs.lock().await.push(make_sample_job("job-B", "done"));
                st_b.persist_checked().await
            }
        );
        assert!(ra.is_ok() && rb.is_ok());
        let (loaded, _) = load_json_with_backup::<Vec<Job>>("jobs", &dir.join("jobs.json"));
        let ids: HashSet<String> = loaded.into_iter().map(|j| j.id).collect();
        assert!(ids.contains("job-A") && ids.contains("job-B"));

        // Giả lập lỗi đĩa (đích là file thay vì thư mục) -> phải trả lỗi có tên phân hệ [persist:jobs]
        let bad_root = dir.join("not-a-dir");
        std::fs::write(&bad_root, "blocker").unwrap();
        let bad_st = AppState {
            data_root: bad_root,
            jobs: Mutex::new(vec![make_sample_job("job-X", "done")]),
            tools: Mutex::new(vec![]),
            seeds: Mutex::new(vec![]),
            campaigns: Mutex::new(vec![]),
            schedules: Mutex::new(vec![]),
            persist_lock: Mutex::new(()),
            persist_errors: Mutex::new(HashMap::new()),
            running: Mutex::new(false),
            logins: Mutex::new(HashMap::new()),
            login_start: Mutex::new(()),
        };
        let err = bad_st.persist_checked().await.unwrap_err();
        assert!(err.iter().any(|m| m.contains("[persist:jobs]")));
        assert!(bad_st.persist_errors.lock().await.contains_key("jobs"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persist_keeps_a_valid_backup_and_reports_backup_write_failure() {
        let dir = std::env::temp_dir().join(format!("panel-backup-{}-{}", std::process::id(), now_s()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("jobs.json");
        let backup = dir.join("jobs.json.bak");
        let first = vec![make_sample_job("first", "done")];
        let second = vec![make_sample_job("second", "done")];
        persist_json_atomic("jobs", &path, &first, false).unwrap();
        persist_json_atomic("jobs", &path, &second, false).unwrap();
        let good_backup = std::fs::read(&backup).unwrap();

        persist_json_atomic("jobs", &path, &second, false).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), good_backup);
        std::fs::write(&path, b"[{}]").unwrap();
        persist_json_atomic("jobs", &path, &second, false).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), good_backup);

        std::fs::remove_file(&backup).unwrap();
        std::fs::create_dir(&backup).unwrap();
        let error = persist_json_atomic("jobs", &path, &first, false).unwrap_err();
        assert!(error.contains("[persist:jobs]") && error.contains("jobs.json.bak"));
        let (loaded, _) = load_json_with_backup::<Vec<Job>>("jobs", &path);
        assert_eq!(loaded[0].id, "second");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn p0_2_panel_auth_fails_closed_when_token_missing_or_empty() {
        let headers = HeaderMap::new();
        // Thiếu file token -> PHẢI từ chối 401 (fail-closed)
        let missing = evaluate_panel_auth(Err("missing".into()), &headers, None);
        assert_eq!(missing.unwrap_err().0, StatusCode::UNAUTHORIZED);

        // Token rỗng -> PHẢI từ chối 401
        let empty = evaluate_panel_auth(Ok(String::new()), &headers, None);
        assert_eq!(empty.unwrap_err().0, StatusCode::UNAUTHORIZED);

        // Token hợp lệ nhưng query sai -> từ chối 401
        let wrong = evaluate_panel_auth(Ok("DUMMY_TOKEN_ABC".into()), &headers, Some("token=WRONG"));
        assert_eq!(wrong.unwrap_err().0, StatusCode::UNAUTHORIZED);

        // Token đúng qua header -> cho qua
        let mut ok_headers = HeaderMap::new();
        ok_headers.insert("x-panel-token", "DUMMY_TOKEN_ABC".parse().unwrap());
        assert!(evaluate_panel_auth(Ok("DUMMY_TOKEN_ABC".into()), &ok_headers, None).is_ok());
        assert_eq!(evaluate_panel_auth(Err("unreadable".into()), &ok_headers, None).unwrap_err().0, StatusCode::UNAUTHORIZED);

        for (header, value) in [("authorization", "Bearer DUMMY_TOKEN_ABC"), ("cookie", "other=1; panel_token=DUMMY_TOKEN_ABC")] {
            let mut ok_headers = HeaderMap::new();
            ok_headers.insert(header, value.parse().unwrap());
            assert!(evaluate_panel_auth(Ok("DUMMY_TOKEN_ABC".into()), &ok_headers, None).is_ok());
        }

        // Token đúng qua query -> cho qua và gắn Set-Cookie HttpOnly
        let q_ok = evaluate_panel_auth(Ok("DUMMY_TOKEN_ABC".into()), &headers, Some("token=DUMMY_TOKEN_ABC")).unwrap();
        let ck = q_ok.expect("should set cookie");
        assert!(ck.contains("HttpOnly") && ck.contains("SameSite=Lax"));
    }

    #[test]
    fn extension_cors_requires_a_loopback_or_extension_origin() {
        for origin in [
            "http://localhost:3462",
            "http://127.0.0.1",
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
        ] {
            let mut headers = HeaderMap::new();
            headers.insert("origin", origin.parse().unwrap());
            assert_eq!(allowed_ext_origin(&headers).as_deref(), Some(origin));
        }

        for origin in ["http://localhost.example", "http://127.0.0.1.example", "http://other@localhost"] {
            let mut headers = HeaderMap::new();
            headers.insert("origin", origin.parse().unwrap());
            assert_eq!(allowed_ext_origin(&headers), None);
        }
    }

    #[test]
    fn p2_ops_overview_surfaces_actionable_items_and_manifest() {
        let mut j = make_sample_job("job-err-1", "needs_verification");
        j.interrupted_before_restart = true;
        let blocks = HashMap::from([(
            "acc11".to_string(),
            serde_json::json!({"reason": "Checkpoint Facebook — cần đăng nhập lại"}),
        )]);
        let autopilot = serde_json::json!({"stale": true, "service_state": "running", "age_seconds": 1800});
        let items = build_ops_attention_items(&[j], &[], &[], &[], &blocks, &autopilot, 2_000_000);
        assert!(items.iter().any(|x| x["id"] == "fb-job-err-1" && x["target_tab"] == "fb"));
        assert!(items.iter().any(|x| x["id"] == "blk-acc11" && x["target_tab"] == "accounts"));
        assert!(items.iter().any(|x| x["id"] == "autopilot-stale" && x["target_tab"] == "auto"));

        let dir = std::env::temp_dir().join(format!("panel-manifest-{}", now_s()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("deploy-manifest.json"),
            r#"{"release":"p2-wave3-test","deployed_at_ict":"2026-12-05T02:00:00+07:00","scope":"P2","files":{"a.py":"abc"}}"#,
        )
        .unwrap();
        let mf = read_deploy_manifest(&dir);
        assert_eq!(mf["available"], true);
        assert_eq!(mf["release"], "p2-wave3-test");
        assert_eq!(mf["files_count"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn clean_stale_chrome_locks(profile_dir: &str) -> Result<usize, String> {
    let norm = profile_dir.trim_end_matches('/');
    let dir = std::path::Path::new(norm);
    if !dir.is_dir() {
        return Ok(0);
    }
    // Chờ nhẹ tối đa 2 giây nếu Chrome từ nhóm trước vừa thoát nhưng chưa kịp giải phóng PID
    for attempt in 0..4 {
        if let Some(pid) = find_live_chrome_for_profile(norm) {
            if attempt < 3 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                continue;
            }
            return Err(format!("Profile đang có Chrome (PID {pid}) hoạt động — không xóa lock"));
        }
        break;
    }
    let mut removed = 0usize;
    for fname in ["SingletonLock", "SingletonCookie", "SingletonSocket"] {
        let lp = dir.join(fname);
        if lp.symlink_metadata().is_ok() && std::fs::remove_file(&lp).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

async fn resolve_links(profile_dir: &str, links: &[String], st: &Arc<AppState>, job_id: &str, proxy: &str) -> Vec<(String, String, String)> {
    // trả về (input, group_ref, name)
    let mut out = Vec::new();
    let resolve_lock = match ProfileSessionGuard::acquire(
        profile_dir,
        &format!("crawl-resolve-{job_id}"),
        "crawl_resolve",
        false,
    ) {
        Ok(g) => g,
        Err(msg) => {
            push_log(st, job_id, format!("[resolve] ⚠️ {msg}")).await;
            for l in links { out.push((l.clone(), String::new(), String::new())); }
            return out;
        }
    };
    match clean_stale_chrome_locks(profile_dir) {
        Ok(n) if n > 0 => push_log(st, job_id, format!("[resolve] 🧹 Đã tự dọn {n} file lock Chrome cũ trước khi giải link")).await,
        Err(msg) => {
            push_log(st, job_id, format!("[resolve] ⚠️ {msg}")).await;
            release_lock_after_chrome_exit(resolve_lock).await;
            for l in links { out.push((l.clone(), String::new(), String::new())); }
            return out;
        }
        _ => {}
    }
    let mut cfg = BrowserConfig::builder()
        .with_head()
        .user_data_dir(profile_dir)
        .arg("--no-sandbox")
        .arg("--use-gl=angle")
        .arg("--use-angle=gl")
        .arg("--enable-webgl")
        .arg("--ignore-gpu-blocklist")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--disable-features=AutomationControlled,WebRtcHideLocalIpsWithMdns")
        .arg("--window-size=1500,950");
    if !proxy.is_empty() {
        let ep = proxy_endpoint(proxy).await;
        cfg = cfg.arg(format!("--proxy-server={ep}"));
    }
    let config = cfg.build().expect("browser config");
    let (mut browser, mut handler) = match Browser::launch(config).await {
        Ok(v) => v,
        Err(e) => {
            push_log(st, job_id, format!("[resolve] Không mở được trình duyệt: {e}")).await;
            release_lock_after_chrome_exit(resolve_lock).await;
            for l in links {
                out.push((l.clone(), String::new(), String::new()));
            }
            return out;
        }
    };
    if let Some(bpid) = find_live_chrome_for_profile(profile_dir) {
        resolve_lock.update_browser_pid(bpid);
    }
    let h = tokio::spawn(async move { while let Some(_) = handler.next().await {} });
    let page = match browser.new_page("https://www.facebook.com/").await {
        Ok(p) => p,
        Err(e) => {
            push_log(st, job_id, format!("[resolve] Không tạo được tab: {e}")).await;
            let _ = browser.close().await;
            h.abort();
            release_lock_after_chrome_exit(resolve_lock).await;
            for l in links {
                out.push((l.clone(), String::new(), String::new()));
            }
            return out;
        }
    };
    let mut prev_input = String::new();
    let mut prev_gref = String::new();
    for l in links {
        // Chuẩn hoá đầu vào: ID số trần, slug trần hoặc link thiếu scheme → URL nhóm đầy đủ.
        // (Thiếu bước này, goto() với ID/slug trần sẽ thất bại và trình duyệt đứng yên
        //  ở trang nhóm trước → resolve nhầm sang nhóm cũ, lỗi đã gặp 25/11 tối.)
        let nav = if l.starts_with("http") {
            l.clone()
        } else if !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()) {
            format!("https://www.facebook.com/groups/{l}")
        } else if l.contains("facebook.com") {
            format!("https://{l}")
        } else if !l.is_empty() && !l.contains(char::is_whitespace) {
            format!("https://www.facebook.com/groups/{l}")
        } else {
            l.clone()
        };
        let _ = page.goto(nav.as_str()).await;
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        let cur = page.url().await.ok().flatten().unwrap_or_default();
        let mut name = page
            .evaluate(
                "() => { const h1=document.querySelector('h1'); return h1 ? (h1.innerText||'').split('\\n')[0].trim() : ''; }",
            )
            .await
            .ok()
            .and_then(|v| v.into_value::<String>().ok())
            .unwrap_or_default();
        let mut gref = extract_group_ref(&cur).unwrap_or_default();
        if gref.is_empty() {
            // Dự phòng: trang đích không đọc được nhưng đầu vào đã là link/ID nhóm rõ ràng
            // thì cứ để crawler tự mở (nó xử lý được ID số và link /groups/).
            gref = extract_group_ref(&nav).unwrap_or_default();
        }
        if !gref.is_empty() && gref == prev_gref && *l != prev_input {
            // Trang không hề chuyển (vẫn ở nhóm trước) mà lại nhận kết quả của nhóm trước
            // → không tin được, dùng ref suy từ chính đầu vào và để crawler tự mở.
            let fallback = extract_group_ref(&nav).unwrap_or_default();
            push_log(st, job_id, format!("[resolve] CẢNH BÁO: {l} không chuyển trang được (vẫn ở {gref}) — dùng ref từ đầu vào: {fallback}")).await;
            gref = fallback;
            name = String::new(); // tên đọc được là của trang cũ, không dùng
        }
        push_log(st, job_id, format!("[resolve] {l} → {gref} ({name})")).await;
        prev_input = l.clone();
        prev_gref = gref.clone();
        out.push((l.clone(), gref, name));
    }
    let _ = browser.close().await;
    h.abort();
    release_lock_after_chrome_exit(resolve_lock).await;
    out
}

// ---------- chạy job ----------
async fn set_group(st: &Arc<AppState>, job_id: &str, idx: usize, f: impl FnOnce(&mut GroupTask)) {
    let mut jobs = st.jobs.lock().await;
    if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
        if let Some(g) = j.groups.get_mut(idx) {
            f(g);
        }
    }
}

async fn run_job(st: Arc<AppState>, job_id: String) {
    let job0 = {
        let jobs = st.jobs.lock().await;
        jobs.iter().find(|j| j.id == job_id).cloned()
    };
    let Some(job0) = job0 else { return };
    let all_profs = profiles();
    let selected_profs: Vec<Profile> = job0
        .effective_profiles()
        .into_iter()
        .filter_map(|pid| all_profs.iter().find(|p| p.id == pid).cloned())
        .collect();
    if selected_profs.is_empty() {
        push_log(&st, &job_id, "Không tìm thấy profile hợp lệ".into()).await;
        let mut jobs = st.jobs.lock().await;
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            j.status = "failed".into();
        }
        drop(jobs);
        st.persist().await;
        return;
    }

    // Bước 1: chuẩn hoá nhanh các link trực tiếp; chỉ mở Chrome giải link nếu có link /share/g/
    let mut need_browser_idx: Vec<usize> = Vec::new();
    let mut need_browser_links: Vec<String> = Vec::new();
    for (i, g) in job0.groups.iter().enumerate() {
        if let Some(gref) = try_direct_group_ref(&g.input) {
            let gref2 = gref.clone();
            set_group(&st, &job_id, i, move |grp| {
                grp.group_ref = gref2;
                grp.status = "pending".into();
            })
            .await;
            push_log(&st, &job_id, format!("[nhóm {}] chuẩn hóa trực tiếp → {}", i + 1, gref)).await;
        } else {
            need_browser_idx.push(i);
            need_browser_links.push(g.input.clone());
        }
    }
    if !need_browser_links.is_empty() {
        let first_prof = &selected_profs[0];
        let first_proxy = proxy_for(&first_prof.id);
        push_log(
            &st,
            &job_id,
            format!("Đang giải {} link rút gọn bằng acc {}...", need_browser_links.len(), first_prof.name),
        )
        .await;
        let resolved = resolve_links(&first_prof.dir, &need_browser_links, &st, &job_id, &first_proxy).await;
        for (k, (_, gref, name)) in resolved.iter().enumerate() {
            let idx = need_browser_idx[k];
            let (gref2, name2) = (gref.clone(), name.clone());
            set_group(&st, &job_id, idx, move |g| {
                g.group_ref = gref2;
                g.name = name2;
                g.status = if g.group_ref.is_empty() { "failed".into() } else { "pending".into() };
                if g.group_ref.is_empty() {
                    g.error = "Không giải được link (nhóm kín hoặc link hỏng)".into();
                }
            })
            .await;
        }
    }
    st.persist().await;

    // Bước 2: xếp hàng các nhóm hợp lệ để dàn acc chạy song song (work-stealing queue)
    let pending_indices: VecDeque<usize> = {
        let jobs = st.jobs.lock().await;
        if let Some(j) = jobs.iter().find(|j| j.id == job_id) {
            j.groups
                .iter()
                .enumerate()
                .filter(|(_, g)| !g.group_ref.is_empty())
                .map(|(i, _)| i)
                .collect()
        } else {
            VecDeque::new()
        }
    };
    let total_valid = pending_indices.len();
    let worker_count = selected_profs.len().min(total_valid.max(1));
    let is_parallel = worker_count > 1;
    if is_parallel {
        let acc_names: Vec<String> = selected_profs.iter().take(worker_count).map(|p| p.id.clone()).collect();
        push_log(
            &st,
            &job_id,
            format!(
                "⚡ Bắt đầu cào SONG SONG {} nhóm bằng {} tài khoản: [{}]",
                total_valid,
                worker_count,
                acc_names.join(", ")
            ),
        )
        .await;
    }

    let member_budget = ((job0.max_members as u64).saturating_add(199) / 200).saturating_add(15);
    let max_minutes = match job0.mode.as_str() {
        "members" => member_budget.clamp(25, 180),
        "both" | "all" => member_budget.saturating_add(10).clamp(30, 180),
        _ => 10,
    };
    let queue = Arc::new(Mutex::new(pending_indices));
    let mut worker_handles = Vec::new();

    for (w_idx, prof) in selected_profs.into_iter().take(worker_count).enumerate() {
        let st_w = st.clone();
        let jid_w = job_id.clone();
        let q_w = queue.clone();
        let mode_w = job0.mode.clone();
        let filter_w = job0.filter.clone();
        let fresh_w = job0.fresh;
        let max_age_w = job0.max_age_days;
        let max_posts_w = job0.max_posts;
        let max_members_w = job0.max_members;

        worker_handles.push(tokio::spawn(async move {
            // Giãn nhịp khởi chạy nhẹ để tránh trùng lock Xvfb ở cùng 1 mili-giây
            if w_idx > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(800 * w_idx as u64)).await;
            }
            let proxy = proxy_for(&prof.id);
            if !proxy.is_empty() {
                push_log(&st_w, &jid_w, format!("[{} · proxy] chạy qua {}", prof.id, mask_proxy(&proxy))).await;
            } else {
                push_log(&st_w, &jid_w, format!("[{}] chạy bằng IP máy chủ (chưa gắn proxy)", prof.id)).await;
            }

            loop {
                let next_idx = {
                    let mut q = q_w.lock().await;
                    q.pop_front()
                };
                let Some(i) = next_idx else { break };

                let (stop, gref) = {
                    let jobs = st_w.jobs.lock().await;
                    if let Some(j) = jobs.iter().find(|j| j.id == jid_w) {
                        (j.stop_flag, j.groups[i].group_ref.clone())
                    } else {
                        (true, String::new())
                    }
                };
                if stop {
                    set_group(&st_w, &jid_w, i, |g| g.status = "skipped".into()).await;
                    continue;
                }
                if gref.is_empty() {
                    continue;
                }

                let out_dir = data_dir().join("jobs").join(&jid_w).join(format!("g{:02}", i + 1));
                let out_s = out_dir.to_string_lossy().to_string();
                let prof_label = prof.name.clone();
                set_group(&st_w, &jid_w, i, move |g| {
                    g.status = "running".into();
                    g.out_dir = out_s;
                    g.assigned_profile = prof_label;
                })
                .await;
                st_w.persist().await;
                push_log(
                    &st_w,
                    &jid_w,
                    format!(
                        "[{} · nhóm {}] bắt đầu cào {gref} (chế độ {}, tối đa {} TV, ngân sách {} phút)",
                        prof.id,
                        i + 1,
                        mode_w,
                        max_members_w,
                        max_minutes
                    ),
                )
                .await;

                let crawl_job_key = format!("crawl-{jid_w}-g{}", i + 1);
                let crawl_lock = match ProfileSessionGuard::acquire(&prof.dir, &crawl_job_key, "crawl", true) {
                    Ok(g) => g,
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        match ProfileSessionGuard::acquire(&prof.dir, &crawl_job_key, "crawl", true) {
                            Ok(g) => g,
                            Err(msg) => {
                                push_log(&st_w, &jid_w, format!("[{} · nhóm {}] ⚠️ {msg}", prof.id, i + 1)).await;
                                set_group(&st_w, &jid_w, i, move |g| { g.status = "failed".into(); g.error = msg; }).await;
                                st_w.persist().await;
                                continue;
                            }
                        }
                    }
                };
                match clean_stale_chrome_locks(&prof.dir) {
                    Ok(n) if n > 0 => push_log(&st_w, &jid_w, format!("[{}] 🧹 Đã tự dọn {n} file lock Chrome cũ", prof.id)).await,
                    Err(msg) => {
                        push_log(&st_w, &jid_w, format!("[{} · nhóm {}] ⚠️ {msg}", prof.id, i + 1)).await;
                        release_lock_after_chrome_exit(crawl_lock).await;
                        set_group(&st_w, &jid_w, i, move |g| { g.status = "failed".into(); g.error = msg; }).await;
                        st_w.persist().await;
                        continue;
                    }
                    _ => {}
                }
                let mut cmd = browser_command(&crawler_bin());
                cmd.arg("--profile").arg(&prof.dir)
                    .arg("--group").arg(&gref)
                    .arg("--mode").arg(&mode_w)
                    .arg("--max-posts").arg(max_posts_w.to_string())
                    .arg("--max-members").arg(max_members_w.to_string())
                    .arg("--max-minutes").arg(max_minutes.to_string())
                    .arg("--out").arg(out_dir.to_string_lossy().to_string());
                if filter_w == "heysoft" || filter_w == "heybay" {
                    cmd.arg("--filter").arg(&filter_w);
                }
                if max_age_w > 0 {
                    cmd.arg("--max-age-days").arg(max_age_w.to_string());
                } else if mode_w != "members" && filter_w != "heybay" {
                    // Mặc định toàn hệ thống: chỉ cào bài viết mới 1-2 ngày (<= 2 ngày)
                    cmd.arg("--max-age-days").arg("2");
                }
                if fresh_w {
                    cmd.arg("--fresh");
                }
                if !proxy.is_empty() {
                    cmd.arg("--proxy").arg(&proxy);
                }
                record_ip_activity(&proxy, &prof.id, "crawl-start");
                cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
                cmd.process_group(0);

                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        release_lock_after_chrome_exit(crawl_lock).await;
                        set_group(&st_w, &jid_w, i, move |g| {
                            g.status = "failed".into();
                            g.error = format!("Không chạy được crawler: {e}");
                        })
                        .await;
                        continue;
                    }
                };
                let pid = child.id();
                if let Some(p) = pid {
                    crawl_lock.update_browser_pid(p);
                    let mut jobs = st_w.jobs.lock().await;
                    if let Some(j) = jobs.iter_mut().find(|j| j.id == jid_w) {
                        j.child_pid = Some(p);
                        if !j.child_pids.contains(&p) {
                            j.child_pids.push(p);
                        }
                    }
                }
                if let Some(out) = child.stdout.take() {
                    let st2 = st_w.clone();
                    let jid2 = jid_w.clone();
                    let tag = if is_parallel { format!("[{}] ", prof.id) } else { String::new() };
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(out).lines();
                        while let Ok(Some(l)) = lines.next_line().await {
                            push_log(&st2, &jid2, format!("{tag}{l}")).await;
                        }
                    });
                }
                if let Some(err) = child.stderr.take() {
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(err).lines();
                        while let Ok(Some(_)) = lines.next_line().await {}
                    });
                }
                let _ = child.wait().await;
                release_lock_after_chrome_exit(crawl_lock).await;
                record_ip_activity(&proxy, &prof.id, "crawl-done");
                if let Some(p) = pid {
                    let mut jobs = st_w.jobs.lock().await;
                    if let Some(j) = jobs.iter_mut().find(|j| j.id == jid_w) {
                        j.child_pids.retain(|&x| x != p);
                        j.child_pid = j.child_pids.last().copied();
                    }
                }

                // đọc summary
                let summary = tokio::fs::read_to_string(out_dir.join("summary.json")).await.unwrap_or_default();
                let v: serde_json::Value = serde_json::from_str(&summary).unwrap_or(serde_json::Value::Null);
                let posts = v.get("posts").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                let members = v.get("members").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                let leads = v.get("leads_filtered").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
                let detected_name = v
                    .get("group_name")
                    .or_else(|| v.get("name"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let stopped = {
                    let jobs = st_w.jobs.lock().await;
                    jobs.iter().find(|j| j.id == jid_w).map(|j| j.stop_flag).unwrap_or(false)
                };
                set_group(&st_w, &jid_w, i, move |g| {
                    g.posts = posts;
                    g.members = members;
                    g.leads = leads;
                    if g.name.is_empty() && !detected_name.is_empty() {
                        g.name = detected_name;
                    }
                    g.status = if stopped { "skipped".into() } else { "done".into() };
                })
                .await;
                push_log(
                    &st_w,
                    &jid_w,
                    format!("[{} · nhóm {}] xong: {} bài · {} thành viên · {} lead", prof.id, i + 1, posts, members, leads),
                )
                .await;
                st_w.persist().await;
            }
        }));
    }

    for h in worker_handles {
        let _ = h.await;
    }

    let stopped = {
        let jobs = st.jobs.lock().await;
        jobs.iter().find(|j| j.id == job_id).map(|j| j.stop_flag).unwrap_or(false)
    };
    {
        let mut jobs = st.jobs.lock().await;
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            if stopped {
                for g in j.groups.iter_mut() {
                    if g.status == "pending" || g.status == "running" {
                        g.status = "skipped".into();
                    }
                }
            }
            j.child_pids.clear();
            j.child_pid = None;
            j.status = if stopped { "stopped".into() } else { "done".into() };
        }
    }

    // Chống trùng data toàn hệ thống (Link bài, SĐT, nội dung đăng chéo nhóm & giữa các lượt cào)
    if !stopped && job0.dedup {
        let (kept, removed, stats_msg) = dedup_fb_job_outputs(&st, &job_id).await;
        if removed > 0 || kept > 0 {
            push_log(
                &st,
                &job_id,
                format!("[Chống trùng] 🛡️ Giữ {kept} lead mới hoàn toàn · Đã loại {removed} lead trùng ({stats_msg})."),
            )
            .await;
        }
    }

    // Tự động đồng bộ sang Google Sheet nếu đã bật (chặn đẩy nhầm job bộ lọc HeyBay vào sheet HeySoft)
    if !stopped {
        let gs = load_gsheet_cfg();
        if gs.auto_sync_fb && gs.is_configured() && job0.filter == "heybay" {
            push_log(&st, &job_id, "[Google Sheet] ⏭️ Bỏ qua tự động đồng bộ vào sheet HeySoft (đây là job bộ lọc HeyBay — tải file CSV riêng ở nút 'Tải CSV HeyBay').".into()).await;
        } else if gs.auto_sync_fb && gs.is_configured() {
            match sync_fb_job_to_sheet(&st, &job_id).await {
                Ok(v) => {
                    let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
                    let dup = v.get("skipped_dup").and_then(|x| x.as_u64()).unwrap_or(0);
                    let sh = v.get("sheet_name").and_then(|x| x.as_str()).unwrap_or(&gs.sheet_name);
                    push_log(&st, &job_id, format!("[Google Sheet] ✅ Tự động đồng bộ xong vào '{sh}': +{added} dòng mới (bỏ qua {dup} trùng).")).await;
                }
                Err(e) => {
                    push_log(&st, &job_id, format!("[Google Sheet] ⚠️ Tự động đồng bộ lỗi: {e}")).await;
                }
            }
        }
    }

    push_log(&st, &job_id, "=== JOB KẾT THÚC ===".into()).await;
    st.persist().await;
}

static JOB_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn gen_job_id() -> String {
    let seq = JOB_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    format!("job-{}-{}-{}", now_s(), std::process::id(), seq)
}

async fn runner_loop(st: Arc<AppState>) {
    // Chạy SONG SONG nhiều acc (cả giữa nhiều job lẫn nhiều acc trong cùng 1 job):
    // tối đa 5 hồ sơ trình duyệt chạy đồng thời, không bao giờ cho 2 task đụng chung 1 hồ sơ.
    let mut handles: Vec<tokio::task::JoinHandle<()>> = Vec::new();
    loop {
        handles.retain(|h| !h.is_finished());
        loop {
            let next = {
                let mut jobs = st.jobs.lock().await;
                let mut running_profiles: HashSet<String> = HashSet::new();
                for j in jobs.iter().filter(|j| j.status == "running") {
                    for p in j.effective_profiles() {
                        running_profiles.insert(p);
                    }
                }
                let mut found = None;
                for j in jobs.iter_mut() {
                    if j.status != "queued" {
                        continue;
                    }
                    let need = j.effective_profiles();
                    let overlaps = need.iter().any(|p| running_profiles.contains(p));
                    let fits_slots = running_profiles.is_empty() || (running_profiles.len() + need.len() <= 5);
                    if !overlaps && fits_slots {
                        j.status = "running".into();
                        for p in need {
                            running_profiles.insert(p);
                        }
                        found = Some(j.id.clone());
                        break;
                    }
                }
                found
            };
            match next {
                Some(id) => {
                    st.persist().await;
                    let st2 = st.clone();
                    handles.push(tokio::spawn(async move {
                        run_job(st2.clone(), id.clone()).await;
                        let info = {
                            let jobs = st2.jobs.lock().await;
                            jobs.iter().find(|j| j.id == id).map(|j| {
                                (
                                    j.status.clone(),
                                    j.groups.iter().map(|g| g.posts).sum::<usize>(),
                                    j.groups.iter().map(|g| g.leads).sum::<usize>(),
                                )
                            })
                        };
                        if let Some((status, posts, leads)) = info {
                            notify_telegram(&format!(
                                "🕷️ Lượt cào Facebook {} — {} bài, {} lead. Mở Marketing Suite để xem/tải CSV.",
                                status, posts, leads
                            ))
                            .await;
                        }
                    }));
                }
                None => break,
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
}

// ---------- HTTP handlers ----------
async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn api_heybay_plan() -> Result<Response, StatusCode> {
    let file = tokio::fs::read(data_dir().join("heybay-seeding-plan.xlsx"))
        .await
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        })?;
    let headers = [
        ("content-type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ("content-disposition", "attachment; filename=Ke-hoach-seeding-HeyBay.xlsx"),
        ("cache-control", "no-store"),
    ];
    Ok((headers, file).into_response())
}

fn profile_cookie_info(dir: &str) -> (bool, u64) {
    let p = PathBuf::from(dir).join("Default").join("Cookies");
    if let Ok(md) = std::fs::metadata(&p) {
        let ok = md.len() >= 4096;
        let mt = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        return (ok, mt);
    }
    (false, 0)
}

async fn api_profiles(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let px_map = load_proxies();
    let vault_map: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(data_dir().join("account-vault.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let busy_set: HashSet<String> = {
        let jobs = st.jobs.lock().await;
        let mut s = HashSet::new();
        for j in jobs.iter().filter(|j| j.status == "running") {
            for pid in j.effective_profiles() {
                s.insert(pid);
            }
        }
        s
    };
    let list: Vec<serde_json::Value> = profiles()
        .iter()
        .map(|p| {
            let (has_cookies, cookie_updated) = profile_cookie_info(&p.dir);
            let raw_px = px_map.get(&p.id).cloned().unwrap_or_default();
            let vrec = vault_map.get(&p.id);
            let uid = vrec.and_then(|v| v.get("uid")).and_then(|x| x.as_str()).unwrap_or("");
            let has_twofa = vrec
                .and_then(|v| v.get("twofa_secret"))
                .and_then(|x| x.as_str())
                .is_some_and(|s| !s.trim().is_empty());
            let has_saved_pass = vrec
                .and_then(|v| v.get("password"))
                .and_then(|x| x.as_str())
                .is_some_and(|s| !s.trim().is_empty());
            let has_saved_cookie = vrec
                .and_then(|v| v.get("cookie"))
                .and_then(|x| x.as_str())
                .is_some_and(|s| s.contains("c_user=") && s.contains("xs="));
            let has_mail_oauth = vrec
                .and_then(|v| v.get("email_refresh_token"))
                .and_then(|x| x.as_str())
                .is_some_and(|s| !s.trim().is_empty());
            let last_login_status = vrec.and_then(|v| v.get("last_login_status")).and_then(|x| x.as_str()).unwrap_or("");
            let last_login_method = vrec.and_then(|v| v.get("last_login_method")).and_then(|x| x.as_str()).unwrap_or("");
            let last_login_message = vrec.and_then(|v| v.get("last_login_message")).and_then(|x| x.as_str()).unwrap_or("");
            let last_login_at = vrec.and_then(|v| v.get("last_login_at")).and_then(|x| x.as_u64()).unwrap_or(0);
            let exit_ip = vrec.and_then(|v| v.get("exit_ip")).and_then(|x| x.as_str()).unwrap_or("");
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "intended_role": p.intended_role,
                "dir": p.dir,
                "base": is_base_profile(&p.id),
                "has_cookies": has_cookies,
                "cookie_updated": cookie_updated,
                "busy": busy_set.contains(&p.id),
                "proxy_set": !raw_px.is_empty(),
                "proxy_masked": mask_proxy(&raw_px),
                "uid": uid,
                "has_twofa": has_twofa,
                "has_saved_pass": has_saved_pass,
                "has_saved_cookie": has_saved_cookie,
                "has_mail_oauth": has_mail_oauth,
                "last_login_status": last_login_status,
                "last_login_method": last_login_method,
                "last_login_message": last_login_message,
                "last_login_at": last_login_at,
                "exit_ip": exit_ip,
            })
        })
        .collect();
    Json(serde_json::Value::Array(list))
}

// ---------- quản lý tài khoản FB (thêm/gỡ từ giao diện) ----------
#[derive(Deserialize)]
struct NewProfileReq {
    name: String,
}

async fn api_create_profile(Json(req): Json<NewProfileReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa nhập tên tài khoản".into()));
    }
    // id mới: accNN tuần tự nối tiếp số lớn nhất đang dùng (main=#01, acc02..accNN)
    let _profile_guard = PROFILE_WRITE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let mut dyn_list = read_dyn_profiles()?;
    let mut max_n = 3usize;
    for p in &dyn_list {
        if let Some(rest) = p.id.strip_prefix("acc") {
            if let Ok(n) = rest.parse::<usize>() {
                max_n = max_n.max(n);
            }
        }
    }
    let (next_n, id, dir) = (max_n.saturating_add(1)..=999_999)
        .map(|n| (n, format!("acc{n:02}"), format!("/home/ethan/fb-crawler/data/fb-profile-acc{n:02}")))
        .find(|(_, _, dir)| !std::path::Path::new(dir).exists())
        .ok_or((StatusCode::CONFLICT, "Hết mã hồ sơ khả dụng.".into()))?;
    std::fs::create_dir_all(&dir).map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Không tạo được thư mục hồ sơ.".into()))?;
    dyn_list.push(Profile { id: id.clone(), name: format!("[{next_n:02}] {name}"), dir, intended_role: None });
    save_dyn_profiles(&dyn_list)?;
    Ok(Json(serde_json::json!({"ok": true, "id": id})))
}

async fn api_delete_profile(Path(id): Path<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if is_base_profile(&id) {
        return Err((StatusCode::BAD_REQUEST, "Tài khoản gốc không gỡ được".into()));
    }
    let _profile_guard = PROFILE_WRITE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let mut dyn_list = read_dyn_profiles()?;
    let before = dyn_list.len();
    dyn_list.retain(|p| p.id != id);
    if dyn_list.len() == before {
        return Err((StatusCode::NOT_FOUND, "Không thấy tài khoản".into()));
    }
    save_dyn_profiles(&dyn_list)?;
    // Chỉ gỡ khỏi danh sách — thư mục phiên đăng nhập trên đĩa được giữ nguyên để khôi phục nếu cần.
    Ok(Json(serde_json::json!({"ok": true})))
}

// ---------- phiên đăng nhập tương tác ----------
// Mở trình duyệt bằng đúng profile của acc (đi qua proxy của acc nếu có), giữ phiên sống
// trong panel để người dùng xem ảnh chụp + gõ thông tin đăng nhập từ xa. Mật khẩu chỉ đi
// thẳng vào trang Facebook qua CDP, không lưu, không ghi log.
use chromiumoxide::cdp::browser_protocol::emulation::{
    SetGeolocationOverrideParams, SetLocaleOverrideParams, SetTimezoneOverrideParams,
    SetUserAgentOverrideParams,
};
use chromiumoxide::cdp::browser_protocol::input::{DispatchKeyEventParams, DispatchKeyEventType, DispatchMouseEventParams, DispatchMouseEventType, MouseButton};
use chromiumoxide::cdp::browser_protocol::network::{CookieParam, SetCookiesParams};
use chromiumoxide::cdp::browser_protocol::page::{AddScriptToEvaluateOnNewDocumentParams, CaptureScreenshotFormat, CaptureScreenshotParams};

#[derive(Deserialize, Default)]
struct ProfileFingerprintSpec {
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    user_agent: String,
    #[serde(default)]
    width: i64,
    #[serde(default)]
    height: i64,
    #[serde(default)]
    timezone: String,
    #[serde(default)]
    locale: String,
    #[serde(default)]
    latitude: Option<f64>,
    #[serde(default)]
    longitude: Option<f64>,
    #[serde(default)]
    override_js: String,
    #[serde(default)]
    ua_override_params: serde_json::Value,
}

async fn load_profile_fingerprint(profile_id: &str) -> Option<ProfileFingerprintSpec> {
    let py = env_or("CHROME_LOGIN_PY", "/home/ethan/marketing-suite/chrome_proxy_login.py");
    let payload = serde_json::json!({ "profile_id": profile_id }).to_string();
    let out = Command::new("python3")
        .arg(&py)
        .arg("fingerprint")
        .arg(&payload)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    let last = txt.lines().rev().find(|l| l.trim().starts_with('{'))?;
    let spec: ProfileFingerprintSpec = serde_json::from_str(last).ok()?;
    if spec.ok && !spec.user_agent.is_empty() { Some(spec) } else { None }
}

fn load_vault_cookie_params(profile_id: &str) -> Vec<CookieParam> {
    let Ok(raw_json) = std::fs::read_to_string(data_dir().join("account-vault.json")) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_json) else {
        return Vec::new();
    };
    let Some(raw_ck) = val.get(profile_id).and_then(|v| v.get("cookie")).and_then(|x| x.as_str()) else {
        return Vec::new();
    };
    if !raw_ck.contains("c_user=") || !raw_ck.contains("xs=") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for seg in raw_ck.split(';') {
        let Some((k, v)) = seg.trim().split_once('=') else { continue; };
        let k = k.trim();
        let v = v.trim();
        if k.is_empty() || v.is_empty() { continue; }
        if let Ok(cp) = CookieParam::builder()
            .name(k.to_string())
            .value(v.to_string())
            .domain(".facebook.com".to_string())
            .path("/".to_string())
            .secure(true)
            .http_only(matches!(k, "xs" | "datr" | "sb" | "fr"))
            .build()
        {
            out.push(cp);
        }
    }
    out
}

#[derive(Deserialize)]
struct LoginStartReq {
    profile: String,
    mode: Option<LoginMode>,
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum LoginMode {
    PostActions,
}

const FACEBOOK_HOME: &str = "https://www.facebook.com/";

fn facebook_post_url(raw: Option<&str>) -> Result<String, (StatusCode, String)> {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(FACEBOOK_HOME.to_string());
    }
    let normalized = ext_bridge::normalize_fb_post_ref(trimmed)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let uri = normalized.parse::<axum::http::Uri>().ok();
    if uri.is_some_and(|uri| {
        uri.scheme_str() == Some("https") && uri.authority().is_some_and(|authority| {
            ["facebook.com", "www.facebook.com"].iter().any(|host| authority.as_str().eq_ignore_ascii_case(host))
        })
    }) {
        Ok(normalized)
    } else {
        Err((StatusCode::BAD_REQUEST, "Hãy nhập Post ID hoặc link HTTPS từ facebook.com / www.facebook.com.".into()))
    }
}

async fn enable_post_actions(page: &chromiumoxide::Page) -> Result<(), (StatusCode, String)> {
    let result = page.evaluate_expression(include_str!("../static/post-actions.js")).await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Chưa mở được bộ chọn bài trong trình duyệt Ubuntu.".into()))?;
    if result.into_value::<bool>().unwrap_or(false) {
        Ok(())
    } else {
        Err((StatusCode::BAD_REQUEST, "Mở một trang Facebook trong phiên Ubuntu rồi chọn bài đăng.".into()))
    }
}

async fn api_login_start(State(st): State<Arc<AppState>>, Json(req): Json<LoginStartReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let prof = profiles().into_iter().find(|p| p.id == req.profile)
        .ok_or((StatusCode::BAD_REQUEST, "Không thấy tài khoản".to_string()))?;
    let post_mode = matches!(req.mode, Some(LoginMode::PostActions));
    let target = if post_mode { facebook_post_url(req.url.as_deref())? } else { FACEBOOK_HOME.to_string() };
    let _start = st.login_start.lock().await;
    {
        let sessions = st.logins.lock().await;
        if let Some(session) = sessions.get(&req.profile) {
            if post_mode {
                if req.url.as_deref().is_some_and(|url| !url.trim().is_empty()) {
                    session.page.goto(target.as_str()).await
                        .map_err(|_| (StatusCode::BAD_GATEWAY, "Không mở được link Facebook đã nhập.".into()))?;
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                }
                enable_post_actions(&session.page).await?;
            }
            return Ok(Json(serde_json::json!({"ok": true, "already": true})));
        }
    }
    // Chặn xung đột hồ sơ: acc đang cào/đăng thì không mở thêm trình duyệt đăng nhập trên cùng hồ sơ
    {
        let jobs = st.jobs.lock().await;
        if jobs.iter().any(|j| j.status == "running" && j.effective_profiles().contains(&req.profile)) {
            return Err((StatusCode::BAD_REQUEST, "Acc này đang có lượt cào chạy — chờ cào xong hoặc dừng lượt cào trước khi mở đăng nhập (hai trình duyệt dùng chung một hồ sơ sẽ khoá nhau).".into()));
        }
        let camps = st.campaigns.lock().await;
        if camps.iter().any(|c| c.profile == req.profile && c.run_state == "dang_chay") {
            return Err((StatusCode::BAD_REQUEST, "Acc này đang chạy đăng seeding — chờ đăng xong trước khi mở đăng nhập.".into()));
        }
    }
    let login_lock = ProfileSessionGuard::acquire(
        &prof.dir,
        &format!("manual-login-{}-{}", prof.id, now_s()),
        "manual_login",
        false,
    )
    .map_err(|msg| (StatusCode::CONFLICT, msg))?;
    if let Err(msg) = clean_stale_chrome_locks(&prof.dir) {
        release_lock_after_chrome_exit(login_lock).await;
        return Err((StatusCode::BAD_REQUEST, msg));
    }
    let proxy = proxy_for(&prof.id);
    let fp_spec = load_profile_fingerprint(&prof.id).await;
    let win_w = fp_spec.as_ref().map(|f| f.width).filter(|&w| w >= 1024).unwrap_or(1500);
    let win_h = fp_spec.as_ref().map(|f| f.height).filter(|&h| h >= 680).unwrap_or(950);
    let mut cfg = BrowserConfig::builder()
        .with_head()
        .user_data_dir(&prof.dir)
        .arg("--no-sandbox")
        .arg("--use-gl=angle")
        .arg("--use-angle=gl")
        .arg("--enable-webgl")
        .arg("--ignore-gpu-blocklist")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--disable-features=AutomationControlled,WebRtcHideLocalIpsWithMdns")
        .arg("--force-webrtc-ip-handling-policy=disable_non_proxied_udp")
        .arg("--enforce-webrtc-ip-permission-check")
        .arg("--lang=vi-VN")
        .arg(format!("--window-size={win_w},{win_h}"));
    if let Some(ref fp) = fp_spec {
        cfg = cfg.arg(format!("--user-agent={}", fp.user_agent));
    }
    if !proxy.is_empty() {
        let ep = proxy_endpoint(&proxy).await;
        cfg = cfg.arg(format!("--proxy-server={ep}"));
    }
    let config = match cfg.build() {
        Ok(c) => c,
        Err(e) => {
            release_lock_after_chrome_exit(login_lock).await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Cấu hình Chrome lỗi: {e}")));
        }
    };
    let (mut browser, mut handler) = match Browser::launch(config).await {
        Ok(pair) => pair,
        Err(e) => {
            release_lock_after_chrome_exit(login_lock).await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Không mở được trình duyệt (profile đang bị tiến trình khác giữ?): {e}")));
        }
    };
    if let Some(bpid) = find_live_chrome_for_profile(&prof.dir) {
        login_lock.update_browser_pid(bpid);
    }
    let handle = tokio::spawn(async move { while let Some(_) = handler.next().await {} });
    let need_vault_cookie_seed = !profile_cookie_info(&prof.dir).0;
    let vault_cookies = if need_vault_cookie_seed {
        load_vault_cookie_params(&prof.id)
    } else {
        Vec::new()
    };
    // Luôn mở about:blank trước để áp 100% Fingerprint (UA + Client Hints Windows + WebGL + Timezone) trước gói tin đầu tiên tới Facebook!
    let initial_url = "about:blank";
    let page = match browser.new_page(initial_url).await {
        Ok(page) => page,
        Err(e) => {
            let _ = browser.close().await;
            handle.abort();
            release_lock_after_chrome_exit(login_lock).await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Không mở được trang: {e}")));
        }
    };
    if let Some(ref fp) = fp_spec {
        if let Ok(ua_p) = serde_json::from_value::<SetUserAgentOverrideParams>(fp.ua_override_params.clone()) {
            let _ = page.execute(ua_p).await;
        }
        if !fp.timezone.is_empty() {
            let _ = page.execute(SetTimezoneOverrideParams::new(fp.timezone.clone())).await;
        }
        if !fp.locale.is_empty() {
            let _ = page.execute(SetLocaleOverrideParams::builder().locale(fp.locale.clone()).build()).await;
        }
        if let (Some(lat), Some(lon)) = (fp.latitude, fp.longitude) {
            if let Ok(geo_p) = serde_json::from_value::<SetGeolocationOverrideParams>(serde_json::json!({
                "latitude": lat,
                "longitude": lon,
                "accuracy": 45.0
            })) {
                let _ = page.execute(geo_p).await;
            }
        }
        if !fp.override_js.is_empty() {
            let _ = page.execute(AddScriptToEvaluateOnNewDocumentParams::new(fp.override_js.clone())).await;
        }
    }
    if !vault_cookies.is_empty() {
        let _ = page.execute(SetCookiesParams::new(vault_cookies)).await;
    }
    if post_mode {
        let opened = async {
            page.goto(target.as_str()).await
                .map_err(|_| (StatusCode::BAD_GATEWAY, "Không mở được link Facebook đã nhập.".into()))?;
            tokio::time::sleep(std::time::Duration::from_millis(1800)).await;
            enable_post_actions(&page).await
        }.await;
        if let Err(err) = opened {
            let _ = browser.close().await;
            handle.abort();
            release_lock_after_chrome_exit(login_lock).await;
            return Err(err);
        }
    } else {
        let _ = page.goto(target.as_str()).await;
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
    st.logins.lock().await.insert(req.profile.clone(), LoginSession { browser, page, handle, session_lock: login_lock });
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_login_post_actions(State(st): State<Arc<AppState>>, Path(profile): Path<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let sessions = st.logins.lock().await;
    let session = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên Facebook Ubuntu.".into()))?;
    enable_post_actions(&session.page).await?;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_login_shot(State(st): State<Arc<AppState>>, Path(profile): Path<String>) -> Response {
    let sessions = st.logins.lock().await;
    let Some(sess) = sessions.get(&profile) else {
        return (StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập").into_response();
    };
    let params = CaptureScreenshotParams::builder().format(CaptureScreenshotFormat::Png).build();
    match sess.page.execute(params).await {
        Ok(resp) => {
            use base64::Engine;
            match base64::engine::general_purpose::STANDARD.decode(&resp.result.data) {
                Ok(bytes) => Response::builder()
                    .header("content-type", "image/png")
                    .body(axum::body::Body::from(bytes))
                    .unwrap(),
                Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Ảnh lỗi").into_response(),
            }
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Không chụp được: {e}")).into_response(),
    }
}

async fn api_login_status(State(st): State<Arc<AppState>>, Path(profile): Path<String>) -> Json<serde_json::Value> {
    let sessions = st.logins.lock().await;
    let Some(sess) = sessions.get(&profile) else {
        return Json(serde_json::json!({"open": false}));
    };
    let url = sess.page.url().await.ok().flatten().unwrap_or_default();
    let js = r#"() => ({
        form: location.pathname.startsWith('/login') ||
            !!document.querySelector('input[name="email"], input[name="pass"]'),
        nav: !!document.querySelector('[role="navigation"], [aria-label="Facebook"]'),
        checkpoint: location.pathname.startsWith('/checkpoint'),
        two_factor: location.pathname.startsWith('/two_factor') ||
            !!document.querySelector('input[name="approvals_code"], input[autocomplete="one-time-code"]'),
        selected_post: window.__MS_SELECTED_POST || null
    })"#;
    let state = sess.page.evaluate(js).await.ok()
        .and_then(|v| v.into_value::<serde_json::Value>().ok())
        .unwrap_or(serde_json::json!({}));
    let facebook = url.parse::<axum::http::Uri>().ok().is_some_and(|uri|
        uri.scheme_str() == Some("https") && matches!(uri.host(), Some("www.facebook.com" | "facebook.com" | "m.facebook.com"))
    );
    let two_factor = facebook && state["two_factor"].as_bool() == Some(true);
    let checkpoint = facebook && state["checkpoint"].as_bool() == Some(true);
    Json(serde_json::json!({
        "open": true,
        "url": if facebook && !checkpoint && !two_factor { Some(url) } else { None },
        "login_form": state["form"],
        "checkpoint": checkpoint,
        "two_factor": two_factor,
        "logged_in": facebook && !two_factor && !checkpoint &&
            state["nav"].as_bool() == Some(true) && state["form"].as_bool() == Some(false),
        "selected_post": state["selected_post"],
    }))
}

#[derive(Deserialize)]
struct LoginTypeReq {
    field: String, // email | pass | code
    text: String,
}

/// Gửi một phím thật (keydown + keyup) vào trang — giống hệt người gõ bàn phím vật lý.
async fn tap_key(page: &chromiumoxide::Page, key: &str, code: &str, vk: i64, modifiers: Option<i64>) {
    let mut d = DispatchKeyEventParams::new(DispatchKeyEventType::KeyDown);
    d.key = Some(key.to_string());
    d.code = Some(code.to_string());
    d.windows_virtual_key_code = Some(vk);
    d.modifiers = modifiers;
    let _ = page.execute(d).await;
    let mut u = DispatchKeyEventParams::new(DispatchKeyEventType::KeyUp);
    u.key = Some(key.to_string());
    u.code = Some(code.to_string());
    u.windows_virtual_key_code = Some(vk);
    u.modifiers = modifiers;
    let _ = page.execute(u).await;
}

/// Xoá sạch ô đang focus bằng phím thật: Ctrl+A rồi Backspace (không đọc giá trị — chạy cả trên ô mật khẩu).
async fn clear_focused_field(page: &chromiumoxide::Page) {
    tap_key(page, "a", "KeyA", 65, Some(2)).await;
    tap_key(page, "Backspace", "Backspace", 8, None).await;
}

/// Gõ từng ký tự bằng sự kiện phím thật, có nhịp nghỉ như người gõ (không dán cả đoạn cùng lúc).
async fn type_like_human(page: &chromiumoxide::Page, text: &str) {
    for (i, ch) in text.chars().enumerate() {
        let mut p = DispatchKeyEventParams::new(DispatchKeyEventType::Char);
        p.text = Some(ch.to_string());
        let _ = page.execute(p).await;
        let jitter = 45 + ((i as u64 * 53 + text.len() as u64) % 80);
        tokio::time::sleep(std::time::Duration::from_millis(jitter)).await;
    }
}

async fn api_login_type(State(st): State<Arc<AppState>>, Path(profile): Path<String>, Json(req): Json<LoginTypeReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let sel = match req.field.as_str() {
        "email" => "input[name=\"email\"], #email",
        "pass" => "input[name=\"pass\"], #pass",
        "code" => "input[name=\"approvals_code\"], input[name=\"n\"], input[name=\"c\"], input[autocomplete=\"one-time-code\"], input[inputmode=\"numeric\"], input[type=\"text\"]",
        _ => return Err((StatusCode::BAD_REQUEST, "field không hợp lệ".into())),
    };
    let sessions = st.logins.lock().await;
    let sess = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập".to_string()))?;
    let js = format!("() => {{ const els = Array.from(document.querySelectorAll('{sel}')); const el = els.find(e => e.offsetParent !== null && !e.disabled); if (!el) return false; el.focus(); el.click(); return true; }}");
    let focused = sess.page.evaluate(js).await.ok().and_then(|v| v.into_value::<bool>().ok()).unwrap_or(false);
    if !focused {
        return Err((StatusCode::BAD_REQUEST, "Không thấy ô nhập trên trang (đợi trang tải xong hoặc chụp ảnh kiểm tra)".into()));
    }
    clear_focused_field(&sess.page).await;
    type_like_human(&sess.page, &req.text).await;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_login_fill_vault(State(st): State<Arc<AppState>>, Path(profile): Path<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let raw_json = std::fs::read_to_string(data_dir().join("account-vault.json"))
        .map_err(|_| (StatusCode::NOT_FOUND, "Chưa có dữ liệu Vault".to_string()))?;
    let val: serde_json::Value = serde_json::from_str(&raw_json)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Vault JSON lỗi".to_string()))?;
    let rec = val.get(&profile).ok_or((StatusCode::NOT_FOUND, "Hồ sơ này chưa lưu thông tin trong Vault".to_string()))?;
    let uid = rec.get("login_id").or_else(|| rec.get("uid")).and_then(|x| x.as_str()).unwrap_or("").trim();
    let pass = rec.get("password").and_then(|x| x.as_str()).unwrap_or("").trim();
    if uid.is_empty() || pass.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Hồ sơ này chưa lưu UID hoặc Mật khẩu".into()));
    }
    let sessions = st.logins.lock().await;
    let sess = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập".to_string()))?;
    for (sel, txt) in [("input[name=\"email\"], #email", uid), ("input[name=\"pass\"], #pass", pass)] {
        let js = format!("() => {{ const el = document.querySelector('{sel}'); if (!el) return false; el.focus(); el.click(); return true; }}");
        let ok = sess.page.evaluate(js).await.ok().and_then(|v| v.into_value::<bool>().ok()).unwrap_or(false);
        if !ok {
            return Err((StatusCode::BAD_REQUEST, "Trang hiện tại không phải màn hình nhập UID/Mật khẩu".into()));
        }
        clear_focused_field(&sess.page).await;
        type_like_human(&sess.page, txt).await;
        tokio::time::sleep(std::time::Duration::from_millis(320)).await;
    }
    Ok(Json(serde_json::json!({"ok": true})))
}

#[derive(Deserialize)]
struct LoginClickReq {
    fx: f64,
    fy: f64,
}

/// Bấm chuột thật vào trang tại vị trí tương đối (0..1) trên ảnh chụp — người dùng bấm vào ảnh là bấm vào trang.
async fn api_login_click(State(st): State<Arc<AppState>>, Path(profile): Path<String>, Json(req): Json<LoginClickReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let sessions = st.logins.lock().await;
    let sess = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập".to_string()))?;
    let vp: serde_json::Value = sess
        .page
        .evaluate("() => ({ w: window.innerWidth, h: window.innerHeight })".to_string())
        .await
        .ok()
        .and_then(|v| v.into_value().ok())
        .unwrap_or(serde_json::json!({"w": 1280, "h": 800}));
    let w = vp["w"].as_f64().unwrap_or(1280.0);
    let h = vp["h"].as_f64().unwrap_or(800.0);
    let x = req.fx.clamp(0.0, 1.0) * w;
    let y = req.fy.clamp(0.0, 1.0) * h;
    let mut p = DispatchMouseEventParams::new(DispatchMouseEventType::MousePressed, x, y);
    p.button = Some(MouseButton::Left);
    p.click_count = Some(1);
    let _ = sess.page.execute(p).await;
    let mut r = DispatchMouseEventParams::new(DispatchMouseEventType::MouseReleased, x, y);
    r.button = Some(MouseButton::Left);
    r.click_count = Some(1);
    let _ = sess.page.execute(r).await;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[derive(Deserialize)]
struct LoginKeyReq {
    kind: String, // char | key
    text: Option<String>,
    key: Option<String>,
    code: Option<String>,
}

/// Nhận từng phím từ bàn phím của người dùng và gửi vào trang như phím thật (chế độ "Gõ trực tiếp").
async fn api_login_key(State(st): State<Arc<AppState>>, Path(profile): Path<String>, Json(req): Json<LoginKeyReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let sessions = st.logins.lock().await;
    let sess = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập".to_string()))?;
    match req.kind.as_str() {
        "char" => {
            let t = req.text.unwrap_or_default();
            if !t.is_empty() {
                type_like_human(&sess.page, &t).await;
            }
        }
        "key" => {
            let key = req.key.unwrap_or_default();
            let code = req.code.clone().unwrap_or_else(|| key.clone());
            let vk: i64 = match key.as_str() {
                "Backspace" => 8,
                "Enter" => 13,
                "Tab" => 9,
                "Escape" => 27,
                "Delete" => 46,
                "ArrowLeft" => 37,
                "ArrowUp" => 38,
                "ArrowRight" => 39,
                "ArrowDown" => 40,
                "Home" => 36,
                "End" => 35,
                "PageUp" => 33,
                "PageDown" => 34,
                " " => 32,
                _ => 0,
            };
            if vk > 0 {
                tap_key(&sess.page, &key, &code, vk, None).await;
            }
        }
        _ => return Err((StatusCode::BAD_REQUEST, "kind không hợp lệ".into())),
    }
    Ok(Json(serde_json::json!({"ok": true})))
}

#[derive(Deserialize)]
struct LoginSubmitReq {
    kind: String, // login | code | any
}

async fn api_login_submit(State(st): State<Arc<AppState>>, Path(profile): Path<String>, Json(req): Json<LoginSubmitReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let sessions = st.logins.lock().await;
    let sess = sessions.get(&profile).ok_or((StatusCode::NOT_FOUND, "Chưa mở phiên đăng nhập".to_string()))?;
    let js = match req.kind.as_str() {
        "code" => "() => { const b = document.querySelector('button[type=\"submit\"], [type=\"submit\"]'); if (b) { b.click(); return true; } return false; }",
        _ => "() => { const b = document.querySelector('button[name=\"login\"], [data-testid=\"royal_login_button\"], button[type=\"submit\"]'); if (b) { b.click(); return true; } const f = document.querySelector('form'); if (f) { f.requestSubmit ? f.requestSubmit() : f.submit(); return true; } return false; }",
    };
    let clicked = sess.page.evaluate(js).await.ok().and_then(|v| v.into_value::<bool>().ok()).unwrap_or(false);
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    if clicked {
        Ok(Json(serde_json::json!({"ok": true})))
    } else {
        Err((StatusCode::BAD_REQUEST, "Không thấy nút bấm trên trang — chụp ảnh để kiểm tra".into()))
    }
}

async fn api_login_close(State(st): State<Arc<AppState>>, Path(profile): Path<String>) -> Json<serde_json::Value> {
    let removed = {
        let mut sessions = st.logins.lock().await;
        sessions.remove(&profile)
    };
    if let Some(mut sess) = removed {
        let _ = sess.browser.close().await;
        sess.handle.abort();
        release_lock_after_chrome_exit(sess.session_lock).await;
    }
    Json(serde_json::json!({"ok": true}))
}

// ---------- API proxy theo tài khoản ----------
async fn api_proxies() -> Json<serde_json::Value> {
    let map = load_proxies();
    let list: Vec<serde_json::Value> = profiles()
        .iter()
        .map(|p| {
            let raw = map.get(&p.id).cloned().unwrap_or_default();
            serde_json::json!({"profile": p.id, "name": p.name, "set": !raw.is_empty(), "masked": mask_proxy(&raw)})
        })
        .collect();
    Json(serde_json::Value::Array(list))
}

#[derive(Deserialize)]
struct ProxyReq {
    profile: String,
    proxy: String,
}

async fn api_set_proxy(Json(req): Json<ProxyReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if !profiles().iter().any(|p| p.id == req.profile) {
        return Err((StatusCode::BAD_REQUEST, "profile không tồn tại".into()));
    }
    let mut map = load_proxies();
    let norm = normalize_proxy(&req.proxy);
    if norm.is_empty() {
        map.remove(&req.profile);
    } else {
        map.insert(req.profile.clone(), norm);
    }
    save_proxies(&map);
    Ok(Json(serde_json::json!({"ok": true})))
}

#[derive(Deserialize)]
struct BulkProxyReq {
    profiles: Vec<String>,
    proxy: String,
}

async fn api_set_proxy_bulk(Json(req): Json<BulkProxyReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let valid: HashSet<String> = profiles().into_iter().map(|p| p.id).collect();
    let norm = normalize_proxy(&req.proxy);
    let mut map = load_proxies();
    let mut updated = 0usize;
    for pid in req.profiles {
        if !valid.contains(&pid) {
            continue;
        }
        if norm.is_empty() {
            map.remove(&pid);
        } else {
            map.insert(pid, norm.clone());
        }
        updated += 1;
    }
    save_proxies(&map);
    Ok(Json(serde_json::json!({"ok": true, "updated": updated})))
}

#[derive(Deserialize)]
struct ProxyTestReq {
    profile: String,
}

async fn api_test_proxy(Json(req): Json<ProxyTestReq>) -> Json<serde_json::Value> {
    let raw = proxy_for(&req.profile);
    if raw.is_empty() {
        return Json(serde_json::json!({"ok": false, "error": "Tài khoản này chưa có proxy"}));
    }
    let glg = run_genlogin_guard_py("proxy_test", serde_json::json!({"profile": req.profile, "proxy": raw})).await;
    if glg.get("ok").is_some() {
        return Json(glg);
    }
    Json(serde_json::json!({"ok": false, "error": "Không kết nối được qua proxy"}))
}

#[derive(Serialize)]
struct JobSummary {
    id: String,
    created: u64,
    profile_name: String,
    mode: String,
    filter: String,
    status: String,
    groups: usize,
    posts: usize,
    members: usize,
    leads: usize,
}

async fn api_jobs(State(st): State<Arc<AppState>>) -> Json<Vec<JobSummary>> {
    let jobs = st.jobs.lock().await;
    let mut out: Vec<JobSummary> = jobs
        .iter()
        .map(|j| JobSummary {
            id: j.id.clone(),
            created: j.created,
            profile_name: j.profile_name.clone(),
            mode: j.mode.clone(),
            filter: j.filter.clone(),
            status: j.status.clone(),
            groups: j.groups.len(),
            posts: j.groups.iter().map(|g| g.posts).sum(),
            members: j.groups.iter().map(|g| g.members).sum(),
            leads: j.groups.iter().map(|g| g.leads).sum(),
        })
        .collect();
    out.reverse();
    Json(out)
}

#[derive(Deserialize)]
struct CreateJob {
    links_text: String,
    #[serde(default)]
    profile: String,
    #[serde(default)]
    profiles: Option<Vec<String>>,
    mode: String,
    max_posts: Option<usize>,
    max_members: Option<usize>,
    filter: Option<String>,
    #[serde(default)]
    fresh: Option<bool>,
    #[serde(default)]
    dedup: Option<bool>,
    #[serde(default)]
    max_age_days: Option<i64>,
}

async fn api_create_job(State(st): State<Arc<AppState>>, Json(body): Json<CreateJob>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let links: Vec<String> = body
        .links_text
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if links.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa dán link nhóm nào".into()));
    }
    let all_profs = profiles();
    let mut req_ids: Vec<String> = Vec::new();
    if let Some(list) = body.profiles {
        for id in list {
            let t = id.trim().to_string();
            if !t.is_empty() && !req_ids.contains(&t) {
                req_ids.push(t);
            }
        }
    }
    if req_ids.is_empty() && !body.profile.trim().is_empty() {
        req_ids.push(body.profile.trim().to_string());
    }
    if req_ids.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa chọn tài khoản Facebook nào để cào".into()));
    }
    let mut selected: Vec<Profile> = Vec::new();
    for id in &req_ids {
        let Some(p) = all_profs.iter().find(|p| p.id == *id).cloned() else {
            return Err((StatusCode::BAD_REQUEST, format!("Profile không hợp lệ: {id}")));
        };
        selected.push(p);
    }
    {
        let logins = st.logins.lock().await;
        for p in &selected {
            if logins.contains_key(&p.id) {
                return Err((StatusCode::BAD_REQUEST, format!("Đang mở phiên đăng nhập của acc {} — đóng phiên đăng nhập trước khi cào để tránh xung đột hồ sơ.", p.name)));
            }
        }
    }
    let primary = &selected[0];
    let profile_ids: Vec<String> = selected.iter().map(|p| p.id.clone()).collect();
    let profile_label = if selected.len() == 1 {
        primary.name.clone()
    } else {
        format!("⚡ {} acc song song ({})", selected.len(), profile_ids.join(" + "))
    };
    let id = gen_job_id();
    let job = Job {
        id: id.clone(),
        created: now_s(),
        profile: primary.id.clone(),
        profiles: profile_ids,
        profile_name: profile_label.clone(),
        mode: if ["posts", "members", "both"].contains(&body.mode.as_str()) { body.mode.clone() } else { "posts".into() },
        max_posts: body.max_posts.unwrap_or(300).min(10000),
        max_members: body.max_members.unwrap_or(1000).min(100000),
        filter: body.filter.clone().unwrap_or_else(|| "none".into()),
        fresh: body.fresh.unwrap_or(true),
        dedup: body.dedup.unwrap_or(true),
        max_age_days: body.max_age_days.unwrap_or_else(|| if body.mode == "members" || body.filter.as_deref() == Some("heybay") { 0 } else { 2 }),
        status: "queued".into(),
        verification_state: String::new(),
        interrupted_before_restart: false,
        groups: links
            .iter()
            .map(|l| GroupTask { input: l.clone(), status: "pending".into(), ..Default::default() })
            .collect(),
        log: vec![format!("Đã tạo job: {} nhóm · {}", links.len(), profile_label)],
        stop_flag: false,
        child_pid: None,
        child_pids: Vec::new(),
    };
    {
        let mut jobs = st.jobs.lock().await;
        jobs.push(job);
    }
    st.persist().await;
    Ok(Json(serde_json::json!({ "id": id })))
}

fn read_leads(job: &Job) -> Vec<serde_json::Value> {
    // Đếm số nhóm khác nhau mà cùng 1 tác giả (không ẩn danh) xuất hiện trong cùng 1 job → ≥3 nhóm = seller đi rải bài, loại hết!
    let mut author_group_counts: HashMap<String, HashSet<String>> = HashMap::new();
    for g in &job.groups {
        if g.out_dir.is_empty() { continue; }
        let p = PathBuf::from(&g.out_dir).join("leads_filtered.json");
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&s) {
                for r in rows {
                    let a_link = r.get("author_link").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let a_name = r.get("author").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
                    let is_anon = a_name.is_empty() || a_name.contains("ẩn danh") || a_name.contains("anonymous");
                    let akey = if is_anon {
                        String::new()
                    } else if !a_link.is_empty() {
                        let lo = a_link.to_lowercase();
                        if lo.contains("profile.php") {
                            lo.split("id=").nth(1)
                                .map(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
                                .filter(|id| !id.is_empty())
                                .map(|id| format!("uid:{id}"))
                                .unwrap_or_default()
                        } else {
                            lo.split('?').next().unwrap_or(&lo).trim_end_matches('/').to_string()
                        }
                    } else {
                        format!("name:{a_name}")
                    };
                    if !akey.is_empty() {
                        author_group_counts.entry(akey).or_default().insert(g.group_ref.clone());
                    }
                }
            }
        }
    }
    let spam_authors: HashSet<String> = author_group_counts
        .into_iter()
        .filter(|(_, gs)| gs.len() >= 3)
        .map(|(k, _)| k)
        .collect();

    let mut out = Vec::new();
    let mut seen_p: HashSet<String> = HashSet::new();
    let mut seen_ph: HashSet<String> = HashSet::new();
    let mut seen_fp: HashSet<String> = HashSet::new();
    for g in &job.groups {
        if g.out_dir.is_empty() {
            continue;
        }
        let p = PathBuf::from(&g.out_dir).join("leads_filtered.json");
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(mut rows) = serde_json::from_str::<Vec<serde_json::Value>>(&s) {
                for mut r in rows.drain(..) {
                    let a_link = r.get("author_link").and_then(|x| x.as_str()).unwrap_or("").trim();
                    let a_name = r.get("author").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
                    let is_anon = a_name.is_empty() || a_name.contains("ẩn danh") || a_name.contains("anonymous");
                    let akey = if is_anon {
                        String::new()
                    } else if !a_link.is_empty() {
                        let lo = a_link.to_lowercase();
                        if lo.contains("profile.php") {
                            lo.split("id=").nth(1)
                                .map(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
                                .filter(|id| !id.is_empty())
                                .map(|id| format!("uid:{id}"))
                                .unwrap_or_default()
                        } else {
                            lo.split('?').next().unwrap_or(&lo).trim_end_matches('/').to_string()
                        }
                    } else {
                        format!("name:{a_name}")
                    };
                    if !akey.is_empty() && spam_authors.contains(&akey) {
                        continue;
                    }
                    r["group_name"] = serde_json::Value::String(if g.name.is_empty() { g.group_ref.clone() } else { g.name.clone() });
                    if r.get("phones").is_none() {
                        if let Some(c) = r.get("contacts").cloned() {
                            r["phones"] = c;
                        }
                    }
                    if r.get("post_url").is_none() {
                        if let Some(l) = r.get("link").cloned() {
                            r["post_url"] = l;
                        }
                    }
                    // Tránh trùng ngay cả khi gộp nhiều nhóm trong cùng 1 lượt cào
                    if job.dedup {
                        let pk = dedup_norm_post_key(r.get("post_url").and_then(|x| x.as_str()).unwrap_or(""));
                        let phs = dedup_all_phones(&r);
                        let fp = dedup_text_fp(r.get("text").and_then(|x| x.as_str()).unwrap_or(""));
                        if (!pk.is_empty() && seen_p.contains(&pk))
                            || phs.iter().any(|ph| seen_ph.contains(ph))
                            || (fp.len() >= 20 && seen_fp.contains(&fp))
                        {
                            continue;
                        }
                        if !pk.is_empty() { seen_p.insert(pk); }
                        for ph in phs { seen_ph.insert(ph); }
                        if fp.len() >= 20 { seen_fp.insert(fp); }
                    }
                    out.push(r);
                }
            }
        }
    }
    out
}

async fn api_job(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<serde_json::Value>, StatusCode> {
    let jobs = st.jobs.lock().await;
    let j = jobs.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let leads = read_leads(j);
    Ok(Json(serde_json::json!({
        "job": j,
        "leads": leads,
    })))
}

async fn api_stop(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Json<serde_json::Value> {
    let pids: Vec<u32> = {
        let mut jobs = st.jobs.lock().await;
        if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
            j.stop_flag = true;
            let mut all = j.child_pids.clone();
            if let Some(p) = j.child_pid {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
            all
        } else {
            Vec::new()
        }
    };
    for pid in pids {
        let _ = Command::new("kill").arg("-TERM").arg(format!("-{pid}")).output().await;
    }
    Json(serde_json::json!({ "ok": true }))
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

async fn api_leads_csv(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Response, StatusCode> {
    let jobs = st.jobs.lock().await;
    let j = jobs.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let leads = read_leads(j);
    let mut csv = String::from("\u{feff}group,tier,category,age,author,phone,zalo_url,emails,post_url,author_link,text,opening_script\n");
    for r in &leads {
        let phones = r.get("phones").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let emails = r.get("emails").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let phone_cell = if phones.is_empty() { String::new() } else { format!("'{phones}") };
        let line = [
            csv_escape(r.get("group_name").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("tier").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("category").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("age_label").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("author").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(&phone_cell),
            csv_escape(r.get("zalo_url").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(&emails),
            csv_escape(r.get("post_url").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("author_link").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("text").and_then(|x| x.as_str()).unwrap_or("")),
            csv_escape(r.get("opening_script").and_then(|x| x.as_str()).unwrap_or("")),
        ]
        .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", format!("attachment; filename=\"{id}-leads.csv\"").parse().unwrap());
    Ok((headers, csv).into_response())
}

/// CSV lead HeyBay chi tiết (hạng A/B/C, công ty, thị trường, ngành) gộp mọi nhóm của job.
async fn api_heybay_csv(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Response, StatusCode> {
    let jobs = st.jobs.lock().await;
    let j = jobs.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let mut dedup: std::collections::HashMap<String, (String, serde_json::Value)> = std::collections::HashMap::new();
    for g in &j.groups {
        if g.out_dir.is_empty() {
            continue;
        }
        let Ok(txt) = tokio::fs::read_to_string(PathBuf::from(&g.out_dir).join("leads_heybay.json")).await else { continue };
        let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&txt) else { continue };
        for r in rows {
            let purl = r.get("profile_url").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
            let key = if !purl.is_empty() {
                purl
            } else {
                r.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase()
            };
            let new_has_mob = !r.get("phone_mobile").and_then(|x| x.as_str()).unwrap_or("").trim().is_empty();
            let new_tier = r.get("tier").and_then(|x| x.as_str()).unwrap_or("C");
            match dedup.get(&key) {
                Some((_, old_r)) => {
                    let old_has_mob = !old_r.get("phone_mobile").and_then(|x| x.as_str()).unwrap_or("").trim().is_empty();
                    let old_tier = old_r.get("tier").and_then(|x| x.as_str()).unwrap_or("C");
                    if (new_has_mob && !old_has_mob) || (new_tier < old_tier) {
                        dedup.insert(key, (g.name.clone(), r));
                    }
                }
                None => {
                    dedup.insert(key, (g.name.clone(), r));
                }
            }
        }
    }
    if dedup.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }
    let mut merged: Vec<(String, serde_json::Value)> = dedup.into_values().collect();
    merged.sort_by(|(_, a), (_, b)| {
        let ta = a.get("tier").and_then(|x| x.as_str()).unwrap_or("C");
        let tb = b.get("tier").and_then(|x| x.as_str()).unwrap_or("C");
        let ma = !a.get("phone_mobile").and_then(|x| x.as_str()).unwrap_or("").is_empty();
        let mb = !b.get("phone_mobile").and_then(|x| x.as_str()).unwrap_or("").is_empty();
        ta.cmp(tb).then_with(|| mb.cmp(&ma))
    });
    let mut csv = String::from("\u{feff}group,tier,tier_label,company_name,name,profile_url,entity_type,market,vertical,phone_mobile,other_contacts,email,websites,signals,source_text\n");
    for (gname, r) in &merged {
        let get = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("");
        let line = [
            csv_escape(gname),
            csv_escape(get("tier")),
            csv_escape(get("tier_label")),
            csv_escape(get("company_name")),
            csv_escape(get("name")),
            csv_escape(get("profile_url")),
            csv_escape(get("entity_type")),
            csv_escape(get("market")),
            csv_escape(get("vertical")),
            csv_escape(get("phone_mobile")),
            csv_escape(get("other_contacts")),
            csv_escape(get("email")),
            csv_escape(get("websites")),
            csv_escape(get("signals")),
            csv_escape(get("source_text")),
        ]
        .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", format!("attachment; filename=\"{id}-heybay.csv\"").parse().unwrap());
    Ok((headers, csv).into_response())
}

// ---------- tool jobs (web / seo) ----------
fn web_bin() -> String {
    env_or("WEB_BIN", "/home/ethan/web-crawler/web-crawler")
}
fn company_py() -> String {
    env_or("COMPANY_PY", "/home/ethan/marketing-suite/company_crawler.py")
}
fn seo_bin() -> String {
    env_or("SEO_BIN", "/home/ethan/seo-tool/seo-tool")
}
fn seo_pro_py() -> String {
    env_or("SEO_PRO_PY", "/home/ethan/marketing-suite/seo_suite_pro.py")
}
fn wp_seo_py() -> String {
    env_or("WP_SEO_PY", "/home/ethan/marketing-suite/wp_seo_autofix.py")
}
fn wp_cfg_file() -> PathBuf {
    data_dir().join("wp_sites.json")
}
fn backlink_py() -> String {
    env_or("BACKLINK_PY", "/home/ethan/marketing-suite/backlink_manager.py")
}

async fn tlog(st: &Arc<AppState>, id: &str, line: String) {
    let mut tools = st.tools.lock().await;
    if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
        j.log.push(line);
        if j.log.len() > 400 {
            let cut = j.log.len() - 400;
            j.log.drain(0..cut);
        }
    }
}

async fn run_tool_job(st: Arc<AppState>, id: String) {
    let job = {
        let tools = st.tools.lock().await;
        tools.iter().find(|j| j.id == id).cloned()
    };
    let Some(job) = job else { return };
    let out_dir = data_dir().join("tools").join(&id);
    let out_s = out_dir.to_string_lossy().to_string();
    {
        let mut tools = st.tools.lock().await;
        if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
            j.out_dir = out_s.clone();
        }
    }
    let p = &job.params;
    let gs = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let gn = |k: &str, d: usize| p.get(k).and_then(|v| v.as_u64()).unwrap_or(d as u64) as usize;
    let mut cmd = Command::new(match job.kind.as_str() {
        "web" => web_bin(),
        "company" | "seo-report" | "seo-drift" | "wp-seo-scan" | "seo-backlink-check" | "seo-compare" => "python3".to_string(),
        _ => seo_bin(),
    });
    match job.kind.as_str() {
        "company" => {
            let _ = std::fs::create_dir_all(&out_dir);
            let pmode = {
                let s = gs("profile_mode");
                if ["heysoft", "heybay", "custom"].contains(&s.as_str()) { s } else { "heysoft".into() }
            };
            let min_y = p.get("min_years").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let max_y = p.get("max_years").and_then(|v| v.as_f64()).unwrap_or(if pmode == "heysoft" { 4.0 } else { 0.0 });
            let max_c = gn("max_companies", 30).min(500);
            cmd.arg(company_py())
                .arg("--profile-mode").arg(&pmode)
                .arg("--keywords").arg(gs("keywords"))
                .arg("--province").arg(gs("province"))
                .arg("--min-years").arg(min_y.to_string())
                .arg("--max-years").arg(max_y.to_string())
                .arg("--max-companies").arg(max_c.to_string())
                .arg("--out").arg(&out_s);
            if p.get("mobile_only").and_then(|v| v.as_bool()).unwrap_or(pmode == "heybay") {
                cmd.arg("--mobile-only");
            }
            let px_mode = gs("proxy_mode");
            if px_mode != "none" && px_mode != "direct" {
                let px_map = load_proxies();
                let picked = if !px_mode.is_empty() && px_mode != "auto" {
                    px_map.get(&px_mode).cloned().unwrap_or_default()
                } else {
                    px_map.get("acc02").cloned().or_else(|| px_map.values().next().cloned()).unwrap_or_default()
                };
                if !picked.is_empty() {
                    cmd.arg("--proxy").arg(picked);
                }
            }
        }
        "web" => {
            let _ = std::fs::create_dir_all(&out_dir);
            let raw_urls = {
                let multi = gs("urls");
                if !multi.trim().is_empty() { multi } else { gs("url") }
            };
            let urls_file = out_dir.join("urls.txt");
            let _ = std::fs::write(&urls_file, &raw_urls);
            cmd.arg("--urls-file").arg(urls_file.to_string_lossy().to_string())
                .arg("--max-pages").arg(gn("max_pages", 200).to_string())
                .arg("--depth").arg(gn("depth", 2).to_string())
                .arg("--sitemap").arg(if p.get("sitemap").and_then(|v| v.as_bool()).unwrap_or(true) { "1" } else { "0" })
                .arg("--render-js").arg(if p.get("render_js").and_then(|v| v.as_bool()).unwrap_or(true) { "1" } else { "0" })
                .arg("--out").arg(&out_s);
            let px_mode = gs("proxy_mode");
            if px_mode != "none" && px_mode != "direct" {
                let px_map = load_proxies();
                let picked = if !px_mode.is_empty() && px_mode != "auto" {
                    px_map.get(&px_mode).cloned().unwrap_or_default()
                } else {
                    px_map.get("acc02").cloned().or_else(|| px_map.values().next().cloned()).unwrap_or_default()
                };
                if !picked.is_empty() {
                    cmd.arg("--proxy").arg(picked);
                }
            }
        }
        "seo-suggest" => {
            cmd.arg("suggest").arg("--seed").arg(gs("seed"))
                .arg("--max-req").arg(gn("max_req", 55).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-questions" => {
            cmd.arg("questions").arg("--seed").arg(gs("seed"))
                .arg("--out").arg(&out_s);
        }
        "seo-multi" => {
            cmd.arg("suggest-multi").arg("--seed").arg(gs("seed"))
                .arg("--max-req").arg(gn("max_req", 40).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-rank" => {
            cmd.arg("rank").arg("--domain").arg(gs("domain"))
                .arg("--keywords").arg(gs("keywords"))
                .arg("--out").arg(&out_s);
        }
        "seo-kd" => {
            cmd.arg("kd").arg("--keyword").arg(gs("seed"))
                .arg("--out").arg(&out_s);
            let px_map = load_proxies();
            let picked = px_map.get("acc02").cloned().or_else(|| px_map.values().next().cloned()).unwrap_or_default();
            if !picked.is_empty() {
                cmd.arg("--proxy").arg(picked);
            }
        }
        "seo-trends" => {
            cmd.arg("trends").arg("--seed").arg(gs("seed"))
                .arg("--out").arg(&out_s);
            let px_map = load_proxies();
            let picked = px_map.get("acc02").cloned().or_else(|| px_map.values().next().cloned()).unwrap_or_default();
            if !picked.is_empty() {
                cmd.arg("--proxy").arg(picked);
            }
        }
        "seo-audit" => {
            cmd.arg("audit").arg("--url").arg(gs("url")).arg("--out").arg(&out_s);
        }
        "seo-audit-site" => {
            cmd.arg("audit-site").arg("--sitemap").arg(gs("sitemap"))
                .arg("--max-urls").arg(gn("max_urls", 100).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-vitals" => {
            cmd.arg("vitals").arg("--url").arg(gs("url")).arg("--out").arg(&out_s);
        }
        "seo-deep" => {
            cmd.arg("deep-audit").arg("--url").arg(gs("url")).arg("--out").arg(&out_s);
        }
        "seo-linkcheck" => {
            cmd.arg("linkcheck").arg("--url").arg(gs("url"))
                .arg("--max-pages").arg(gn("max_pages", 30).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-redirects" => {
            cmd.arg("redirects").arg("--url").arg(gs("url")).arg("--out").arg(&out_s);
        }
        "seo-cluster" => {
            cmd.arg("cluster").arg("--csv").arg(gs("csv_path")).arg("--out").arg(&out_s);
        }
        "seo-content" => {
            cmd.arg("content-audit").arg("--url").arg(gs("url")).arg("--out").arg(&out_s);
            let kw = gs("keyword");
            if !kw.trim().is_empty() {
                cmd.arg("--keyword").arg(kw);
            }
        }
        "seo-trust" => {
            cmd.arg("trust").arg("--site").arg(gs("url"))
                .arg("--max-pages").arg(gn("max_pages", 30).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-robots-ai" => {
            cmd.arg("schema").arg("robots").arg("--site").arg(gs("url")).arg("--out").arg(&out_s);
        }
        "seo-llms" => {
            cmd.arg("schema").arg("llms").arg("--sitemap").arg(gs("sitemap")).arg("--out").arg(&out_s);
            let br = gs("brand");
            if !br.trim().is_empty() {
                cmd.arg("--brand").arg(br);
            }
        }
        "seo-indexnow" => {
            cmd.arg("indexnow")
                .arg("--host").arg(gs("host"))
                .arg("--key").arg(gs("key"))
                .arg("--urls").arg(gs("urls"))
                .arg("--out").arg(&out_s);
            if job.params.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(true) {
                cmd.arg("--dry-run");
            }
        }
        "seo-interlink" => {
            cmd.arg("interlink").arg("--csv").arg(gs("csv_path")).arg("--out").arg(&out_s);
            let thr = gs("threshold");
            if !thr.trim().is_empty() {
                cmd.arg("--threshold").arg(thr);
            }
        }
        "seo-striking" => {
            cmd.arg("striking").arg("--csv").arg(gs("csv_path")).arg("--out").arg(&out_s);
        }
        "seo-report" => {
            let _ = std::fs::create_dir_all(&out_dir);
            let brand = {
                let b = gs("brand");
                if b.trim().is_empty() { "HEYSOFT".to_string() } else { b }
            };
            let contact = {
                let c = gs("contact");
                if c.trim().is_empty() { "https://heysoft.vn · sales@heysoft.vn".to_string() } else { c }
            };
            cmd.arg(seo_pro_py())
                .arg("report")
                .arg("--url").arg(gs("url"))
                .arg("--brand").arg(brand)
                .arg("--contact").arg(contact)
                .arg("--max-pages").arg(gn("max_pages", 12).min(50).to_string())
                .arg("--out").arg(&out_s);
            if p.get("skip_vitals").and_then(|v| v.as_bool()).unwrap_or(false) {
                cmd.arg("--skip-vitals");
            }
        }
        "seo-drift" => {
            let _ = std::fs::create_dir_all(&out_dir);
            cmd.arg(seo_pro_py())
                .arg("drift")
                .arg("--url").arg(gs("url"))
                .arg("--out").arg(&out_s);
        }
        "wp-seo-scan" => {
            let _ = std::fs::create_dir_all(&out_dir);
            cmd.arg(wp_seo_py())
                .arg("scan")
                .arg("--site").arg(gs("url"))
                .arg("--config").arg(wp_cfg_file().to_string_lossy().to_string())
                .arg("--max-posts").arg(gn("max_posts", 25).min(100).to_string())
                .arg("--out").arg(&out_s);
        }
        "seo-backlink-check" => {
            let _ = std::fs::create_dir_all(&out_dir);
            cmd.arg(backlink_py())
                .arg("check")
                .arg("--all")
                .arg("--out").arg(&out_s);
        }
        "seo-compare" => {
            let _ = std::fs::create_dir_all(&out_dir);
            cmd.arg(env_or("SEO_COMPARE_PY", "/home/ethan/marketing-suite/seo_competitor.py"))
                .arg("--url").arg(gs("url"))
                .arg("--competitors").arg(gs("competitors"))
                .arg("--out").arg(&out_s);
        }
        _ => {}
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.process_group(0);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            tlog(&st, &id, format!("Không chạy được: {e}")).await;
            let mut tools = st.tools.lock().await;
            if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
                j.status = "failed".into();
            }
            st.persist().await;
            return;
        }
    };
    let pid = child.id();
    {
        let mut tools = st.tools.lock().await;
        if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
            j.child_pid = pid;
        }
    }
    if let Some(out) = child.stdout.take() {
        let st2 = st.clone();
        let jid = id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                tlog(&st2, &jid, l).await;
            }
        });
    }
    if let Some(err) = child.stderr.take() {
        let log_err = matches!(job.kind.as_str(), "seo-report" | "seo-drift" | "wp-seo-scan" | "seo-backlink-check" | "seo-compare");
        let st2 = st.clone();
        let jid = id.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if log_err && !l.trim().is_empty() {
                    tlog(&st2, &jid, format!("[stderr] {l}")).await;
                }
            }
        });
    }
    let exit_ok = child.wait().await.map(|s| s.success()).unwrap_or(false);
    let stopped = {
        let mut tools = st.tools.lock().await;
        let mut s = false;
        if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
            j.child_pid = None;
            s = j.stop_flag;
            let strict_exit = matches!(job.kind.as_str(), "seo-report" | "seo-drift" | "wp-seo-scan" | "seo-backlink-check" | "seo-compare");
            j.status = if s {
                "stopped".into()
            } else if strict_exit && !exit_ok {
                "failed".into()
            } else {
                "done".into()
            };
        }
        s
    };
    if !stopped && (job.kind == "web" || job.kind == "company") {
        let (kept_w, removed_w) = dedup_web_tool_outputs(&out_dir);
        if removed_w > 0 || kept_w > 0 {
            tlog(&st, &id, format!("[Chống trùng] 🛡️ Giữ {kept_w} công ty mới · Đã loại {removed_w} MST/domain/SĐT trùng.")).await;
        }
        let gs = load_gsheet_cfg();
        if gs.auto_sync_web && gs.is_configured() {
            match sync_web_tool_to_sheet(&st, &id).await {
                Ok(v) => {
                    let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
                    let dup = v.get("skipped_dup").and_then(|x| x.as_u64()).unwrap_or(0);
                    tlog(&st, &id, format!("[Google Sheet] ✅ Tự động đẩy +{added} công ty mới (bỏ qua {dup} trùng).")).await;
                }
                Err(e) => {
                    tlog(&st, &id, format!("[Google Sheet] ⚠️ Tự động đồng bộ lỗi: {e}")).await;
                }
            }
        }
    }
    if !stopped && exit_ok && job.kind == "seo-drift" {
        if let Ok(raw) = std::fs::read_to_string(out_dir.join("summary.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                let p0 = v.get("p0_regressions").and_then(|x| x.as_u64()).unwrap_or(0);
                let chg = v.get("changes").and_then(|x| x.as_u64()).unwrap_or(0);
                let u = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
                if p0 > 0 {
                    let msg = format!("🚨 SEO DRIFT P0 ({u}): phát hiện {p0} lỗi tụt điểm nghiêm trọng ({chg} thay đổi). Kiểm tra ngay trên Marketing Suite!");
                    tlog(&st, &id, msg.clone()).await;
                    notify_telegram(&msg).await;
                }
            }
        }
    }
    if !stopped && exit_ok && job.kind == "seo-backlink-check" {
        if let Ok(raw) = std::fs::read_to_string(out_dir.join("summary.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                let iss = v.get("issues_count").and_then(|x| x.as_u64()).unwrap_or(0);
                let lost = v.get("lost").and_then(|x| x.as_u64()).unwrap_or(0);
                let brk = v.get("broken").and_then(|x| x.as_u64()).unwrap_or(0);
                let warn = v.get("warn").and_then(|x| x.as_u64()).unwrap_or(0);
                let tot = v.get("checked").and_then(|x| x.as_u64()).unwrap_or(0);
                if iss > 0 {
                    let msg = format!("🚨 BACKLINK MONITOR ({tot} link): phát hiện {lost} mất link · {brk} trang lỗi · {warn} đổi nofollow/noindex! Mở tab Đăng bài & Backlink để xử lý.");
                    tlog(&st, &id, msg.clone()).await;
                    notify_telegram(&msg).await;
                }
            }
        }
    }
    tlog(&st, &id, "=== KẾT THÚC ===".into()).await;
    st.persist().await;
}

async fn tool_runner_loop(st: Arc<AppState>) {
    loop {
        let next = {
            let mut tools = st.tools.lock().await;
            let mut found = None;
            for j in tools.iter_mut() {
                if j.status == "queued" {
                    j.status = "running".into();
                    found = Some(j.id.clone());
                    break;
                }
            }
            found
        };
        match next {
            Some(id) => {
                st.persist().await;
                run_tool_job(st.clone(), id.clone()).await;
                let info = {
                    let tools = st.tools.lock().await;
                    tools.iter().find(|j| j.id == id).map(|j| (j.status.clone(), j.title.clone()))
                };
                if let Some((status, title)) = info {
                    notify_telegram(&format!("🔎 Job '{}' đã {} — mở Marketing Suite để tải kết quả.", title, status)).await;
                }
            }
            None => tokio::time::sleep(std::time::Duration::from_secs(3)).await,
        }
    }
}

#[derive(Deserialize)]
struct CreateTool {
    kind: String,
    params: serde_json::Value,
}

async fn api_create_tool(State(st): State<Arc<AppState>>, Json(body): Json<CreateTool>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let kind = body.kind.clone();
    if !["web", "company", "seo-suggest", "seo-questions", "seo-trends", "seo-multi", "seo-kd", "seo-rank", "seo-audit", "seo-audit-site", "seo-vitals", "seo-deep", "seo-linkcheck", "seo-redirects", "seo-cluster", "seo-content", "seo-trust", "seo-robots-ai", "seo-llms", "seo-indexnow", "seo-interlink", "seo-striking", "seo-report", "seo-drift", "wp-seo-scan", "seo-backlink-check", "seo-compare"].contains(&kind.as_str()) {
        return Err((StatusCode::BAD_REQUEST, "Loại job không hợp lệ".into()));
    }
    // Cụm từ khóa: chỉ nhận file keywords.csv nằm trong thư mục dữ liệu của tool hoặc /tmp
    if kind == "seo-cluster" {
        let p = body.params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("");
        if !(p.ends_with("keywords.csv") && (p.contains("/data/tools/") || p.starts_with("/tmp/"))) {
            return Err((StatusCode::BAD_REQUEST, "Đường dẫn phải là file keywords.csv của một job Mở rộng từ khóa".into()));
        }
    }
    if kind == "seo-interlink" || kind == "seo-striking" {
        let p = body.params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("").trim();
        if p.is_empty() || p.contains("..") || !(p.ends_with(".csv") && (p.contains("/data/") || p.starts_with("/tmp/"))) || !std::path::Path::new(p).exists() {
            return Err((StatusCode::BAD_REQUEST, "Đường dẫn phải là file .csv hợp lệ trong /data/ hoặc /tmp/".into()));
        }
    }
    // Kiểm tra đầu vào không được rỗng để tránh sinh job chạy rác
    let get_s = |k: &str| body.params.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    match kind.as_str() {
        "web" => {
            if get_s("url").is_empty() && get_s("urls").is_empty() {
                return Err((StatusCode::BAD_REQUEST, "Chưa nhập địa chỉ website cần cào".into()));
            }
        }
        "seo-suggest" | "seo-questions" | "seo-trends" | "seo-multi" | "seo-kd" => {
            if get_s("seed").is_empty() {
                return Err((StatusCode::BAD_REQUEST, "Chưa nhập từ khóa hạt giống".into()));
            }
        }
        "seo-audit-site" | "seo-llms" => {
            if get_s("sitemap").is_empty() {
                return Err((StatusCode::BAD_REQUEST, "Chưa nhập đường dẫn sitemap.xml".into()));
            }
        }
        "seo-audit" | "seo-vitals" | "seo-deep" | "seo-linkcheck" | "seo-redirects" | "seo-content" | "seo-trust" | "seo-robots-ai" | "seo-report" | "seo-drift" | "wp-seo-scan" | "seo-compare" => {
            if get_s("url").is_empty() {
                return Err((StatusCode::BAD_REQUEST, "Chưa nhập URL đích".into()));
            }
        }
        _ => {}
    }
    let title = match kind.as_str() {
        "company" => {
            let pm = get_s("profile_mode");
            let kw = get_s("keywords").replace('\n', ", ");
            let label = if pm == "heybay" { "HeyBay (Ngành bay)" } else if pm == "heysoft" { "HeySoft (<4 năm)" } else { "Tùy chỉnh" };
            if kw.is_empty() {
                format!("Cào Công ty · {label}")
            } else {
                let short: String = kw.chars().take(42).collect();
                format!("Cào Công ty · {label}: {short}")
            }
        }
        "web" => {
            let raw_u = if !get_s("urls").is_empty() { get_s("urls") } else { get_s("url") };
            let lines: Vec<&str> = raw_u.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
            if lines.len() > 1 {
                format!("Cào {} website ({} + {} site khác)", lines.len(), lines[0], lines.len() - 1)
            } else {
                format!("Cào web: {}", lines.first().copied().unwrap_or(""))
            }
        }
        "seo-suggest" => format!("Từ khóa: {}", body.params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-questions" => format!("Câu hỏi quanh từ khóa: {}", body.params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-trends" => format!("Xu hướng Trends: {}", body.params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-multi" => format!("Từ khóa đa nguồn: {}", body.params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-rank" => format!("Thứ hạng {}: {}", body.params.get("domain").and_then(|v| v.as_str()).unwrap_or(""), body.params.get("keywords").and_then(|v| v.as_str()).unwrap_or("").replace('\n', ", ")),
        "seo-kd" => format!("Độ khó từ khóa: {}", body.params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-audit" => format!("Audit: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-vitals" => format!("Vitals (Lighthouse): {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-deep" => format!("Audit sâu (SEOmator): {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-linkcheck" => format!("Kiểm tra link: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-redirects" => format!("Chuỗi redirect: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-cluster" => format!("Cụm từ khóa: {}", body.params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-content" => format!("Content/GEO: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-trust" => format!("Trust E-E-A-T: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-robots-ai" => format!("AI Bots robots.txt: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-llms" => format!("Sinh llms.txt: {}", body.params.get("sitemap").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-indexnow" => format!("IndexNow: {}", body.params.get("host").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-interlink" => format!("Internal Link: {}", body.params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-striking" => format!("GSC Cận Top: {}", body.params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-report" => format!("Báo cáo PDF: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-drift" => format!("SEO Drift: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "wp-seo-scan" => format!("Quét WP Auto-Fix: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-backlink-check" => "Kiểm tra Backlink còn sống (toàn bộ)".to_string(),
        "seo-compare" => format!("So sánh đối thủ: {}", body.params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        _ => format!("Audit site: {}", body.params.get("sitemap").and_then(|v| v.as_str()).unwrap_or("")),
    };
    if title.ends_with(": ") || title.ends_with(":") && kind != "web" {
        // vẫn cho qua, title chỉ để hiển thị
    }
    let id = format!("t{}-{}-{:03}", kind.replace('-', ""), now_s(), SimpleRng(rng_seed()).below(1000));
    let job = ToolJob {
        id: id.clone(),
        created: now_s(),
        kind,
        title,
        status: "queued".into(),
        verification_state: String::new(),
        interrupted_before_restart: false,
        out_dir: String::new(),
        params: body.params,
        log: vec!["Đã tạo job".into()],
        stop_flag: false,
        child_pid: None,
    };
    {
        let mut tools = st.tools.lock().await;
        tools.push(job);
    }
    st.persist().await;
    Ok(Json(serde_json::json!({ "id": id })))
}

async fn api_tools(State(st): State<Arc<AppState>>) -> Json<Vec<ToolJob>> {
    let tools = st.tools.lock().await;
    let mut out = tools.clone();
    for t in &mut out {
        if t.kind == "seo-rank" && (t.title.trim().is_empty() || t.title.starts_with("Audit site:")) {
            let dom = t.params.get("domain").and_then(|v| v.as_str()).unwrap_or("");
            let kws = t.params.get("keywords").and_then(|v| v.as_str()).unwrap_or("").replace('\n', ", ");
            let kws_cnt = kws.split(',').filter(|s| !s.trim().is_empty()).count();
            t.title = format!("Thứ hạng {} ({} từ khóa): {}", dom, kws_cnt, kws.chars().take(64).collect::<String>());
        }
    }
    out.reverse();
    Json(out)
}

async fn api_tool(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<serde_json::Value>, StatusCode> {
    let tools = st.tools.lock().await;
    let j = tools.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let summary = if j.out_dir.is_empty() {
        serde_json::Value::Null
    } else {
        std::fs::read_to_string(PathBuf::from(&j.out_dir).join("summary.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(serde_json::Value::Null)
    };
    let mut leads: Vec<serde_json::Value> = Vec::new();
    if (j.kind == "web" || j.kind == "company") && !j.out_dir.is_empty() {
        if let Ok(raw) = std::fs::read_to_string(PathBuf::from(&j.out_dir).join("leads.jsonl")) {
            for line in raw.lines().take(500) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    leads.push(v);
                }
            }
        }
    }
    Ok(Json(serde_json::json!({ "job": j, "summary": summary, "leads": leads })))
}

async fn api_tool_stop(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Json<serde_json::Value> {
    let pid = {
        let mut tools = st.tools.lock().await;
        if let Some(j) = tools.iter_mut().find(|j| j.id == id) {
            j.stop_flag = true;
            j.child_pid
        } else {
            None
        }
    };
    if let Some(pid) = pid {
        let _ = Command::new("kill").arg("-TERM").arg(format!("-{pid}")).output().await;
    }
    Json(serde_json::json!({ "ok": true }))
}

async fn api_tool_file(State(st): State<Arc<AppState>>, Path((id, name)): Path<(String, String)>) -> Result<Response, StatusCode> {
    const ALLOWED: &[&str] = &[
        "companies.csv", "leads.csv", "leads.jsonl", "pages.csv", "pages.jsonl",
        "keywords.csv", "keywords.jsonl", "audit.csv", "audit.jsonl",
        "summary.json", "lighthouse.json", "vitals.csv", "deep-audit.json",
        "links.csv", "broken.csv", "clusters.csv", "clusters.jsonl",
        "redirects.csv", "report.html",
        "content-audit.json", "trust.csv", "trust.json", "robots-ai.json",
        "llms.txt", "indexing_log.csv", "interlink.csv", "striking.csv", "striking-pages.json",
        "action-plan.md", "drift-report.json", "wp-fix-plan.json", "wp-fix-plan.csv", "backlinks-check.csv", "compare.html", "compare.csv",
    ];
    if !ALLOWED.contains(&name.as_str()) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let tools = st.tools.lock().await;
    let j = tools.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let path = PathBuf::from(&j.out_dir).join(&name);
    let data = std::fs::read(&path).map_err(|_| StatusCode::NOT_FOUND)?;
    let mut headers = HeaderMap::new();
    let ctype = if name.ends_with(".csv") { "text/csv; charset=utf-8" } else { "application/octet-stream" };
    headers.insert("content-type", ctype.parse().unwrap());
    headers.insert("content-disposition", format!("attachment; filename=\"{id}-{name}\"").parse().unwrap());
    Ok((headers, data).into_response())
}
async fn api_tool_view_compare(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let tools = st.tools.lock().await;
    let j = tools.iter().find(|t| t.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let path = PathBuf::from(&j.out_dir).join("compare.html");
    drop(tools);
    let bytes = tokio::fs::read(&path).await.map_err(|_| StatusCode::NOT_FOUND)?;
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/html; charset=utf-8".parse().unwrap());
    Ok((headers, bytes).into_response())
}

async fn api_tool_view_report(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, StatusCode> {
    let tools = st.tools.lock().await;
    let j = tools.iter().find(|j| j.id == id).ok_or(StatusCode::NOT_FOUND)?;
    let path = PathBuf::from(&j.out_dir).join("report.html");
    let data = std::fs::read_to_string(&path).map_err(|_| StatusCode::NOT_FOUND)?;
    Ok(Html(data).into_response())
}

// ---------- WordPress SEO Auto-Fix (/wp-json) ----------
#[derive(Deserialize)]
struct WpConfigSave {
    site_url: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    app_password: Option<String>,
    #[serde(default)]
    brand_name: Option<String>,
}

#[derive(Deserialize)]
struct WpApplyReq {
    job_id: String,
    post_ids: Vec<u64>,
    #[serde(default)]
    fixes: Vec<String>,
}

#[derive(Deserialize)]
struct WpRollbackReq {
    backup: String,
}

fn read_wp_cfg_raw() -> serde_json::Value {
    std::fs::read_to_string(wp_cfg_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

async fn api_wp_get_config() -> Json<serde_json::Value> {
    let v = read_wp_cfg_raw();
    let site_url = v.get("site_url").and_then(|x| x.as_str()).unwrap_or("https://blog.heysoft.vn");
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
    let brand_name = v.get("brand_name").and_then(|x| x.as_str()).unwrap_or("HEYSOFT");
    let pwd = v.get("app_password").and_then(|x| x.as_str()).unwrap_or("");
    let has_pwd = !pwd.trim().is_empty();
    let masked = if pwd.len() >= 6 {
        format!("{}••••{}", &pwd[..2], &pwd[pwd.len() - 2..])
    } else if has_pwd {
        "••••••".to_string()
    } else {
        String::new()
    };
    Json(serde_json::json!({
        "site_url": site_url,
        "username": username,
        "brand_name": brand_name,
        "has_password": has_pwd,
        "masked_password": masked,
    }))
}

async fn api_wp_save_config(Json(req): Json<WpConfigSave>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let site = req.site_url.trim().trim_end_matches('/').to_string();
    if site.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa nhập địa chỉ website WordPress".into()));
    }
    let old = read_wp_cfg_raw();
    let old_pwd = old.get("app_password").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let new_pwd = match req.app_password {
        Some(p) if !p.trim().is_empty() => p.trim().to_string(),
        _ => old_pwd,
    };
    let brand = req
        .brand_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| old.get("brand_name").and_then(|x| x.as_str()))
        .unwrap_or("HEYSOFT")
        .to_string();
    let cfg = serde_json::json!({
        "site_url": site,
        "username": req.username.trim(),
        "app_password": new_pwd,
        "brand_name": brand,
    });
    let _ = std::fs::create_dir_all(data_dir());
    let path = wp_cfg_file();
    std::fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap())
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Lỗi lưu cấu hình: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(Json(serde_json::json!({ "ok": true, "site_url": site, "has_password": !new_pwd.is_empty() })))
}

async fn run_wp_py_json(args: Vec<String>) -> Json<serde_json::Value> {
    let out = Command::new("python3")
        .arg(wp_seo_py())
        .args(&args)
        .output()
        .await;
    match out {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&stdout) {
                Json(v)
            } else {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Json(serde_json::json!({
                    "ok": false,
                    "error": if !stdout.is_empty() { stdout } else if !stderr.is_empty() { stderr } else { "Không nhận được phản hồi từ wp_seo_autofix.py".to_string() }
                }))
            }
        }
        Err(e) => Json(serde_json::json!({ "ok": false, "error": format!("Lỗi chạy Python: {e}") })),
    }
}

async fn api_wp_test() -> Json<serde_json::Value> {
    if !wp_cfg_file().exists() {
        return Json(serde_json::json!({ "ok": false, "error": "Chưa lưu cấu hình WordPress (Site URL + Username + Application Password)." }));
    }
    run_wp_py_json(vec![
        "test-auth".into(),
        "--config".into(),
        wp_cfg_file().to_string_lossy().to_string(),
    ])
    .await
}

async fn api_wp_plan(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let out_dir = {
        let tools = st.tools.lock().await;
        tools
            .iter()
            .find(|j| j.id == id)
            .map(|j| j.out_dir.clone())
            .ok_or((StatusCode::NOT_FOUND, "Không tìm thấy job quét WordPress".into()))?
    };
    let path = PathBuf::from(out_dir).join("wp-fix-plan.json");
    let raw = std::fs::read_to_string(&path)
        .map_err(|_| (StatusCode::NOT_FOUND, "Chưa có file wp-fix-plan.json (job chưa chạy xong hoặc lỗi)".into()))?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Lỗi đọc plan JSON: {e}")))?;
    Ok(Json(val))
}

async fn api_wp_apply(
    State(st): State<Arc<AppState>>,
    Json(req): Json<WpApplyReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.post_ids.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa chọn bài viết nào để áp dụng sửa".into()));
    }
    if !wp_cfg_file().exists() {
        return Err((StatusCode::BAD_REQUEST, "Chưa lưu cấu hình WordPress Application Password".into()));
    }
    let out_dir = {
        let tools = st.tools.lock().await;
        tools
            .iter()
            .find(|j| j.id == req.job_id)
            .map(|j| j.out_dir.clone())
            .ok_or((StatusCode::NOT_FOUND, "Không tìm thấy job quét WordPress".into()))?
    };
    let plan_path = PathBuf::from(out_dir).join("wp-fix-plan.json");
    if !plan_path.exists() {
        return Err((StatusCode::NOT_FOUND, "Không tìm thấy wp-fix-plan.json".into()));
    }
    let allowed = ["excerpt", "img_alt", "body_h1", "schema_jsonld"];
    let clean_fixes: Vec<String> = req
        .fixes
        .into_iter()
        .filter(|f| allowed.contains(&f.as_str()))
        .collect();
    if clean_fixes.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa chọn hạng mục sửa nào".into()));
    }
    let ids_csv = req
        .post_ids
        .iter()
        .take(50)
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let fixes_csv = clean_fixes.join(",");
    Ok(run_wp_py_json(vec![
        "apply".into(),
        "--config".into(),
        wp_cfg_file().to_string_lossy().to_string(),
        "--plan".into(),
        plan_path.to_string_lossy().to_string(),
        "--post-ids".into(),
        ids_csv,
        "--fixes".into(),
        fixes_csv,
    ])
    .await)
}

async fn api_wp_backups() -> Json<serde_json::Value> {
    let dir = data_dir().join("wp_backups");
    let mut items: Vec<serde_json::Value> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        files.reverse();
        for p in files.into_iter().take(40) {
            if let Ok(raw) = std::fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    items.push(serde_json::json!({
                        "file": fname,
                        "site": v.get("site").and_then(|x| x.as_str()).unwrap_or(""),
                        "post_id": v.get("post_id").and_then(|x| x.as_u64()).unwrap_or(0),
                        "title": v.get("title").and_then(|x| x.as_str()).unwrap_or(""),
                        "backed_up_at": v.get("backed_up_at").and_then(|x| x.as_u64()).unwrap_or(0),
                    }));
                }
            }
        }
    }
    Json(serde_json::json!({ "backups": items }))
}

async fn api_wp_rollback(Json(req): Json<WpRollbackReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let name = req.backup.trim();
    if name.is_empty() || !name.ends_with(".json") || name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err((StatusCode::BAD_REQUEST, "Tên file backup không hợp lệ".into()));
    }
    if !wp_cfg_file().exists() {
        return Err((StatusCode::BAD_REQUEST, "Chưa lưu cấu hình WordPress Application Password".into()));
    }
    let full = data_dir().join("wp_backups").join(name);
    if !full.exists() {
        return Err((StatusCode::NOT_FOUND, "Không tìm thấy file backup".into()));
    }
    Ok(run_wp_py_json(vec![
        "rollback".into(),
        "--config".into(),
        wp_cfg_file().to_string_lossy().to_string(),
        "--backup".into(),
        full.to_string_lossy().to_string(),
    ])
    .await)
}
// ---------- Backlink Publisher & Live Backlink Monitor (SQLite) ----------
async fn run_bl_py_json(args: Vec<String>) -> Json<serde_json::Value> {
    let out = Command::new("python3")
        .arg(backlink_py())
        .args(&args)
        .output()
        .await;
    match out {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&stdout) {
                Json(v)
            } else {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Json(serde_json::json!({
                    "ok": false,
                    "error": if !stdout.is_empty() { stdout } else if !stderr.is_empty() { stderr } else { "Lỗi gọi backlink_manager.py".to_string() }
                }))
            }
        }
        Err(e) => Json(serde_json::json!({ "ok": false, "error": format!("Lỗi chạy Python: {e}") })),
    }
}

async fn run_bl_py_with_json(subcmd: &str, payload: serde_json::Value) -> Json<serde_json::Value> {
    let _ = std::fs::create_dir_all(data_dir());
    let tmp = data_dir().join(format!(".bl-req-{}-{}.json", now_s(), std::process::id()));
    let _ = std::fs::write(&tmp, serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()));
    let res = run_bl_py_json(vec![
        subcmd.to_string(),
        "--json-file".into(),
        tmp.to_string_lossy().to_string(),
    ])
    .await;
    let _ = std::fs::remove_file(&tmp);
    res
}

async fn api_bl_sites_list() -> Json<serde_json::Value> {
    run_bl_py_json(vec!["sites-list".into()]).await
}

async fn api_bl_sites_save(Json(body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    run_bl_py_with_json("sites-save", body).await
}

async fn api_bl_sites_delete(Path(id): Path<String>) -> Json<serde_json::Value> {
    run_bl_py_json(vec!["sites-delete".into(), "--id".into(), id]).await
}

async fn api_bl_sites_test(Path(id): Path<String>) -> Json<serde_json::Value> {
    run_bl_py_json(vec!["sites-test".into(), "--id".into(), id]).await
}

async fn api_bl_publish(Json(body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    run_bl_py_with_json("publish", body).await
}

async fn api_bl_articles() -> Json<serde_json::Value> {
    run_bl_py_json(vec!["articles-list".into()]).await
}

#[derive(Deserialize, Default)]
struct BlListQuery {
    #[serde(default)]
    status: String,
    #[serde(default)]
    q: String,
}

async fn api_bl_list(Query(q): Query<BlListQuery>) -> Json<serde_json::Value> {
    let mut args = vec!["list".into()];
    if !q.status.trim().is_empty() {
        args.push("--status".into());
        args.push(q.status);
    }
    if !q.q.trim().is_empty() {
        args.push("--q".into());
        args.push(q.q);
    }
    run_bl_py_json(args).await
}

async fn api_bl_add(Json(body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    run_bl_py_with_json("add", body).await
}

async fn api_bl_delete(Path(id): Path<u64>) -> Json<serde_json::Value> {
    run_bl_py_json(vec!["delete".into(), "--id".into(), id.to_string()]).await
}

#[derive(Deserialize, Default)]
struct BlCheckReq {
    #[serde(default)]
    ids: Vec<u64>,
    #[serde(default)]
    only_issues: bool,
}

async fn api_bl_check(Json(req): Json<BlCheckReq>) -> Json<serde_json::Value> {
    let mut args = vec!["check".into()];
    if !req.ids.is_empty() {
        args.push("--ids".into());
        args.push(req.ids.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    } else if req.only_issues {
        args.push("--only-issues".into());
    } else {
        args.push("--all".into());
    }
    run_bl_py_json(args).await
}

async fn api_bl_analytics() -> Json<serde_json::Value> {
    run_bl_py_json(vec!["analytics".into()]).await
}

#[derive(Deserialize)]
struct BlScanSiteReq {
    site: String,
    target_domain: String,
    #[serde(default)]
    max_posts: Option<usize>,
    #[serde(default)]
    group_tag: Option<String>,
}

async fn api_bl_scan_site(Json(req): Json<BlScanSiteReq>) -> Json<serde_json::Value> {
    let mp = req.max_posts.unwrap_or(30).min(100).max(5);
    let gt = req.group_tag.unwrap_or_else(|| "Blog nội bộ".into());
    run_bl_py_json(vec![
        "scan-site".into(),
        "--site".into(),
        req.site,
        "--target-domain".into(),
        req.target_domain,
        "--max-posts".into(),
        mp.to_string(),
        "--group-tag".into(),
        gt,
        "--check-now".into(),
    ])
    .await
}

async fn api_bl_history(Path(id): Path<u64>) -> Json<serde_json::Value> {
    run_bl_py_json(vec!["history".into(), "--id".into(), id.to_string()]).await
}

async fn api_bl_dir_list() -> Json<serde_json::Value> {
    run_bl_py_json(vec!["dir-list".into()]).await
}

async fn api_bl_dir_add(Json(body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    run_bl_py_with_json("dir-add", body).await
}

async fn api_bl_dir_delete(Path(id): Path<String>) -> Json<serde_json::Value> {
    run_bl_py_json(vec!["dir-delete".into(), "--id".into(), id]).await
}

async fn api_bl_export_csv() -> Result<Response, StatusCode> {
    let out = Command::new("python3")
        .arg(backlink_py())
        .arg("export-csv")
        .output()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", "attachment; filename=\"backlinks-monitor.csv\"".parse().unwrap());
    Ok((headers, out.stdout).into_response())
}



// ---------- seeding ----------
// Thiết kế an toàn (đã chốt): thư viện nội dung spintax -> chiến dịch sinh hàng chờ
// xem trước toàn bộ -> NGƯỜI DUYỆT mới chuyển trạng thái. Trần/ngày theo tuổi acc,
// giãn cách ngẫu nhiên, mỗi nhóm nghỉ 48h giữa hai lần đăng (tính trên lịch đã xếp).
#[derive(Serialize, Deserialize, Clone)]
struct SeedItem {
    id: String,
    brand: String,
    title: String,
    body: String,
    #[serde(default)]
    share_url: String,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    first_comment: String,
    created: u64,
}

#[derive(Serialize, Deserialize, Clone)]
struct QueueItem {
    group_ref: String,
    text: String,
    #[serde(default)]
    share_url: String,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    first_comment: String,
    scheduled: u64,
    status: String,
    #[serde(default)]
    post_url: String,
    #[serde(default)]
    note: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Campaign {
    id: String,
    name: String,
    seed_id: String,
    profile: String,
    profile_name: String,
    tier: String,
    daily_cap: u32,
    status: String,
    created: u64,
    items: Vec<QueueItem>,
    #[serde(default)]
    gap_min: u64,
    #[serde(default)]
    gap_max: u64,
    #[serde(default)]
    run_dir: String,
    #[serde(default)]
    run_state: String,
}

struct SimpleRng(u64);
impl SimpleRng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        if n <= 1 { 0 } else { self.next() % n }
    }
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo { lo } else { lo + self.below(hi - lo) }
    }
}

fn rng_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64 ^ 0x9E3779B97F4A7C15)
        .unwrap_or(0x2545F4914F6CDD1D)
}

// Đếm số biến thể của mẫu spintax {a|b|c} (lồng nhau được).
/// Độ dài biến thể DÀI NHẤT của mẫu spintax (để kiểm tra giới hạn 2.200 ký tự chuẩn Facebook).
fn spintax_max_len(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'{' {
            let mut depth = 0i32;
            let mut j = i;
            while j < b.len() {
                if b[j] == b'{' { depth += 1; }
                if b[j] == b'}' { depth -= 1; if depth == 0 { break; } }
                j += 1;
            }
            if j >= b.len() { break; }
            let inner = &s[i + 1..j];
            let mut parts: Vec<String> = Vec::new();
            let mut d = 0i32;
            let mut cur = String::new();
            for c in inner.chars() {
                if c == '{' { d += 1; }
                if c == '}' { d -= 1; }
                if c == '|' && d == 0 { parts.push(std::mem::take(&mut cur)); } else { cur.push(c); }
            }
            parts.push(cur);
            let alt_max = parts.iter().map(|p| spintax_max_len(p)).max().unwrap_or(0);
            return i + alt_max + spintax_max_len(&s[j + 1..]);
        }
        i += 1;
    }
    s.chars().count()
}

fn spintax_count(s: &str) -> u64 {
    fn parse_seq(b: &[u8], pos: &mut usize, end: Option<u8>) -> u64 {
        let mut total: u64 = 1;
        while *pos < b.len() {
            let c = b[*pos];
            if Some(c) == end || c == b'|' {
                break;
            }
            if c == b'{' {
                *pos += 1;
                total = total.saturating_mul(parse_group(b, pos));
            } else {
                *pos += 1;
            }
        }
        total
    }
    fn parse_group(b: &[u8], pos: &mut usize) -> u64 {
        let mut sum: u64 = 0;
        loop {
            sum = sum.saturating_add(parse_seq(b, pos, Some(b'}')));
            if *pos < b.len() && b[*pos] == b'|' {
                *pos += 1;
                continue;
            }
            if *pos < b.len() && b[*pos] == b'}' {
                *pos += 1;
            }
            break;
        }
        if sum == 0 { 1 } else { sum }
    }
    let b = s.as_bytes();
    let mut pos = 0usize;
    parse_seq(b, &mut pos, None)
}

fn spintax_expand(s: &str, rng: &mut SimpleRng) -> String {
    fn expand_seq(b: &[u8], pos: &mut usize, rng: &mut SimpleRng, end: Option<u8>) -> String {
        let mut out = String::new();
        while *pos < b.len() {
            let c = b[*pos];
            if Some(c) == end || c == b'|' {
                break;
            }
            if c == b'{' {
                *pos += 1;
                // thu thập các lựa chọn ở tầng này
                let mut options: Vec<String> = Vec::new();
                loop {
                    let saved = *pos;
                    let txt = expand_seq(b, pos, rng, Some(b'}'));
                    // expand_seq dừng ở '|' hoặc '}'; cần phân biệt: nó trả text của 1 lựa chọn
                    options.push(txt);
                    let _ = saved;
                    if *pos < b.len() && b[*pos] == b'|' {
                        *pos += 1;
                        continue;
                    }
                    if *pos < b.len() && b[*pos] == b'}' {
                        *pos += 1;
                    }
                    break;
                }
                // LƯU Ý: cách trên mở rộng đệ quy từng lựa chọn ngay khi duyệt — lựa chọn
                // không được chọn vẫn tiêu thụ rng, chấp nhận được cho mục đích biến thể.
                let pick = rng.below(options.len() as u64) as usize;
                out.push_str(&options[pick]);
            } else {
                // chép nguyên 1 ký tự UTF-8
                let start = *pos;
                let mut e = start + 1;
                while e < b.len() && (b[e] & 0xC0) == 0x80 {
                    e += 1;
                }
                out.push_str(std::str::from_utf8(&b[start..e]).unwrap_or(""));
                *pos = e;
            }
        }
        out
    }
    let b = s.as_bytes();
    let mut pos = 0usize;
    let mut rng2 = SimpleRng(rng.next() | 1);
    expand_seq(b, &mut pos, &mut rng2, None)
}

#[derive(Deserialize)]
struct CreateSeedReq {
    brand: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    share_url: String,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    first_comment: String,
}

#[derive(Deserialize)]
struct UploadMediaReq {
    filename: String,
    data_base64: String,
}

fn decode_b64_simple(input: &str) -> Result<Vec<u8>, String> {
    let clean: String = input
        .split_once(',')
        .map(|(_, r)| r)
        .unwrap_or(input)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let val = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let bytes = clean.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    let mut i = 0;
    while i < bytes.len() {
        let mut chunk = [0u8; 4];
        let mut count = 0;
        while count < 4 && i < bytes.len() {
            let b = bytes[i];
            i += 1;
            if b == b'=' { break; }
            chunk[count] = val(b).ok_or_else(|| "Dữ liệu base64 không hợp lệ".to_string())?;
            count += 1;
        }
        if count >= 2 { out.push((chunk[0] << 2) | (chunk[1] >> 4)); }
        if count >= 3 { out.push((chunk[1] << 4) | (chunk[2] >> 2)); }
        if count >= 4 { out.push((chunk[2] << 6) | chunk[3]); }
    }
    Ok(out)
}

async fn api_seed_upload(Json(req): Json<UploadMediaReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ext = std::path::Path::new(&req.filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "webp", "gif"].contains(&ext.as_str()) {
        return Err((StatusCode::BAD_REQUEST, "Chỉ hỗ trợ ảnh PNG/JPG/WEBP/GIF".into()));
    }
    let bytes = decode_b64_simple(&req.data_base64).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
        return Err((StatusCode::BAD_REQUEST, "Ảnh trống hoặc vượt quá 8 MB".into()));
    }
    let dir = data_dir().join("seed_media");
    tokio::fs::create_dir_all(&dir).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let safe_stem: String = req.filename.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
    let fname = format!("{}-{}.{}", now_s(), if safe_stem.is_empty() { "img".to_string() } else { safe_stem }, ext);
    let full = dir.join(&fname);
    tokio::fs::write(&full, &bytes).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "name": req.filename,
        "path": full.to_string_lossy().to_string(),
        "size": bytes.len()
    })))
}

async fn api_seeds(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let seeds = st.seeds.lock().await;
    let list: Vec<serde_json::Value> = seeds
        .iter()
        .rev()
        .map(|s| {
            serde_json::json!({
                "id": s.id, "brand": s.brand, "title": s.title, "body": s.body,
                "share_url": s.share_url,
                "images": s.images, "first_comment": s.first_comment,
                "variants": spintax_count(&s.body), "created": s.created
            })
        })
        .collect();
    Json(serde_json::json!(list))
}

/// Hồ sơ thương hiệu + guardrails port từ SEO Command Center v4.5 (file brands.json trong data dir).
async fn api_brands() -> Json<serde_json::Value> {
    let p = data_dir().join("brands.json");
    match tokio::fs::read_to_string(&p).await {
        Ok(s) => match serde_json::from_str::<serde_json::Value>(&s) {
            Ok(v) => Json(v),
            Err(_) => Json(serde_json::json!({"brands": [], "guardrails": null})),
        },
        Err(_) => Json(serde_json::json!({"brands": [], "guardrails": null})),
    }
}

async fn api_create_seed(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CreateSeedReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let share_u = ext_bridge::normalize_fb_post_ref(&req.share_url)
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    if req.body.trim().is_empty() && share_u.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Cần nhập Nội dung bài viết hoặc Post ID / Link bài viết cần chia sẻ".into()));
    }
    let max_len = spintax_max_len(req.body.trim());
    if max_len > 2200 {
        return Err((StatusCode::BAD_REQUEST, format!("Biến thể dài nhất của mẫu là {max_len} ký tự — vượt giới hạn 2.200 ký tự của bài Facebook (chuẩn duyệt từ Command Center). Rút gọn mẫu trước khi lưu.")));
    }
    let id = format!("seed-{}", now_s() + SimpleRng(rng_seed()).below(997));
    let item = SeedItem {
        id: id.clone(),
        brand: req.brand.trim().to_string(),
        title: req.title.trim().to_string(),
        body: req.body.trim().to_string(),
        share_url: share_u.clone(),
        images: req.images.into_iter().filter(|p| !p.trim().is_empty()).take(4).collect(),
        first_comment: req.first_comment.trim().to_string(),
        created: now_s(),
    };
    let variants = spintax_count(&item.body);
    st.seeds.lock().await.push(item);
    st.persist().await;
    Ok(Json(serde_json::json!({ "id": id, "variants": variants, "share_url": share_u })))
}

async fn api_delete_seed(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    st.seeds.lock().await.retain(|s| s.id != id);
    st.persist().await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct CreateCampaignReq {
    seed_id: String,
    name: String,
    profile: String,
    groups_text: String,
    tier: String,
    #[serde(default)]
    start_hour: Option<u64>,
    #[serde(default)]
    end_hour: Option<u64>,
    #[serde(default)]
    gap_min: Option<u64>,
    #[serde(default)]
    gap_max: Option<u64>,
    #[serde(default)]
    daily_cap: Option<u32>,
}

const ICT: u64 = 7 * 3600;
fn ict_day_start(ts: u64) -> u64 {
    ((ts + ICT) / 86400) * 86400 - ICT
}

async fn api_campaigns(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let camps = st.campaigns.lock().await;
    let list: Vec<serde_json::Value> = camps
        .iter()
        .rev()
        .map(|c| {
            serde_json::json!({
                "id": c.id, "name": c.name, "profile": c.profile, "profile_name": c.profile_name, "tier": c.tier,
                "daily_cap": c.daily_cap, "status": c.status, "run_state": c.run_state, "created": c.created,
                "items": c.items.len(),
                "queued": c.items.iter().filter(|i| i.status == "queued").count(),
                "first_at": c.items.first().map(|i| i.scheduled).unwrap_or(0),
                "last_at": c.items.last().map(|i| i.scheduled).unwrap_or(0)
            })
        })
        .collect();
    Json(serde_json::json!(list))
}

async fn api_create_campaign(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CreateCampaignReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let seeds = st.seeds.lock().await;
    let seed = seeds
        .iter()
        .find(|s| s.id == req.seed_id)
        .cloned()
        .ok_or((StatusCode::BAD_REQUEST, "Không thấy nội dung trong thư viện".to_string()))?;
    drop(seeds);
    let groups: Vec<String> = req
        .groups_text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if groups.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa có nhóm nào".into()));
    }
    let is_share_seed = !seed.share_url.trim().is_empty();
    let variants = spintax_count(&seed.body);
    if !is_share_seed && groups.len() >= 4 && variants < 27 {
        return Err((
            StatusCode::BAD_REQUEST,
            format!(
                "Nội dung mới có {} biến thể — đăng {} nhóm cần tối thiểu 27 biến thể để tránh trùng lặp. Thêm lựa chọn trong {{...|...}} rồi tạo lại.",
                variants,
                groups.len()
            ),
        ));
    }
    if is_share_seed && !seed.body.trim().is_empty() && groups.len() >= 4 && variants < 4 {
        return Err((
            StatusCode::BAD_REQUEST,
            format!(
                "Lời dẫn chia sẻ mới có {} biến thể — chia sẻ {} nhóm nên có tối thiểu 4 biến thể {{...|...}} (hoặc để trống lời dẫn) để tránh lặp.",
                variants,
                groups.len()
            ),
        ));
    }
    // Chống trùng 7 ngày (chuẩn group_manager của Command Center): cùng một mẫu
    // nội dung không được xếp đăng lại vào cùng một nhóm trong vòng 7 ngày.
    {
        let camps = st.campaigns.lock().await;
        let week_ago = now_s().saturating_sub(7 * 86400);
        let mut blocked: Vec<String> = Vec::new();
        for c in camps.iter() {
            if c.status == "da_huy" || c.created < week_ago || c.seed_id != req.seed_id {
                continue;
            }
            for it in c.items.iter() {
                if groups.contains(&it.group_ref) && !blocked.contains(&it.group_ref) {
                    blocked.push(it.group_ref.clone());
                }
            }
        }
        if !blocked.is_empty() {
            return Err((
                StatusCode::BAD_REQUEST,
                format!(
                    "Chống trùng 7 ngày: mẫu nội dung này đã được xếp đăng vào nhóm {} trong 7 ngày qua. Chọn mẫu khác hoặc chờ hết 7 ngày.",
                    blocked.join(", ")
                ),
            ));
        }
    }
    let profile_name = profiles()
        .into_iter()
        .find(|p| p.id == req.profile)
        .map(|p| p.name)
        .unwrap_or_else(|| "?".into());
    let daily_cap: u32 = req.daily_cap.map(|v| v.clamp(1, 60)).unwrap_or_else(|| match req.tier.as_str() {
        "safe3" => 3,
        "safe4" => 4,
        "new" => 10,
        "old" => 60,
        _ => 25,
    });
    let start_hour = req.start_hour.unwrap_or(8).min(23);
    let end_hour = req.end_hour.unwrap_or(21).min(24);
    let gap_min = req.gap_min.unwrap_or(180).max(60);
    let gap_max = req.gap_max.unwrap_or(360).max(gap_min + 30);

    // Cooldown 48h: lần đăng gần nhất đã xếp lịch cho từng nhóm ở mọi chiến dịch.
    // Đồng thời nạp: số bài đã xếp theo (nhóm, ngày) cho trần 3 bài/nhóm/ngày,
    // và tập (nhóm, nội dung) đã dùng trong 7 ngày cho chống trùng theo biến thể.
    let mut group_last: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut group_day: std::collections::HashMap<(String, u64), u32> = std::collections::HashMap::new();
    let mut used_texts: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    {
        let camps = st.campaigns.lock().await;
        let week_ago = now_s().saturating_sub(7 * 86400);
        for c in camps.iter() {
            if c.status == "da_huy" {
                continue;
            }
            for it in c.items.iter() {
                let e = group_last.entry(it.group_ref.clone()).or_insert(0);
                if it.scheduled > *e {
                    *e = it.scheduled;
                }
                *group_day.entry((it.group_ref.clone(), ict_day_start(it.scheduled))).or_insert(0) += 1;
                if c.created >= week_ago {
                    used_texts.insert((it.group_ref.clone(), it.text.clone()));
                }
            }
        }
    }

    let mut rng = SimpleRng(rng_seed());
    let now = now_s();
    let mut cursor = now + 900;
    // đưa cursor vào cửa sổ đăng nếu đang ngoài giờ
    let win_start = |ts: u64| ict_day_start(ts) + start_hour * 3600;
    let win_end = |ts: u64| ict_day_start(ts) + end_hour * 3600;
    if cursor < win_start(cursor) {
        cursor = win_start(cursor) + rng.range(0, 600);
    }
    if cursor >= win_end(cursor) {
        cursor = win_start(cursor + 86400) + rng.range(0, 600);
    }
    let mut per_day: std::collections::HashMap<u64, u32> = std::collections::HashMap::new();
    let mut items: Vec<QueueItem> = Vec::new();
    for g in groups.iter() {
        cursor += rng.range(gap_min, gap_max);
        // cooldown nhóm 48h
        if let Some(last) = group_last.get(g) {
            if cursor < last + 48 * 3600 {
                cursor = last + 48 * 3600 + rng.range(0, 600);
            }
        }
        // cửa sổ giờ đăng
        if cursor >= win_end(cursor) || cursor < win_start(cursor) {
            let base = if cursor < win_start(cursor) { cursor } else { cursor + 86400 };
            cursor = win_start(base) + rng.range(0, 600);
        }
        // trần/ngày của tài khoản + trần 3 bài/ngày của từng nhóm (guardrail Command Center)
        loop {
            let day = ict_day_start(cursor);
            let acnt = per_day.get(&day).copied().unwrap_or(0);
            let gkey = (g.clone(), day);
            let gcnt = group_day.get(&gkey).copied().unwrap_or(0);
            if acnt < daily_cap && gcnt < 3 {
                per_day.insert(day, acnt + 1);
                group_day.insert(gkey, gcnt + 1);
                break;
            }
            cursor = win_start(cursor + 86400) + rng.range(0, 600);
        }
        // chống trùng theo biến thể: biến thể đã dùng cho nhóm này trong 7 ngày thì sinh lại
        let mut text = if seed.body.trim().is_empty() {
            String::new()
        } else {
            spintax_expand(&seed.body, &mut rng)
        };
        if !text.is_empty() {
            let mut tries = 0;
            while used_texts.contains(&(g.clone(), text.clone())) && tries < 5 {
                text = spintax_expand(&seed.body, &mut rng);
                tries += 1;
            }
            if used_texts.contains(&(g.clone(), text.clone())) {
                return Err((
                    StatusCode::BAD_REQUEST,
                    format!("Nhóm {g}: biến thể nội dung trùng với bài đã xếp trong 7 ngày qua (chống trùng 7 ngày). Đổi mẫu nội dung khác cho nhóm này."),
                ));
            }
            used_texts.insert((g.clone(), text.clone()));
        }
        let fc_text = if seed.first_comment.trim().is_empty() {
            String::new()
        } else {
            spintax_expand(&seed.first_comment, &mut rng)
        };
        items.push(QueueItem {
            group_ref: g.clone(),
            text,
            share_url: seed.share_url.clone(),
            images: seed.images.clone(),
            first_comment: fc_text,
            scheduled: cursor,
            status: "queued".into(),
            post_url: String::new(),
            note: String::new(),
        });
        group_last.insert(g.clone(), cursor);
    }

    let id = format!("camp-{}", now_s() + rng.below(997));
    let camp = Campaign {
        id: id.clone(),
        name: if req.name.trim().is_empty() { seed.title.clone() } else { req.name.trim().to_string() },
        seed_id: seed.id.clone(),
        profile: req.profile.clone(),
        profile_name,
        tier: req.tier.clone(),
        daily_cap,
        status: "cho_duyet".into(),
        created: now,
        items,
        gap_min,
        gap_max,
        run_dir: String::new(),
        run_state: String::new(),
    };
    st.campaigns.lock().await.push(camp);
    st.persist().await;
    Ok(Json(serde_json::json!({ "id": id })))
}

async fn api_campaign(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let camps = st.campaigns.lock().await;
    let c = camps
        .iter()
        .find(|c| c.id == id)
        .ok_or((StatusCode::NOT_FOUND, "Không thấy chiến dịch".to_string()))?;
    Ok(Json(serde_json::to_value(c).unwrap()))
}

async fn api_campaign_set_status(
    State(st): State<Arc<AppState>>,
    Path((id, action)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let mut camps = st.campaigns.lock().await;
    let c = camps
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or((StatusCode::NOT_FOUND, "Không thấy chiến dịch".to_string()))?;
    match action.as_str() {
        "approve" => {
            if c.status != "cho_duyet" {
                return Err((StatusCode::BAD_REQUEST, "Chiến dịch không ở trạng thái chờ duyệt".into()));
            }
            c.status = "da_duyet".into();
        }
        "cancel" => {
            c.status = "da_huy".into();
        }
        _ => return Err((StatusCode::BAD_REQUEST, "Hành động lạ".into())),
    }
    let status = c.status.clone();
    drop(camps);
    st.persist().await;
    Ok(Json(serde_json::json!({ "ok": true, "status": status })))
}

async fn api_campaign_csv(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let camps = st.campaigns.lock().await;
    let c = camps
        .iter()
        .find(|c| c.id == id)
        .ok_or((StatusCode::NOT_FOUND, "Không thấy chiến dịch".to_string()))?;
    let mut out = String::from("\u{feff}thoi_gian,nhom,noi_dung,trang_thai,link_bai\n");
    for it in c.items.iter() {
        out.push_str(&format!(
            "{},{},{},{},{}\n",
            it.scheduled,
            csv_escape(&it.group_ref),
            csv_escape(&it.text),
            it.status,
            csv_escape(&it.post_url)
        ));
    }
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", format!("attachment; filename=\"{}.csv\"", c.id).parse().unwrap());
    Ok((headers, out).into_response())
}

// ---------- lớp chạy 24/7: lịch tự động + cảnh báo ----------
// Lịch tự động: tới giờ (giờ VN) là tự sinh job tương ứng vào hàng chờ sẵn có.
// Cảnh báo Telegram: chỉ gửi khi có SUITE_TG_TOKEN + SUITE_TG_CHAT trong env của
// service; chưa cấu hình thì bỏ qua lặng lẽ.
#[derive(Serialize, Deserialize, Clone)]
struct Schedule {
    id: String,
    name: String,
    job_kind: String, // tool | fb
    spec: serde_json::Value,
    freq: String, // daily | weekly
    hour: u64,
    #[serde(default)]
    weekday: u64, // 0=Thứ 2 .. 6=Chủ nhật (chỉ dùng khi weekly)
    enabled: bool,
    #[serde(default)]
    last_run: u64,
    created: u64,
}

async fn notify_telegram(text: &str) {
    let token = std::env::var("SUITE_TG_TOKEN").unwrap_or_default();
    let chat = std::env::var("SUITE_TG_CHAT").unwrap_or_default();
    if token.is_empty() || chat.is_empty() {
        return;
    }
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let _ = Command::new("curl")
        .args(["-s", "-m", "10", "-X", "POST", &url, "-d", &format!("chat_id={}", chat), "-d", &format!("text={}", text)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;
}

fn make_tool_job(kind: &str, params: serde_json::Value) -> ToolJob {
    let title = match kind {
        "web" => format!("Cào web: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-suggest" => format!("Từ khóa: {}", params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-questions" => format!("Câu hỏi quanh từ khóa: {}", params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-trends" => format!("Xu hướng Trends: {}", params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-multi" => format!("Từ khóa đa nguồn: {}", params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-rank" => format!(
            "Thứ hạng {}: {}",
            params.get("domain").and_then(|v| v.as_str()).unwrap_or(""),
            params.get("keywords").and_then(|v| v.as_str()).unwrap_or("").replace('\n', ", ")
        ),
        "seo-kd" => format!("Độ khó từ khóa: {}", params.get("seed").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-audit" => format!("Audit: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-vitals" => format!("Vitals (Lighthouse): {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-deep" => format!("Audit sâu (SEOmator): {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-linkcheck" => format!("Kiểm tra link: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-redirects" => format!("Chuỗi redirect: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-cluster" => format!("Cụm từ khóa: {}", params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-content" => format!("Content/GEO: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-trust" => format!("Trust E-E-A-T: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-robots-ai" => format!("AI Bots robots.txt: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-llms" => format!("Sinh llms.txt: {}", params.get("sitemap").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-indexnow" => format!("IndexNow: {}", params.get("host").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-interlink" => format!("Internal Link: {}", params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-striking" => format!("GSC Cận Top: {}", params.get("csv_path").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-report" => format!("Báo cáo PDF: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-drift" => format!("SEO Drift: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "wp-seo-scan" => format!("Quét WP Auto-Fix: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        "seo-backlink-check" => "Kiểm tra Backlink còn sống (lịch 24/7)".to_string(),
        "seo-compare" => format!("So sánh đối thủ: {}", params.get("url").and_then(|v| v.as_str()).unwrap_or("")),
        _ => format!("Audit site: {}", params.get("sitemap").and_then(|v| v.as_str()).unwrap_or("")),
    };
    ToolJob {
        id: format!("t{}-{}-{:03}", kind.replace('-', ""), now_s(), SimpleRng(rng_seed()).below(1000)),
        created: now_s(),
        kind: kind.to_string(),
        title,
        status: "queued".into(),
        verification_state: String::new(),
        interrupted_before_restart: false,
        out_dir: String::new(),
        params,
        log: vec!["Đã tạo job (lịch tự động)".into()],
        stop_flag: false,
        child_pid: None,
    }
}

fn make_fb_job(spec: &serde_json::Value) -> Option<Job> {
    let links_text = spec.get("links_text").and_then(|v| v.as_str()).unwrap_or("");
    let links: Vec<String> = links_text.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if links.is_empty() {
        return None;
    }
    let all_profs = profiles();
    let mut selected: Vec<Profile> = Vec::new();
    if let Some(arr) = spec.get("profiles").and_then(|v| v.as_array()) {
        for x in arr {
            if let Some(pid) = x.as_str() {
                if let Some(p) = all_profs.iter().find(|p| p.id == pid).cloned() {
                    if !selected.iter().any(|s| s.id == p.id) {
                        selected.push(p);
                    }
                }
            }
        }
    }
    if selected.is_empty() {
        let profile_id = spec.get("profile").and_then(|v| v.as_str()).unwrap_or("main");
        let prof = all_profs.into_iter().find(|p| p.id == profile_id)?;
        selected.push(prof);
    }
    let primary = &selected[0];
    let profile_ids: Vec<String> = selected.iter().map(|p| p.id.clone()).collect();
    let profile_label = if selected.len() == 1 {
        primary.name.clone()
    } else {
        format!("⚡ {} acc song song ({})", selected.len(), profile_ids.join(" + "))
    };
    let mode = spec.get("mode").and_then(|v| v.as_str()).unwrap_or("posts").to_string();
    let is_members_mode = mode == "members";
    Some(Job {
        id: gen_job_id(),
        created: now_s(),
        profile: primary.id.clone(),
        profiles: profile_ids,
        profile_name: profile_label.clone(),
        mode: if ["posts", "members", "both"].contains(&mode.as_str()) { mode } else { "posts".into() },
        max_posts: spec.get("max_posts").and_then(|v| v.as_u64()).unwrap_or(300).min(10000) as usize,
        max_members: spec.get("max_members").and_then(|v| v.as_u64()).unwrap_or(1000).min(100000) as usize,
        filter: spec.get("filter").and_then(|v| v.as_str()).unwrap_or("heysoft").to_string(),
        fresh: spec.get("fresh").and_then(|v| v.as_bool()).unwrap_or(true),
        dedup: spec.get("dedup").and_then(|v| v.as_bool()).unwrap_or(true),
        max_age_days: spec.get("max_age_days").and_then(|v| v.as_i64()).unwrap_or_else(|| if is_members_mode { 0 } else { 2 }),
        status: "queued".into(),
        verification_state: String::new(),
        interrupted_before_restart: false,
        groups: links.iter().map(|l| GroupTask { input: l.clone(), status: "pending".into(), ..Default::default() }).collect(),
        log: vec![format!("Đã tạo job (lịch tự động): {} nhóm · {}", links.len(), profile_label)],
        stop_flag: false,
        child_pid: None,
        child_pids: Vec::new(),
    })
}

async fn scheduler_loop(st: Arc<AppState>) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(45)).await;
        let now = now_s();
        let due: Vec<Schedule> = {
            let mut sch = st.schedules.lock().await;
            let mut out = Vec::new();
            for s in sch.iter_mut() {
                if !s.enabled {
                    continue;
                }
                let slot = ict_day_start(now) + s.hour.min(23) * 3600;
                let in_slot = now >= slot && now < slot + 3600 && s.last_run < slot;
                let due = if s.freq == "weekly" {
                    let day_no = (now + ICT) / 86400;
                    let wd = (day_no + 3) % 7; // 0=Thứ 2
                    wd == s.weekday && in_slot
                } else {
                    in_slot
                };
                if due {
                    s.last_run = now;
                    out.push(s.clone());
                }
            }
            out
        };
        if due.is_empty() {
            continue;
        }
        for s in &due {
            if s.job_kind == "fb" {
                if let Some(job) = make_fb_job(&s.spec) {
                    st.jobs.lock().await.push(job);
                    notify_telegram(&format!("⏰ Lịch tự động '{}' đã tạo lượt cào Facebook mới", s.name)).await;
                }
            } else if s.job_kind == "seeding" {
                let camp_id = s.spec.get("campaign_id").and_then(|v| v.as_str()).unwrap_or("auto").to_string();
                let prof_filter = s.spec.get("profile").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let dry_run = s.spec.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
                let auto_approve = s.spec.get("auto_approve").and_then(|v| v.as_bool()).unwrap_or(true);
                match launch_scheduled_seeding(st.clone(), &camp_id, &prof_filter, dry_run, auto_approve).await {
                    Ok((picked_id, picked_name, prof, count)) => {
                        let mode_lbl = if dry_run {
                            "dry-run"
                        } else if auto_approve {
                            "tự động đăng không cần duyệt tay"
                        } else {
                            "chờ duyệt 1 chạm"
                        };
                        let msg = format!(
                            "⏰ Lịch Auto Seeding '{}' đã mở đợt mới: {} ({} · acc {} · {} nhóm · {})",
                            s.name, picked_name, picked_id, prof, count, mode_lbl
                        );
                        println!("[scheduler] {msg}");
                        notify_telegram(&msg).await;
                    }
                    Err(reason) => {
                        let msg = format!("⚠️ Lịch Auto Seeding '{}' bỏ qua lượt này: {}", s.name, reason);
                        println!("[scheduler] {msg}");
                        notify_telegram(&msg).await;
                    }
                }
            } else if s.job_kind == "warm" {
                let prof = s.spec.get("profile").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let groups_txt = s.spec.get("groups_text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let max_actions = s.spec.get("max_actions").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
                let per_group = s.spec.get("per_group").and_then(|v| v.as_u64()).unwrap_or(3) as usize;
                let comment_ratio = s.spec.get("comment_ratio").and_then(|v| v.as_u64()).unwrap_or(50);
                let gap_min = s.spec.get("gap_min").and_then(|v| v.as_u64()).unwrap_or(120);
                let gap_max = s.spec.get("gap_max").and_then(|v| v.as_u64()).unwrap_or(240);
                let sname = s.name.clone();
                match launch_scheduled_warm(st.clone(), prof, groups_txt, max_actions, per_group, comment_ratio, gap_min, gap_max, sname).await {
                    Ok(info) => {
                        println!("[scheduler] {info}");
                        notify_telegram(&info).await;
                    }
                    Err(reason) => {
                        let msg = format!("⚠️ Lịch Auto Nuôi acc '{}' bỏ qua lượt này: {}", s.name, reason);
                        println!("[scheduler] {msg}");
                        notify_telegram(&msg).await;
                    }
                }
            } else if let Some(tk) = s.spec.get("tool_kind").and_then(|v| v.as_str()) {
                let params = s.spec.get("params").cloned().unwrap_or(serde_json::json!({}));
                let job = make_tool_job(tk, params);
                let title = job.title.clone();
                st.tools.lock().await.push(job);
                notify_telegram(&format!("⏰ Lịch tự động '{}' đã tạo job mới: {}", s.name, title)).await;
            }
        }
        st.persist().await;
    }
}



// ---------- POOL tai khoan (FB pool + AI pool) — them 29/11/2026 ----------
fn ai_pool_file() -> PathBuf { data_dir().join("ai-pool.json") }

const AI_POOL_DEFAULT: &str = r#"{"config":{"quota_cooldown_sec":18000,"temp_cooldown_sec":60},"accounts":[{"id":"zunef-1","provider":"zunef","base_url":"https://claude.zunef.com/v1","key_env":"ZUNEF_API_KEY","models":["claude-sonnet-4-6"],"default_model":"claude-sonnet-4-6","priority":1,"status":"active","used_requests":0,"cooldown_until":0,"proxy":null},{"id":"openrouter-1","provider":"openrouter","base_url":"https://openrouter.ai/api/v1","key_env":"OPENROUTER_API_KEY","models":["openai/gpt-4o-mini","google/gemini-2.0-flash-001"],"default_model":"openai/gpt-4o-mini","priority":2,"status":"active","used_requests":0,"cooldown_until":0,"proxy":null},{"id":"meta-model-1","provider":"meta-model-api","base_url":"https://api.meta.ai/v1","key_env":"MODEL_API_KEY","models":[],"default_model":"","priority":3,"status":"disabled","used_requests":0,"cooldown_until":0,"proxy":null}]}"#;

fn load_ai_pool() -> serde_json::Value {
    if let Ok(t) = std::fs::read_to_string(ai_pool_file()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) { return v; }
    }
    serde_json::from_str(AI_POOL_DEFAULT).unwrap_or(serde_json::json!({"accounts":[]}))
}

fn ai_pool_public(pool: &serde_json::Value) -> serde_json::Value {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let accs: Vec<serde_json::Value> = pool.get("accounts").and_then(|a| a.as_array()).cloned().unwrap_or_default().iter().map(|a| {
        let cd = a.get("cooldown_until").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let st = if a.get("status").and_then(|v| v.as_str()) == Some("disabled") { "disabled" } else if cd > now { "cooldown" } else { "active" };
        serde_json::json!({
            "id": a.get("id"), "provider": a.get("provider"), "base_url": a.get("base_url"),
            "key_env": a.get("key_env"), "models": a.get("models"), "default_model": a.get("default_model"),
            "priority": a.get("priority"), "status": st, "cooldown_until": cd,
            "used_requests": a.get("used_requests").and_then(|v| v.as_u64()).unwrap_or(0),
            "last_error": a.get("last_error"),
        })
    }).collect();
    serde_json::json!({"accounts": accs, "config": pool.get("config").cloned().unwrap_or(serde_json::json!({}))})
}

async fn local_http(port: u16, method: &str, path: &str, body: Option<String>) -> Result<(u16, String), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let addr = format!("127.0.0.1:{port}");
    let mut stream = tokio::time::timeout(std::time::Duration::from_secs(5), tokio::net::TcpStream::connect(&addr))
        .await
        .map_err(|_| "timeout".to_string())?
        .map_err(|e| e.to_string())?;
    let payload = body.unwrap_or_default();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nhost: {addr}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
    let mut raw = String::new();
    tokio::time::timeout(std::time::Duration::from_secs(60), stream.read_to_string(&mut raw))
        .await
        .map_err(|_| "timeout".to_string())?
        .map_err(|e| e.to_string())?;
    let pos = raw.find("\r\n\r\n").ok_or("bad_response")?;
    let status = raw[..pos]
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(200);
    Ok((status, raw[pos + 4..].to_string()))
}

async fn router_http(method: &str, path: &str, body: Option<String>) -> Result<String, String> {
    let (_, b) = local_http(18720, method, path, body).await?;
    Ok(b)
}

async fn api_pool_ai() -> Json<serde_json::Value> {
    let pool = load_ai_pool();
    let alive = router_http("GET", "/healthz", None).await.map(|b| b.contains("\"ok\"")).unwrap_or(false);
    let mut pubv = ai_pool_public(&pool);
    pubv["router_alive"] = serde_json::json!(alive);
    pubv["router_url"] = serde_json::json!("http://127.0.0.1:18720/v1/chat/completions");
    Json(pubv)
}

async fn api_pool_ai_metrics() -> Json<serde_json::Value> {
    if let Ok((200, b)) = local_http(18720, "GET", "/pool/metrics", None).await {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&b) {
            return Json(v);
        }
    }
    let pool = load_ai_pool();
    let mut pubv = ai_pool_public(&pool);
    let total = pubv.get("accounts").and_then(|a| a.as_array()).map(|a| a.len()).unwrap_or(0);
    pubv["router_alive"] = serde_json::json!(false);
    pubv["router_url"] = serde_json::json!("http://127.0.0.1:18720/v1/chat/completions");
    pubv["summary"] = serde_json::json!({
        "total_accounts": total, "active_accounts": 0, "cooldown_accounts": 0,
        "disabled_accounts": 0, "configured_keys": 0, "req_today": 0, "fail_today": 0,
        "tokens_today": 0, "req_7d": 0, "fail_7d": 0, "tokens_7d": 0,
        "success_rate_7d": 100.0, "avg_latency_ms": 0
    });
    pubv["daily_series"] = serde_json::json!([]);
    pubv["recent_events"] = serde_json::json!([]);
    Json(pubv)
}

async fn api_pool_ai_reset(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match local_http(18720, "POST", "/pool/reset", Some(req.to_string())).await {
        Ok((_, b)) => Ok(Json(serde_json::from_str(&b).unwrap_or(serde_json::json!({"ok": true})))),
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router: {e}"))),
    }
}

async fn api_pool_ai_toggle(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match local_http(18720, "POST", "/pool/toggle", Some(req.to_string())).await {
        Ok((st, b)) if st < 400 => Ok(Json(serde_json::from_str(&b).unwrap_or(serde_json::json!({"ok": true})))),
        Ok((_, b)) => Err((StatusCode::BAD_REQUEST, b)),
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router: {e}"))),
    }
}

async fn api_pool_ai_add(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match local_http(18720, "POST", "/pool/add", Some(req.to_string())).await {
        Ok((st, b)) if st < 400 => Ok(Json(serde_json::from_str(&b).unwrap_or(serde_json::json!({"ok": true})))),
        Ok((st, b)) => {
            let msg = serde_json::from_str::<serde_json::Value>(&b)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()))
                .unwrap_or(b);
            Err((StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_REQUEST), msg))
        }
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router: {e}"))),
    }
}

async fn api_pool_ai_delete(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match local_http(18720, "POST", "/pool/delete", Some(req.to_string())).await {
        Ok((st, b)) if st < 400 => Ok(Json(serde_json::from_str(&b).unwrap_or(serde_json::json!({"ok": true})))),
        Ok((st, b)) => {
            let msg = serde_json::from_str::<serde_json::Value>(&b)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()))
                .unwrap_or(b);
            Err((StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_REQUEST), msg))
        }
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router: {e}"))),
    }
}

async fn api_pool_ai_save(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let accs = req.get("accounts").and_then(|a| a.as_array()).ok_or((StatusCode::BAD_REQUEST, "Thiếu mảng accounts".into()))?;
    for a in accs {
        for bad in ["api_key", "key", "password", "secret", "token"] {
            if a.get(bad).is_some() { return Err((StatusCode::BAD_REQUEST, format!("Không lưu key thật trong pool (trường '{bad}') — chỉ ghi tên biến môi trường key_env, key thật nằm ở ~/ai-pool/.env"))); }
        }
        let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let url = a.get("base_url").and_then(|v| v.as_str()).unwrap_or("");
        if id.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err((StatusCode::BAD_REQUEST, "Mỗi acc cần id + base_url http(s)".into()));
        }
        let ke = a.get("key_env").and_then(|v| v.as_str()).unwrap_or("");
        if !ke.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
            return Err((StatusCode::BAD_REQUEST, "key_env chỉ gồm A-Z 0-9 _ (tên biến môi trường)".into()));
        }
    }
    let mut out = req.clone();
    if out.get("config").is_none() { out["config"] = serde_json::json!({"quota_cooldown_sec": 18000, "temp_cooldown_sec": 60}); }
    let txt = serde_json::to_string_pretty(&out).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::write(ai_pool_file(), txt).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true, "accounts": accs.len()})))
}

async fn api_pool_ai_health() -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match router_http("POST", "/pool/healthcheck", Some("{}".into())).await {
        Ok(b) => Ok(Json(serde_json::from_str(&b).unwrap_or(serde_json::json!({"raw": b})))),
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router (127.0.0.1:18720): {e} — kiểm tra service ai-pool"))),
    }
}

async fn api_pool_fb(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let px_map = load_proxies();
    let busy_set: HashSet<String> = {
        let jobs = st.jobs.lock().await;
        let mut s = HashSet::new();
        for j in jobs.iter().filter(|j| j.status == "running") { for pid in j.effective_profiles() { s.insert(pid); } }
        s
    };
    let role = |id: &str| -> &str {
        match id {
            "main" => "#01 Acc chính — Đăng bài / Bài mồi & Tương tác (IP #1)",
            "acc02" => "#02 Đọc + Đăng/Comment phụ (IP #1)",
            "acc03" => "#03 Đăng bài & Đi Comment tự nhiên (IP #1)",
            _ => "Luân phiên theo phân cụm IP",
        }
    };
    let list: Vec<serde_json::Value> = profiles().iter().map(|p| {
        let (has_cookies, cookie_updated) = profile_cookie_info(&p.dir);
        let raw_px = px_map.get(&p.id).cloned().unwrap_or_default();
        serde_json::json!({
            "id": p.id, "name": p.name, "dir": p.dir, "role": role(&p.id),
            "has_cookies": has_cookies, "cookie_updated": cookie_updated,
            "busy": busy_set.contains(&p.id),
            "proxy_set": !raw_px.is_empty(), "proxy_masked": mask_proxy(&raw_px),
        })
    }).collect();
    Json(serde_json::json!({
        "accounts": list,
        "rules": [
            "ĐỌC (cào/quét/plan) thì xoay pool — GHI (share/join/đăng) thì GHIM đúng acc sở hữu (bài học 23/11)",
            "1 acc = 1 proxy sticky riêng, không dùng chung proxy cho nhiều acc",
            "Checkpoint/chết phiên = dừng acc đó ngay, không retry dồn — đăng nhập lại ở tab Tài khoản & Proxy",
            "Thêm acc mới: tạo ở tab Tài khoản & Proxy → nuôi hồ sơ → gắn proxy riêng → mới cho chạy việc thật"
        ]
    }))
}


// ---------- XUONG NOI DUNG: PHONG MARKETING AGENT (13 PHONG) + UGC AFFILIATE K3 ----------
#[derive(Deserialize)]
struct ContentGenReq {
    brand: String,
    kind: String,
    topic: String,
    count: Option<u32>,
    extra: Option<String>,
    #[serde(default)]
    agent_role: Option<String>,
    #[serde(default)]
    ugc_framework: Option<String>,
    #[serde(default)]
    audience: Option<String>,
    #[serde(default)]
    tone: Option<String>,
    #[serde(default)]
    use_playbook: Option<bool>,
}

fn content_playbook_file() -> PathBuf { data_dir().join("content-playbook.json") }

fn load_content_playbook() -> serde_json::Value {
    if let Ok(t) = std::fs::read_to_string(content_playbook_file()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            return v;
        }
    }
    serde_json::json!({
        "ugc_k3_notes": "Nguyên tắc UGC Affiliate K3: mở đầu bằng Hook 3 giây đánh đúng nỗi đau/tình huống thật -> trình bày trải nghiệm có kiểm chứng (ưu + nhược minh bạch) -> chứng minh kết quả/so sánh -> CTA mềm gắn giỏ hàng/Zalo/inbox. Không phóng đại công dụng, không nói sáo rỗng.",
        "brand_extra": ""
    })
}

async fn api_content_playbook_get() -> Json<serde_json::Value> {
    Json(load_content_playbook())
}

async fn api_content_playbook_save(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let txt = serde_json::to_string_pretty(&req).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::write(content_playbook_file(), txt).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true})))
}

fn brand_rules(brand: &str) -> &'static str {
    match brand {
        "powertips" => "Thương hiệu PowerTips (Fanpage vệ tinh chia sẻ kiến thức kỹ thuật điện, an toàn điện và bản tin ngành điện của Công ty TNHH Thiết Bị Năng Lượng Green Power Sài Gòn, website powertips.vn). GIỌNG VĂN CÔNG TY / BAN BIÊN TẬP KỸ THUẬT: chuẩn mực, khách quan, chuyên sâu, rõ ràng như tài liệu doanh nghiệp. TUYỆT ĐỐI KHÔNG dùng giọng cá nhân bán hàng (cấm xưng 'mình', 'em', 'shop', 'bên em', 'anh em ơi', cấm chèo kéo 'inbox ngay', 'giá siêu rẻ', 'chốt đơn'). Bố cục chuẩn PowerTips: Tiêu đề IN HOA sắc nét -> 2 câu dẫn nêu thực trạng kỹ thuật -> 3 gạch đầu dòng ngắn có biểu tượng kỹ thuật -> 1 dòng cảnh báo an toàn (⚠️) -> lời mời đọc bài chi tiết trên powertips.vn -> hashtag #PowerTIPS #GreenPowerSaiGon. Luật cứng vật liệu: đầu cos/lug phải gọi là 'đồng thiếc', TUYỆT ĐỐI không gọi 'đồng mạ thiếc'.",
        "heybay" => "Thương hiệu HeyBay (đại lý vé máy bay). Chỉ nói về vé máy bay/du lịch. KHÔNG nêu tên nhà cung cấp/gateway. Giọng thân thiện, minh bạch giá. Slogan: Bay không giới hạn, giá không bất ngờ.",
        "heysoft" => "Thương hiệu HeySoft (phần mềm Odoo ERP, thiết kế website và giải pháp chuyển đổi số cho doanh nghiệp B2B). Giọng chuyên gia doanh nghiệp, thực tế, rõ số liệu/quy trình, không hứa hẹn lố.",
        "greenpower" => "Thương hiệu Công ty TNHH Thiết Bị Năng Lượng Green Power Sài Gòn (thiết bị điện & phụ kiện lưới điện trung - hạ thế B2B 0.6kV - 500kV). GIỌNG VĂN DOANH NGHIỆP B2B CHUYÊN NGHIỆP: chuẩn mực kỹ thuật (TCVN, IEC 61238, TCCS 09:2021/EVN), đáng tin cậy, TUYỆT ĐỐI không dùng giọng cá nhân bán hàng dạo ('mình', 'em', 'shop', 'chốt đơn'). Luật cứng vật liệu: đầu cos/lug bắt buộc gọi là 'đồng thiếc', TUYỆT ĐỐI không gọi 'đồng mạ thiếc'.",
        _ => "Giọng văn doanh nghiệp chuyên nghiệp, tự nhiên, trung thực, không khoa trương.",
    }
}

fn agent_role_prompt(role: &str) -> &'static str {
    match role {
        "director" => "Vai trò [Phòng 01 - Giám đốc Chiến lược Marketing]: Xây dựng kế hoạch tổng thể gồm mục tiêu, 3 góc tiếp cận chủ lực, lịch triển khai 7 ngày, phân bổ nội dung cho Fanpage/Group/Video ngắn và KPI đo lường.",
        "research" => "Vai trò [Phòng 02 - Nghiên cứu Thị trường & Insight]: Phân tích chân dung khách hàng mục tiêu, 5 nỗi đau lớn nhất, 5 rào cản khiến họ chần chừ mua, và 5 góc nội dung chạm đúng insight.",
        "hook" => "Vai trò [Phòng 03 - Chuyên gia Hook 3 giây & Tiêu đề]: Viết các câu mở đầu dừng cuộn trong 3 giây đầu (đa dạng dạng câu hỏi, sự thật bất ngờ, nỗi đau cụ thể, con số, cảnh báo sai lầm) kèm lý do mỗi hook hiệu quả.",
        "fanpage" => "Vai trò [Phòng 04 - Biên tập Nuôi Fanpage]: Viết bài đăng Fanpage giàu giá trị (Value / Story / Edu / Promo nhẹ) tối ưu giữ chân người đọc, ngắt đoạn thoáng, có câu hỏi kích thích bình luận và CTA mềm phù hợp đăng qua Graph API.",
        "seeding" => "Vai trò [Phòng 05 - Chuyên viên Seeding Group công khai]: Viết bài chia sẻ/thảo luận và comment tương tác tự nhiên, minh bạch thương hiệu, không giả danh khách hàng, không spam link phản cảm.",
        "ugc_script" => "Vai trò [Phòng 06 - Biên kịch UGC Affiliate K3]: Viết kịch bản video UGC bán hàng/affiliate 30-60s mang cảm giác người dùng thật chia sẻ trải nghiệm (Hook 3s -> Nỗi đau/tình huống -> Trải nghiệm thật + bằng chứng -> Ưu/nhược rõ ràng -> CTA chuyển đổi + caption & hashtag).",
        "video_short" => "Vai trò [Phòng 07 - Đạo diễn Video Ngắn Reels/TikTok/Shorts]: Chia rõ từng cảnh theo giây (0-3s, 3-15s, 15-40s, 40-55s), ghi cụ thể: hình ảnh/B-roll, lời thoại dễ đọc, chữ hiện trên màn hình và CTA cuối.",
        "seo_blog" => "Vai trò [Phòng 08 - Chuyên gia SEO & Nội dung Blog]: Xây dựng dàn ý H1/H2/H3 chuẩn intent tìm kiếm, meta title/description, danh sách câu hỏi FAQ và đoạn mở bài giữ chân người đọc.",
        "ads_copy" => "Vai trò [Phòng 09 - Copywriter Quảng cáo Chuyển đổi]: Viết biến thể bài chạy Ads theo khung PAS / AIDA / BAB, rõ USP, loại bỏ từ vi phạm chính sách quảng cáo Facebook, kèm gợi ý headline & nút CTA.",
        "visual_prompt" => "Vai trò [Phòng 10 - Giám đốc Mỹ thuật / Visual Prompt]: Thiết kế bộ mô tả hình ảnh sạch, ánh sáng và bố cục chuẩn thương hiệu (Prompt tiếng Anh chi tiết + mô tả tiếng Việt + tỉ lệ khung hình), không chữ lỗi và không logo giả.",
        "community" => "Vai trò [Phòng 11 - Chăm sóc Cộng đồng & Kịch bản Trả lời]: Soạn bộ mẫu phản hồi comment tích cực, comment hỏi giá, comment chê/nghi ngờ và tin nhắn mở đầu inbox tự nhiên, tăng tỉ lệ chuyển đổi.",
        "email_zalo" => "Vai trò [Phòng 12 - Chăm sóc Zalo / Tin nhắn Chốt Sale]: Viết chuỗi tin nhắn follow-up ngắn gọn (lần 1 chào hỏi/gửi giá trị, lần 2 gửi case thực tế, lần 3 nhắc ưu đãi nhẹ) không gây phiền khách.",
        "qa_compliance" => "Vai trò [Phòng 13 - Kiểm duyệt & Tối ưu Chuyển đổi]: Rà soát rủi ro chính sách Facebook/quảng cáo, kiểm tra lỗi hứa hẹn quá đà, chỉ ra điểm yếu của nội dung và viết lại bản hoàn chỉnh sắc nét hơn.",
        _ => "Vai trò Copywriter đa năng tiếng Việt cho hoạt động marketing minh bạch.",
    }
}

fn ugc_framework_prompt(fw: &str) -> &'static str {
    match fw {
        "k3_problem_agitate" => "Áp dụng khung UGC Affiliate K3 [Nỗi đau -> Xoáy vấn đề -> Giải pháp -> CTA mềm]: bắt đầu bằng tình huống ai cũng từng gặp, chỉ rõ cái giá phải trả nếu làm sai, đưa giải pháp tự nhiên kèm lý do chọn, kết bằng CTA nhẹ.",
        "k3_unbox_review" => "Áp dụng khung UGC Affiliate K3 [Trải nghiệm thật 7 ngày / Mở hộp]: nêu kỳ vọng ban đầu, 2-3 điểm ưng nhất + 1 điểm chưa hoàn hảo để tăng độ tin cậy, chốt ai phù hợp/không phù hợp rồi mới gợi ý đặt.",
        "k3_story_pov" => "Áp dụng khung UGC Affiliate K3 [Kể chuyện POV]: mở đầu bằng trải nghiệm cá nhân hoặc câu chuyện khách hàng thực tế ('Từng mất thời gian/tiền oan vì...'), rút ra bài học rồi lồng ghép sản phẩm/dịch vụ như lời giải tự nhiên.",
        "k3_compare_myth" => "Áp dụng khung UGC Affiliate K3 [Đúng hay Sai / Đập tan hiểu lầm]: lật lại 2-3 hiểu lầm phổ biến của khách hàng bằng lý lẽ và ví dụ cụ thể, dẫn dắt sang tiêu chuẩn đúng và gợi ý giải pháp.",
        "k3_listicle_top" => "Áp dụng khung UGC Affiliate K3 [Top 3 tiêu chí / Checklist trước khi chọn]: cho người xem bộ tiêu chí đánh giá hữu ích (lưu lại dùng ngay), lồng ghép ưu điểm của sản phẩm đúng tiêu chí cuối.",
        _ => "",
    }
}

fn kind_prompt(kind: &str, topic: &str, count: u32, extra: &str) -> String {
    match kind {
        "comment" => format!("Viết {count} comment ngắn (mỗi comment 1-2 câu) để tương tác tự nhiên dưới bài viết về chủ đề: {topic}. Comment phản ứng với nội dung, KHÔNG giả làm khách hàng, KHÔNG chào bán, KHÔNG chèn số điện thoại/link. Mỗi comment cách nhau bằng 1 dòng '---'. {extra}"),
        "image" => format!("Tạo {count} bộ mô tả hình ảnh để đưa cho tool tạo hình về chủ đề: {topic}. Mỗi bộ gồm: (1) Prompt tiếng Anh chi tiết (phong cách, ánh sáng, bố cục), (2) Dòng mô tả tiếng Việt ngắn, (3) Tỉ lệ khung hình gợi ý. Mỗi bộ cách nhau bằng 1 dòng '---'. Hình phải sạch, không chữ trong hình, không logo giả. {extra}"),
        "video" => format!("Viết {count} kịch bản video ngắn (30-60 giây) về chủ đề: {topic}, để đưa vào AI Video Studio dựng video. Cấu trúc: Hook 3 giây đầu; danh sách cảnh đánh số (thời lượng, hình ảnh/B-roll, lời thoại/voiceover, chữ trên màn hình); CTA mềm; kèm caption đăng bài + 3-5 hashtag. Mỗi kịch bản cách nhau bằng 1 dòng '---'. {extra}"),
        "fanpage_post" => format!("Viết {count} bài đăng Fanpage hoàn chỉnh về chủ đề: {topic}, sẵn sàng đăng qua Facebook Graph API. Mỗi bài gồm: dòng mở đầu thu hút (hook), thân bài chia ý thoáng dễ đọc, câu hỏi kích thích bình luận và CTA mềm + 3-5 hashtag. Mỗi bài cách nhau bằng 1 dòng '---'. {extra}"),
        "ugc_affiliate" => format!("Viết {count} kịch bản/nội dung UGC Affiliate về chủ đề: {topic}. Mỗi phiên bản gồm: (1) Hook 3 giây đầu, (2) Nội dung chính theo mạch trải nghiệm thật, (3) Điểm lưu ý/bằng chứng tạo niềm tin, (4) CTA chuyển đổi mềm + caption đăng kèm. Mỗi phiên bản cách nhau bằng 1 dòng '---'. {extra}"),
        "plan" => format!("Lập kế hoạch nội dung chi tiết cho chủ đề: {topic} (gồm {count} tuyến bài/ý tưởng cụ thể, mỗi ý tưởng nêu rõ mục tiêu, hook mở đầu, định dạng và kênh đăng). {extra}"),
        _ => format!("Viết {count} bài đăng Facebook hoàn chỉnh về chủ đề: {topic}, để seeding CÔNG KHAI dưới danh nghĩa thương hiệu (không giả danh khách hàng). Mỗi bài: mở đầu thu hút, thân bài có giá trị thật, kết thúc CTA mềm. Mỗi bài cách nhau bằng 1 dòng '---'. {extra}"),
    }
}

async fn api_content_gen(Json(req): Json<ContentGenReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let topic = req.topic.trim().to_string();
    if topic.is_empty() { return Err((StatusCode::BAD_REQUEST, "Chưa nhập chủ đề".into())); }
    let count = req.count.unwrap_or(3).clamp(1, 10);
    let role = req.agent_role.as_deref().unwrap_or("");
    let ugc_fw = req.ugc_framework.as_deref().unwrap_or("");
    let audience = req.audience.as_deref().unwrap_or("").trim();
    let tone = req.tone.as_deref().unwrap_or("").trim();

    let mut sys_parts: Vec<String> = vec![
        "Bạn là hệ thống Phòng Marketing Agent tiếng Việt chuyên nghiệp. Luật cứng: minh bạch thương hiệu, người duyệt mới đăng; không giả danh khách hàng, không bịa số liệu/trải nghiệm, không spam.".into(),
        brand_rules(&req.brand).into(),
    ];
    if !role.is_empty() {
        sys_parts.push(agent_role_prompt(role).into());
    }
    let fw_txt = ugc_framework_prompt(ugc_fw);
    if !fw_txt.is_empty() {
        sys_parts.push(fw_txt.into());
    }
    if req.use_playbook.unwrap_or(true) {
        let pb = load_content_playbook();
        if let Some(n) = pb.get("ugc_k3_notes").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            sys_parts.push(format!("Ghi chú Playbook UGC K3: {}", n.trim()));
        }
        if let Some(b) = pb.get("brand_extra").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            sys_parts.push(format!("Ghi chú thêm của thương hiệu: {}", b.trim()));
        }
    }
    sys_parts.push("Viết tiếng Việt tự nhiên, sắc gọn, KHÔNG dùng ký tự em-dash (—).".into());
    let system = sys_parts.join("\n");

    let mut extra_buf = req.extra.as_deref().unwrap_or("").trim().to_string();
    if !audience.is_empty() {
        extra_buf.push_str(&format!(" Đối tượng mục tiêu: {audience}."));
    }
    if !tone.is_empty() {
        extra_buf.push_str(&format!(" Giọng văn mong muốn: {tone}."));
    }
    let user = kind_prompt(&req.kind, &topic, count, extra_buf.trim());

    let body = serde_json::json!({"model": "auto", "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}).to_string();
    let raw = router_http("POST", "/v1/chat/completions", Some(body)).await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("Không gọi được ai-pool router: {e}")))?;
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
    if let Some(c) = v.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("message")).and_then(|m| m.get("content")).and_then(|c| c.as_str()) {
        return Ok(Json(serde_json::json!({
            "ok": true,
            "content": c,
            "model": v.get("model"),
            "agent_role": role,
            "ugc_framework": ugc_fw,
        })));
    }
    let err = v.get("error").map(|e| e.to_string()).unwrap_or_else(|| raw.chars().take(200).collect());
    Err((StatusCode::BAD_GATEWAY, format!("Pool AI chưa có acc sống để viết (mọi acc lỗi/cooldown). Kiểm tra tab Pool: điền key vào ~/ai-pool/.env hoặc bấm Gỡ cooldown rồi thử lại. Chi tiết router: {err}")))
}

fn content_drafts_file() -> PathBuf { data_dir().join("content-drafts.jsonl") }

#[derive(Deserialize)]
struct ContentSaveReq {
    brand: String,
    kind: String,
    topic: String,
    content: String,
    #[serde(default)]
    agent_role: String,
    #[serde(default)]
    ugc_framework: String,
}

async fn api_content_save(Json(req): Json<ContentSaveReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.content.trim().is_empty() { return Err((StatusCode::BAD_REQUEST, "Nội dung trống".into())); }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let line = serde_json::json!({
        "ts": ts,
        "brand": req.brand,
        "kind": req.kind,
        "topic": req.topic,
        "agent_role": req.agent_role,
        "ugc_framework": req.ugc_framework,
        "content": req.content,
    }).to_string();
    let mut f = tokio::fs::OpenOptions::new().create(true).append(true).open(content_drafts_file()).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    use tokio::io::AsyncWriteExt;
    f.write_all((line + "\n").as_bytes()).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_content_drafts() -> Json<serde_json::Value> {
    let txt = tokio::fs::read_to_string(content_drafts_file()).await.unwrap_or_default();
    let mut items: Vec<serde_json::Value> = txt.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    items.reverse(); items.truncate(30);
    Json(serde_json::json!({"drafts": items}))
}

// ---------- NUOI FANPAGE GRAPH API (SONG SONG THEO TUNG ACC — port 18725) ----------
fn fanpage_port() -> u16 {
    env_or("FANPAGE_PORT", "18725").parse().unwrap_or(18725)
}

async fn fanpage_proxy(method: &str, path: &str, body: Option<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match local_http(fanpage_port(), method, path, body).await {
        Ok((st, raw)) => {
            let v = serde_json::from_str::<serde_json::Value>(&raw)
                .unwrap_or_else(|_| serde_json::json!({"ok": st < 400, "raw": raw}));
            if st < 400 {
                Ok(Json(v))
            } else {
                let msg = v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()).unwrap_or(raw);
                Err((StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_REQUEST), msg))
            }
        }
        Err(e) => Err((StatusCode::BAD_GATEWAY, format!("Dịch vụ Nuôi Fanpage Bridge (127.0.0.1:{}) chưa chạy: {e}", fanpage_port()))),
    }
}

async fn api_fanpage_state() -> Json<serde_json::Value> {
    match local_http(fanpage_port(), "GET", "/state", None).await {
        Ok((200, raw)) => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                return Json(v);
            }
        }
        _ => {}
    }
    Json(serde_json::json!({
        "ok": true,
        "service_alive": false,
        "accounts": [],
        "pages": [],
        "channels": [],
        "posts": [],
        "counts": {},
        "scheduler": {"running": false, "max_workers": 0, "active_accounts": []},
        "logs": []
    }))
}

async fn api_fanpage_upsert_page(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", "/pages", Some(req.to_string())).await
}

async fn api_fanpage_delete_page(Path(id): Path<u64>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("DELETE", &format!("/pages/{id}"), None).await
}

async fn api_fanpage_test_page(Path(id): Path<u64>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", &format!("/pages/{id}/test"), Some("{}".into())).await
}

async fn api_fanpage_channel_mode(Path(id): Path<u64>, Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", &format!("/channels/{id}/mode"), Some(req.to_string())).await
}

async fn api_fanpage_checklist_get(Path(id): Path<u64>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("GET", &format!("/channels/{id}/checklist"), None).await
}

async fn api_fanpage_checklist_post(Path(id): Path<u64>, Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", &format!("/channels/{id}/checklist"), Some(req.to_string())).await
}

async fn api_fanpage_create_posts(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", "/posts", Some(req.to_string())).await
}

async fn api_fanpage_publish_post(Path(id): Path<u64>, Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", &format!("/posts/{id}/publish"), Some(req.to_string())).await
}

async fn api_fanpage_delete_post(Path(id): Path<u64>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("DELETE", &format!("/posts/{id}"), None).await
}

async fn api_fanpage_publish_parallel(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", "/publish-parallel", Some(req.to_string())).await
}

async fn api_fanpage_scheduler(Path(action): Path<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if !matches!(action.as_str(), "start" | "stop" | "tick") {
        return Err((StatusCode::BAD_REQUEST, "action phải là start | stop | tick".into()));
    }
    fanpage_proxy("POST", &format!("/scheduler/{action}"), Some("{}".into())).await
}

async fn api_fanpage_upload(Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    fanpage_proxy("POST", "/upload", Some(req.to_string())).await
}

async fn fanpage_personal_js() -> impl IntoResponse {
    (
        [("content-type", "text/javascript; charset=utf-8")],
        include_str!("../static/fanpage-personal.js"),
    )
}

async fn ops_canvas_js() -> impl IntoResponse {
    (
        [("content-type", "text/javascript; charset=utf-8")],
        include_str!("../static/ops-canvas.js"),
    )
}

async fn api_fanpage_personal_get(Path(resource): Path<String>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if !matches!(resource.as_str(), "profile-drafts" | "invite-tasks" | "draft-agent") {
        return Err((StatusCode::NOT_FOUND, "Không tìm thấy mục này".into()));
    }
    fanpage_proxy("GET", &format!("/personal/{resource}"), None).await
}

async fn api_fanpage_personal_post(Path(resource): Path<String>, Json(req): Json<serde_json::Value>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if !matches!(resource.as_str(), "profile-drafts" | "invite-tasks" | "caption" | "draft-agent") {
        return Err((StatusCode::NOT_FOUND, "Không tìm thấy mục này".into()));
    }
    fanpage_proxy("POST", &format!("/personal/{resource}"), Some(req.to_string())).await
}

// ---------- nuôi tương tác acc (warm-engage: Like + Comment) ----------
fn warm_bin() -> String {
    std::env::var("WARM_BIN").unwrap_or_else(|_| "/home/ethan/marketing-suite/warm-engage".into())
}

fn warm_dir() -> PathBuf {
    data_dir().join("warm")
}

static WARM_PID: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);

fn warm_running() -> bool {
    match *WARM_PID.lock().unwrap() {
        Some(p) => std::path::Path::new(&format!("/proc/{p}")).exists(),
        None => false,
    }
}

const WARM_DEFAULT_COMMENTS: &str = r#"# Kho comment mẫu cho warm-engage — mỗi dòng 1 mẫu, hỗ trợ spintax {a|b|c}.
# Nguyên tắc: phản ứng tự nhiên với nội dung bài. Không giả khách hàng, không chào bán dịch vụ, không SĐT/link.
{Bài viết hay quá|Chia sẻ hữu ích quá|Nội dung chất lượng quá} {ạ|cả nhà ạ|nha}
{Cảm ơn bạn đã chia sẻ|Cảm ơn tác giả đã chia sẻ} {nha|nhé ạ}
{Đúng cái mình đang cần tìm hiểu|Đang thắc mắc đúng phần này} luôn, {cảm ơn bạn|cảm ơn cả nhà} đã chia sẻ
{Lưu lại để đọc kỹ|Đánh dấu bài này để xem lại} {thôi|nè cả nhà}
{Thông tin rất thực tế|Góc nhìn này hay nè|Phần này viết dễ hiểu quá} {ạ|nha}
{Cho mình hỏi thêm một chút|Mình thắc mắc thêm xíu} về phần này được không {ạ|nhỉ}?
{Có ai đã thử cách này chưa|Nhà mình có ai áp dụng rồi không} {ạ|nhỉ}, cho {mình|em} xin thêm kinh nghiệm với
{Đọc xong vỡ ra nhiều thứ|Nghe hợp lý ghê|Thấy tâm đắc phần này} {ạ|luôn}
{Hóng phần tiếp theo của bạn|Chờ bài chia sẻ tiếp theo} {nha|nhé}
{Cả nhà cho mình hỏi|Cho em hỏi cả nhà} thêm về vấn đề này với {ạ|nha}
{Rất đáng đọc|Bài này nên ghim lên đầu nhóm} {luôn ạ|đó cả nhà}
{Cảm ơn admin đã duyệt bài|Cảm ơn nhóm mình} toàn bài hay {thôi|không}
{Mình cũng đang gặp trường hợp giống vậy|Hoàn cảnh của mình cũng tương tự} luôn {nè|ạ}
{Chia sẻ rất chi tiết|Viết kỹ quá} {ạ|, cảm ơn bạn nhiều}
{Ủng hộ tinh thần chia sẻ của bạn|Thích những bài chia sẻ thật như này} {ạ|nha}
"#;

#[derive(Deserialize)]
struct WarmPlanReq {
    profile: String,
    groups_text: String,
    per_group: Option<usize>,
    max_actions: Option<usize>,
    comment_ratio: Option<u64>,
    self_name: Option<String>,
}

#[derive(Deserialize)]
struct WarmRunReq {
    code: String,
    dry_run: Option<bool>,
    gap_min: Option<u64>,
    gap_max: Option<u64>,
    love_ratio: Option<u64>,
    warm_min: Option<u64>,
    warm_max: Option<u64>,
}

#[derive(Deserialize)]
struct WarmCommentsReq {
    text: String,
}

fn spawn_warm(args: Vec<String>) -> Result<(), (StatusCode, String)> {
    let wd = warm_dir();
    let mut cmd = browser_command(&warm_bin());
    for a in &args {
        cmd.arg(a);
    }
    let log_file = std::fs::File::create(wd.join("warm.log")).ok();
    if let Some(f) = log_file {
        if let Ok(f2) = f.try_clone() {
            cmd.stdout(std::process::Stdio::from(f)).stderr(std::process::Stdio::from(f2));
        } else {
            cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        }
    } else {
        cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    }
    let child = cmd
        .spawn()
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Không chạy được warm-engage: {e}")))?;
    *WARM_PID.lock().unwrap() = child.id();
    Ok(())
}

async fn api_warm_state() -> Json<serde_json::Value> {
    let wd = warm_dir();
    let plan = tokio::fs::read_to_string(wd.join("plan.json"))
        .await
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let status = tokio::fs::read_to_string(wd.join("status.json"))
        .await
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let comments = tokio::fs::read_to_string(wd.join("comments.txt")).await.unwrap_or_default();
    let log = tokio::fs::read_to_string(wd.join("warm.log")).await.unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(30)..].join("\n");
    Json(serde_json::json!({
        "running": warm_running(),
        "plan": plan,
        "status": status,
        "comments": comments,
        "log_tail": tail
    }))
}

async fn api_warm_plan(
    State(st): State<Arc<AppState>>,
    Json(req): Json<WarmPlanReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if warm_running() {
        return Err((StatusCode::BAD_REQUEST, "Đang có lượt nuôi acc chạy — chờ xong hoặc bấm Dừng trước".into()));
    }
    let prof = profiles()
        .into_iter()
        .find(|p| p.id == req.profile)
        .ok_or((StatusCode::BAD_REQUEST, "Không thấy profile acc".to_string()))?;
    if st.logins.lock().await.contains_key(&prof.id) {
        return Err((StatusCode::BAD_REQUEST, "Đang mở phiên đăng nhập của acc này — đóng phiên đăng nhập trước".into()));
    }
    if let Some(busy_msg) = profile_session_busy_message(&prof.dir) {
        return Err((StatusCode::CONFLICT, busy_msg));
    }
    if req.groups_text.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Chưa nhập danh sách nhóm".into()));
    }
    let wd = warm_dir();
    tokio::fs::create_dir_all(&wd).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::write(wd.join("groups.txt"), &req.groups_text).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if !wd.join("comments.txt").exists() {
        tokio::fs::write(wd.join("comments.txt"), WARM_DEFAULT_COMMENTS).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }
    let _ = tokio::fs::remove_file(wd.join("plan.json")).await;
    tokio::fs::write(wd.join("last_profile.txt"), &prof.id).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if let Err(msg) = clean_stale_chrome_locks(&prof.dir) {
        return Err((StatusCode::BAD_REQUEST, msg));
    }
    let mut args: Vec<String> = vec![
        "--plan".into(),
        "--profile".into(),
        prof.dir.clone(),
        "--groups".into(),
        wd.join("groups.txt").to_string_lossy().to_string(),
        "--comments".into(),
        wd.join("comments.txt").to_string_lossy().to_string(),
        "--work".into(),
        wd.to_string_lossy().to_string(),
        "--per-group".into(),
        req.per_group.unwrap_or(5).clamp(1, 20).to_string(),
        "--max-actions".into(),
        req.max_actions.unwrap_or(20).clamp(1, 60).to_string(),
        "--comment-ratio".into(),
        req.comment_ratio.unwrap_or(60).min(100).to_string(),
    ];
    if let Some(sn) = req.self_name.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        args.push("--self-name".into());
        args.push(sn);
    }
    let px = proxy_for(&prof.id);
    if let Err(msg) = check_shared_ip_guard(&st, &prof.id, &px).await {
        return Err((StatusCode::BAD_REQUEST, msg));
    }
    if !px.is_empty() {
        args.push("--proxy".into());
        args.push(px.clone());
    }
    spawn_warm(args)?;
    record_ip_activity(&px, &prof.id, "warm-plan");
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_warm_run(
    State(st): State<Arc<AppState>>,
    Json(req): Json<WarmRunReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if warm_running() {
        return Err((StatusCode::BAD_REQUEST, "Đang có lượt nuôi acc chạy — chờ xong hoặc bấm Dừng trước".into()));
    }
    let wd = warm_dir();
    let plan_txt = tokio::fs::read_to_string(wd.join("plan.json"))
        .await
        .map_err(|_| (StatusCode::BAD_REQUEST, "Chưa có kế hoạch — hãy Lập kế hoạch trước".to_string()))?;
    let plan: serde_json::Value = serde_json::from_str(&plan_txt)
        .map_err(|_| (StatusCode::BAD_REQUEST, "plan.json hỏng — lập lại kế hoạch".to_string()))?;
    let real_code = plan["code"].as_str().unwrap_or("").to_string();
    if real_code.is_empty() || req.code.trim() != real_code {
        return Err((StatusCode::BAD_REQUEST, "Sai mã duyệt — đối chiếu mã in trong kế hoạch".into()));
    }
    let prof_id = tokio::fs::read_to_string(wd.join("last_profile.txt")).await.unwrap_or_default().trim().to_string();
    if !prof_id.is_empty() && st.logins.lock().await.contains_key(&prof_id) {
        return Err((StatusCode::BAD_REQUEST, "Đang mở phiên đăng nhập của acc này — đóng phiên đăng nhập trước".into()));
    }
    let plan_prof_dir = plan["profile"].as_str().unwrap_or("");
    let busy_check_target = if !plan_prof_dir.is_empty() { plan_prof_dir } else { prof_id.as_str() };
    if !busy_check_target.is_empty() {
        if let Some(busy_msg) = profile_session_busy_message(busy_check_target) {
            return Err((StatusCode::CONFLICT, busy_msg));
        }
    }
    let mut args: Vec<String> = vec![
        "--run".into(),
        wd.join("plan.json").to_string_lossy().to_string(),
        "--work".into(),
        wd.to_string_lossy().to_string(),
        "--confirm".into(),
        real_code,
        "--gap-min".into(),
        req.gap_min.unwrap_or(120).max(30).to_string(),
        "--gap-max".into(),
        req.gap_max.unwrap_or(300).max(60).to_string(),
    ];
    args.push("--love-ratio".into());
    args.push(req.love_ratio.unwrap_or(0).min(100).to_string());
    args.push("--warm-min".into());
    args.push(req.warm_min.unwrap_or(0).to_string());
    args.push("--warm-max".into());
    args.push(req.warm_max.unwrap_or(0).to_string());
    if req.dry_run.unwrap_or(false) {
        args.push("--dry-run".into());
    }
    let mut used_px = String::new();
    if !prof_id.is_empty() {
        let px = proxy_for(&prof_id);
        if let Err(msg) = check_shared_ip_guard(&st, &prof_id, &px).await {
            return Err((StatusCode::BAD_REQUEST, msg));
        }
        if !px.is_empty() {
            args.push("--proxy".into());
            args.push(px.clone());
        }
        used_px = px;
    }
    spawn_warm(args)?;
    if !prof_id.is_empty() {
        record_ip_activity(&used_px, &prof_id, "warm-run");
    }
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_warm_stop() -> Json<serde_json::Value> {
    let _ = std::process::Command::new("pkill").arg("-f").arg("warm-engage").status();
    *WARM_PID.lock().unwrap() = None;
    Json(serde_json::json!({"ok": true}))
}

async fn api_warm_comments(Json(req): Json<WarmCommentsReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let n = req.text.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#')).count();
    if n == 0 {
        return Err((StatusCode::BAD_REQUEST, "Kho comment trống".into()));
    }
    if n > 300 || req.text.len() > 60000 {
        return Err((StatusCode::BAD_REQUEST, "Kho comment quá lớn (tối đa 300 mẫu)".into()));
    }
    let wd = warm_dir();
    tokio::fs::create_dir_all(&wd).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::write(wd.join("comments.txt"), &req.text).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true, "count": n})))
}

async fn api_warm_shot(Path(idx): Path<usize>) -> Response {
    let p = warm_dir().join("shots").join(format!("run-{idx}.png"));
    match tokio::fs::read(&p).await {
        Ok(bytes) => ([(axum::http::header::CONTENT_TYPE, "image/png")], bytes).into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "Chưa có ảnh minh chứng").into_response(),
    }
}

/// Lịch tự động nuôi tương tác acc (Like + Comment) chạy 2 pha (--plan -> --run --confirm) an toàn:
/// - Chỉ chạy khung 08:00-21:30 ICT
/// - Bỏ qua nếu đang có lượt warm khác, hoặc acc đang bận seeding / login / bị checkpoint
/// - Tự dùng proxy riêng của acc và kho comments.txt (không chào bán, không link)
async fn launch_scheduled_warm(
    st: Arc<AppState>,
    profile_id: String,
    groups_text: String,
    max_actions: usize,
    per_group: usize,
    comment_ratio: u64,
    gap_min: u64,
    gap_max: u64,
    sched_name: String,
) -> Result<String, String> {
    if !in_seeding_window(now_s()) {
        return Err("Ngoài khung giờ an toàn 08:00–21:30 ICT".into());
    }
    if warm_running() {
        return Err("Đang có một lượt nuôi acc khác chạy".into());
    }
    let prof = profiles()
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| format!("Không thấy profile '{profile_id}'"))?;
    if st.logins.lock().await.contains_key(&prof.id) {
        return Err(format!("Acc '{}' đang mở phiên đăng nhập", prof.id));
    }
    if let Some(reason) = account_block_reason(&prof.id) {
        return Err(format!(
            "🛑 Cầu chì an toàn: Acc '{}' đã bị ngừng toàn bộ phiên do phát hiện chặn/hạn chế ({reason})",
            prof.id
        ));
    }
    {
        let camps = st.campaigns.lock().await;
        if camps.iter().any(|c| {
            c.profile == prof.id
                && (c.status == "dung_checkpoint"
                    || c.run_state == "dung_checkpoint"
                    || c.run_state == "dung_het_dang_nhap")
        }) {
            return Err(format!("Acc '{}' đang bị checkpoint/hết phiên — tự bỏ qua", prof.id));
        }
        if camps.iter().any(|c| c.profile == prof.id && c.status == "dang_dang") {
            return Err(format!("Acc '{}' đang chạy seeding — tránh đụng profile", prof.id));
        }
    }
    if let Some(busy_msg) = profile_session_busy_message(&prof.dir) {
        return Err(busy_msg);
    }
    if let Err(msg) = clean_stale_chrome_locks(&prof.dir) {
        return Err(msg);
    }

    let wd = warm_dir();
    tokio::fs::create_dir_all(&wd).await.map_err(|e| e.to_string())?;
    if !groups_text.trim().is_empty() {
        tokio::fs::write(wd.join("groups.txt"), &groups_text).await.map_err(|e| e.to_string())?;
    } else if !wd.join("groups.txt").exists() {
        return Err("Chưa có danh sách nhóm nuôi (warm/groups.txt)".into());
    }
    if !wd.join("comments.txt").exists() {
        tokio::fs::write(wd.join("comments.txt"), WARM_DEFAULT_COMMENTS).await.map_err(|e| e.to_string())?;
    }
    let _ = tokio::fs::remove_file(wd.join("plan.json")).await;
    tokio::fs::write(wd.join("last_profile.txt"), &prof.id).await.map_err(|e| e.to_string())?;

    let px = proxy_for(&prof.id);
    if let Err(msg) = check_shared_ip_guard(&st, &prof.id, &px).await {
        return Err(msg);
    }
    record_ip_activity(&px, &prof.id, "warm-start");
    let max_a = max_actions.clamp(1, 30);
    let per_g = per_group.clamp(1, 10);
    let c_ratio = comment_ratio.min(100);
    let gmin = gap_min.max(60);
    let gmax = gap_max.max(gmin + 30);
    let prof_dir = prof.dir.clone();
    let prof_name = prof.name.clone();
    let prof_id_c = prof.id.clone();
    let sched_name_c = sched_name.clone();

    tokio::spawn(async move {
        let mut plan_cmd = browser_command(&warm_bin());
        plan_cmd
            .arg("--plan")
            .arg("--profile").arg(&prof_dir)
            .arg("--groups").arg(wd.join("groups.txt"))
            .arg("--comments").arg(wd.join("comments.txt"))
            .arg("--work").arg(&wd)
            .arg("--per-group").arg(per_g.to_string())
            .arg("--max-actions").arg(max_a.to_string())
            .arg("--comment-ratio").arg(c_ratio.to_string());
        if !px.is_empty() {
            plan_cmd.arg("--proxy").arg(&px);
        }
        if let Ok(f) = std::fs::File::create(wd.join("warm.log")) {
            if let Ok(f2) = f.try_clone() {
                plan_cmd.stdout(std::process::Stdio::from(f)).stderr(std::process::Stdio::from(f2));
            }
        }
        let mut child = match plan_cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                println!("[warm-auto] Không chạy được pha plan cho {prof_id_c}: {e}");
                return;
            }
        };
        *WARM_PID.lock().unwrap() = child.id();
        let _ = child.wait().await;
        *WARM_PID.lock().unwrap() = None;

        // Kiểm tra xem pha plan có gặp checkpoint / chặn / hết phiên không -> ngắt cầu chì acc ngay!
        if let Ok(log_txt) = tokio::fs::read_to_string(wd.join("warm.log")).await {
            if log_txt.contains("checkpoint") || log_txt.contains("hết phiên") || log_txt.contains("bị hạn chế") {
                let reason = "Phát hiện chặn/checkpoint trong pha lập kế hoạch nuôi acc";
                mark_account_blocked(&prof_id_c, reason, "warm-engage");
                let msg = format!("🛑 NGỪNG PHIÊN ACC {prof_id_c} ({prof_name}): {reason} — đã khoá cầu chì an toàn!");
                println!("[circuit-breaker] {msg}");
                notify_telegram(&msg).await;
                return;
            }
        }

        let plan_txt = match tokio::fs::read_to_string(wd.join("plan.json")).await {
            Ok(t) => t,
            Err(_) => {
                println!("[warm-auto] Không có plan.json sau pha plan cho {prof_id_c}");
                return;
            }
        };
        let plan_v: serde_json::Value = serde_json::from_str(&plan_txt).unwrap_or_default();
        let code = plan_v["code"].as_str().unwrap_or("").to_string();
        let n_items = plan_v["items"].as_array().map(|a| a.len()).unwrap_or(0);
        if code.is_empty() || n_items == 0 {
            println!("[warm-auto] Kế hoạch nuôi acc {prof_id_c} trống (0 bài mới)");
            return;
        }

        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let mut run_cmd = browser_command(&warm_bin());
        run_cmd
            .arg("--run").arg(wd.join("plan.json"))
            .arg("--work").arg(&wd)
            .arg("--confirm").arg(&code)
            .arg("--gap-min").arg(gmin.to_string())
            .arg("--gap-max").arg(gmax.to_string())
            .arg("--love-ratio").arg("25")
            .arg("--warm-min").arg("15")
            .arg("--warm-max").arg("35");
        if !px.is_empty() {
            run_cmd.arg("--proxy").arg(&px);
        }
        if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(wd.join("warm.log")) {
            if let Ok(f2) = f.try_clone() {
                run_cmd.stdout(std::process::Stdio::from(f)).stderr(std::process::Stdio::from(f2));
            }
        }
        match run_cmd.spawn() {
            Ok(mut c2) => {
                *WARM_PID.lock().unwrap() = c2.id();
                let _ = c2.wait().await;
                *WARM_PID.lock().unwrap() = None;
                record_ip_activity(&px, &prof_id_c, "warm-done");
                // Kiểm tra status.json xem acc có bị chặn/checkpoint giữa lượt không -> NGỪNG PHIÊN ACC NGAY!
                let st_end = tokio::fs::read_to_string(wd.join("status.json"))
                    .await
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                    .and_then(|v| v["state"].as_str().map(|s| s.to_string()))
                    .unwrap_or_default();
                if st_end == "dung_checkpoint" || st_end == "dung_het_dang_nhap" {
                    let reason = if st_end == "dung_het_dang_nhap" {
                        "Hết phiên đăng nhập Facebook khi nuôi acc"
                    } else {
                        "Facebook báo chặn / checkpoint / hạn chế tương tác khi nuôi acc"
                    };
                    mark_account_blocked(&prof_id_c, reason, "warm-engage");
                    let msg = format!("🛑 NGỪNG PHIÊN ACC {prof_id_c} ({prof_name}): {reason} — đã khóa cầu chì toàn hệ thống cho acc này!");
                    println!("[circuit-breaker] {msg}");
                    notify_telegram(&msg).await;
                } else {
                    let msg = format!("✅ Auto Nuôi acc '{sched_name_c}' ({prof_name}) đã hoàn tất lượt tương tác ({n_items} bài)");
                    println!("[warm-auto] {msg}");
                    notify_telegram(&msg).await;
                }
            }
            Err(e) => {
                println!("[warm-auto] Lỗi chạy pha run cho {prof_id_c}: {e}");
            }
        }
    });

    Ok(format!(
        "🔥 Lịch Auto Nuôi acc '{sched_name}' đã khởi chạy cho acc {} (tối đa {max_a} hành động, giãn cách {gmin}-{gmax}s)",
        prof.id
    ))
}

#[derive(Deserialize)]
struct WarmAutoNowReq {
    profile: Option<String>,
    max_actions: Option<usize>,
    per_group: Option<usize>,
    comment_ratio: Option<u64>,
    gap_min: Option<u64>,
    gap_max: Option<u64>,
    groups_text: Option<String>,
}

async fn api_warm_auto_now(
    State(st): State<Arc<AppState>>,
    Json(req): Json<WarmAutoNowReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let profile = req.profile.unwrap_or_else(|| "acc03".into());
    let mut groups = req.groups_text.unwrap_or_default();
    let mut max_a = req.max_actions.unwrap_or(5);
    let mut per_g = req.per_group.unwrap_or(2);
    let mut c_ratio = req.comment_ratio.unwrap_or(35);
    let mut gmin = req.gap_min.unwrap_or(120);
    let mut gmax = req.gap_max.unwrap_or(240);
    if groups.trim().is_empty() {
        let schs = st.schedules.lock().await;
        if let Some(sc) = schs
            .iter()
            .find(|s| s.job_kind == "warm" && s.spec.get("profile").and_then(|v| v.as_str()) == Some(profile.as_str()))
        {
            if let Some(gt) = sc.spec.get("groups_text").and_then(|v| v.as_str()) {
                groups = gt.to_string();
            }
            if req.max_actions.is_none() {
                if let Some(m) = sc.spec.get("max_actions").and_then(|v| v.as_u64()) {
                    max_a = m as usize;
                }
            }
            if req.per_group.is_none() {
                if let Some(pg) = sc.spec.get("per_group").and_then(|v| v.as_u64()) {
                    per_g = pg as usize;
                }
            }
            if req.comment_ratio.is_none() {
                if let Some(cr) = sc.spec.get("comment_ratio").and_then(|v| v.as_u64()) {
                    c_ratio = cr;
                }
            }
            if req.gap_min.is_none() {
                if let Some(v) = sc.spec.get("gap_min").and_then(|v| v.as_u64()) {
                    gmin = v;
                }
            }
            if req.gap_max.is_none() {
                if let Some(v) = sc.spec.get("gap_max").and_then(|v| v.as_u64()) {
                    gmax = v;
                }
            }
        }
    }
    match launch_scheduled_warm(
        st.clone(),
        profile.clone(),
        groups,
        max_a,
        per_g,
        c_ratio,
        gmin,
        gmax,
        format!("Chạy trực tiếp ({profile})"),
    )
    .await
    {
        Ok(msg) => Ok(Json(serde_json::json!({
            "ok": true,
            "message": msg,
            "show_browser": show_browser_enabled(),
            "wslg_available": wslg_available(),
        }))),
        Err(e) => Err((StatusCode::BAD_REQUEST, e)),
    }
}

// ---------- chạy đăng seeding (seed-poster) ----------
fn poster_bin() -> String {
    std::env::var("POSTER_BIN").unwrap_or_else(|_| "/home/ethan/marketing-suite/seed-poster".into())
}

#[derive(Deserialize)]
struct RunCampaignReq {
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    auto_approve: bool,
}

/// Đồng bộ trạng thái từ seed-poster (status.json) vào hàng chờ của chiến dịch.
/// Trần cứng toàn hệ thống: tối đa 3 bài đăng / chia sẻ trong MỖI KHUNG 8 TIẾNG (rolling window)
/// trên 1 tài khoản Facebook (tính gộp TẤT CẢ mọi Fanpage và chiến dịch) để hạn chế bị Check-IP / Checkpoint.
const ACCOUNT_WINDOW_SHARE_CAP: usize = 3;
const ACCOUNT_WINDOW_SECS: u64 = 8 * 3600; // 8 tiếng = 28.800 giây
/// Thời gian nghỉ tối thiểu khi đổi sang acc Facebook KHÁC trên cùng 1 IP proxy (20 phút = 1.200s)
const SHARED_IP_SWITCH_COOLDOWN_SECS: u64 = 30 * 60;

/// Cầu chì ngắt phiên trung tâm theo từng tài khoản (`data/account-blocks.json`):
/// Khi BẤT KỲ module nào (seed-poster, warm-engage) gặp chặn / hạn chế / checkpoint / hết phiên
/// → lập tức khoá mọi phiên tiếp theo của RIÊNG acc đó (các acc sạch khác vẫn chạy bình thường).
fn account_blocks_file() -> PathBuf {
    data_dir().join("account-blocks.json")
}
fn load_account_blocks() -> HashMap<String, serde_json::Value> {
    std::fs::read_to_string(account_blocks_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn account_block_reason(profile_id: &str) -> Option<String> {
    let map = load_account_blocks();
    map.get(profile_id).map(|v| {
        v.get("reason")
            .and_then(|r| r.as_str())
            .unwrap_or("Phát hiện chặn / checkpoint")
            .to_string()
    })
}
fn mark_account_blocked(profile_id: &str, reason: &str, source: &str) {
    if profile_id.is_empty() {
        return;
    }
    let mut map = load_account_blocks();
    map.insert(
        profile_id.to_string(),
        serde_json::json!({
            "reason": reason,
            "source": source,
            "blocked_at": now_s(),
        }),
    );
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(account_blocks_file(), s);
    }
}
fn clear_account_block(profile_id: &str) {
    let mut map = load_account_blocks();
    map.remove(profile_id);
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(account_blocks_file(), s);
    }
}

#[derive(Deserialize)]
struct ClearBlockReq {
    profile: String,
}

async fn api_account_blocks_get() -> Json<serde_json::Value> {
    let now = now_s();
    let log = load_account_share_log();
    let mut recent_8h: HashMap<String, usize> = HashMap::new();
    let mut next_slot_ict: HashMap<String, String> = HashMap::new();
    for (pid, list) in &log {
        let mut win: Vec<u64> = list.iter().copied().filter(|&ts| now.saturating_sub(ts) < ACCOUNT_WINDOW_SECS).collect();
        win.sort_unstable();
        if !win.is_empty() {
            recent_8h.insert(pid.clone(), win.len());
            if win.len() >= ACCOUNT_WINDOW_SHARE_CAP {
                let unlock = win[0] + ACCOUNT_WINDOW_SECS;
                let t = (unlock + ICT) % 86400;
                next_slot_ict.insert(pid.clone(), format!("{:02}:{:02} ICT", t / 3600, (t % 3600) / 60));
            }
        }
    }
    Json(serde_json::json!({
        "ok": true,
        "blocks": load_account_blocks(),
        "daily_cap": ACCOUNT_WINDOW_SHARE_CAP,
        "window_cap": ACCOUNT_WINDOW_SHARE_CAP,
        "window_hours": ACCOUNT_WINDOW_SECS / 3600,
        "shared_ip_cooldown_min": SHARED_IP_SWITCH_COOLDOWN_SECS / 60,
        "today_shares": load_account_daily_shares().get(&ict_day_key(now)).cloned().unwrap_or_default(),
        "recent_8h_shares": recent_8h,
        "next_slot_ict": next_slot_ict,
        "ip_activity": load_ip_activity(),
    }))
}

async fn api_account_blocks_clear(Json(req): Json<ClearBlockReq>) -> Json<serde_json::Value> {
    clear_account_block(&req.profile);
    Json(serde_json::json!({ "ok": true, "cleared": req.profile, "blocks": load_account_blocks() }))
}

fn ict_day_key(ts: u64) -> String {
    format!("day-{}", (ts + ICT) / 86400)
}
fn account_daily_shares_file() -> PathBuf {
    data_dir().join("account-daily-shares.json")
}
fn load_account_daily_shares() -> HashMap<String, HashMap<String, usize>> {
    std::fs::read_to_string(account_daily_shares_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn account_share_log_file() -> PathBuf {
    data_dir().join("account-share-log.json")
}
fn load_account_share_log() -> HashMap<String, Vec<u64>> {
    std::fs::read_to_string(account_share_log_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
/// Đếm số lần đăng/chia sẻ của `profile_id` trong đúng khung trượt 8 tiếng gần nhất.
/// Trả về `(so_lan_trong_8h, moc_thoi_gian_cu_nhat_trong_khung_8h)`.
fn account_shares_in_window(profile_id: &str) -> (usize, Option<u64>) {
    let now = now_s();
    let log = load_account_share_log();
    let mut win: Vec<u64> = log
        .get(profile_id)
        .map(|v| v.iter().copied().filter(|&ts| now.saturating_sub(ts) < ACCOUNT_WINDOW_SECS).collect())
        .unwrap_or_default();
    win.sort_unstable();
    (win.len(), win.first().copied())
}
fn format_8h_wait(oldest_ts: Option<u64>) -> String {
    let now = now_s();
    let Some(old) = oldest_ts else {
        return "8 tiếng".to_string();
    };
    let unlock = old + ACCOUNT_WINDOW_SECS;
    let rem = unlock.saturating_sub(now);
    let hrs = rem / 3600;
    let mins = (rem % 3600 + 59) / 60;
    let t = (unlock + ICT) % 86400;
    let hh = t / 3600;
    let mm = (t % 3600) / 60;
    if hrs > 0 {
        format!("{hrs} giờ {mins} phút (mở lại lúc {hh:02}:{mm:02} ICT)")
    } else {
        format!("{mins} phút (mở lại lúc {hh:02}:{mm:02} ICT)")
    }
}
fn record_account_share(profile_id: &str, delta: usize) {
    if delta == 0 || profile_id.is_empty() {
        return;
    }
    let now = now_s();
    // 1. Ghi nhật ký mốc thời gian chính xác cho khung trượt 8 tiếng (giữ lịch sử 48h)
    let mut log = load_account_share_log();
    let keep_since = now.saturating_sub(48 * 3600);
    for list in log.values_mut() {
        list.retain(|&ts| ts >= keep_since);
    }
    let entries = log.entry(profile_id.to_string()).or_default();
    for i in 0..delta {
        entries.push(now.saturating_add(i as u64));
    }
    if let Ok(s) = serde_json::to_string_pretty(&log) {
        let _ = std::fs::write(account_share_log_file(), s);
    }
    // 2. Giữ đồng bộ bộ đếm theo ngày cho báo cáo
    let today_num = (now + ICT) / 86400;
    let day = format!("day-{today_num}");
    let mut map = load_account_daily_shares();
    map.retain(|k, _| {
        k.strip_prefix("day-")
            .and_then(|n| n.parse::<u64>().ok())
            .map(|d| today_num.saturating_sub(d) <= 7)
            .unwrap_or(false)
    });
    let entry = map.entry(day).or_default().entry(profile_id.to_string()).or_insert(0);
    *entry += delta;
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(account_daily_shares_file(), s);
    }
    // 3. Cập nhật mốc hoạt động IP để chống chuyển acc gấp trên cùng 1 IP
    record_ip_activity(&proxy_for(profile_id), profile_id, "seeding");
}

// ---------- Lá chắn Chống Check-IP (Khóa IP dùng chung + Nghỉ 20 phút khi đổi acc + Fail-closed Proxy) ----------
fn proxy_endpoint_key(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return "direct-local".to_string();
    }
    let after_scheme = s.split("://").last().unwrap_or(s);
    let host_port = after_scheme.rsplit('@').next().unwrap_or(after_scheme);
    host_port.trim_end_matches('/').to_lowercase()
}
fn ip_activity_file() -> PathBuf {
    data_dir().join("ip-activity-log.json")
}
fn load_ip_activity() -> HashMap<String, serde_json::Value> {
    std::fs::read_to_string(ip_activity_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn record_ip_activity(raw_proxy: &str, profile_id: &str, action: &str) {
    if profile_id.is_empty() {
        return;
    }
    let key = proxy_endpoint_key(raw_proxy);
    let mut map = load_ip_activity();
    map.insert(
        key,
        serde_json::json!({
            "last_profile": profile_id,
            "last_ts": now_s(),
            "action": action,
        }),
    );
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(ip_activity_file(), s);
    }
}
async fn verify_proxy_alive(raw_proxy: &str) -> Result<(), String> {
    let key = proxy_endpoint_key(raw_proxy);
    if key == "direct-local" {
        return Ok(());
    }
    match tokio::time::timeout(
        std::time::Duration::from_secs(4),
        tokio::net::TcpStream::connect(&key),
    )
    .await
    {
        Ok(Ok(_)) => Ok(()),
        _ => Err(format!(
            "🛡️ Chống lộ IP thật: Proxy '{key}' hiện không phản hồi — dừng mở Chrome để tránh Facebook check IP thật!"
        )),
    }
}
async fn check_shared_ip_guard(st: &AppState, profile_id: &str, raw_proxy: &str) -> Result<(), String> {
    let ip_key = proxy_endpoint_key(raw_proxy);
    // 1. Fail-closed: kiểm tra proxy còn sống trước khi mở Chrome
    verify_proxy_alive(raw_proxy).await?;
    // 2. Tuyệt đối không chạy 2 acc Facebook KHÁC NHAU cùng lúc trên cùng 1 IP
    {
        let camps = st.campaigns.lock().await;
        for c in camps.iter() {
            if c.status == "dang_dang" && c.profile != profile_id && proxy_endpoint_key(&proxy_for(&c.profile)) == ip_key {
                return Err(format!(
                    "🛡️ Chống Check-IP: IP '{ip_key}' đang chạy seeding bằng acc '{}' — không chạy song song 2 acc trên cùng 1 IP!",
                    c.profile
                ));
            }
        }
    }
    if warm_running() {
        let wp = std::fs::read_to_string(warm_dir().join("last_profile.txt"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if !wp.is_empty() && wp != profile_id && proxy_endpoint_key(&proxy_for(&wp)) == ip_key {
            return Err(format!(
                "🛡️ Chống Check-IP: IP '{ip_key}' đang chạy nuôi acc '{}' — chờ xong mới chạy acc '{}'!",
                wp, profile_id
            ));
        }
    }
    {
        let logins = st.logins.lock().await;
        for other in logins.keys() {
            if other != profile_id && proxy_endpoint_key(&proxy_for(other)) == ip_key {
                return Err(format!(
                    "🛡️ Chống Check-IP: IP '{ip_key}' đang mở phiên đăng nhập của acc '{other}' — đóng trước khi chạy acc '{profile_id}'!"
                ));
            }
        }
    }
    // 3. Nếu vừa chạy 1 acc KHÁC trên cùng 1 IP, bắt buộc nghỉ đủ 20 phút trước khi chuyển acc
    let act = load_ip_activity();
    if let Some(v) = act.get(&ip_key) {
        let last_p = v.get("last_profile").and_then(|x| x.as_str()).unwrap_or("");
        let last_ts = v.get("last_ts").and_then(|x| x.as_u64()).unwrap_or(0);
        if !last_p.is_empty() && last_p != profile_id && last_ts > 0 {
            let elapsed = now_s().saturating_sub(last_ts);
            if elapsed < SHARED_IP_SWITCH_COOLDOWN_SECS {
                let wait_m = (SHARED_IP_SWITCH_COOLDOWN_SECS - elapsed + 59) / 60;
                let elapsed_m = elapsed / 60;
                return Err(format!(
                    "🛡️ Chống Check-IP: IP '{ip_key}' vừa hoạt động bằng acc '{last_p}' cách đây {elapsed_m} phút — cần nghỉ đủ 20 phút (còn ~{wait_m} phút) mới chuyển sang acc '{profile_id}', hoặc gắn proxy riêng 1 acc = 1 IP!"
                ));
            }
        }
    }
    Ok(())
}

async fn watch_seed_run(st: Arc<AppState>, camp_id: String, run_dir: String) {
    let dir = PathBuf::from(&run_dir);
    for _ in 0..4320 {
        // tối đa ~6 giờ
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        let Ok(txt) = tokio::fs::read_to_string(dir.join("status.json")).await else { continue };
        let Ok(sv) = serde_json::from_str::<serde_json::Value>(&txt) else { continue };
        let Ok(mtxt) = tokio::fs::read_to_string(dir.join("meta.json")).await else { continue };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&mtxt) else { continue };
        let Some(map) = meta["camp_items"].as_array() else { continue };
        let state = sv["state"].as_str().unwrap_or("").to_string();
        let pitems = sv["items"].as_array().cloned().unwrap_or_default();
        let mut newly_posted_prof: Option<(String, usize)> = None;
        {
            let mut camps = st.campaigns.lock().await;
            if let Some(c) = camps.iter_mut().find(|c| c.id == camp_id) {
                let mut newly_posted = 0usize;
                c.run_state = state.clone();
                for (k, ci) in map.iter().enumerate() {
                    let Some(ci) = ci.as_u64() else { continue };
                    let Some(pit) = pitems.get(k) else { continue };
                    let Some(item) = c.items.get_mut(ci as usize) else { continue };
                    let ps = pit["status"].as_str().unwrap_or("");
                    let was_done = item.status == "da_dang";
                    item.status = match ps {
                        "dang_mo" | "dang_dien" => "dang_dien".to_string(),
                        "cho_duyet_dang" => "cho_dang".to_string(),
                        "da_dang" => "da_dang".to_string(),
                        "bo_qua" => "bo_qua".to_string(),
                        "loi" => "loi".to_string(),
                        _ => item.status.clone(),
                    };
                    if !was_done && item.status == "da_dang" {
                        newly_posted += 1;
                    }
                    item.note = pit["note"].as_str().unwrap_or("").to_string();
                    if let Some(pu) = pit["post_url"].as_str() {
                        if !pu.is_empty() {
                            item.post_url = pu.to_string();
                        }
                    }
                }
                if newly_posted > 0 {
                    newly_posted_prof = Some((c.profile.clone(), newly_posted));
                }
                if state != "dang_chay" {
                    if state == "dung_checkpoint" || state == "dung_het_dang_nhap" {
                        c.status = "dung_checkpoint".into();
                        let reason = if state == "dung_het_dang_nhap" {
                            "Hết phiên đăng nhập Facebook khi chia sẻ seeding"
                        } else {
                            "Facebook báo chặn / hạn chế / checkpoint khi chia sẻ seeding"
                        };
                        mark_account_blocked(&c.profile, reason, "seed-poster");
                        println!("[circuit-breaker] 🛑 NGỪNG PHIÊN ACC {}: {reason}", c.profile);
                    } else if state == "dung_loi" {
                        // Poster hỏng hạ tầng (không mở được trình duyệt/tab) — KHÔNG gộp
                        // với "xong": đánh dấu riêng để người dùng thấy và chạy lại.
                        c.status = "loi_chay".into();
                    } else {
                        c.status = "da_duyet".into();
                    }
                }
            }
        }
        if let Some((prof_id, delta)) = newly_posted_prof {
            record_account_share(&prof_id, delta);
        }
        st.persist().await;
        if state != "dang_chay" {
            let done_prof = {
                let camps = st.campaigns.lock().await;
                camps.iter().find(|c| c.id == camp_id).map(|c| c.profile.clone()).unwrap_or_default()
            };
            if !done_prof.is_empty() {
                record_ip_activity(&proxy_for(&done_prof), &done_prof, "seeding-done");
            }
            let posted = pitems.iter().filter(|i| i["status"].as_str() == Some("da_dang")).count();
            notify_telegram(&format!("🌱 Lượt đăng seeding {camp_id} kết thúc: {state} · {posted} bài đã đăng")).await;
            break;
        }
    }
}

fn in_seeding_window(ts: u64) -> bool {
    let t = (ts + ICT) % 86400;
    let h = t / 3600;
    let m = (t % 3600) / 60;
    if h < 8 || h > 21 {
        return false;
    }
    if h == 21 && m > 30 {
        return false;
    }
    true
}

async fn launch_scheduled_seeding(
    st: Arc<AppState>,
    requested_camp_id: &str,
    profile_filter: &str,
    dry_run: bool,
    auto_approve: bool,
) -> Result<(String, String, String, usize), String> {
    if !in_seeding_window(now_s()) {
        return Err("Ngoài khung giờ an toàn 08:00–21:30 ICT".into());
    }
    let (picked_id, picked_name, picked_prof) = {
        let camps = st.campaigns.lock().await;
        let bad_profiles: HashSet<String> = camps
            .iter()
            .filter(|c| {
                c.status == "dung_checkpoint"
                    || c.run_state == "dung_checkpoint"
                    || c.run_state == "dung_het_dang_nhap"
            })
            .map(|c| c.profile.clone())
            .collect();
        let busy_profiles: HashSet<String> = camps
            .iter()
            .filter(|c| c.status == "dang_dang")
            .map(|c| c.profile.clone())
            .collect();

        let pick = if requested_camp_id.is_empty() || requested_camp_id == "auto" {
            camps
                .iter()
                .rev()
                .find(|c| {
                    c.status == "da_duyet"
                        && c.items.iter().any(|it| it.status == "queued")
                        && (profile_filter.is_empty() || c.profile == profile_filter)
                        && !bad_profiles.contains(&c.profile)
                        && !busy_profiles.contains(&c.profile)
                        && account_block_reason(&c.profile).is_none()
                        && account_shares_in_window(&c.profile).0 < ACCOUNT_WINDOW_SHARE_CAP
                })
                .cloned()
        } else {
            let found = camps.iter().find(|c| c.id == requested_camp_id).cloned();
            if let Some(ref c) = found {
                if bad_profiles.contains(&c.profile) {
                    return Err(format!(
                        "Tài khoản '{}' đang bị checkpoint/hết phiên — tự động bỏ qua để bảo vệ acc",
                        c.profile
                    ));
                }
                if busy_profiles.contains(&c.profile) {
                    return Err(format!("Tài khoản '{}' đang chạy 1 chiến dịch seeding khác", c.profile));
                }
                if c.status != "da_duyet" {
                    return Err(format!("Chiến dịch '{}' có trạng thái '{}' (chỉ tự chạy khi da_duyet)", c.name, c.status));
                }
                if !c.items.iter().any(|it| it.status == "queued") {
                    return Err(format!("Chiến dịch '{}' đã hết bài chờ đăng", c.name));
                }
            }
            found
        };

        match pick {
            Some(c) => (c.id, c.name, c.profile),
            None => {
                return Err("Không có chiến dịch da_duyet hợp lệ (hoặc acc đang checkpoint/bận)".into());
            }
        }
    };

    match launch_campaign_run(st, picked_id.clone(), dry_run, auto_approve).await {
        Ok(v) => {
            let cnt = v.get("items").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
            Ok((picked_id, picked_name, picked_prof, cnt))
        }
        Err((_, msg)) => Err(msg),
    }
}

async fn api_campaign_run(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<RunCampaignReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let v = launch_campaign_run(st, id, req.dry_run, req.auto_approve).await?;
    Ok(Json(v))
}

async fn launch_campaign_run(
    st: Arc<AppState>,
    id: String,
    dry_run: bool,
    auto_approve: bool,
) -> Result<serde_json::Value, (StatusCode, String)> {
    let (camp, prof_dir, camp_proxy) = {
        let camps = st.campaigns.lock().await;
        let c = camps
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or((StatusCode::NOT_FOUND, "Không thấy chiến dịch".to_string()))?;
        if c.status != "da_duyet" && c.status != "loi_chay" {
            return Err((StatusCode::BAD_REQUEST, "Chiến dịch chưa được duyệt (hoặc đang chạy đăng)".into()));
        }
        if camps.iter().any(|o| o.id != id && o.profile == c.profile && o.status == "dang_dang") {
            return Err((StatusCode::BAD_REQUEST, format!("Tài khoản '{}' đang chạy một chiến dịch seeding khác", c.profile)));
        }
        let prof = profiles()
            .into_iter()
            .find(|p| p.id == c.profile)
            .ok_or((StatusCode::BAD_REQUEST, "Không thấy profile acc".to_string()))?;
        let px = proxy_for(&prof.id);
        (c, prof.dir, px)
    };
    if st.logins.lock().await.contains_key(&camp.profile) {
        return Err((StatusCode::BAD_REQUEST, "Đang mở phiên đăng nhập của acc này — đóng phiên đăng nhập trước khi chạy đăng seeding.".into()));
    }
    if let Some(reason) = account_block_reason(&camp.profile) {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("🛑 Cầu chì an toàn: Acc '{}' đã bị ngừng toàn bộ phiên do phát hiện chặn/hạn chế ({reason})", camp.profile),
        ));
    }
    // Lá chắn Chống Check-IP: kiểm tra proxy sống + không chạy trùng 2 acc cùng IP + nghỉ 20 phút khi đổi acc
    if let Err(msg) = check_shared_ip_guard(&st, &camp.profile, &camp_proxy).await {
        return Err((StatusCode::BAD_REQUEST, msg));
    }
    // Bảo vệ cứng theo TÀI KHOẢN: tối đa 3 bài đăng / chia sẻ mỗi 8 tiếng (khung trượt rolling 8h)
    let (used_8h, oldest_8h) = account_shares_in_window(&camp.profile);
    if !dry_run && used_8h >= ACCOUNT_WINDOW_SHARE_CAP {
        let wait_str = format_8h_wait(oldest_8h);
        return Err((
            StatusCode::BAD_REQUEST,
            format!(
                "🛡️ Bảo vệ acc (tối đa {}/8 tiếng): tài khoản '{}' đã đăng/chia sẻ đủ {}/{} bài trong 8 tiếng gần nhất — cần nghỉ thêm {} để hạn chế bị Check-IP!",
                ACCOUNT_WINDOW_SHARE_CAP, camp.profile, used_8h, ACCOUNT_WINDOW_SHARE_CAP, wait_str
            ),
        ));
    }
    let remaining_acc_quota = if dry_run {
        ACCOUNT_WINDOW_SHARE_CAP
    } else {
        ACCOUNT_WINDOW_SHARE_CAP.saturating_sub(used_8h)
    };
    // Chỉ chạy đúng 1 đợt theo trần 3 bài / 8 tiếng (kẹp chặt <= hạn mức còn lại của khung 8 tiếng)
    let today_end = ict_day_start(now_s()) + 86400;
    let cap = (camp.daily_cap.max(1) as usize).min(remaining_acc_quota).max(1);
    let due_today: Vec<usize> = camp
        .items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.status == "queued" && it.scheduled < today_end)
        .map(|(i, _)| i)
        .take(cap)
        .collect();
    let camp_items: Vec<usize> = if !due_today.is_empty() {
        due_today
    } else {
        camp.items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.status == "queued")
            .map(|(i, _)| i)
            .take(cap)
            .collect()
    };
    if camp_items.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Không còn bài nào đang chờ đăng".into()));
    }
    let run_dir = data_dir().join("seedruns").join(format!("{}-{}", id, now_s()));
    tokio::fs::create_dir_all(run_dir.join("control")).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::create_dir_all(run_dir.join("shots")).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let items_json: Vec<serde_json::Value> = camp_items
        .iter()
        .map(|&i| serde_json::json!({
            "group_ref": camp.items[i].group_ref,
            "text": camp.items[i].text,
            "share_url": camp.items[i].share_url,
            "images": camp.items[i].images,
            "first_comment": camp.items[i].first_comment
        }))
        .collect();
    tokio::fs::write(run_dir.join("items.json"), serde_json::to_string_pretty(&items_json).unwrap()).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    tokio::fs::write(run_dir.join("meta.json"), serde_json::json!({"camp_items": camp_items}).to_string()).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let gmin = if camp.gap_min >= 60 { camp.gap_min } else { 180 };
    let gmax = if camp.gap_max >= gmin { camp.gap_max } else { gmin.max(360) };
    let seed_lock = ProfileSessionGuard::acquire(
        &prof_dir,
        &format!("seed-{id}"),
        "seed_poster",
        false,
    )
    .map_err(|msg| (StatusCode::CONFLICT, msg))?;
    if let Err(msg) = clean_stale_chrome_locks(&prof_dir) {
        release_lock_after_chrome_exit(seed_lock).await;
        return Err((StatusCode::BAD_REQUEST, msg));
    }
    let mut cmd = browser_command(&poster_bin());
    cmd.arg("--profile")
        .arg(&prof_dir)
        .arg("--items")
        .arg(run_dir.join("items.json"))
        .arg("--work")
        .arg(&run_dir)
        .arg("--gap-min")
        .arg(gmin.to_string())
        .arg("--gap-max")
        .arg(gmax.to_string());
    if !camp_proxy.is_empty() {
        cmd.arg("--proxy").arg(&camp_proxy);
    }
    if dry_run {
        cmd.arg("--dry-run");
    } else if auto_approve {
        cmd.arg("--auto-approve");
    }
    let log_file = std::fs::File::create(run_dir.join("poster.log")).ok();
    if let Some(f) = log_file {
        if let Ok(f2) = f.try_clone() {
            cmd.stdout(std::process::Stdio::from(f)).stderr(std::process::Stdio::from(f2));
        } else {
            cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        }
    } else {
        cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    }
    let mut seed_child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            release_lock_after_chrome_exit(seed_lock).await;
            return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("Không chạy được seed-poster: {e}")));
        }
    };
    if let Some(cpid) = seed_child.id() {
        seed_lock.update_browser_pid(cpid);
    }
    tokio::spawn(async move {
        let _ = seed_child.wait().await;
        release_lock_after_chrome_exit(seed_lock).await;
    });
    record_ip_activity(&camp_proxy, &camp.profile, "seeding-start");

    {
        let mut camps = st.campaigns.lock().await;
        if let Some(c) = camps.iter_mut().find(|c| c.id == id) {
            c.status = "dang_dang".into();
            c.run_dir = run_dir.to_string_lossy().to_string();
            c.run_state = "dang_chay".into();
        }
    }
    st.persist().await;
    tokio::spawn(watch_seed_run(st.clone(), id.clone(), run_dir.to_string_lossy().to_string()));
    Ok(serde_json::json!({"ok": true, "dry_run": dry_run, "items": camp_items.len()}))
}

async fn api_campaign_item_action(
    State(st): State<Arc<AppState>>,
    Path((id, idx, action)): Path<(String, usize, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let run_dir = {
        let camps = st.campaigns.lock().await;
        let c = camps
            .iter()
            .find(|c| c.id == id)
            .ok_or((StatusCode::NOT_FOUND, "Không thấy chiến dịch".to_string()))?;
        if c.run_dir.is_empty() {
            return Err((StatusCode::BAD_REQUEST, "Chiến dịch chưa có lượt chạy đăng".into()));
        }
        c.run_dir.clone()
    };
    // idx là vị trí bài trong chiến dịch → ánh xạ sang vị trí trong lượt chạy qua meta.json
    let meta_txt = tokio::fs::read_to_string(PathBuf::from(&run_dir).join("meta.json")).await.unwrap_or_default();
    let meta: serde_json::Value = serde_json::from_str(&meta_txt).unwrap_or(serde_json::json!({}));
    let pos = meta["camp_items"]
        .as_array()
        .and_then(|a| a.iter().position(|v| v.as_u64() == Some(idx as u64)))
        .ok_or((StatusCode::BAD_REQUEST, "Bài này không thuộc lượt chạy".to_string()))?;
    let flag = match action.as_str() {
        "approve" => format!("approve-{pos}"),
        "skip" => format!("skip-{pos}"),
        _ => return Err((StatusCode::BAD_REQUEST, "Hành động lạ".into())),
    };
    let p = PathBuf::from(&run_dir).join("control").join(flag);
    tokio::fs::write(&p, "1").await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_campaign_shot(
    State(st): State<Arc<AppState>>,
    Path((id, idx)): Path<(String, usize)>,
) -> Response {
    let run_dir = {
        let camps = st.campaigns.lock().await;
        camps.iter().find(|c| c.id == id).map(|c| c.run_dir.clone()).unwrap_or_default()
    };
    if run_dir.is_empty() {
        return (StatusCode::NOT_FOUND, "Chưa có lượt chạy").into_response();
    }
    // ánh xạ vị trí hiển thị (thứ tự bài trong chiến dịch) → vị trí trong lượt chạy qua meta.json
    let meta_txt = tokio::fs::read_to_string(PathBuf::from(&run_dir).join("meta.json")).await.unwrap_or_default();
    let meta: serde_json::Value = serde_json::from_str(&meta_txt).unwrap_or(serde_json::json!({}));
    let pos = meta["camp_items"]
        .as_array()
        .and_then(|a| a.iter().position(|v| v.as_u64() == Some(idx as u64)));
    let Some(pos) = pos else {
        return (StatusCode::NOT_FOUND, "Bài này không thuộc lượt chạy").into_response();
    };
    for name in [format!("shot-{pos}-after.png"), format!("shot-{pos}.png")] {
        if let Ok(bytes) = tokio::fs::read(PathBuf::from(&run_dir).join("shots").join(name)).await {
            let mut headers = HeaderMap::new();
            headers.insert("content-type", "image/png".parse().unwrap());
            return (headers, bytes).into_response();
        }
    }
    (StatusCode::NOT_FOUND, "Chưa có ảnh").into_response()
}

async fn api_campaign_delete(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    {
        let mut camps = st.campaigns.lock().await;
        if let Some(c) = camps.iter().find(|c| c.id == id) {
            if c.status == "dang_dang" {
                return Err((StatusCode::BAD_REQUEST, "Chiến dịch đang chạy — hãy hủy trước khi xoá".into()));
            }
        } else {
            return Err((StatusCode::NOT_FOUND, "Không thấy chiến dịch".into()));
        }
        camps.retain(|c| c.id != id);
    }
    st.persist().await;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn api_campaign_log(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let run_dir = {
        let camps = st.campaigns.lock().await;
        camps.iter().find(|c| c.id == id).map(|c| c.run_dir.clone()).unwrap_or_default()
    };
    if run_dir.is_empty() {
        return Json(serde_json::json!({"log": ""}));
    }
    let txt = tokio::fs::read_to_string(PathBuf::from(&run_dir).join("poster.log")).await.unwrap_or_default();
    let tail: String = txt.lines().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    Json(serde_json::json!({"log": tail}))
}

#[derive(Deserialize)]
struct CreateScheduleReq {
    name: String,
    job_kind: String,
    spec: serde_json::Value,
    freq: String,
    hour: u64,
    #[serde(default)]
    weekday: u64,
}

async fn api_schedules(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let sch = st.schedules.lock().await;
    Json(serde_json::to_value(&*sch).unwrap())
}

async fn api_create_schedule(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CreateScheduleReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.name.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Thiếu tên lịch".into()));
    }
    let id = format!("sch-{}", now_s() + SimpleRng(rng_seed()).below(997));
    let s = Schedule {
        id: id.clone(),
        name: req.name.trim().to_string(),
        job_kind: match req.job_kind.as_str() {
            "fb" => "fb".into(),
            "seeding" => "seeding".into(),
            "warm" => "warm".into(),
            _ => "tool".into(),
        },
        spec: req.spec,
        freq: if req.freq == "weekly" { "weekly".into() } else { "daily".into() },
        hour: req.hour.min(23),
        weekday: req.weekday.min(6),
        enabled: true,
        last_run: 0,
        created: now_s(),
    };
    st.schedules.lock().await.push(s);
    st.persist().await;
    Ok(Json(serde_json::json!({ "id": id })))
}

async fn api_schedule_toggle(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let mut sch = st.schedules.lock().await;
    let mut state = false;
    if let Some(s) = sch.iter_mut().find(|s| s.id == id) {
        s.enabled = !s.enabled;
        state = s.enabled;
    }
    drop(sch);
    st.persist().await;
    Json(serde_json::json!({ "ok": true, "enabled": state }))
}

async fn api_schedule_delete(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    st.schedules.lock().await.retain(|s| s.id != id);
    st.persist().await;
    Json(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct SetSchedCampReq {
    campaign_id: String,
}

async fn api_schedule_set_campaign(
    State(st): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<SetSchedCampReq>,
) -> Json<serde_json::Value> {
    let mut updated = false;
    {
        let mut sch = st.schedules.lock().await;
        if let Some(s) = sch.iter_mut().find(|s| s.id == id) {
            if let Some(obj) = s.spec.as_object_mut() {
                obj.insert("campaign_id".into(), serde_json::Value::String(req.campaign_id.clone()));
                updated = true;
            }
        }
    }
    if updated {
        st.persist().await;
    }
    Json(serde_json::json!({ "ok": updated, "schedule_id": id, "campaign_id": req.campaign_id }))
}

#[derive(Deserialize)]
struct CleanupSchedulesReq {
    remove_disabled: Option<bool>,
}

async fn api_schedules_cleanup(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CleanupSchedulesReq>,
) -> Json<serde_json::Value> {
    let valid_ids: HashSet<String> = profiles().into_iter().map(|p| p.id).collect();
    let rm_disabled = req.remove_disabled.unwrap_or(true);
    let mut removed = 0usize;
    {
        let mut sch = st.schedules.lock().await;
        let before = sch.len();
        sch.retain(|s| {
            if rm_disabled && !s.enabled {
                return false;
            }
            if let Some(p) = s.spec.get("profile").and_then(|v| v.as_str()) {
                if !p.trim().is_empty() && !valid_ids.contains(p.trim()) {
                    return false;
                }
            }
            true
        });
        removed = before.saturating_sub(sch.len());
    }
    if removed > 0 {
        st.persist().await;
    }
    Json(serde_json::json!({ "ok": true, "removed": removed }))
}

async fn run_autopilot_subcmd(args: &[&str], stdin_body: Option<&str>, timeout_secs: u64) -> serde_json::Value {
    use tokio::io::AsyncWriteExt;
    let script = env_or("AUTOPILOT_PY", "/home/ethan/marketing-suite/heybay_autopilot.py");
    let mut cmd = Command::new("python3");
    cmd.arg(&script)
        .args(args)
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .stdin(if stdin_body.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return serde_json::json!({"ok": false, "error": format!("Không gọi được heybay_autopilot.py: {e}")}),
    };
    if let (Some(body), Some(mut sin)) = (stdin_body, child.stdin.take()) {
        let _ = sin.write_all(body.as_bytes()).await;
        let _ = sin.shutdown().await;
    }
    match tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), child.wait_with_output()).await {
        Ok(Ok(out)) => {
            let txt = String::from_utf8_lossy(&out.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("");
            if !last.is_empty() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(last) {
                    return v;
                }
            }
            let err = String::from_utf8_lossy(&out.stderr);
            serde_json::json!({"ok": false, "error": format!("{txt} {err}").chars().take(220).collect::<String>()})
        }
        Ok(Err(e)) => serde_json::json!({"ok": false, "error": format!("Lỗi tiến trình autopilot: {e}")}),
        Err(_) => serde_json::json!({"ok": false, "error": format!("Quá thời gian chờ ({timeout_secs}s)")}),
    }
}

async fn api_share_coordinator_board() -> Json<serde_json::Value> {
    Json(run_autopilot_subcmd(&["share-board"], None, 20).await)
}

async fn api_comment_mode_get() -> Json<serde_json::Value> {
    Json(run_autopilot_subcmd(&["comment-mode"], None, 10).await)
}

async fn api_comment_mode_post(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let raw = payload.to_string();
    Json(run_autopilot_subcmd(&["set-comment-mode"], Some(&raw), 15).await)
}

async fn api_ops_canvas_get() -> Json<serde_json::Value> {
    Json(run_autopilot_subcmd(&["ops-canvas"], None, 10).await)
}

async fn api_share_verify_now() -> Json<serde_json::Value> {
    let script = env_or("AUTOPILOT_PY", "/home/ethan/marketing-suite/heybay_autopilot.py");
    let _ = Command::new("python3")
        .arg(&script)
        .arg("verify-shares")
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Json(serde_json::json!({"ok": true, "message": "Đã kích hoạt quét xác nhận bài Share chờ đối soát"}))
}

async fn api_warm_niche_groups(Path(profile): Path<String>) -> Json<serde_json::Value> {
    Json(run_autopilot_subcmd(&["niche-groups", profile.as_str()], None, 15).await)
}

async fn api_personal_auto_publish(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let raw = payload.to_string();
    Json(run_autopilot_subcmd(&["personal-post"], Some(&raw), 95).await)
}

// ---------- Tự động săn bài đăng mới từ Fanpage -> Tạo & Chạy Seeding ----------
fn watcher_py() -> String {
    env_or("WATCHER_PY", "/home/ethan/marketing-suite/fanpage_post_watcher.py")
}

async fn run_watcher_py(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    use tokio::io::AsyncWriteExt;
    let script = watcher_py();
    let mut child = match Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return serde_json::json!({"ok": false, "error": format!("Không chạy được fanpage_post_watcher: {e}")}),
    };
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(payload.to_string().as_bytes()).await;
        let _ = sin.shutdown().await;
    }
    match tokio::time::timeout(std::time::Duration::from_secs(180), child.wait_with_output()).await {
        Ok(Ok(out)) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
            serde_json::from_str(last).unwrap_or_else(|_| {
                let err = String::from_utf8_lossy(&out.stderr);
                let head: String = format!("{text} {err}").chars().take(260).collect();
                serde_json::json!({"ok": false, "error": format!("watcher trả lạ: {head}")})
            })
        }
        Ok(Err(e)) => serde_json::json!({"ok": false, "error": format!("watcher lỗi: {e}")}),
        Err(_) => serde_json::json!({"ok": false, "error": "Quét Fanpage quá thời gian (180s)"}),
    }
}

async fn api_seed_watchers_list() -> Json<serde_json::Value> {
    Json(run_watcher_py("list", serde_json::json!({})).await)
}

async fn api_seed_watchers_upsert(Json(req): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_watcher_py("upsert", req).await)
}

async fn api_seed_watchers_delete(Path(id): Path<String>) -> Json<serde_json::Value> {
    Json(run_watcher_py("delete", serde_json::json!({"id": id})).await)
}

async fn api_seed_watchers_scan(Json(req): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_watcher_py("scan", req).await)
}

/// Vòng lặp nền: mỗi 60 phút trong khung 08:00-21:00 ICT tự quét các Fanpage đang bật theo dõi.
/// Khi có bài đăng mới: tự tạo mẫu Spintax bằng AI Pool, lập + duyệt chiến dịch Seeding,
/// gắn vào lịch tự chạy và kích hoạt đăng ngay (nếu acc rảnh & an toàn).
async fn fanpage_watcher_loop() {
    tokio::time::sleep(std::time::Duration::from_secs(90)).await;
    loop {
        if in_seeding_window(now_s()) {
            let res = run_watcher_py("scan", serde_json::json!({})).await;
            let n_new = res.get("new_posts_found").and_then(|v| v.as_u64()).unwrap_or(0);
            if n_new > 0 {
                let mut lines = vec![format!("🤖 Tự săn bài mới Fanpage: phát hiện {n_new} bài mới!")];
                if let Some(arr) = res.get("created").and_then(|v| v.as_array()) {
                    for it in arr {
                        let br = it["brand"].as_str().unwrap_or("");
                        let hl = it["headline"].as_str().unwrap_or("");
                        let nt = it["note"].as_str().unwrap_or("");
                        lines.push(format!("• [{br}] {hl} → {nt}"));
                    }
                }
                let msg = lines.join("\n");
                println!("[fanpage-watcher] {msg}");
                notify_telegram(&msg).await;
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

// ---------- dashboard ----------
async fn api_dashboard(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let since = now_s().saturating_sub(86400);
    let jobs = st.jobs.lock().await;
    let tools = st.tools.lock().await;
    let fb24: Vec<&Job> = jobs.iter().filter(|j| j.created >= since).collect();
    let posts24: usize = fb24.iter().map(|j| j.groups.iter().map(|g| g.posts).sum::<usize>()).sum();
    let members24: usize = fb24.iter().map(|j| j.groups.iter().map(|g| g.members).sum::<usize>()).sum();
    let leads24: usize = fb24.iter().map(|j| j.groups.iter().map(|g| g.leads).sum::<usize>()).sum();
    let running = jobs.iter().filter(|j| j.status == "running" || j.status == "queued").count()
        + tools.iter().filter(|j| j.status == "running" || j.status == "queued").count();
    let tools24 = tools.iter().filter(|j| j.created >= since).count();
    let mut recent: Vec<serde_json::Value> = Vec::new();
    for j in jobs.iter() {
        recent.push(serde_json::json!({
            "created": j.created, "kind": "Cào Facebook", "title": format!("{} · {} · {} nhóm", j.profile_name, j.mode, j.groups.len()),
            "status": j.status,
            "result": format!("{} bài · {} TV · {} lead", j.groups.iter().map(|g| g.posts).sum::<usize>(), j.groups.iter().map(|g| g.members).sum::<usize>(), j.groups.iter().map(|g| g.leads).sum::<usize>())
        }));
    }
    for t in tools.iter() {
        let label = match t.kind.as_str() {
            "company" => "Cào Công Ty",
            "web" => "Cào Web",
            "seo-suggest" => "SEO · Từ khóa",
            "seo-rank" => "SEO · Thứ hạng",
            "seo-audit" => "SEO · Audit",
            "seo-audit-site" => "SEO · Audit site",
            "seo-vitals" => "SEO · Vitals",
            "seo-deep" => "SEO · Audit sâu",
            "seo-linkcheck" => "SEO · Kiểm tra link",
            "seo-redirects" => "SEO · Redirect",
            "seo-cluster" => "SEO · Cụm từ khóa",
            "seo-content" => "SEO · Content/GEO",
            "seo-trust" => "SEO · E-E-A-T Trust",
            "seo-robots-ai" => "SEO · AI Bots",
            "seo-llms" => "SEO · llms.txt",
            "seo-indexnow" => "SEO · IndexNow",
            "seo-interlink" => "SEO · Internal Link",
            "seo-striking" => "SEO · GSC Cận Top",
            "seo-report" => "SEO · Báo cáo PDF",
            "seo-drift" => "SEO · Drift Monitor",
            "wp-seo-scan" => "WP · SEO Auto-Fix",
            "seo-backlink-check" => "SEO · Backlink Monitor",
            "seo-compare" => "SEO · So sánh đối thủ",
            _ => "Job",
        };
        recent.push(serde_json::json!({
            "created": t.created, "kind": label, "title": t.title, "status": t.status, "result": ""
        }));
    }
    recent.sort_by_key(|r| std::cmp::Reverse(r.get("created").and_then(|v| v.as_u64()).unwrap_or(0)));
    recent.truncate(8);
    Json(serde_json::json!({
        "fb_jobs_24h": fb24.len(),
        "posts_24h": posts24,
        "members_24h": members24,
        "leads_24h": leads24,
        "tool_jobs_24h": tools24,
        "running": running,
        "recent": recent,
    }))
}

fn read_deploy_manifest(root: &std::path::Path) -> serde_json::Value {
    let p = root.join("deploy-manifest.json");
    match std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    {
        Some(v) => {
            let files_count = v
                .get("files")
                .and_then(|f| f.as_object())
                .map(|m| m.len())
                .unwrap_or(0);
            serde_json::json!({
                "available": true,
                "release": v.get("release").and_then(|x| x.as_str()).unwrap_or("unknown"),
                "deployed_at_ict": v.get("deployed_at_ict").and_then(|x| x.as_str()).unwrap_or(""),
                "scope": v.get("scope").and_then(|x| x.as_str()).unwrap_or(""),
                "files_count": files_count,
                "binary_sha256": v.get("binary_sha256").and_then(|x| x.as_str()).unwrap_or(""),
            })
        }
        None => serde_json::json!({
            "available": false,
            "release": "untracked",
            "deployed_at_ict": "",
            "scope": "",
            "files_count": 0,
            "binary_sha256": "",
        }),
    }
}

fn read_autopilot_summary(root: &std::path::Path, now: u64) -> serde_json::Value {
    let p = root.join("heybay-autopilot.json");
    let raw = std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let val_to_str = |opt: Option<&serde_json::Value>| -> String {
        match opt {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    };
    let val_to_u64 = |opt: Option<&serde_json::Value>| -> u64 {
        match opt {
            Some(serde_json::Value::Number(n)) => n.as_u64().or_else(|| n.as_f64().map(|f| f as u64)).unwrap_or(0),
            Some(serde_json::Value::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
            _ => 0,
        }
    };
    match raw {
        Some(v) => {
            let service_state = v
                .get("service_state")
                .and_then(|x| x.as_str())
                .unwrap_or("unknown")
                .to_string();
            let hb_val = v.get("service_heartbeat_at").filter(|x| !x.is_null()).or_else(|| v.get("updated_at"));
            let heartbeat_at = val_to_str(hb_val);
            let heartbeat_epoch = val_to_u64(hb_val);
            let last_full_cycle = val_to_str(v.get("last_full_cycle_ok_at"));
            let panel_reach = v
                .get("panel_reachability")
                .and_then(|x| x.as_str())
                .unwrap_or("unknown")
                .to_string();
            let mtime_s = std::fs::metadata(&p)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let age_s = if heartbeat_epoch > 0 {
                now.saturating_sub(heartbeat_epoch)
            } else if mtime_s > 0 {
                now.saturating_sub(mtime_s)
            } else {
                0
            };
            let stale = service_state != "paused" && age_s > 1200;
            serde_json::json!({
                "available": true,
                "service_state": service_state,
                "service_heartbeat_at": heartbeat_at,
                "service_heartbeat_epoch": heartbeat_epoch,
                "last_full_cycle_ok_at": last_full_cycle,
                "panel_reachability": panel_reach,
                "age_seconds": age_s,
                "stale": stale,
            })
        }
        None => serde_json::json!({
            "available": false,
            "service_state": "missing",
            "service_heartbeat_at": "",
            "service_heartbeat_epoch": 0,
            "last_full_cycle_ok_at": "",
            "panel_reachability": "unknown",
            "age_seconds": 0,
            "stale": true,
        }),
    }
}

fn build_ops_attention_items(
    jobs: &[Job],
    tools: &[ToolJob],
    campaigns: &[Campaign],
    persist_errors: &[PersistErrorRecord],
    blocks_map: &HashMap<String, serde_json::Value>,
    autopilot: &serde_json::Value,
    now: u64,
) -> Vec<serde_json::Value> {
    let mut items: Vec<serde_json::Value> = Vec::new();

    for pe in persist_errors {
        items.push(serde_json::json!({
            "id": format!("persist-{}", pe.subsystem),
            "severity": "bad",
            "category": "Hệ thống lưu trữ",
            "title": format!("Lỗi ghi dữ liệu [{}]", pe.subsystem),
            "reason": pe.error,
            "action_label": "Kiểm tra cấu hình",
            "target_tab": "auto",
            "target_subpane": "dedup",
            "target_id": "",
        }));
    }

    for j in jobs.iter().take(30) {
        if j.status == "needs_verification" || j.status == "failed" {
            let reason = if j.interrupted_before_restart || j.status == "needs_verification" {
                "Job bị ngắt trước khi khởi động lại Panel — cần kiểm tra xem dữ liệu đã lưu đủ chưa."
            } else {
                j.log
                    .iter()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .map(|s| s.as_str())
                    .unwrap_or("Tác vụ cào Facebook gặp lỗi khi chạy.")
            };
            items.push(serde_json::json!({
                "id": format!("fb-{}", j.id),
                "severity": if j.status == "failed" { "bad" } else { "warn" },
                "category": "Cào Facebook",
                "title": format!("{} · {} ({})", j.id, j.profile_name, j.status),
                "reason": reason.chars().take(160).collect::<String>(),
                "action_label": "Mở chi tiết job",
                "target_tab": "fb",
                "target_subpane": "detail",
                "target_id": j.id,
            }));
            if items.len() >= 12 {
                break;
            }
        }
    }

    for t in tools.iter().take(30) {
        if t.status == "needs_verification" || t.status == "failed" {
            let tab = if t.kind == "web" || t.kind == "company" { "web" } else { "seo" };
            let reason = if t.interrupted_before_restart || t.status == "needs_verification" {
                "Job Web/SEO bị ngắt khi khởi động lại — cần đối soát lại kết quả."
            } else {
                t.log
                    .iter()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .map(|s| s.as_str())
                    .unwrap_or("Job Web/SEO báo lỗi.")
            };
            items.push(serde_json::json!({
                "id": format!("tool-{}", t.id),
                "severity": if t.status == "failed" { "bad" } else { "warn" },
                "category": if tab == "web" { "Cào Web / Công ty" } else { "SEO · WP · Backlink" },
                "title": format!("{} · {}", t.id, t.title),
                "reason": reason.chars().take(160).collect::<String>(),
                "action_label": "Xem lý do lỗi",
                "target_tab": tab,
                "target_subpane": "",
                "target_id": t.id,
            }));
            if items.len() >= 18 {
                break;
            }
        }
    }

    for c in campaigns.iter().take(20) {
        if c.run_state == "needs_post_check" || c.status == "dung_checkpoint" || c.status == "loi_chay" {
            let reason = if c.run_state == "needs_post_check" {
                "Chiến dịch Seeding đang chạy dở trước restart — cần đối soát bài đã đăng để tránh đăng lặp."
            } else if c.status == "dung_checkpoint" {
                "Tài khoản gặp checkpoint Facebook — cần quản lý đăng nhập/xác minh lại."
            } else {
                "Chiến dịch Seeding dừng do lỗi thực thi."
            };
            items.push(serde_json::json!({
                "id": format!("camp-{}", c.id),
                "severity": "warn",
                "category": "Seeding",
                "title": format!("Chiến dịch {} ({})", c.name, c.profile_name),
                "reason": reason,
                "action_label": "Mở chiến dịch",
                "target_tab": "seed",
                "target_subpane": "",
                "target_id": c.id,
            }));
        }
    }

    for (pid, blk) in blocks_map.iter() {
        let reason = blk
            .get("reason")
            .and_then(|v| v.as_str())
            .or_else(|| blk.get("note").and_then(|v| v.as_str()))
            .unwrap_or("Tài khoản đang bị tạm cách ly hoặc cần đăng nhập lại.");
        items.push(serde_json::json!({
            "id": format!("blk-{pid}"),
            "severity": "warn",
            "category": "Tài khoản & Proxy",
            "title": format!("Tài khoản {pid} cần người quản lý xử lý"),
            "reason": reason.chars().take(160).collect::<String>(),
            "action_label": "Mở tài khoản",
            "target_tab": "accounts",
            "target_subpane": "",
            "target_id": pid,
        }));
    }

    if autopilot.get("stale").and_then(|v| v.as_bool()).unwrap_or(false) {
        let st = autopilot.get("service_state").and_then(|v| v.as_str()).unwrap_or("unknown");
        let age_m = autopilot.get("age_seconds").and_then(|v| v.as_u64()).unwrap_or(0) / 60;
        items.push(serde_json::json!({
            "id": "autopilot-stale",
            "severity": "warn",
            "category": "Autopilot",
            "title": format!("Nhịp Autopilot chậm/cũ ({st})"),
            "reason": format!("Chưa có heartbeat mới trong {age_m} phút (hoặc tệp trạng thái thiếu)."),
            "action_label": "Xem tự động hóa",
            "target_tab": "auto",
            "target_subpane": "",
            "target_id": "",
        }));
    }

    let _ = now;
    items
}

async fn api_ops_overview(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let now = now_s();
    let since = now.saturating_sub(86400);
    let jobs = st.jobs.lock().await.clone();
    let tools = st.tools.lock().await.clone();
    let campaigns = st.campaigns.lock().await.clone();
    let persist_errors: Vec<PersistErrorRecord> = st.persist_errors.lock().await.values().cloned().collect();
    let root = data_dir();
    let blocks_map: HashMap<String, serde_json::Value> = std::fs::read_to_string(root.join("account_blocks.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let manifest = read_deploy_manifest(&root);
    let autopilot = read_autopilot_summary(&root, now);
    let attention_items = build_ops_attention_items(
        &jobs,
        &tools,
        &campaigns,
        &persist_errors,
        &blocks_map,
        &autopilot,
        now,
    );

    let fb24 = jobs.iter().filter(|j| j.created >= since).count();
    let leads24: usize = jobs
        .iter()
        .filter(|j| j.created >= since)
        .map(|j| j.groups.iter().map(|g| g.leads).sum::<usize>())
        .sum();
    let tools24 = tools.iter().filter(|t| t.created >= since).count();
    let running = jobs.iter().filter(|j| j.status == "running" || j.status == "queued").count()
        + tools.iter().filter(|t| t.status == "running" || t.status == "queued").count();

    Json(serde_json::json!({
        "ok": true,
        "generated_at": now,
        "deploy_manifest": manifest,
        "autopilot": autopilot,
        "today_summary": {
            "fb_jobs_24h": fb24,
            "leads_24h": leads24,
            "tool_jobs_24h": tools24,
            "running": running,
            "attention_count": attention_items.len(),
            "persist_error_count": persist_errors.len(),
        },
        "attention_items": attention_items,
    }))
}

// ---------- bộ nhóm mục tiêu lưu sẵn (Group Presets) ----------
#[derive(Clone, Serialize, Deserialize)]
struct GroupSet {
    id: String,
    name: String,
    #[serde(default)]
    filter: String,
    links_text: String,
    created: u64,
}

fn group_sets_file() -> PathBuf {
    data_dir().join("group_sets.json")
}

fn default_group_sets() -> Vec<GroupSet> {
    vec![
        GroupSet {
            id: "preset-heysoft-core".into(),
            name: "💻 HeySoft · Bộ 4 nhóm Web / App / AI / ERP (Bài viết · 3 ngày)".into(),
            filter: "heysoft".into(),
            links_text: "https://www.facebook.com/groups/889225739554684\nhttps://www.facebook.com/groups/293243112049270\nhttps://www.facebook.com/groups/863865008743750\nhttps://www.facebook.com/groups/thietkewebvietnam".into(),
            created: now_s(),
        },
        GroupSet {
            id: "preset-heybay-core".into(),
            name: "✈️ HeyBay · Nhóm Du lịch / Du học / XKLĐ Châu Âu (Thành viên)".into(),
            filter: "heybay".into(),
            links_text: "https://www.facebook.com/groups/26514454904843150".into(),
            created: now_s(),
        },
    ]
}

fn load_group_sets() -> Vec<GroupSet> {
    match std::fs::read_to_string(group_sets_file())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<GroupSet>>(&s).ok())
    {
        Some(v) => v,
        None => {
            let def = default_group_sets();
            save_group_sets(&def);
            def
        }
    }
}

fn save_group_sets(list: &[GroupSet]) {
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(group_sets_file(), s);
    }
}

async fn api_group_sets() -> Json<Vec<GroupSet>> {
    Json(load_group_sets())
}

#[derive(Deserialize)]
struct CreateGroupSetReq {
    name: String,
    #[serde(default)]
    filter: String,
    links_text: String,
}

async fn api_create_group_set(Json(req): Json<CreateGroupSetReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let name = req.name.trim().to_string();
    let links: Vec<String> = req.links_text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    if name.is_empty() || links.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Cần nhập tên bộ nhóm và ít nhất 1 link nhóm".into()));
    }
    let mut list = load_group_sets();
    let id = format!("gset-{}", now_s());
    list.push(GroupSet {
        id: id.clone(),
        name,
        filter: if req.filter.is_empty() { "heysoft".into() } else { req.filter },
        links_text: links.join("\n"),
        created: now_s(),
    });
    save_group_sets(&list);
    Ok(Json(serde_json::json!({"ok": true, "id": id})))
}

async fn api_delete_group_set(Path(id): Path<String>) -> Json<serde_json::Value> {
    let mut list = load_group_sets();
    list.retain(|x| x.id != id);
    save_group_sets(&list);
    Json(serde_json::json!({"ok": true}))
}

// ---------- sức khỏe hệ thống (RAM / Disk / Accounts / Sheet) ----------
async fn api_system(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let mut mem_total_mb = 0u64;
    let mut mem_avail_mb = 0u64;
    if let Ok(txt) = std::fs::read_to_string("/proc/meminfo") {
        for ln in txt.lines() {
            if let Some(rest) = ln.strip_prefix("MemTotal:") {
                mem_total_mb = rest.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) / 1024;
            } else if let Some(rest) = ln.strip_prefix("MemAvailable:") {
                mem_avail_mb = rest.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) / 1024;
            }
        }
    }
    let mut disk_used_pct = 0u64;
    let mut disk_avail_gb = 0.0f64;
    if let Ok(o) = Command::new("df").args(["-B1", "/home/ethan"]).output().await {
        let s = String::from_utf8_lossy(&o.stdout);
        if let Some(line) = s.lines().nth(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 5 {
                let avail_b = cols[3].parse::<f64>().unwrap_or(0.0);
                disk_avail_gb = (avail_b / 1_073_741_824.0 * 10.0).round() / 10.0;
                disk_used_pct = cols[4].trim_end_matches('%').parse::<u64>().unwrap_or(0);
            }
        }
    }
    let all_p = profiles();
    let logged_in = all_p.iter().filter(|p| profile_cookie_info(&p.dir).0).count();
    let proxies_set = load_proxies().len();
    let running_fb = st.jobs.lock().await.iter().filter(|j| j.status == "running" || j.status == "queued").count();
    let running_tools = st.tools.lock().await.iter().filter(|t| t.status == "running" || t.status == "queued").count();
    let gs = load_gsheet_cfg();
    let dd = load_dedup_index();
    let persist_errors: Vec<PersistErrorRecord> = st.persist_errors.lock().await.values().cloned().collect();
    let auth_configured = read_panel_token().is_ok();
    let deploy_manifest = read_deploy_manifest(&data_dir());
    Json(serde_json::json!({
        "mem_total_mb": mem_total_mb,
        "mem_used_mb": mem_total_mb.saturating_sub(mem_avail_mb),
        "mem_avail_mb": mem_avail_mb,
        "disk_avail_gb": disk_avail_gb,
        "disk_used_pct": disk_used_pct,
        "profiles_total": all_p.len(),
        "profiles_ready": logged_in,
        "proxies_set": proxies_set,
        "running_jobs": running_fb + running_tools,
        "gsheet_configured": gs.is_configured(),
        "gsheet_fb_tab": gs.fb_sheet_name,
        "gsheet_web_tab": gs.web_sheet_name,
        "dedup_enabled": dd.enabled,
        "dedup_seen_total": dd.seen_posts.len() + dd.seen_phones.len() + dd.seen_domains.len(),
        "dedup_blocked_total": dd.total_blocked,
        "auth_configured": auth_configured,
        "auth_fail_closed": true,
        "persist_errors": persist_errors,
        "deploy_manifest": deploy_manifest,
        "panel_build": {
            "pkg_version": env!("CARGO_PKG_VERSION"),
            "pid": std::process::id(),
        },
        "state_file_owners": {
            "jobs.json": "marketing-suite-panel",
            "tools.json": "marketing-suite-panel",
            "seeds.json": "marketing-suite-panel",
            "campaigns.json": "marketing-suite-panel",
            "schedules.json": "marketing-suite-panel",
            "heybay-autopilot.json": "heybay_autopilot.py",
            "comment-delivery-ledger.json": "comment_delivery_ledger.py + warm-engage (flock)",
            "profile-sessions.json": "profile_session_lock.py + panel (flock)"
        },
    }))
}

// ---------- hệ thống chống trùng data toàn cục (4 lớp) ----------
#[derive(Clone, Serialize, Deserialize)]
struct DedupIndex {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default = "default_true")]
    dedup_by_post_url: bool,
    #[serde(default = "default_true")]
    dedup_by_phone: bool,
    #[serde(default = "default_true")]
    dedup_by_content: bool,
    #[serde(default = "default_true")]
    dedup_by_domain: bool,
    #[serde(default)]
    seen_posts: HashSet<String>,
    #[serde(default)]
    seen_phones: HashSet<String>,
    #[serde(default)]
    seen_fps: HashSet<String>,
    #[serde(default)]
    seen_domains: HashSet<String>,
    #[serde(default)]
    seen_msts: HashSet<String>,
    #[serde(default)]
    seen_company_names: HashSet<String>,
    #[serde(default)]
    seen_emails: HashSet<String>,
    #[serde(default)]
    total_blocked: u64,
    #[serde(default)]
    last_updated: u64,
}

impl Default for DedupIndex {
    fn default() -> Self {
        Self {
            enabled: true,
            dedup_by_post_url: true,
            dedup_by_phone: true,
            dedup_by_content: true,
            dedup_by_domain: true,
            seen_posts: HashSet::new(),
            seen_phones: HashSet::new(),
            seen_fps: HashSet::new(),
            seen_domains: HashSet::new(),
            seen_msts: HashSet::new(),
            seen_company_names: HashSet::new(),
            seen_emails: HashSet::new(),
            total_blocked: 0,
            last_updated: 0,
        }
    }
}

fn dedup_file() -> PathBuf {
    data_dir().join("dedup_index.json")
}
fn load_dedup_index() -> DedupIndex {
    std::fs::read_to_string(dedup_file())
        .ok()
        .and_then(|s| serde_json::from_str::<DedupIndex>(&s).ok())
        .unwrap_or_default()
}
fn save_dedup_index(idx: &DedupIndex) {
    if let Ok(s) = serde_json::to_string(idx) {
        let _ = std::fs::write(dedup_file(), s);
    }
}

fn dedup_norm_post_key(url: &str) -> String {
    let s = url.trim();
    if s.is_empty() {
        return String::new();
    }
    for marker in ["/posts/", "/permalink/", "multi_permalinks=", "story_fbid=", "fbid="] {
        if let Some(pos) = s.find(marker) {
            let rest = &s[pos + marker.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 6 {
                return format!("pid:{digits}");
            }
        }
    }
    s.split(['?', '#']).next().unwrap_or(s).trim_end_matches('/').to_ascii_lowercase()
}

fn dedup_norm_phone(raw: &str) -> String {
    let d: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let d = if d.starts_with("840") && d.len() == 12 {
        format!("0{}", &d[3..])
    } else if d.starts_with("84") && (d.len() == 11 || d.len() == 12) {
        format!("0{}", &d[2..])
    } else {
        d
    };
    if d.len() >= 9 && d.len() <= 11 { d } else { String::new() }
}

fn dedup_all_phones(r: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push_raw = |s: &str| {
        for part in s.split([',', ';', '|', '\n', '/']) {
            let np = dedup_norm_phone(part);
            if !np.is_empty() && !out.contains(&np) {
                out.push(np);
            }
        }
    };
    for key in ["phones", "contacts", "mobiles", "others", "phone"] {
        if let Some(val) = r.get(key) {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        push_raw(s);
                    }
                }
            } else if let Some(s) = val.as_str() {
                push_raw(s);
            }
        }
    }
    out
}

fn dedup_all_emails(r: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in ["emails", "email"] {
        if let Some(val) = r.get(key) {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        let lo = s.trim().to_ascii_lowercase();
                        if lo.contains('@') && !out.contains(&lo) { out.push(lo); }
                    }
                }
            } else if let Some(s) = val.as_str() {
                for p in s.split([',', ';', ' ', '|']) {
                    let lo = p.trim().to_ascii_lowercase();
                    if lo.contains('@') && !out.contains(&lo) { out.push(lo); }
                }
            }
        }
    }
    out
}

fn fold_vn_char(c: char) -> char {
    match c {
        'à'|'á'|'ạ'|'ả'|'ã'|'â'|'ầ'|'ấ'|'ậ'|'ẩ'|'ẫ'|'ă'|'ằ'|'ắ'|'ặ'|'ẳ'|'ẵ'|'À'|'Á'|'Ạ'|'Ả'|'Ã'|'Â'|'Ầ'|'Ấ'|'Ậ'|'Ẩ'|'Ẫ'|'Ă'|'Ằ'|'Ắ'|'Ặ'|'Ẳ'|'Ẵ' => 'a',
        'è'|'é'|'ẹ'|'ẻ'|'ẽ'|'ê'|'ề'|'ế'|'ệ'|'ể'|'ễ'|'È'|'É'|'Ẹ'|'Ẻ'|'Ẽ'|'Ê'|'Ề'|'Ế'|'Ệ'|'Ể'|'Ễ' => 'e',
        'ì'|'í'|'ị'|'ỉ'|'ĩ'|'Ì'|'Í'|'Ị'|'Ỉ'|'Ĩ' => 'i',
        'ò'|'ó'|'ọ'|'ỏ'|'õ'|'ô'|'ồ'|'ố'|'ộ'|'ổ'|'ỗ'|'ơ'|'ờ'|'ớ'|'ợ'|'ở'|'ỡ'|'Ò'|'Ó'|'Ọ'|'Ỏ'|'Õ'|'Ô'|'Ồ'|'Ố'|'Ộ'|'Ổ'|'Ỗ'|'Ơ'|'Ờ'|'Ớ'|'Ợ'|'Ở'|'Ỡ' => 'o',
        'ù'|'ú'|'ụ'|'ủ'|'ũ'|'ư'|'ừ'|'ứ'|'ự'|'ử'|'ữ'|'Ù'|'Ú'|'Ụ'|'Ủ'|'Ũ'|'Ư'|'Ừ'|'Ứ'|'Ự'|'Ử'|'Ữ' => 'u',
        'ỳ'|'ý'|'ỵ'|'ỷ'|'ỹ'|'Ỳ'|'Ý'|'Ỵ'|'Ỷ'|'Ỹ' => 'y',
        'đ'|'Đ' => 'd',
        _ => c.to_ascii_lowercase(),
    }
}

fn dedup_strip_vn(raw: &str) -> String {
    raw.replace('\u{00a0}', " ").chars().map(fold_vn_char).collect()
}

fn dedup_text_fp(raw: &str) -> String {
    let norm = dedup_strip_vn(raw);
    let head_len = norm.char_indices().nth(180).map(|(i, _)| i).unwrap_or(norm.len());
    let head = &norm[..head_len];
    let mut body = norm.as_str();
    if let Some(dot) = head.find('·') {
        if dot < 90 {
            let after_dot = &head[dot + '·'.len_utf8()..];
            let mut end_rel = 0usize;
            for u in [
                " phut", " gio", " ngay", " tuan", " thang", " nam",
                " min", " mins", " hr", " hrs", " hour", " hours", " day", " days", " week", " weeks",
                "vua xong", "just now", "hom qua", "hom kia", "yesterday",
            ] {
                if let Some(p) = after_dot.find(u) {
                    if p < 40 {
                        end_rel = end_rel.max(p + u.len());
                    }
                }
            }
            if end_rel > 0 {
                let abs_pos = dot + '·'.len_utf8() + end_rel;
                let mut rest = norm[abs_pos..].trim_start_matches([' ', '·', '\n', '\r', '\t']);
                if let Some(r2) = rest.strip_prefix("theo doi") {
                    rest = r2.trim_start_matches([' ', '·', '\n', '\r', '\t']);
                } else if let Some(r2) = rest.strip_prefix("follow") {
                    rest = r2.trim_start_matches([' ', '·', '\n', '\r', '\t']);
                }
                body = rest;
            } else if let Some(nl) = after_dot.find('\n') {
                body = norm[dot + '·'.len_utf8() + nl + 1..].trim();
            }
        }
    }
    let mut out = String::with_capacity(70);
    for c in body.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            if out.len() >= 70 {
                break;
            }
        }
    }
    out
}

fn dedup_norm_domain(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    if s.starts_with("mst-") { return String::new(); }
    if let Some(rest) = s.strip_prefix("https://") { s = rest.to_string(); }
    else if let Some(rest) = s.strip_prefix("http://") { s = rest.to_string(); }
    if let Some(rest) = s.strip_prefix("www.") { s = rest.to_string(); }
    let d = s.split(['/', '?', '#']).next().unwrap_or("").trim().to_string();
    if matches!(d.as_str(), "" | "ctymoi.com" | "masothue.com" | "tratencongty.com" | "yellowpages.vn" | "hosocongty.vn" | "facebook.com" | "fb.com") {
        String::new()
    } else {
        d
    }
}

fn dedup_norm_company_name(raw: &str) -> String {
    let clean: String = dedup_strip_vn(raw).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if clean.len() >= 8 { clean } else { String::new() }
}

fn dedup_norm_mst(raw: &str) -> String {
    let d: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() >= 10 && d.len() <= 13 { d } else { String::new() }
}

fn merge_gsheet_ledger_into(idx: &mut DedupIndex) {
    let lp = data_dir().join("gsheet_ledger.json");
    let Ok(raw) = std::fs::read_to_string(&lp) else { return; };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { return; };
    let add_arr = |key: &str, set: &mut HashSet<String>| {
        if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
            for it in arr {
                if let Some(s) = it.as_str() {
                    if !s.is_empty() { set.insert(s.to_string()); }
                }
            }
        }
    };
    add_arr("fb_posts", &mut idx.seen_posts);
    add_arr("fb_phones", &mut idx.seen_phones);
    add_arr("web_phones", &mut idx.seen_phones);
    add_arr("fb_fps", &mut idx.seen_fps);
    add_arr("web_domains", &mut idx.seen_domains);
    add_arr("web_msts", &mut idx.seen_msts);
    add_arr("web_names", &mut idx.seen_company_names);
    add_arr("web_emails", &mut idx.seen_emails);
}

async fn dedup_fb_job_outputs(st: &Arc<AppState>, job_id: &str) -> (usize, usize, String) {
    let mut idx = load_dedup_index();
    if !idx.enabled {
        return (0, 0, "đang tắt chống trùng toàn hệ thống".into());
    }
    merge_gsheet_ledger_into(&mut idx);
    let groups_meta: Vec<(usize, String)> = {
        let jobs = st.jobs.lock().await;
        let Some(j) = jobs.iter().find(|j| j.id == job_id) else { return (0, 0, String::new()); };
        j.groups.iter().enumerate().map(|(i, g)| (i, g.out_dir.clone())).collect()
    };

    let mut total_kept = 0usize;
    let mut total_removed = 0usize;
    for (gi, out_dir) in groups_meta {
        if out_dir.is_empty() { continue; }
        let p = PathBuf::from(&out_dir).join("leads_filtered.json");
        let Ok(raw) = std::fs::read_to_string(&p) else { continue; };
        let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else { continue; };
        if rows.is_empty() { continue; }
        let raw_bak = PathBuf::from(&out_dir).join("leads_raw_before_dedup.json");
        if !raw_bak.exists() {
            let _ = std::fs::write(&raw_bak, &raw);
        }
        let mut kept: Vec<serde_json::Value> = Vec::new();
        let mut removed = 0usize;
        for r in rows {
            let post_u = r.get("post_url").or_else(|| r.get("link")).and_then(|x| x.as_str()).unwrap_or("");
            let pk = dedup_norm_post_key(post_u);
            let phs = dedup_all_phones(&r);
            let fp = dedup_text_fp(r.get("text").and_then(|x| x.as_str()).unwrap_or(""));
            let is_dup = (idx.dedup_by_post_url && !pk.is_empty() && idx.seen_posts.contains(&pk))
                || (idx.dedup_by_phone && phs.iter().any(|ph| idx.seen_phones.contains(ph)))
                || (idx.dedup_by_content && fp.len() >= 20 && idx.seen_fps.contains(&fp));
            if is_dup {
                removed += 1;
            } else {
                if !pk.is_empty() { idx.seen_posts.insert(pk); }
                for ph in phs { idx.seen_phones.insert(ph); }
                if fp.len() >= 20 { idx.seen_fps.insert(fp); }
                kept.push(r);
            }
        }
        total_kept += kept.len();
        total_removed += removed;
        if let Ok(s) = serde_json::to_string_pretty(&kept) {
            let _ = std::fs::write(&p, s);
        }
        let klen = kept.len();
        set_group(st, job_id, gi, move |g| {
            g.leads = klen;
            g.dups_removed = removed;
        })
        .await;
    }
    idx.total_blocked += total_removed as u64;
    idx.last_updated = now_s();
    save_dedup_index(&idx);
    let msg = format!("kho nhớ: {} bài · {} SĐT · {} vân tay nội dung", idx.seen_posts.len(), idx.seen_phones.len(), idx.seen_fps.len());
    (total_kept, total_removed, msg)
}

fn dedup_web_tool_outputs(out_dir: &PathBuf) -> (usize, usize) {
    let mut idx = load_dedup_index();
    if !idx.enabled || !idx.dedup_by_domain {
        return (0, 0);
    }
    merge_gsheet_ledger_into(&mut idx);
    let p = out_dir.join("leads.jsonl");
    let Ok(raw) = std::fs::read_to_string(&p) else { return (0, 0); };
    let bak = out_dir.join("leads_raw_before_dedup.jsonl");
    if !bak.exists() {
        let _ = std::fs::write(&bak, &raw);
    }
    let mut kept_lines: Vec<String> = Vec::new();
    let mut removed = 0usize;
    for line in raw.lines() {
        if line.trim().is_empty() { continue; }
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
            let dom = dedup_norm_domain(v.get("website").or_else(|| v.get("domain")).or_else(|| v.get("source_url")).and_then(|x| x.as_str()).unwrap_or(""));
            let mst = dedup_norm_mst(v.get("tax_code").and_then(|x| x.as_str()).unwrap_or(""));
            let cname = dedup_norm_company_name(v.get("company_name").and_then(|x| x.as_str()).unwrap_or(""));
            let phs = dedup_all_phones(&v);
            let ems = dedup_all_emails(&v);
            let is_dup = (!dom.is_empty() && idx.seen_domains.contains(&dom))
                || (!mst.is_empty() && idx.seen_msts.contains(&mst))
                || (!cname.is_empty() && idx.seen_company_names.contains(&cname))
                || (idx.dedup_by_phone && phs.iter().any(|ph| idx.seen_phones.contains(ph)))
                || ems.iter().any(|e| idx.seen_emails.contains(e));
            if is_dup {
                removed += 1;
            } else {
                if !dom.is_empty() { idx.seen_domains.insert(dom); }
                if !mst.is_empty() { idx.seen_msts.insert(mst); }
                if !cname.is_empty() { idx.seen_company_names.insert(cname); }
                for ph in phs { idx.seen_phones.insert(ph); }
                for e in ems { idx.seen_emails.insert(e); }
                kept_lines.push(line.to_string());
            }
        }
    }
    if removed > 0 {
        let _ = std::fs::write(&p, kept_lines.join("\n") + "\n");
    }
    idx.total_blocked += removed as u64;
    idx.last_updated = now_s();
    save_dedup_index(&idx);
    (kept_lines.len(), removed)
}

async fn api_get_dedup() -> Json<serde_json::Value> {
    let d = load_dedup_index();
    Json(serde_json::json!({
        "enabled": d.enabled,
        "dedup_by_post_url": d.dedup_by_post_url,
        "dedup_by_phone": d.dedup_by_phone,
        "dedup_by_content": d.dedup_by_content,
        "dedup_by_domain": d.dedup_by_domain,
        "seen_posts": d.seen_posts.len(),
        "seen_phones": d.seen_phones.len(),
        "seen_fps": d.seen_fps.len(),
        "seen_domains": d.seen_domains.len(),
        "total_blocked": d.total_blocked,
        "last_updated": d.last_updated,
    }))
}

#[derive(Deserialize)]
struct SaveDedupReq {
    enabled: Option<bool>,
    dedup_by_post_url: Option<bool>,
    dedup_by_phone: Option<bool>,
    dedup_by_content: Option<bool>,
    dedup_by_domain: Option<bool>,
}

async fn api_save_dedup(Json(req): Json<SaveDedupReq>) -> Json<serde_json::Value> {
    let mut d = load_dedup_index();
    if let Some(v) = req.enabled { d.enabled = v; }
    if let Some(v) = req.dedup_by_post_url { d.dedup_by_post_url = v; }
    if let Some(v) = req.dedup_by_phone { d.dedup_by_phone = v; }
    if let Some(v) = req.dedup_by_content { d.dedup_by_content = v; }
    if let Some(v) = req.dedup_by_domain { d.dedup_by_domain = v; }
    d.last_updated = now_s();
    save_dedup_index(&d);
    Json(serde_json::json!({"ok": true}))
}

async fn api_rebuild_dedup(State(st): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let mut d = load_dedup_index();
    let jobs_snap: Vec<Job> = st.jobs.lock().await.clone();
    for j in &jobs_snap {
        for g in &j.groups {
            if g.out_dir.is_empty() { continue; }
            let p = PathBuf::from(&g.out_dir).join("leads_filtered.json");
            if let Ok(raw) = std::fs::read_to_string(&p) {
                if let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                    for r in rows {
                        let post_u = r.get("post_url").or_else(|| r.get("link")).and_then(|x| x.as_str()).unwrap_or("");
                        let pk = dedup_norm_post_key(post_u);
                        let phs = dedup_all_phones(&r);
                        let fp = dedup_text_fp(r.get("text").and_then(|x| x.as_str()).unwrap_or(""));
                        if !pk.is_empty() { d.seen_posts.insert(pk); }
                        for ph in phs { d.seen_phones.insert(ph); }
                        if fp.len() >= 20 { d.seen_fps.insert(fp); }
                    }
                }
            }
        }
    }
    let tools_snap: Vec<ToolJob> = st.tools.lock().await.clone();
    for t in &tools_snap {
        if (t.kind != "web" && t.kind != "company") || t.out_dir.is_empty() { continue; }
        if let Ok(raw) = std::fs::read_to_string(PathBuf::from(&t.out_dir).join("leads.jsonl")) {
            for line in raw.lines() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    let dom = dedup_norm_domain(v.get("website").or_else(|| v.get("domain")).or_else(|| v.get("source_url")).and_then(|x| x.as_str()).unwrap_or(""));
                    let mst = dedup_norm_mst(v.get("tax_code").and_then(|x| x.as_str()).unwrap_or(""));
                    let cname = dedup_norm_company_name(v.get("company_name").and_then(|x| x.as_str()).unwrap_or(""));
                    if !dom.is_empty() { d.seen_domains.insert(dom); }
                    if !mst.is_empty() { d.seen_msts.insert(mst); }
                    if !cname.is_empty() { d.seen_company_names.insert(cname); }
                    for ph in dedup_all_phones(&v) { d.seen_phones.insert(ph); }
                    for em in dedup_all_emails(&v) { d.seen_emails.insert(em); }
                }
            }
        }
    }
    merge_gsheet_ledger_into(&mut d);
    d.last_updated = now_s();
    save_dedup_index(&d);
    Json(serde_json::json!({
        "ok": true,
        "seen_posts": d.seen_posts.len(),
        "seen_phones": d.seen_phones.len(),
        "seen_fps": d.seen_fps.len(),
        "seen_domains": d.seen_domains.len(),
    }))
}

async fn api_clear_dedup() -> Json<serde_json::Value> {
    let mut d = load_dedup_index();
    d.seen_posts.clear();
    d.seen_phones.clear();
    d.seen_fps.clear();
    d.seen_domains.clear();
    d.seen_msts.clear();
    d.seen_company_names.clear();
    d.seen_emails.clear();
    d.total_blocked = 0;
    d.last_updated = now_s();
    save_dedup_index(&d);
    Json(serde_json::json!({"ok": true}))
}

// ---------- tự động đồng bộ Google Sheet (đa Tab: FB + Web) ----------
fn default_sheet_url() -> String {
    "https://docs.google.com/spreadsheets/d/18HZMAo8YEPj7xSahQ8oGW-3pV62HXR-VZc1r6mhB5DQ/edit?gid=1374643808#gid=1374643808".into()
}
fn default_sheet_name() -> String {
    "DATA FB CÀO".into()
}
fn default_sheet_gid() -> Option<i64> {
    Some(1374643808)
}
fn default_web_sheet_name() -> String {
    "DS data tương lai".into()
}
fn default_web_sheet_gid() -> Option<i64> {
    Some(0)
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize)]
struct GSheetConfig {
    #[serde(default = "default_sheet_url")]
    spreadsheet_url: String,
    #[serde(default = "default_sheet_name")]
    sheet_name: String,
    #[serde(default = "default_sheet_gid")]
    gid: Option<i64>,
    #[serde(default = "default_sheet_name")]
    fb_sheet_name: String,
    #[serde(default = "default_sheet_gid")]
    fb_gid: Option<i64>,
    #[serde(default = "default_web_sheet_name")]
    web_sheet_name: String,
    #[serde(default = "default_web_sheet_gid")]
    web_gid: Option<i64>,
    #[serde(default)]
    apps_script_url: String,
    #[serde(default)]
    webhook_url: String,
    #[serde(default)]
    webhook_secret: String,
    #[serde(default)]
    sa_json_path: String,
    #[serde(default = "default_true")]
    auto_sync_fb: bool,
    #[serde(default = "default_true")]
    auto_sync_web: bool,
}

impl Default for GSheetConfig {
    fn default() -> Self {
        Self {
            spreadsheet_url: default_sheet_url(),
            sheet_name: default_sheet_name(),
            gid: default_sheet_gid(),
            fb_sheet_name: default_sheet_name(),
            fb_gid: default_sheet_gid(),
            web_sheet_name: default_web_sheet_name(),
            web_gid: default_web_sheet_gid(),
            apps_script_url: String::new(),
            webhook_url: String::new(),
            webhook_secret: String::new(),
            sa_json_path: String::new(),
            auto_sync_fb: true,
            auto_sync_web: true,
        }
    }
}

impl GSheetConfig {
    fn is_configured(&self) -> bool {
        !self.apps_script_url.trim().is_empty()
            || !self.webhook_url.trim().is_empty()
            || (!self.sa_json_path.trim().is_empty() && std::path::Path::new(&self.sa_json_path).exists())
    }
}

fn gsheet_cfg_file() -> PathBuf {
    data_dir().join("gsheet.json")
}
fn gsheet_sa_file() -> PathBuf {
    data_dir().join("gsheet_sa.json")
}
fn gsheet_script_path() -> String {
    env_or("GSHEET_SYNC_PY", "/home/ethan/marketing-suite/gsheet_sync.py")
}
fn gsheet_code_gs_path() -> String {
    env_or("GSHEET_CODE_GS", "/home/ethan/marketing-suite/Code.gs")
}

fn extract_gid_from_url(url: &str) -> Option<i64> {
    let idx = url.find("gid=")?;
    let rest = &url[idx + 4..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i64>().ok()
}

fn mask_secret_url(u: &str) -> String {
    let s = u.trim();
    if s.len() <= 32 {
        return s.to_string();
    }
    let head: String = s.chars().take(28).collect();
    let tail: String = s.chars().rev().take(10).collect::<String>().chars().rev().collect();
    format!("{head}•••{tail}")
}

fn load_gsheet_cfg() -> GSheetConfig {
    std::fs::read_to_string(gsheet_cfg_file())
        .ok()
        .and_then(|s| serde_json::from_str::<GSheetConfig>(&s).ok())
        .unwrap_or_default()
}

fn save_gsheet_cfg(cfg: &GSheetConfig) {
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let f = gsheet_cfg_file();
        let _ = std::fs::write(&f, s);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
        }
    }
}

fn read_sa_email(sa_path: &str) -> String {
    if sa_path.is_empty() {
        return String::new();
    }
    std::fs::read_to_string(sa_path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("client_email").and_then(|x| x.as_str()).map(|x| x.to_string()))
        .unwrap_or_default()
}

async fn run_gsheet_python(input_file: Option<&PathBuf>, kind: &str, test_only: bool, max_age_days: Option<i64>) -> Result<serde_json::Value, String> {
    let cfg = load_gsheet_cfg();
    if !gsheet_cfg_file().exists() {
        save_gsheet_cfg(&cfg);
    }
    let mut cmd = Command::new("python3");
    cmd.arg(gsheet_script_path())
        .arg("--config")
        .arg(gsheet_cfg_file())
        .arg("--kind")
        .arg(kind);
    if let Some(d) = max_age_days {
        if d > 0 {
            cmd.arg("--max-age-days").arg(d.to_string());
        }
    }
    if test_only {
        cmd.arg("--test");
    } else if let Some(inp) = input_file {
        cmd.arg("--input").arg(inp);
    }
    let out = cmd.output().await.map_err(|e| format!("Không chạy được python3 gsheet_sync.py: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let parsed = serde_json::from_str::<serde_json::Value>(&stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "ok": false,
            "error": if !stdout.is_empty() { stdout.clone() } else { stderr.clone() }
        })
    });
    if out.status.success() && parsed.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        Ok(parsed)
    } else {
        let msg = parsed
            .get("error")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| if !stderr.is_empty() { stderr } else { "Đồng bộ Google Sheet thất bại".into() });
        Err(msg)
    }
}

async fn sync_fb_job_to_sheet(st: &Arc<AppState>, job_id: &str) -> Result<serde_json::Value, String> {
    let (leads, max_age) = {
        let jobs = st.jobs.lock().await;
        let j = jobs.iter().find(|j| j.id == job_id).ok_or_else(|| "Không tìm thấy lượt cào".to_string())?;
        let ma = if j.mode == "members" || j.filter == "heybay" {
            None
        } else {
            Some(if j.max_age_days > 0 { j.max_age_days } else { 2 })
        };
        (read_leads(j), ma)
    };
    if leads.is_empty() {
        return Ok(serde_json::json!({"ok": true, "added": 0, "skipped_dup": 0, "note": "Lượt cào chưa có lead sau lọc để đẩy"}));
    }
    let job_dir = data_dir().join("jobs").join(job_id);
    let _ = std::fs::create_dir_all(&job_dir);
    let payload_path = job_dir.join("gsheet_payload.json");
    let json_txt = serde_json::to_string(&leads).map_err(|e| e.to_string())?;
    tokio::fs::write(&payload_path, json_txt).await.map_err(|e| e.to_string())?;
    let res = run_gsheet_python(Some(&payload_path), "fb", false, max_age).await;
    let _ = tokio::fs::remove_file(&payload_path).await;
    res
}

async fn sync_web_tool_to_sheet(st: &Arc<AppState>, tool_id: &str) -> Result<serde_json::Value, String> {
    let out_dir = {
        let tools = st.tools.lock().await;
        let t = tools.iter().find(|t| t.id == tool_id).ok_or_else(|| "Không tìm thấy job web".to_string())?;
        if t.kind != "web" && t.kind != "company" {
            return Err("Chỉ hỗ trợ đồng bộ Google Sheet cho job Cào Web / Cào Công Ty".into());
        }
        t.out_dir.clone()
    };
    if out_dir.is_empty() {
        return Err("Job chưa có dữ liệu".into());
    }
    let mut leads: Vec<serde_json::Value> = Vec::new();
    if let Ok(raw) = tokio::fs::read_to_string(PathBuf::from(&out_dir).join("leads.jsonl")).await {
        for line in raw.lines() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                leads.push(v);
            }
        }
    }
    if leads.is_empty() {
        return Ok(serde_json::json!({"ok": true, "added": 0, "skipped_dup": 0, "note": "Chưa có lead web để đẩy"}));
    }
    let payload_path = PathBuf::from(&out_dir).join("gsheet_payload.json");
    let json_txt = serde_json::to_string(&leads).map_err(|e| e.to_string())?;
    tokio::fs::write(&payload_path, json_txt).await.map_err(|e| e.to_string())?;
    let res = run_gsheet_python(Some(&payload_path), "web", false, None).await;
    let _ = tokio::fs::remove_file(&payload_path).await;
    res
}

async fn api_get_gsheet() -> Json<serde_json::Value> {
    let cfg = load_gsheet_cfg();
    let sa_exists = !cfg.sa_json_path.is_empty() && std::path::Path::new(&cfg.sa_json_path).exists();
    let sa_email = if sa_exists { read_sa_email(&cfg.sa_json_path) } else { String::new() };
    Json(serde_json::json!({
        "spreadsheet_url": cfg.spreadsheet_url,
        "sheet_name": cfg.fb_sheet_name,
        "gid": cfg.fb_gid,
        "fb_sheet_name": cfg.fb_sheet_name,
        "fb_gid": cfg.fb_gid,
        "web_sheet_name": cfg.web_sheet_name,
        "web_gid": cfg.web_gid,
        "apps_script_set": !cfg.apps_script_url.trim().is_empty(),
        "apps_script_masked": mask_secret_url(&cfg.apps_script_url),
        "webhook_set": !cfg.webhook_url.trim().is_empty(),
        "webhook_masked": mask_secret_url(&cfg.webhook_url),
        "sa_configured": sa_exists,
        "sa_email": sa_email,
        "auto_sync_fb": cfg.auto_sync_fb,
        "auto_sync_web": cfg.auto_sync_web,
        "configured": cfg.is_configured(),
    }))
}

#[derive(Deserialize)]
struct SaveGSheetReq {
    spreadsheet_url: Option<String>,
    sheet_name: Option<String>,
    gid: Option<i64>,
    fb_sheet_name: Option<String>,
    fb_gid: Option<i64>,
    web_sheet_name: Option<String>,
    web_gid: Option<i64>,
    apps_script_url: Option<String>,
    clear_apps_script: Option<bool>,
    webhook_url: Option<String>,
    clear_webhook: Option<bool>,
    webhook_secret: Option<String>,
    sa_json_text: Option<String>,
    clear_sa: Option<bool>,
    auto_sync_fb: Option<bool>,
    auto_sync_web: Option<bool>,
}

async fn api_save_gsheet(Json(req): Json<SaveGSheetReq>) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let mut cfg = load_gsheet_cfg();
    if let Some(u) = req.spreadsheet_url {
        let t = u.trim().to_string();
        if !t.is_empty() {
            if let Some(g) = extract_gid_from_url(&t) {
                cfg.gid = Some(g);
                cfg.fb_gid = Some(g);
            }
            cfg.spreadsheet_url = t;
        }
    }
    if let Some(sn) = req.fb_sheet_name.or(req.sheet_name) {
        let t = sn.trim().to_string();
        if !t.is_empty() {
            cfg.sheet_name = t.clone();
            cfg.fb_sheet_name = t;
        }
    }
    if let Some(g) = req.fb_gid.or(req.gid) {
        cfg.gid = Some(g);
        cfg.fb_gid = Some(g);
    }
    if let Some(wn) = req.web_sheet_name {
        let t = wn.trim().to_string();
        if !t.is_empty() {
            cfg.web_sheet_name = t;
        }
    }
    if let Some(wg) = req.web_gid {
        cfg.web_gid = Some(wg);
    }
    if req.clear_apps_script == Some(true) {
        cfg.apps_script_url.clear();
    } else if let Some(u) = req.apps_script_url {
        let t = u.trim().to_string();
        if !t.is_empty() {
            cfg.apps_script_url = t;
        }
    }
    if req.clear_webhook == Some(true) {
        cfg.webhook_url.clear();
    } else if let Some(u) = req.webhook_url {
        let t = u.trim().to_string();
        if !t.is_empty() {
            cfg.webhook_url = t;
        }
    }
    if let Some(sec) = req.webhook_secret {
        cfg.webhook_secret = sec.trim().to_string();
    }
    if req.clear_sa == Some(true) {
        let _ = std::fs::remove_file(gsheet_sa_file());
        cfg.sa_json_path.clear();
    } else if let Some(sa_txt) = req.sa_json_text {
        let t = sa_txt.trim();
        if !t.is_empty() {
            let v: serde_json::Value = serde_json::from_str(t)
                .map_err(|_| (StatusCode::BAD_REQUEST, "Nội dung Service Account không phải JSON hợp lệ".to_string()))?;
            let email = v.get("client_email").and_then(|x| x.as_str()).unwrap_or("");
            let pkey = v.get("private_key").and_then(|x| x.as_str()).unwrap_or("");
            if email.is_empty() || !pkey.contains("PRIVATE KEY") {
                return Err((StatusCode::BAD_REQUEST, "JSON thiếu client_email hoặc private_key của Google Service Account".into()));
            }
            let sa_path = gsheet_sa_file();
            std::fs::write(&sa_path, t).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&sa_path, std::fs::Permissions::from_mode(0o600));
            }
            cfg.sa_json_path = sa_path.to_string_lossy().to_string();
        }
    }
    if let Some(b) = req.auto_sync_fb {
        cfg.auto_sync_fb = b;
    }
    if let Some(b) = req.auto_sync_web {
        cfg.auto_sync_web = b;
    }
    save_gsheet_cfg(&cfg);
    Ok(Json(serde_json::json!({
        "ok": true,
        "configured": cfg.is_configured(),
        "sa_email": read_sa_email(&cfg.sa_json_path),
    })))
}

async fn api_gsheet_code_gs() -> Response {
    let txt = std::fs::read_to_string(gsheet_code_gs_path())
        .unwrap_or_else(|_| "// Không tìm thấy file Code.gs trên máy chủ".into());
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/plain; charset=utf-8".parse().unwrap());
    (headers, txt).into_response()
}

async fn api_gsheet_test() -> Json<serde_json::Value> {
    match run_gsheet_python(None, "fb", true, None).await {
        Ok(v) => Json(v),
        Err(e) => Json(serde_json::json!({"ok": false, "error": e})),
    }
}

async fn api_job_sync_sheet(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Json<serde_json::Value> {
    match sync_fb_job_to_sheet(&st, &id).await {
        Ok(v) => {
            let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
            let dup = v.get("skipped_dup").and_then(|x| x.as_u64()).unwrap_or(0);
            push_log(&st, &id, format!("[Google Sheet] ✅ Đã đẩy tay +{added} dòng mới (bỏ qua {dup} trùng).")).await;
            st.persist().await;
            Json(v)
        }
        Err(e) => {
            push_log(&st, &id, format!("[Google Sheet] ❌ Đẩy lỗi: {e}")).await;
            Json(serde_json::json!({"ok": false, "error": e}))
        }
    }
}

async fn api_tool_sync_sheet(State(st): State<Arc<AppState>>, Path(id): Path<String>) -> Json<serde_json::Value> {
    match sync_web_tool_to_sheet(&st, &id).await {
        Ok(v) => {
            let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
            let dup = v.get("skipped_dup").and_then(|x| x.as_u64()).unwrap_or(0);
            tlog(&st, &id, format!("[Google Sheet] ✅ Đã đẩy tay +{added} đơn vị web (bỏ qua {dup} trùng).")).await;
            st.persist().await;
            Json(v)
        }
        Err(e) => {
            tlog(&st, &id, format!("[Google Sheet] ❌ Đẩy lỗi: {e}")).await;
            Json(serde_json::json!({"ok": false, "error": e}))
        }
    }
}

#[derive(Deserialize)]
struct NoQuery {
    #[serde(default)]
    token: Option<String>,
}

#[tokio::main]
async fn main() {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(dir.join("jobs"));
    let _ = std::fs::create_dir_all(dir.join("tools"));
    harden_sensitive_permissions(&dir);
    let (mut initial, _) = load_json_with_backup::<Vec<Job>>("jobs", &dir.join("jobs.json"));
    if recover_jobs_after_restart(&mut initial) > 0 {
        if let Err(e) = persist_json_atomic("jobs", &dir.join("jobs.json"), &initial, false) {
            eprintln!("[startup] {e}");
        }
    }
    let (mut initial_tools, _) = load_json_with_backup::<Vec<ToolJob>>("tools", &dir.join("tools.json"));
    if recover_tools_after_restart(&mut initial_tools) > 0 {
        if let Err(e) = persist_json_atomic("tools", &dir.join("tools.json"), &initial_tools, false) {
            eprintln!("[startup] {e}");
        }
    }
    let (initial_seeds, _) = load_json_with_backup::<Vec<SeedItem>>("seeds", &dir.join("seeds.json"));
    let (mut initial_camps, _) = load_json_with_backup::<Vec<Campaign>>("campaigns", &dir.join("campaigns.json"));
    let mut recovered_stuck = 0usize;
    let mut reattach_runs: Vec<(String, String)> = Vec::new();
    for c in &mut initial_camps {
        if c.status == "dang_dang" {
            let alive = !c.run_dir.is_empty()
                && std::fs::read_dir("/proc")
                    .ok()
                    .map(|rd| {
                        rd.flatten().any(|e| {
                            std::fs::read_to_string(e.path().join("cmdline"))
                                .map(|cl| cl.contains("seed-poster") && cl.contains(&c.run_dir))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
            if alive {
                reattach_runs.push((c.id.clone(), c.run_dir.clone()));
            } else {
                c.status = "da_duyet".into();
                c.run_state = "needs_post_check".into();
                recovered_stuck += 1;
            }
        }
    }
    if recovered_stuck > 0 {
        if let Err(e) = persist_json_atomic("campaigns", &dir.join("campaigns.json"), &initial_camps, false) {
            eprintln!("[startup] {e}");
        }
        println!("[startup] Đã tự giải kẹt {recovered_stuck} chiến dịch seeding từ dang_dang -> da_duyet (needs_post_check)");
    }
    let (initial_schedules, _) = load_json_with_backup::<Vec<Schedule>>("schedules", &dir.join("schedules.json"));
    let st = Arc::new(AppState {
        data_root: dir.clone(),
        jobs: Mutex::new(initial),
        tools: Mutex::new(initial_tools),
        seeds: Mutex::new(initial_seeds),
        campaigns: Mutex::new(initial_camps),
        schedules: Mutex::new(initial_schedules),
        persist_lock: Mutex::new(()),
        persist_errors: Mutex::new(HashMap::new()),
        running: Mutex::new(false),
        logins: Mutex::new(HashMap::new()),
        login_start: Mutex::new(()),
    });
    let st2 = st.clone();
    tokio::spawn(async move { runner_loop(st2).await });
    let st3 = st.clone();
    tokio::spawn(async move { tool_runner_loop(st3).await });
    let st4 = st.clone();
    tokio::spawn(async move { scheduler_loop(st4).await });
    tokio::spawn(async move { fanpage_watcher_loop().await });
    tokio::spawn(async move { inbox_hub_loop().await });
    for (cid, rdir) in reattach_runs {
        println!("[startup] Đã nối lại theo dõi lượt seeding đang chạy: {cid} ({rdir})");
        tokio::spawn(watch_seed_run(st.clone(), cid, rdir));
    }

    let app = Router::new()
        .route("/", get(index))
        .route("/api/profiles", get(api_profiles).post(api_create_profile))
        .route("/api/profiles/import", post(profile_import::import_profiles))
        .route("/assets/profile-import.js", get(profile_import::client_script))
        .route("/api/profiles/:id", delete(api_delete_profile))
        .route("/api/chrome-profiles/preview", post(api_chrome_profiles_preview))
        .route("/api/chrome-profiles/check-live", post(api_chrome_profiles_check_live))
        .route("/api/chrome-profiles/provision", post(api_chrome_profiles_provision))
        .route("/api/chrome-profiles/auto-login", post(api_chrome_profiles_auto_login))
        .route("/api/chrome-profiles/test-proxy", post(api_chrome_profiles_test_proxy))
        .route("/api/chrome-profiles/totp", post(api_chrome_profiles_totp))
        .route("/api/chrome-profiles/mail-code", post(api_chrome_profiles_mail_code))
        .route("/api/chrome-profiles/jobs", get(api_chrome_profiles_jobs))
        .route("/api/chrome-profiles/jobs/stop", post(api_chrome_profiles_stop_job))
        .route("/api/slots/board", get(api_slots_board))
        .route("/api/slots/sessions", get(api_slots_sessions))
        .route("/api/login/start", post(api_login_start))
        .route("/api/login/:profile/shot", get(api_login_shot))
        .route("/api/login/:profile/status", get(api_login_status))
        .route("/api/login/:profile/type", post(api_login_type))
        .route("/api/login/:profile/fill-vault", post(api_login_fill_vault))
        .route("/api/login/:profile/click", post(api_login_click))
        .route("/api/login/:profile/key", post(api_login_key))
        .route("/api/login/:profile/submit", post(api_login_submit))
        .route("/api/login/:profile/close", post(api_login_close))
        .route("/api/login/:profile/post-actions", post(api_login_post_actions))
        .route("/api/proxies", get(api_proxies).post(api_set_proxy))
        .route("/api/proxies/bulk", post(api_set_proxy_bulk))
        .route("/api/proxies/test", post(api_test_proxy))
        .route("/assets/genlogin-suite.js", get(api_genlogin_client_script))
        .route("/api/genlogin/overview", get(api_genlogin_overview))
        .route("/api/genlogin/settings", post(api_genlogin_settings_save))
        .route("/api/genlogin/proxies/bulk-add", post(api_genlogin_proxies_bulk_add))
        .route("/api/genlogin/proxies/check-all", post(api_genlogin_proxies_check_all))
        .route("/api/genlogin/proxies/meta", post(api_genlogin_proxies_meta))
        .route("/api/genlogin/proxies/assign", post(api_genlogin_proxies_assign))
        .route("/api/genlogin/cache/clear", post(api_genlogin_cache_clear))
        .route("/api/genlogin/bookmarks/seed", post(api_genlogin_bookmarks_seed))
        .route("/api/genlogin/extensions", post(api_genlogin_extensions))
        .route("/api/genlogin/accounts/meta", post(api_genlogin_account_meta))
        .route("/api/genlogin/accounts.csv", get(api_genlogin_accounts_csv))
        .route("/api/group-sets", get(api_group_sets).post(api_create_group_set))
        .route("/api/group-sets/:id", delete(api_delete_group_set))
        .route("/api/system", get(api_system))
        .route("/api/dedup", get(api_get_dedup).post(api_save_dedup))
        .route("/api/dedup/rebuild", post(api_rebuild_dedup))
        .route("/api/dedup/clear", post(api_clear_dedup))
        .route("/api/gsheet", get(api_get_gsheet).post(api_save_gsheet))
        .route("/api/gsheet/code-gs", get(api_gsheet_code_gs))
        .route("/api/gsheet/test", post(api_gsheet_test))
        .route("/api/jobs", get(api_jobs).post(api_create_job))
        .route("/api/jobs/:id", get(api_job))
        .route("/api/jobs/:id/stop", post(api_stop))
        .route("/api/jobs/:id/leads.csv", get(api_leads_csv))
        .route("/api/jobs/:id/heybay.csv", get(api_heybay_csv))
        .route("/api/jobs/:id/sync-sheet", post(api_job_sync_sheet))
        .route("/api/tools", get(api_tools).post(api_create_tool))
        .route("/api/tools/:id", get(api_tool))
        .route("/api/tools/:id/stop", post(api_tool_stop))
        .route("/api/tools/:id/file/:name", get(api_tool_file))
        .route("/api/tools/:id/view/report.html", get(api_tool_view_report))
        .route("/api/tools/:id/view/compare.html", get(api_tool_view_compare))
        .route("/api/tools/:id/sync-sheet", post(api_tool_sync_sheet))
        .route("/api/wp/config", get(api_wp_get_config).post(api_wp_save_config))
        .route("/api/wp/test", post(api_wp_test))
        .route("/api/wp/plan/:id", get(api_wp_plan))
        .route("/api/wp/apply", post(api_wp_apply))
        .route("/api/wp/backups", get(api_wp_backups))
        .route("/api/wp/rollback", post(api_wp_rollback))
        .route("/api/backlinks/sites", get(api_bl_sites_list).post(api_bl_sites_save))
        .route("/api/backlinks/sites/:id", delete(api_bl_sites_delete))
        .route("/api/backlinks/sites/:id/test", post(api_bl_sites_test))
        .route("/api/backlinks/publish", post(api_bl_publish))
        .route("/api/backlinks/articles", get(api_bl_articles))
        .route("/api/backlinks", get(api_bl_list).post(api_bl_add))
        .route("/api/backlinks/check", post(api_bl_check))
        .route("/api/backlinks/analytics", get(api_bl_analytics))
        .route("/api/backlinks/scan-site", post(api_bl_scan_site))
        .route("/api/backlinks/directory", get(api_bl_dir_list).post(api_bl_dir_add))
        .route("/api/backlinks/directory/:id", delete(api_bl_dir_delete))
        .route("/api/backlinks/export.csv", get(api_bl_export_csv))
        .route("/api/backlinks/:id", delete(api_bl_delete))
        .route("/api/backlinks/:id/history", get(api_bl_history))
        .route("/api/dashboard", get(api_dashboard))
        .route("/api/ops-overview", get(api_ops_overview))
        .route("/api/heybay/plan", get(api_heybay_plan))
        .route("/api/brands", get(api_brands))
        .route("/api/seeds", get(api_seeds).post(api_create_seed))
        .route("/api/seeds/upload", post(api_seed_upload))
        .route("/api/seeds/:id", delete(api_delete_seed))
        .route("/api/campaigns", get(api_campaigns).post(api_create_campaign))
        .route("/api/campaigns/:id", get(api_campaign).delete(api_campaign_delete))
        .route("/api/campaigns/:id/log", get(api_campaign_log))
        .route("/api/campaigns/:id/:action", post(api_campaign_set_status))
        .route("/api/campaigns/:id/queue.csv", get(api_campaign_csv))
        .route("/api/campaigns/:id/run", post(api_campaign_run))
        .route("/api/pool/fb", get(api_pool_fb))
        .route("/api/pool/ai", get(api_pool_ai).post(api_pool_ai_save))
        .route("/api/pool/ai/metrics", get(api_pool_ai_metrics))
        .route("/api/pool/ai/reset", post(api_pool_ai_reset))
        .route("/api/pool/ai/toggle", post(api_pool_ai_toggle))
        .route("/api/pool/ai/add", post(api_pool_ai_add))
        .route("/api/pool/ai/delete", post(api_pool_ai_delete))
        .route("/api/pool/ai/healthcheck", post(api_pool_ai_health))
        .route("/api/content/gen", post(api_content_gen))
        .route("/api/content/drafts", get(api_content_drafts).post(api_content_save))
        .route("/api/content/playbook", get(api_content_playbook_get).post(api_content_playbook_save))
        .route("/api/fanpage/state", get(api_fanpage_state))
        .route("/api/fanpage/pages", post(api_fanpage_upsert_page))
        .route("/api/fanpage/pages/:id", delete(api_fanpage_delete_page))
        .route("/api/fanpage/pages/:id/test", post(api_fanpage_test_page))
        .route("/api/fanpage/channels/:id/mode", post(api_fanpage_channel_mode))
        .route("/api/fanpage/channels/:id/checklist", get(api_fanpage_checklist_get).post(api_fanpage_checklist_post))
        .route("/api/fanpage/posts", post(api_fanpage_create_posts))
        .route("/api/fanpage/posts/:id/publish", post(api_fanpage_publish_post))
        .route("/api/fanpage/posts/:id", delete(api_fanpage_delete_post))
        .route("/api/fanpage/publish-parallel", post(api_fanpage_publish_parallel))
        .route("/api/fanpage/scheduler/:action", post(api_fanpage_scheduler))
        .route("/api/fanpage/upload", post(api_fanpage_upload))
        .route("/assets/fanpage-personal.js", get(fanpage_personal_js))
        .route("/assets/ops-canvas.js", get(ops_canvas_js))
        .route("/api/fanpage/personal/:resource", get(api_fanpage_personal_get).post(api_fanpage_personal_post))
        .route("/api/warm/state", get(api_warm_state))
        .route("/api/warm/plan", post(api_warm_plan))
        .route("/api/warm/run", post(api_warm_run))
        .route("/api/warm/auto-now", post(api_warm_auto_now))
        .route("/api/warm/stop", post(api_warm_stop))
        .route("/api/warm/comments", post(api_warm_comments))
        .route("/api/warm/shot/:idx", get(api_warm_shot))
        .route("/api/ui-prefs", get(api_ui_prefs_get).post(api_ui_prefs_save))
        .route("/api/groups/find", post(api_groups_find))
        .route("/api/groups/state", get(api_groups_state))
        .route("/api/groups/add-to-warm", post(api_groups_add_to_warm))
        .route("/api/farm/accounts", get(api_farm_accounts))
        .route("/api/farm/add", post(api_farm_add))
        .route("/api/farm/remove", post(api_farm_remove))
        .route("/api/farm/status", post(api_farm_status))
        .route("/api/farm/proxy", post(api_farm_proxy))
        .route("/api/farm/open", post(api_farm_open))
        .route("/api/farm/close", post(api_farm_close))
        .route("/api/farm/gate", post(api_farm_gate))
        .route("/api/farm/probe", post(api_farm_probe))
        .route("/api/farm/shot", post(api_farm_shot))
        .route("/api/farm/click", post(api_farm_click))
        .route("/api/farm/type", post(api_farm_type))
        .route("/api/farm/key", post(api_farm_key))
        .route("/api/campaigns/:id/item/:idx/:action", post(api_campaign_item_action))
        .route("/api/campaigns/:id/shot/:idx", get(api_campaign_shot))
        .route("/api/schedules", get(api_schedules).post(api_create_schedule))
        .route("/api/schedules/cleanup", post(api_schedules_cleanup))
        .route("/api/schedules/:id/toggle", post(api_schedule_toggle))
        .route("/api/schedules/:id/set-campaign", post(api_schedule_set_campaign))
        .route("/api/schedules/:id", delete(api_schedule_delete))
        .route("/api/share/coordinator", get(api_share_coordinator_board))
        .route("/api/comment-mode", get(api_comment_mode_get).post(api_comment_mode_post))
        .route("/api/ops-canvas", get(api_ops_canvas_get))
        .route("/api/share/verify-now", post(api_share_verify_now))
        .route("/api/warm/niche-groups/:profile", get(api_warm_niche_groups))
        .route("/api/fanpage/personal-auto-publish", post(api_personal_auto_publish))
        .route("/api/seeding/watchers", get(api_seed_watchers_list).post(api_seed_watchers_upsert))
        .route("/api/seeding/watchers/:id", delete(api_seed_watchers_delete))
        .route("/api/seeding/watchers/scan", post(api_seed_watchers_scan))
        .route("/api/account-blocks", get(api_account_blocks_get))
        .route("/api/account-blocks/clear", post(api_account_blocks_clear))
        .route("/api/inbox/state", get(api_inbox_state))
        .route("/api/inbox/scan", post(api_inbox_scan))
        .route("/api/inbox/reply", post(api_inbox_reply))
        .route("/api/inbox/ai-suggest", post(api_inbox_ai_suggest))
        .route("/api/inbox/hide-comment", post(api_inbox_hide_comment))
        .route("/api/inbox/open-browser", post(api_inbox_open_browser))
        .route("/api/inbox/mark", post(api_inbox_mark))
        .route("/api/inbox/settings", post(api_inbox_settings))
        .route("/api/smart-comment/state", get(api_smart_comment_state))
        .route("/api/smart-comment/add-guide", post(api_smart_comment_add_guide))
        .route("/api/smart-comment/delete-guide", post(api_smart_comment_delete_guide))
        .route("/api/smart-comment/test", post(api_smart_comment_test))
        // ---------- Chrome Extension Companion & 2-Way Bridge ----------
        .route("/api/ext/health", get(ext_bridge::api_ext_health))
        .route("/api/ext/token", get(ext_bridge::api_ext_token))
        .route("/api/ext/state", get(ext_bridge::api_ext_state))
        .route("/api/ext/sync", post(ext_bridge::api_ext_sync))
        .route("/api/ext/sessions/:id", delete(ext_bridge::api_ext_delete_session))
        .route("/api/ext/leads", post(ext_bridge::api_ext_push_leads))
        .route("/api/ext/leads/clear", post(ext_bridge::api_ext_clear_leads))
        .route("/api/ext/leads/sync-sheet", post(ext_bridge::api_ext_leads_sync_sheet))
        .route("/api/ext/leads.csv", get(ext_bridge::api_ext_leads_csv))
        .route("/api/ext/leads/:id", delete(ext_bridge::api_ext_delete_lead))
        .route("/api/ext/members", post(ext_bridge::api_ext_push_members))
        .route("/api/ext/members/clear", post(ext_bridge::api_ext_clear_members))
        .route("/api/ext/members.csv", get(ext_bridge::api_ext_members_csv))
        .route("/api/ext/members/:id", delete(ext_bridge::api_ext_delete_member))
        .route("/api/ext/groups-import", post(ext_bridge::api_ext_groups_import))
        .route("/api/ext/bridge/next", get(ext_bridge::api_ext_bridge_next))
        .route("/api/ext/bridge/enqueue", post(ext_bridge::api_ext_bridge_enqueue))
        .route("/api/ext/bridge/result", post(ext_bridge::api_ext_bridge_result))
        .route("/api/ext/bridge/:id", delete(ext_bridge::api_ext_bridge_delete))
        .route("/api/ext/fanpage-posts", get(ext_bridge::api_ext_fanpage_posts))
        .route("/api/ext/custom-ops", get(ext_bridge::api_ext_custom_ops_list).post(ext_bridge::api_ext_custom_ops_save))
        .route("/api/ext/custom-ops/:id", delete(ext_bridge::api_ext_custom_ops_delete))
        .layer(axum::extract::DefaultBodyLimit::max(14 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(st.clone(), auth))
        .with_state(st);
    let port: u16 = env_or("PORT", "3461").parse().unwrap_or(3461);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.expect("bind");
    println!("fb-crawler-panel listening on 127.0.0.1:{port}");
    axum::serve(listener, app).await.expect("serve");
}

// ---------- Tìm group theo từ khóa (group-finder) ----------
fn groups_work() -> PathBuf {
    data_dir().join("groups")
}
fn group_finder_bin() -> String {
    env_or("GROUP_FINDER_BIN", "/home/ethan/marketing-suite/group-finder")
}

#[derive(Deserialize)]
struct GroupsFindReq {
    profile: String,
    keywords: String,
    max_per_kw: Option<usize>,
    public_only: Option<bool>,
}

async fn api_groups_find(Json(req): Json<GroupsFindReq>) -> Json<serde_json::Value> {
    let Some(prof) = profiles().into_iter().find(|p| p.id == req.profile) else {
        return Json(serde_json::json!({"ok": false, "error": "Không tìm thấy profile"}));
    };
    let running = std::process::Command::new("pgrep")
        .arg("-f")
        .arg("marketing-suite/group-finder")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if running {
        return Json(serde_json::json!({"ok": false, "error": "Đang có lượt tìm đang chạy"}));
    }
    // Mục 1: dùng khóa phiên nguyên tử theo thư mục profile chuẩn hóa (bỏ hẳn pgrep -f theo substring!)
    let gf_job_id = format!("group-finder-{}-{}", prof.id, now_s());
    let gf_lock = match ProfileSessionGuard::acquire(&prof.dir, &gf_job_id, "group_finder", false) {
        Ok(g) => g,
        Err(msg) => {
            return Json(serde_json::json!({"ok": false, "error": "profile_busy", "message": msg}));
        }
    };
    if let Err(msg) = clean_stale_chrome_locks(&prof.dir) {
        release_lock_after_chrome_exit(gf_lock).await;
        return Json(serde_json::json!({"ok": false, "error": msg}));
    }
    let work = groups_work();
    let _ = std::fs::create_dir_all(&work);
    let log = match std::fs::File::create(work.join("run.log")) {
        Ok(f) => f,
        Err(e) => {
            release_lock_after_chrome_exit(gf_lock).await;
            return Json(serde_json::json!({"ok": false, "error": format!("Không tạo được log: {e}")}));
        }
    };
    let Ok(log2) = log.try_clone() else {
        release_lock_after_chrome_exit(gf_lock).await;
        return Json(serde_json::json!({"ok": false, "error": "Không clone được log"}));
    };
    // UI gửi mỗi dòng 1 từ khóa — engine nhận dạng phẩy
    let keywords = req.keywords.replace('\n', ",");
    let mut cmd = browser_command(&group_finder_bin());
    cmd.arg("--profile").arg(&prof.dir)
        .arg("--keywords").arg(&keywords)
        .arg("--work").arg(work.to_string_lossy().to_string())
        .arg("--max-per-kw").arg(req.max_per_kw.unwrap_or(40).to_string());
    if req.public_only.unwrap_or(true) {
        cmd.arg("--public-only");
    }
    let proxy = proxy_for(&prof.id);
    if !proxy.is_empty() {
        cmd.arg("--proxy").arg(&proxy);
    }
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(log2));
    cmd.process_group(0);
    match cmd.spawn() {
        Ok(mut child) => {
            if let Some(cpid) = child.id() {
                gf_lock.update_browser_pid(cpid);
            }
            tokio::spawn(async move {
                let _ = child.wait().await;
                release_lock_after_chrome_exit(gf_lock).await;
            });
            Json(serde_json::json!({"ok": true, "job_id": gf_job_id}))
        }
        Err(e) => {
            release_lock_after_chrome_exit(gf_lock).await;
            Json(serde_json::json!({"ok": false, "error": format!("Không chạy được group-finder: {e}")}))
        }
    }
}

async fn api_groups_state() -> Json<serde_json::Value> {
    let work = groups_work();
    let status: serde_json::Value = std::fs::read_to_string(work.join("status.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    let results: serde_json::Value = std::fs::read_to_string(work.join("results.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::json!([]));
    Json(serde_json::json!({"status": status, "results": results}))
}

#[derive(Deserialize)]
struct GroupsAddReq {
    refs: Vec<String>,
}

async fn api_groups_add_to_warm(Json(req): Json<GroupsAddReq>) -> Json<serde_json::Value> {
    let path = data_dir().join("warm").join("groups.txt");
    let existing: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let mut have: std::collections::HashSet<String> = existing.iter().cloned().collect();
    let mut all = existing.clone();
    let mut added = 0usize;
    for r in &req.refs {
        let r = r.trim().to_string();
        if !r.is_empty() && have.insert(r.clone()) {
            all.push(r);
            added += 1;
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut body = all.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    let _ = std::fs::write(&path, body);
    Json(serde_json::json!({"ok": true, "added": added, "total": all.len()}))
}

// ---------- Dàn acc Facebook (sidecar acc-manager, farm_api.py) ----------
fn farm_api(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    use std::io::Write as _;
    let script = env_or("FARM_API", "/home/ethan/marketing-suite/acc-manager/farm_api.py");
    let mut child = match std::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .env("ACCM_XVFB", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return serde_json::json!({"ok": false, "error": format!("Không chạy được farm_api: {e}")})
        }
    };
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(payload.to_string().as_bytes());
    }
    match child.wait_with_output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            let last = text.lines().last().unwrap_or("");
            serde_json::from_str(last).unwrap_or_else(|_| {
                let head: String = text.chars().take(200).collect();
                serde_json::json!({"ok": false, "error": format!("farm_api trả lạ: {head}")})
            })
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("farm_api lỗi: {e}")}),
    }
}

#[derive(Deserialize)]
struct FarmAccReq {
    acc_id: String,
}
#[derive(Deserialize)]
struct FarmAddReq {
    name: String,
    proxy: Option<String>,
    note: Option<String>,
}
#[derive(Deserialize)]
struct FarmStatusReq {
    acc_id: String,
    status: String,
}
#[derive(Deserialize)]
struct FarmProxyReq {
    acc_id: String,
    proxy: String,
}
#[derive(Deserialize)]
struct FarmGateReq {
    stop: bool,
}

static FARM_UPDATE_LOCK: Mutex<()> = Mutex::const_new(());

async fn api_farm_accounts() -> Json<serde_json::Value> {
    Json(farm_api("list", serde_json::json!({})))
}
async fn api_farm_add(Json(req): Json<FarmAddReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("add", serde_json::json!({"name": req.name, "proxy": req.proxy, "note": req.note})))
}
async fn api_farm_remove(Json(req): Json<FarmAccReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("remove", serde_json::json!({"acc_id": req.acc_id})))
}
async fn api_farm_status(Json(req): Json<FarmStatusReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("status", serde_json::json!({"acc_id": req.acc_id, "status": req.status})))
}
async fn api_farm_proxy(Json(req): Json<FarmProxyReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("proxy", serde_json::json!({"acc_id": req.acc_id, "proxy": req.proxy})))
}
async fn api_farm_open(Json(req): Json<FarmAccReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("open", serde_json::json!({"acc_id": req.acc_id})))
}
async fn api_farm_close(Json(req): Json<FarmAccReq>) -> Json<serde_json::Value> {
    let _guard = FARM_UPDATE_LOCK.lock().await;
    Json(farm_api("close", serde_json::json!({"acc_id": req.acc_id})))
}
async fn api_farm_gate(Json(req): Json<FarmGateReq>) -> Json<serde_json::Value> {
    Json(farm_api("gate", serde_json::json!({"stop": req.stop})))
}
async fn api_farm_probe(Json(req): Json<FarmAccReq>) -> Json<serde_json::Value> {
    Json(farm_api("probe", serde_json::json!({"acc_id": req.acc_id})))
}
async fn api_farm_shot(Json(req): Json<FarmAccReq>) -> Json<serde_json::Value> {
    Json(farm_api("shot", serde_json::json!({"acc_id": req.acc_id})))
}

#[derive(Deserialize)]
struct FarmClickReq {
    acc_id: String,
    x: f64,
    y: f64,
}
async fn api_farm_click(Json(req): Json<FarmClickReq>) -> Json<serde_json::Value> {
    Json(farm_api("click", serde_json::json!({"acc_id": req.acc_id, "x": req.x, "y": req.y})))
}

#[derive(Deserialize)]
struct FarmTypeReq {
    acc_id: String,
    text: String,
}
async fn api_farm_type(Json(req): Json<FarmTypeReq>) -> Json<serde_json::Value> {
    Json(farm_api("type", serde_json::json!({"acc_id": req.acc_id, "text": req.text})))
}

#[derive(Deserialize)]
struct FarmKeyReq {
    acc_id: String,
    key: String,
}
async fn api_farm_key(Json(req): Json<FarmKeyReq>) -> Json<serde_json::Value> {
    Json(farm_api("key", serde_json::json!({"acc_id": req.acc_id, "key": req.key})))
}

// ---------- Hộp thư & Phản hồi Bình luận Hợp nhất (Nick Clone CDP + 4 Fanpage Graph API) ----------
async fn run_inbox_hub_py(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    let script = env_or("INBOX_HUB_PY", "/home/ethan/marketing-suite/inbox_hub.py");
    let port = env_or("PORT", "3462");
    let out = tokio::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .arg(payload.to_string())
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .env("PORT", port)
        .output()
        .await;
    match out {
        Ok(o) => {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("{}");
            serde_json::from_str(last).unwrap_or_else(|_| {
                let err = String::from_utf8_lossy(&o.stderr);
                let head: String = format!("{txt} {err}").chars().take(240).collect();
                serde_json::json!({"ok": false, "error": format!("inbox_hub trả lỗi: {head}")})
            })
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("Không gọi được inbox_hub.py: {e}")}),
    }
}

async fn inbox_hub_loop() {
    // Khởi động: nạp nhanh hộp thư 4 Fanpage sau 12s
    tokio::time::sleep(std::time::Duration::from_secs(12)).await;
    let _ = run_inbox_hub_py("scan_fanpages", serde_json::json!({})).await;
    let mut tick: u64 = 0;
    loop {
        // Mỗi 3 phút (180s): quét nhanh 4 Fanpage qua Graph API (ẩn SĐT + tự động trả lời khách mới trong < 3 phút!)
        tokio::time::sleep(std::time::Duration::from_secs(180)).await;
        tick = tick.wrapping_add(1);
        let st = run_inbox_hub_py("state", serde_json::json!({})).await;
        let auto_on = st
            .get("settings")
            .and_then(|s| s.get("auto_scan_enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if !auto_on {
            continue;
        }
        // Mỗi ~60 phút (20 nhịp x 3 phút) trong khung 08:00-21:30: đảo quét luân phiên 1 Clone/IP + 4 Page
        // (giảm tần suất chuyển đổi acc trên cùng IP để hạn chế tối đa Facebook Check-IP)
        if tick % 20 == 0 && in_seeding_window(now_s()) {
            let _ = run_inbox_hub_py(
                "scan_async",
                serde_json::json!({"mode": "all", "background": true}),
            )
            .await;
        } else {
            let _ = run_inbox_hub_py(
                "scan_async",
                serde_json::json!({"mode": "fanpages", "background": true}),
            )
            .await;
        }
    }
}

async fn api_inbox_state() -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("state", serde_json::json!({})).await)
}
async fn api_inbox_scan(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("scan_async", payload).await)
}
async fn api_inbox_reply(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("reply", payload).await)
}
async fn api_inbox_ai_suggest(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("ai_suggest", payload).await)
}
async fn api_inbox_hide_comment(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("hide_comment", payload).await)
}
async fn api_inbox_open_browser(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("open_browser", payload).await)
}
async fn api_inbox_mark(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("mark", payload).await)
}
async fn api_inbox_settings(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_inbox_hub_py("settings", payload).await)
}

// ---------- AI Đọc bài · Xác định nhu cầu B2B · Kéo khách về HeyBay / Green Power ----------
async fn run_smart_comment_py(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    let script = env_or("SMART_COMMENTER_PY", "/home/ethan/marketing-suite/smart_commenter.py");
    let out = tokio::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .arg(payload.to_string())
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .output()
        .await;
    match out {
        Ok(o) => {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("{}");
            serde_json::from_str(last).unwrap_or_else(|_| serde_json::json!({"ok": false, "error": "smart_commenter lỗi định dạng"}))
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("Không gọi được smart_commenter.py: {e}")}),
    }
}

async fn api_smart_comment_state() -> Json<serde_json::Value> {
    Json(run_smart_comment_py("state", serde_json::json!({})).await)
}
async fn api_smart_comment_add_guide(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_smart_comment_py("add_guide", payload).await)
}
async fn api_smart_comment_delete_guide(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_smart_comment_py("delete_guide", payload).await)
}
async fn api_smart_comment_test(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_smart_comment_py("analyze_one", payload).await)
}

// ---------- Mục 1: Bảng 6 slot & danh sách khóa phiên đang hoạt động ----------
async fn run_profile_session_lock_py(cmd: &str) -> serde_json::Value {
    let script = env_or("PROFILE_LOCK_PY", "/home/ethan/marketing-suite/profile_session_lock.py");
    let out = tokio::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .output()
        .await;
    match out {
        Ok(o) => {
            let txt = String::from_utf8_lossy(&o.stdout);
            serde_json::from_str(txt.trim()).unwrap_or_else(|_| {
                serde_json::json!({"ok": false, "error": "profile_session_lock lỗi định dạng"})
            })
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("Không gọi được profile_session_lock.py: {e}")}),
    }
}

async fn api_slots_board() -> Json<serde_json::Value> {
    Json(run_profile_session_lock_py("board").await)
}

async fn api_slots_sessions() -> Json<serde_json::Value> {
    Json(run_profile_session_lock_py("sessions").await)
}

// ---------- Tạo Chrome kèm Proxy & Đăng nhập Facebook tự động ----------
static CHROME_PROVISION_LOCK: Mutex<()> = Mutex::const_new(());

async fn run_chrome_login_py(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    use tokio::io::AsyncWriteExt;
    let script = env_or("CHROME_LOGIN_PY", "/home/ethan/marketing-suite/chrome_proxy_login.py");
    let mut child = match tokio::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return serde_json::json!({"ok": false, "error": format!("Không gọi được chrome_proxy_login.py: {e}")});
        }
    };
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(payload.to_string().as_bytes()).await;
    }
    match child.wait_with_output().await {
        Ok(o) => {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("");
            if !last.is_empty() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(last) {
                    return v;
                }
            }
            let err = String::from_utf8_lossy(&o.stderr);
            let head: String = format!("{txt} {err}").chars().take(240).collect();
            serde_json::json!({"ok": false, "error": format!("chrome_proxy_login lỗi: {head}")})
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("Lỗi chờ chrome_proxy_login.py: {e}")}),
    }
}

async fn api_chrome_profiles_preview(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("preview", payload).await)
}

async fn api_chrome_profiles_check_live(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("check_live", payload).await)
}

async fn api_chrome_profiles_provision(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let _guard = CHROME_PROVISION_LOCK.lock().await;
    Json(run_chrome_login_py("provision", payload).await)
}

async fn api_chrome_profiles_auto_login(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let _guard = CHROME_PROVISION_LOCK.lock().await;
    Json(run_chrome_login_py("auto_login", payload).await)
}

async fn api_chrome_profiles_test_proxy(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("test_proxy", payload).await)
}

async fn api_chrome_profiles_totp(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("totp", payload).await)
}

async fn api_chrome_profiles_mail_code(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("mail_code", payload).await)
}

async fn api_chrome_profiles_jobs() -> Json<serde_json::Value> {
    Json(run_chrome_login_py("jobs", serde_json::json!({})).await)
}

async fn api_chrome_profiles_stop_job(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_chrome_login_py("stop_job", payload).await)
}

// ---------- GenLogin-grade Suite APIs (Antidetect lớp 2 · Proxy Manager · Cache · Bookmarks · Account Manager) ----------

async fn api_genlogin_client_script() -> impl IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../static/genlogin-suite.js"),
    )
}

async fn run_genlogin_guard_py(cmd: &str, payload: serde_json::Value) -> serde_json::Value {
    use tokio::io::AsyncWriteExt;
    let script = env_or("GENLOGIN_GUARD_PY", "/home/ethan/marketing-suite/genlogin_guard.py");
    let mut child = match tokio::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return serde_json::json!({"ok": false, "error": format!("Không gọi được genlogin_guard.py: {e}")});
        }
    };
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(payload.to_string().as_bytes()).await;
    }
    match child.wait_with_output().await {
        Ok(o) => {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or("");
            if !last.is_empty() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(last) {
                    return v;
                }
            }
            let err = String::from_utf8_lossy(&o.stderr);
            let head: String = format!("{txt} {err}").chars().take(240).collect();
            serde_json::json!({"ok": false, "error": format!("genlogin_guard lỗi: {head}")})
        }
        Err(e) => serde_json::json!({"ok": false, "error": format!("Lỗi chờ genlogin_guard.py: {e}")}),
    }
}

async fn api_genlogin_overview() -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("overview", serde_json::json!({})).await)
}

async fn api_genlogin_settings_save(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("settings_save", payload).await)
}

async fn api_genlogin_proxies_bulk_add(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("proxies_bulk_add", payload).await)
}

async fn api_genlogin_proxies_check_all(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("proxies_check_all", payload).await)
}

async fn api_genlogin_proxies_meta(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("proxies_meta", payload).await)
}

async fn api_genlogin_proxies_assign(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("proxies_assign", payload).await)
}

async fn api_genlogin_cache_clear(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("cache_clear", payload).await)
}

async fn api_genlogin_bookmarks_seed(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("bookmarks_seed", payload).await)
}

async fn api_genlogin_extensions(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("extensions", payload).await)
}

async fn api_genlogin_account_meta(Json(payload): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(run_genlogin_guard_py("account_meta", payload).await)
}

async fn api_genlogin_accounts_csv() -> impl IntoResponse {
    let script = env_or("GENLOGIN_GUARD_PY", "/home/ethan/marketing-suite/genlogin_guard.py");
    let out = tokio::process::Command::new("python3")
        .arg(&script)
        .arg("accounts_csv")
        .env("PANEL_DATA", data_dir().to_string_lossy().to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;
    let body = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => "\u{feff}Mã hồ sơ,Tên hiển thị\n".to_string(),
    };
    (
        [
            (axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (axum::http::header::CONTENT_DISPOSITION, "attachment; filename=\"genlogin-account-manager.csv\""),
        ],
        body,
    )
}



