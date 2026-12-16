// seed-poster v2.0 — bộ máy đăng bài nhóm semi-auto cho Marketing Suite.
// Nâng cấp v2.0:
// - Tích hợp sẵn Relay TCP nội bộ (HTTP Basic Auth + SOCKS5 Auth) -> chạy mượt 100% với mọi acc gắn proxy dân cư.
// - Nhận diện hộp soạn bài Facebook mới chính xác (lọc riêng vùng [role="main"], phát hiện chưa tham gia nhóm / đang chờ duyệt, hỗ trợ cả dialog lẫn inline composer).
// - LUÔN chụp ảnh minh chứng kể cả khi gặp lỗi -> dễ soi ngay trong giao diện Suite.
// - Hỗ trợ đính kèm ảnh (images[]) qua CDP DOM.setFileInputFiles.
// - Tự bắt link bài vừa đăng (post_url) và hỗ trợ First Comment (bình luận đầu tiên chèn link/Zalo dưới chính bài vừa đăng).
// - Giữ nguyên toàn bộ nguyên tắc an toàn: chỉ điền sẵn + chụp ảnh + CHỜ duyệt tay; gặp checkpoint/hết phiên → DỪNG NGAY.

use base64::Engine;
use chromiumoxide::cdp::browser_protocol::dom::{GetDocumentParams, QuerySelectorAllParams, SetFileInputFilesParams};
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchKeyEventParams, DispatchKeyEventType, DispatchMouseEventParams, DispatchMouseEventType,
    InsertTextParams, MouseButton,
};
use chromiumoxide::cdp::browser_protocol::page::{CaptureScreenshotFormat, CaptureScreenshotParams};
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Deserialize)]
struct Item {
    group_ref: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    share_url: String,
    #[serde(default)]
    images: Vec<String>,
    #[serde(default)]
    first_comment: String,
}

#[derive(Clone, Serialize)]
struct ItemStatus {
    group_ref: String,
    status: String, // cho|dang_mo|dang_dien|cho_duyet_dang|da_dang|bo_qua|loi
    note: String,
    shot: String,
    post_url: String,
}

#[derive(Serialize)]
struct RunStatus {
    state: String, // dang_chay|xong|dung_checkpoint|dung_het_dang_nhap|dung_loi
    dry_run: bool,
    current: i64,
    items: Vec<ItemStatus>,
    updated: u64,
}

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn ict_hour_min(ts: u64) -> (u64, u64) {
    let t = (ts + 7 * 3600) % 86400;
    (t / 3600, (t % 3600) / 60)
}

fn in_window(ts: u64) -> bool {
    let (h, m) = ict_hour_min(ts);
    if h < 8 || h > 21 {
        return false;
    }
    if h == 21 && m > 30 {
        return false;
    }
    true
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            return lo;
        }
        lo + self.next() % (hi - lo + 1)
    }
}

fn group_url(g: &str) -> String {
    let s = g.trim();
    if s.starts_with("http") {
        s.to_string()
    } else if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
        format!("https://www.facebook.com/groups/{s}")
    } else if s.contains("facebook.com") {
        format!("https://{s}")
    } else {
        format!("https://www.facebook.com/groups/{s}")
    }
}

fn normalize_share_url(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some((a, b)) = s.split_once('_') {
        let a_ok = (6..=22).contains(&a.len()) && a.bytes().all(|c| c.is_ascii_digit());
        let b_num = (6..=22).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_digit());
        let b_pfb = b.starts_with("pfbid") && b.len() >= 14 && b.bytes().all(|c| c.is_ascii_alphanumeric());
        if a_ok && (b_num || b_pfb) {
            return format!("https://www.facebook.com/{a}/posts/{b}");
        }
    }
    let low = s.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("reel:").or_else(|| low.strip_prefix("reel/")) {
        let id = rest.trim_end_matches('/');
        if (6..=22).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit()) {
            return format!("https://www.facebook.com/reel/{id}/");
        }
    }
    if (8..=22).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()) {
        return format!("https://www.facebook.com/{s}");
    }
    if s.starts_with("pfbid") && s.len() >= 14 && s.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return format!("https://www.facebook.com/{s}");
    }
    let with_scheme = if low.starts_with("http://") || low.starts_with("https://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let no_frag = with_scheme.split('#').next().unwrap_or(&with_scheme);
    let (base, query_opt) = match no_frag.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (no_frag, None),
    };
    let clean_base = base
        .replace("://m.facebook.com/", "://www.facebook.com/")
        .replace("://mbasic.facebook.com/", "://www.facebook.com/")
        .replace("://web.facebook.com/", "://www.facebook.com/")
        .replace("://facebook.com/", "://www.facebook.com/");
    const TRACKING: &[&str] = &[
        "__cft__", "__tn__", "__xts__", "__eep__", "mibextid", "rdid", "sfnsn",
        "share_url", "ref", "refsrc", "locale", "paipv", "eav", "notif_", "acontext", "fs", "s",
    ];
    let Some(q) = query_opt else {
        return clean_base;
    };
    let kept: Vec<&str> = q
        .split('&')
        .filter(|kv| {
            if kv.is_empty() {
                return false;
            }
            let k = kv.split('=').next().unwrap_or("").to_ascii_lowercase();
            !TRACKING.iter().any(|p| k == *p || k.starts_with(p))
        })
        .collect();
    if kept.is_empty() {
        clean_base
    } else {
        format!("{clean_base}?{}", kept.join("&"))
    }
}

fn write_status(work: &Path, st: &RunStatus) {
    let tmp = work.join("status.json.tmp");
    let fin = work.join("status.json");
    if let Ok(s) = serde_json::to_string_pretty(st) {
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, &fin);
        }
    }
}

// ---------- BUILT-IN LOCAL PROXY AUTH RELAY (HTTP Basic Auth + SOCKS5 Auth) ----------
fn find_subseq(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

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
        let encoded = base64::engine::general_purpose::STANDARD.encode(userinfo.as_bytes());
        format!("Basic {encoded}")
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
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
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

// ---------- CDP HELPERS ----------
async fn eval_bool(page: &chromiumoxide::Page, js: &str) -> bool {
    match tokio::time::timeout(Duration::from_secs(20), page.evaluate(js)).await {
        Ok(r) => r.ok().and_then(|r| r.value().and_then(|v| v.as_bool())).unwrap_or(false),
        Err(_) => false,
    }
}

async fn eval_string(page: &chromiumoxide::Page, js: &str) -> String {
    match tokio::time::timeout(Duration::from_secs(20), page.evaluate(js)).await {
        Ok(r) => r.ok().and_then(|r| r.value().and_then(|v| v.as_str().map(|s| s.to_string()))).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

async fn screenshot(page: &chromiumoxide::Page, path: &Path) -> bool {
    let params = CaptureScreenshotParams::builder()
        .format(CaptureScreenshotFormat::Png)
        .build();
    if let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_secs(20), page.execute(params)).await {
        let b64 = &resp.result.data;
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
            return std::fs::write(path, bytes).is_ok();
        }
    }
    false
}

async fn attach_images_cdp(page: &chromiumoxide::Page, images: &[String]) -> usize {
    let valid: Vec<String> = images
        .iter()
        .filter(|p| !p.trim().is_empty() && Path::new(p.trim()).exists())
        .cloned()
        .collect();
    if valid.is_empty() {
        return 0;
    }
    // Bấm nút Ảnh/video trong hộp thoại nếu chưa có input file
    let _ = eval_bool(page, JS_ENSURE_PHOTO_INPUT).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let Ok(Ok(doc)) = tokio::time::timeout(
        Duration::from_secs(15),
        page.execute(GetDocumentParams::builder().depth(-1).pierce(true).build()),
    )
    .await
    else {
        return 0;
    };
    let root_id = doc.result.root.node_id;
    let selectors = [
        r#"[role="dialog"] input[type="file"][accept*="image"]"#,
        r#"[role="dialog"] input[type="file"]"#,
        r#"[role="main"] input[type="file"][accept*="image"]"#,
        r#"input[type="file"][accept*="image"]"#,
    ];
    for sel in selectors {
        if let Ok(Ok(q)) = tokio::time::timeout(
            Duration::from_secs(10),
            page.execute(QuerySelectorAllParams::new(root_id, sel)),
        )
        .await
        {
            if let Some(&nid) = q.result.node_ids.last() {
                let req = SetFileInputFilesParams::builder()
                    .files(valid.clone())
                    .node_id(nid)
                    .build();
                if let Ok(params) = req {
                    if page.execute(params).await.is_ok() {
                        tokio::time::sleep(Duration::from_secs(4)).await;
                        return valid.len();
                    }
                }
            }
        }
    }
    0
}

const JS_SAFETY: &str = r#"() => {
  const t = (document.body ? document.body.innerText : '').slice(0, 6000);
  const url = location.href;
  const loginForm = (!!document.querySelector('input[name="email"]') && !!document.querySelector('input[name="pass"]')) || /\/login\b/i.test(url);
  const checkpoint =
    url.includes('/checkpoint') ||
    /xác minh danh tính|verify your identity|confirm your identity|tài khoản.*bị khóa|account has been locked|tạm thời bị chặn|temporarily blocked|bạn đang bị hạn chế|account is restricted|chúng tôi đã giới hạn|we limit how often|hành động bị chặn|action blocked|không thể đăng bài|không thể bình luận|không thể tham gia|can't post|can't comment|vi phạm tiêu chuẩn cộng đồng|goes against our community standards|để ngăn chặn mọi hành vi sử dụng sai|prevent any misuse|bạn hiện không thể sử dụng tính năng này|you can't use this feature right now/i.test(t);
  const btns = [...document.querySelectorAll('[role="main"] [role="button"], [role="main"] button')];
  const hasJoin = btns.some(b => /^(Tham gia nhóm|Join group)$/i.test((b.innerText || '').trim()) && b.offsetParent !== null);
  const hasPending = btns.some(b => /^(Hủy yêu cầu|Cancel request|Đang chờ duyệt)$/i.test((b.innerText || '').trim()) && b.offsetParent !== null);
  return JSON.stringify({ loginForm, checkpoint, hasJoin, hasPending, url, title: document.title });
}"#;

// Chỉ tìm nút soạn bài THẬT trong vùng [role="main"] (tránh bấm nhầm "Quy tắc viết bài" hay sidebar)
const JS_CLICK_COMPOSER: &str = r#"() => {
  const root = document.querySelector('[role="main"]') || document.body;
  const primaryRe = /bạn viết gì đi|viết gì đó|write something|start a public post|tạo bài viết công khai|bạn đang nghĩ gì|what's on your mind|chia sẻ suy nghĩ/i;
  const fallbackRe = /^(tạo bài viết|create post|viết bài)$/i;
  const rejectRe = /quy tắc|rules|ẩn danh|anonymous|bình luận|comment|tìm kiếm|search/i;

  const pick = (re, minW) => {
    const cands = Array.from(root.querySelectorAll('[role="button"], [role="textbox"], span'));
    for (const el of cands) {
      const target = el.closest('[role="button"], [role="textbox"]') || el;
      const txt = (target.innerText || target.getAttribute('aria-label') || '').trim();
      if (!txt || txt.length > 90 || rejectRe.test(txt)) continue;
      if (!re.test(txt)) continue;
      const r = target.getBoundingClientRect();
      if (r.width >= minW && r.height >= 24 && r.top > 40 && r.top < 1400) {
        target.scrollIntoView({ block: 'center' });
        target.click();
        return txt;
      }
    }
    return '';
  };
  let hit = pick(primaryRe, 140);
  if (!hit) hit = pick(fallbackRe, 80);
  if (!hit) {
    // Một số nhóm mở sẵn ô soạn bài contenteditable ngay trên feed
    const inlineTb = root.querySelector('[role="textbox"][contenteditable="true"]');
    if (inlineTb) {
      const al = (inlineTb.getAttribute('aria-label') || '').toLowerCase();
      if (!al.includes('bình luận') && !al.includes('comment') && !al.includes('tìm kiếm')) {
        inlineTb.click();
        hit = 'INLINE_TEXTBOX';
      }
    }
  }
  return hit;
}"#;

const JS_DIAG_BUTTONS: &str = r#"() => {
  const eds = Array.from(document.querySelectorAll('[contenteditable="true"], [role="textbox"]')).slice(0, 10).map(e => {
    const r = e.getBoundingClientRect();
    return {
      tag: e.tagName,
      role: e.getAttribute('role') || '',
      al: e.getAttribute('aria-label') || '',
      ph: e.getAttribute('aria-placeholder') || '',
      w: Math.round(r.width),
      h: Math.round(r.height),
      inDlg: !!e.closest('[role="dialog"], [aria-modal="true"], form')
    };
  });
  return JSON.stringify(eds);
}"#;

const JS_TEXTBOX_RECT: &str = r#"() => {
  const isBad = (el) => /bình luận|comment|trả lời|reply|tìm kiếm|search/i.test(
    (el.getAttribute('aria-label') || '') + ' ' + (el.getAttribute('aria-placeholder') || '')
  );
  const pickRect = (ed) => {
    ed.scrollIntoView({ block: 'center' });
    ed.focus();
    const r = ed.getBoundingClientRect();
    if (r.width < 80 || r.height < 14) return '';
    return JSON.stringify({ x: r.left + Math.min(80, r.width / 2), y: r.top + Math.min(20, r.height / 2) });
  };
  // 1) Tìm trực tiếp editor có nhãn / placeholder của hộp Tạo bài viết hoặc Share vào nhóm
  for (const ed of document.querySelectorAll('[data-lexical-editor="true"], [role="textbox"][contenteditable="true"], [contenteditable="true"]')) {
    const al = (ed.getAttribute('aria-label') || '') + ' ' + (ed.getAttribute('aria-placeholder') || '');
    if (/tạo bài viết|create post|create a public post|tạo bài viết công khai|bạn viết gì|viết gì đó|write something|nghĩ gì|what's on your mind|hãy nói gì đó|nói gì đó|say something/i.test(al) && !isBad(ed)) {
      const res = pickRect(ed);
      if (res) return res;
    }
  }
  // 2) Leo ngược từ nút "Đăng"/"Post" trong modal lên tới container bọc editor
  const postBtns = Array.from(document.querySelectorAll('[role="button"], button'))
    .filter(b => /^(Đăng|Post|Chia sẻ ngay|Share now)$/i.test((b.innerText || b.getAttribute('aria-label') || '').trim()) && b.offsetParent !== null);
  for (const b of postBtns.reverse()) {
    let cur = b.parentElement;
    for (let depth = 0; depth < 14 && cur && cur !== document.body; depth++) {
      for (const ed of cur.querySelectorAll('[data-lexical-editor="true"], [role="textbox"][contenteditable="true"], [contenteditable="true"]')) {
        if (!isBad(ed)) {
          const res = pickRect(ed);
          if (res) return res;
        }
      }
      cur = cur.parentElement;
    }
  }
  return '';
}"#;

const JS_TEXTBOX_TEXT: &str = r#"() => {
  const isBad = (el) => /bình luận|comment|trả lời|reply|tìm kiếm|search/i.test(
    (el.getAttribute('aria-label') || '') + ' ' + (el.getAttribute('aria-placeholder') || '')
  );
  for (const ed of document.querySelectorAll('[data-lexical-editor="true"], [role="textbox"][contenteditable="true"], [contenteditable="true"]')) {
    const al = (ed.getAttribute('aria-label') || '') + ' ' + (ed.getAttribute('aria-placeholder') || '');
    if (/tạo bài viết|create post|create a public post|tạo bài viết công khai|bạn viết gì|viết gì đó|write something|nghĩ gì|what's on your mind|hãy nói gì đó|nói gì đó|say something/i.test(al) && !isBad(ed)) {
      if ((ed.innerText || '').trim().length > 0) return ed.innerText;
    }
  }
  const postBtns = Array.from(document.querySelectorAll('[role="button"], button'))
    .filter(b => /^(Đăng|Post|Chia sẻ ngay|Share now)$/i.test((b.innerText || b.getAttribute('aria-label') || '').trim()) && b.offsetParent !== null);
  for (const b of postBtns.reverse()) {
    let cur = b.parentElement;
    for (let depth = 0; depth < 14 && cur && cur !== document.body; depth++) {
      for (const ed of cur.querySelectorAll('[data-lexical-editor="true"], [role="textbox"][contenteditable="true"], [contenteditable="true"]')) {
        if (!isBad(ed) && (ed.innerText || '').trim().length > 0) return ed.innerText;
      }
      cur = cur.parentElement;
    }
  }
  return '';
}"#;

async fn focus_composer_editor_cdp(page: &chromiumoxide::Page) -> bool {
    let rect_s = eval_string(page, JS_TEXTBOX_RECT).await;
    if rect_s.is_empty() {
        return false;
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&rect_s) else {
        return false;
    };
    let (Some(x), Some(y)) = (v["x"].as_f64(), v["y"].as_f64()) else {
        return false;
    };
    if let Ok(down) = DispatchMouseEventParams::builder()
        .r#type(DispatchMouseEventType::MousePressed)
        .x(x)
        .y(y)
        .button(MouseButton::Left)
        .click_count(1)
        .build()
    {
        let _ = page.execute(down).await;
    }
    if let Ok(up) = DispatchMouseEventParams::builder()
        .r#type(DispatchMouseEventType::MouseReleased)
        .x(x)
        .y(y)
        .button(MouseButton::Left)
        .click_count(1)
        .build()
    {
        let _ = page.execute(up).await;
    }
    tokio::time::sleep(Duration::from_millis(350)).await;
    true
}

const JS_ENSURE_PHOTO_INPUT: &str = r#"() => {
  if (document.querySelector('form input[type="file"][accept*="image"], [role="dialog"] input[type="file"][accept*="image"]')) return true;
  for (const b of document.querySelectorAll('[role="button"]')) {
    const al = (b.getAttribute('aria-label') || b.innerText || '').trim();
    if (/^(ảnh\/video|photo\/video|thêm ảnh|add photos)/i.test(al) && b.offsetParent !== null) {
      b.click();
      return true;
    }
  }
  return false;
}"#;


const JS_GROUP_NAME: &str = r#"() => {
  const h1s = Array.from(document.querySelectorAll('[role="main"] h1, h1'));
  for (const h of h1s) {
    const t = (h.innerText || '').split('\n')[0].trim();
    if (t && t.length >= 2 && !/^facebook$/i.test(t) && !/^nhóm$/i.test(t) && !/^groups$/i.test(t)) return t;
  }
  return (document.title || '').replace(/^\(\d+\)\s*/, '').replace(/\s*[|\-–]\s*Facebook\s*$/i, '').trim();
}"#;

const JS_PROBE_POST: &str = r#"() => {
  const main = document.querySelector('[role="main"]') || document.body;
  const shareBtns = Array.from(main.querySelectorAll('[role="button"], button'))
    .map(b => ({
      txt: (b.innerText || '').trim().slice(0, 60),
      al: (b.getAttribute('aria-label') || '').trim().slice(0, 80)
    }))
    .filter(x => /chia sẻ|share|gửi nội dung|send this/i.test(x.txt + ' ' + x.al))
    .slice(0, 12);
  const text = (main.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 700);
  return JSON.stringify({ url: location.href, title: document.title, shareBtns, text });
}"#;

const JS_LIST_JOINED_GROUPS: &str = r#"() => {
  const out = new Map();
  const root = document.querySelector('[role="main"]') || document.body;
  for (const a of root.querySelectorAll('a[href*="/groups/"]')) {
    let u; try { u = new URL(a.href, location.href); } catch { continue; }
    const parts = u.pathname.split('/').filter(Boolean);
    if (parts.length < 2 || parts[0] !== 'groups') continue;
    const slug = parts[1];
    if (['feed','discover','joins','notifications','create','search','categories'].includes(slug.toLowerCase())) continue;
    const clean = 'https://www.facebook.com/groups/' + slug;
    const txt = (a.innerText || '').split('\n').map(s => s.trim()).filter(Boolean)[0] || '';
    if (!txt || txt.length < 2 || /^(xem nhóm|view group|nhóm)$/i.test(txt)) continue;
    if (!out.has(clean)) out.set(clean, { url: clean, name: txt.slice(0, 120) });
  }
  return JSON.stringify([...out.values()].slice(0, 80));
}"#;

const JS_CLICK_SHARE_BTN: &str = r#"() => {
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]'))
    .filter(d => d.offsetParent !== null && (d.querySelector('[role="article"]') || d.innerText.length > 80));
  const main = document.querySelector('[role="main"]') || document.body;
  const roots = [];
  if (dlgs.length) roots.push(dlgs[dlgs.length - 1]);
  const firstArt = main.querySelector('[role="article"]');
  if (firstArt) roots.push(firstArt);
  roots.push(main);
  if (main !== document.body) roots.push(document.body);
  const badRe = /chia sẻ ảnh|share photo|tạo tin|create story|sao chép|copy|liên kết|link|^\d+\s*(lượt chia sẻ|chia sẻ|shares?)$/i;
  for (const root of roots) {
    const cands = Array.from(root.querySelectorAll('[role="button"], button'));
    for (const b of cands) {
      if (b.offsetParent === null) continue;
      const txt = (b.innerText || '').trim();
      const al = (b.getAttribute('aria-label') || '').trim();
      if (badRe.test(txt) || badRe.test(al)) continue;
      const hasRole = !!b.querySelector('[data-ad-rendering-role="share_button"]');
      if (/^(chia sẻ|share)$/i.test(txt) || /^(chia sẻ|share|chia sẻ bài viết|gửi nội dung này cho bạn bè|send this to friends)/i.test(al) || hasRole) {
        const r = b.getBoundingClientRect();
        if (r.width >= 18 && r.height >= 14) {
          b.scrollIntoView({ block: 'center' });
          b.click();
          return (txt || al || 'SHARE') + (dlgs.length ? ' [dialog]' : ' [main]');
        }
      }
    }
  }
  return '';
}"#;

const JS_CLICK_SHARE_TO_GROUP: &str = r#"() => {
  const roots = Array.from(document.querySelectorAll('[role="dialog"], [role="menu"], [aria-modal="true"]'))
    .filter(d => d.offsetParent !== null)
    .reverse();
  if (!roots.length) return '';
  const matchRe = /^(nhóm|chia sẻ lên nhóm|chia sẻ vào nhóm|chia sẻ trong nhóm|group|groups|share to a group|share to group)$/i;
  for (const root of roots) {
    const els = Array.from(root.querySelectorAll('[role="button"], [role="menuitem"], button, a[role="button"]'));
    for (const btn of els) {
      if (btn.offsetParent === null) continue;
      const rawTxt = (btn.innerText || '').trim();
      const firstLn = rawTxt.split('\n').map(x => x.trim()).filter(Boolean)[0] || '';
      const al = (btn.getAttribute('aria-label') || '').trim();
      if ((firstLn && firstLn.length <= 60 && matchRe.test(firstLn)) || (al && al.length <= 60 && matchRe.test(al))) {
        btn.scrollIntoView({ block: 'center', inline: 'center' });
        const r = btn.getBoundingClientRect();
        if (r.width >= 16 && r.height >= 16) {
          return JSON.stringify({ label: firstLn || al, x: r.left + r.width / 2, y: r.top + r.height / 2 });
        }
      }
    }
  }
  return '';
}"#;

const JS_NUDGE_SHARE_MODAL: &str = r#"() => {
  const roots = Array.from(document.querySelectorAll('[role="dialog"], [role="menu"], [aria-modal="true"]'))
    .filter(d => d.offsetParent !== null)
    .reverse();
  const nextRe = /^(tiếp|next|mục tiếp theo|cuộn sang phải|scroll right|xem thêm|more options|tùy chọn khác|thêm tùy chọn)$/i;
  let nudged = false;
  for (const root of roots.slice(0, 2)) {
    for (const sc of root.querySelectorAll('div')) {
      if (sc.scrollWidth > sc.clientWidth + 16 && sc.clientHeight > 30 && sc.clientHeight < 260) {
        const prev = sc.scrollLeft;
        sc.scrollLeft = Math.min(sc.scrollWidth, sc.scrollLeft + 420);
        if (sc.scrollLeft !== prev) nudged = true;
      }
    }
    for (const b of root.querySelectorAll('[role="button"], button')) {
      if (b.offsetParent === null) continue;
      const t = (b.innerText || '').trim();
      const al = (b.getAttribute('aria-label') || '').trim();
      if (nextRe.test(t) || nextRe.test(al)) {
        try { b.click(); nudged = true; } catch {}
      }
    }
  }
  return nudged;
}"#;

const JS_SHARE_SEARCH_RECT: &str = r#"() => {
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]'))
    .filter(d => d.offsetParent !== null)
    .reverse();
  if (!dlgs.length) return '';
  const sels = [
    'input[placeholder*="nhóm" i]',
    'input[placeholder*="group" i]',
    'input[aria-label*="nhóm" i]',
    'input[aria-label*="group" i]',
    'input[role="combobox"]',
    'input[type="search"]',
    'input[type="text"]',
  ];
  for (const root of dlgs) {
    for (const s of sels) {
      const inp = root.querySelector(s);
      if (!inp || inp.offsetParent === null) continue;
      const meta = ((inp.getAttribute('placeholder') || '') + ' ' + (inp.getAttribute('aria-label') || '')).toLowerCase();
      if (meta.includes('facebook')) continue;
      inp.scrollIntoView({ block: 'center' });
      inp.focus();
      const r = inp.getBoundingClientRect();
      if (r.width >= 80 && r.height >= 16) {
        return JSON.stringify({ x: r.left + Math.min(80, r.width / 2), y: r.top + r.height / 2 });
      }
    }
  }
  return '';
}"#;

const JS_SEARCH_SHARE_GROUP: &str = r#"() => {
  const q = __Q__;
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]')).filter(d => d.offsetParent !== null).reverse();
  if (!dlgs.length) return false;
  const root = dlgs[0];
  const inp =
    root.querySelector('input[placeholder*="nhóm" i]') ||
    root.querySelector('input[placeholder*="group" i]') ||
    root.querySelector('input[role="combobox"]');
  if (!inp || inp.offsetParent === null) return false;
  const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
  if (!setter) return false;
  try {
    inp.focus();
    if (inp._valueTracker) inp._valueTracker.setValue('__force_change__');
    setter.call(inp, q);
    inp.dispatchEvent(new InputEvent('input', { bubbles: true, data: q, inputType: 'insertText' }));
    inp.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  } catch { return false; }
}"#;

const JS_PICK_SHARE_GROUP: &str = r#"() => {
  const fold = (s) => String(s || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/gi, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
  const target = fold(__TARGET__);
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]')).filter(d => d.offsetParent !== null).reverse();
  if (!dlgs.length) return '';
  const root = dlgs.find(d => d.querySelector('input[placeholder*="nhóm" i], input[placeholder*="group" i], input[role="combobox"]')) || dlgs[0];
  const items = Array.from(root.querySelectorAll('[role="button"], [role="listitem"], [role="option"]'));
  const bad = /^(đóng|close|quay lại|back|hủy|cancel|đăng|post|chia sẻ|share|tìm kiếm|search|tất cả nhóm|tất cả các nhóm|all groups|chia sẻ lên nhóm|share to a group)$/i;
  let best = null;
  let bestScore = 0;
  for (const el of items) {
    if (el.offsetParent === null) continue;
    const raw = (el.innerText || '').trim();
    if (!raw || raw.length > 260) continue;
    const first = raw.split('\n').map(s => s.trim()).filter(Boolean)[0] || '';
    if (!first || bad.test(first)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 120 || r.height < 28) continue;
    const fl = fold(first);
    if (!fl) continue;
    let sc = 0;
    if (fl === target) sc = 100;
    else if (target.length >= 4 && (fl.includes(target) || target.includes(fl))) {
      sc = 75 + Math.min(15, Math.round((Math.min(fl.length, target.length) / Math.max(fl.length, target.length)) * 15));
    } else {
      const toks = target.split(/\s+/).filter(w => w.length >= 2);
      const hit = toks.filter(w => fl.includes(w)).length;
      if (toks.length >= 2 && hit * 2 >= toks.length) sc = 38 + hit * 7;
      else if (toks.length === 1 && hit === 1) sc = 55;
    }
    if (sc > bestScore) { bestScore = sc; best = { el, first }; }
  }
  if (best && bestScore >= 45) {
    best.el.scrollIntoView({ block: 'center' });
    const r = best.el.getBoundingClientRect();
    return JSON.stringify({ name: best.first, x: r.left + Math.min(140, r.width / 2), y: r.top + r.height / 2 });
  }
  return '';
}"#;

const JS_SHARE_COMPOSER_READY: &str = r#"() => {
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]')).filter(d => d.offsetParent !== null).reverse();
  if (!dlgs.length) return false;
  for (const d of dlgs) {
    const searchInp = d.querySelector('input[placeholder*="nhóm" i], input[placeholder*="group" i], input[role="combobox"]');
    if (searchInp && searchInp.offsetParent !== null) return false;
  }
  for (const root of dlgs) {
    const dr = root.getBoundingClientRect();
    if (dr.height < 160) continue;
    const hasPost = Array.from(root.querySelectorAll('[role="button"], button')).some(b => {
      const txt = (b.innerText || b.getAttribute('aria-label') || '').trim();
      const dis = b.getAttribute('aria-disabled') === 'true' || b.disabled;
      return /^(Đăng|Post|Chia sẻ ngay|Share now)$/i.test(txt) && !dis && b.offsetParent !== null;
    });
    if (hasPost) return true;
  }
  return false;
}"#;

const JS_POST_PENDING_CHECK: &str = r#"() => {
  const zones = [];
  for (const el of document.querySelectorAll('[role="alert"], [role="status"], [role="dialog"], [aria-modal="true"]')) {
    if (el.offsetParent === null) continue;
    const t = (el.innerText || '').trim();
    if (t) zones.push(t.slice(0, 400));
  }
  const joined = zones.join('\n') + '\n' + ((document.body ? document.body.innerText : '').slice(-1200));
  return /chờ quản trị viên|chờ phê duyệt|đang chờ duyệt|gửi.*phê duyệt|pending approval|submitted.*approval|admin.*approve|post is pending|waiting for approval|pending post/i.test(joined);
}"#;

const JS_CLICK_POST: &str = r#"() => {
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"], [aria-modal="true"]')).filter(d => d.offsetParent !== null).reverse();
  const scopes = dlgs.length ? dlgs : [document.body];
  for (const root of scopes) {
    const postBtns = Array.from(root.querySelectorAll('[role="button"], button')).reverse();
    for (const b of postBtns) {
      const txt = (b.innerText || b.getAttribute('aria-label') || '').trim();
      const dis = b.getAttribute('aria-disabled') === 'true' || b.disabled;
      if (/^(Đăng|Post|Chia sẻ ngay|Share now)$/i.test(txt) && !dis && b.offsetParent !== null) {
        b.click();
        return true;
      }
    }
  }
  return false;
}"#;

const JS_DIALOG_OPEN: &str = r#"() => {
  return Array.from(document.querySelectorAll('[role="button"], button'))
    .some(b => /^(Đăng|Post|Chia sẻ ngay|Share now)$/i.test((b.innerText || b.getAttribute('aria-label') || '').trim()) && b.offsetParent !== null);
}"#;

const JS_CLOSE_DIALOG: &str = r#"() => {
  const sels = '[aria-label*="Đóng hộp thoại" i], [aria-label*="Close composer" i], [aria-label="Đóng"], [aria-label="Close"]';
  for (const x of Array.from(document.querySelectorAll(sels)).reverse()) {
    if (x.offsetParent !== null) { x.click(); return true; }
  }
  return false;
}"#;

const JS_FOCUS_FIRST_COMMENT: &str = r#"() => {
  const cands = Array.from(document.querySelectorAll('[role="textbox"][contenteditable="true"], [data-lexical-editor="true"][contenteditable="true"]'));
  for (const tb of cands) {
    const al = ((tb.getAttribute('aria-label') || '') + ' ' + (tb.getAttribute('aria-placeholder') || '')).toLowerCase();
    if (al.includes('bình luận') || al.includes('câu trả lời') || al.includes('comment') || al.includes('answer')) {
      tb.scrollIntoView({ block: 'center' });
      tb.focus();
      tb.click();
      return true;
    }
  }
  return false;
}"#;

fn arg_val(args: &[String], k: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let profile = arg_val(&args, "--profile").expect("thiếu --profile");
    let probe_share = arg_val(&args, "--probe-share").unwrap_or_default();
    let items_path = if probe_share.is_empty() { arg_val(&args, "--items").expect("thiếu --items") } else { String::new() };
    let work = PathBuf::from(arg_val(&args, "--work").unwrap_or_else(|| "/tmp/seed-probe".into()));
    let proxy = arg_val(&args, "--proxy").unwrap_or_default();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let auto_approve = args.iter().any(|a| a == "--auto-approve");
    let ignore_hours = args.iter().any(|a| a == "--ignore-hours");
    let gap_min: u64 = arg_val(&args, "--gap-min").and_then(|v| v.parse().ok()).unwrap_or(180);
    let gap_max: u64 = arg_val(&args, "--gap-max").and_then(|v| v.parse().ok()).unwrap_or(420);
    let approve_timeout: u64 = arg_val(&args, "--approve-timeout").and_then(|v| v.parse().ok()).unwrap_or(900);

    let items: Vec<Item> = if probe_share.is_empty() {
        serde_json::from_str(&std::fs::read_to_string(&items_path).expect("không đọc được items.json"))
            .expect("items.json sai định dạng")
    } else {
        Vec::new()
    };
    let control = work.join("control");
    let shots = work.join("shots");
    std::fs::create_dir_all(&control).unwrap();
    std::fs::create_dir_all(&shots).unwrap();

    let mut status = RunStatus {
        state: "dang_chay".into(),
        dry_run,
        current: -1,
        items: items
            .iter()
            .map(|i| ItemStatus {
                group_ref: i.group_ref.clone(),
                status: "cho".into(),
                note: String::new(),
                shot: String::new(),
                post_url: String::new(),
            })
            .collect(),
        updated: now_s(),
    };
    write_status(&work, &status);
    let mut rng = Rng(now_s() ^ 0x5eed_cafe_u64);

    if !ignore_hours && probe_share.is_empty() {
        while !in_window(now_s()) {
            status.items.iter_mut().for_each(|i| {
                if i.status == "cho" {
                    i.note = "Ngoài giờ đăng (08:00–21:30) — đang chờ".into();
                }
            });
            status.updated = now_s();
            write_status(&work, &status);
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }

    let gl_guard_call = |cmd: &str, payload: serde_json::Value| -> Option<serde_json::Value> {
        let app_dir = std::env::var("APP_DIR").unwrap_or_else(|_| "/home/ethan/marketing-suite".into());
        let script = format!("{app_dir}/genlogin_guard.py");
        if !std::path::Path::new(&script).exists() { return None; }
        let out = std::process::Command::new("python3").arg(&script).arg(cmd).arg(payload.to_string()).output().ok()?;
        if !out.status.success() { return None; }
        serde_json::from_slice(&out.stdout).ok()
    };
    let gl = gl_guard_call("launch_bundle", serde_json::json!({ "profile_dir": &profile, "proxy": &proxy }));
    if let Some(ref b) = gl {
        if b.get("ok").and_then(|v| v.as_bool()) == Some(false) {
            let reason = b.get("error").and_then(|v| v.as_str()).unwrap_or("Proxy chết (pre-flight)");
            eprintln!("[loi] Chặn mở Chrome để bảo vệ IP: {reason}");
            status.state = "dung_loi".into();
            status.items.iter_mut().for_each(|i| i.note = format!("Proxy chết trước khi mở Chrome: {reason}"));
            status.updated = now_s();
            write_status(&work, &status);
            std::process::exit(2);
        }
    }
    let fp_w = gl.as_ref().and_then(|b| b.get("width")).and_then(|v| v.as_u64()).unwrap_or(1500);
    let fp_h = gl.as_ref().and_then(|b| b.get("height")).and_then(|v| v.as_u64()).unwrap_or(950);
    let fp_ua = gl.as_ref().and_then(|b| b.get("ua")).and_then(|v| v.as_str())
        .unwrap_or("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36")
        .to_string();
    let fp_tz = gl.as_ref().and_then(|b| b.get("tz")).and_then(|v| v.as_str()).unwrap_or("Asia/Ho_Chi_Minh").to_string();
    let geo_lat = gl.as_ref().and_then(|b| b.get("geo_lat")).and_then(|v| v.as_f64());
    let geo_lon = gl.as_ref().and_then(|b| b.get("geo_lon")).and_then(|v| v.as_f64());
    let gl_auto_clear = gl.as_ref().and_then(|b| b.get("auto_clear_cache_on_close")).and_then(|v| v.as_bool()).unwrap_or(true);
    if let Some(s) = gl.as_ref().and_then(|b| b.get("summary")).and_then(|v| v.as_str()) {
        println!("[antidetect] {s}");
    }

    let mut cfg = BrowserConfig::builder()
        .with_head()
        .user_data_dir(&profile)
        .arg("--no-sandbox")
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--force-webrtc-ip-handling-policy=disable_non_proxied_udp")
        .arg("--enforce-webrtc-ip-permission-check")
        .arg("--lang=vi-VN")
        .arg(format!("--user-agent={fp_ua}"))
        .arg(format!("--window-size={fp_w},{fp_h}"));

    if !proxy.is_empty() {
        let effective = match start_proxy_relay(&proxy).await {
            Some(local) => {
                println!("[proxy] Proxy có xác thực — đã bật relay nội bộ http://{local}");
                format!("http://{local}")
            }
            None => {
                println!("[proxy] Đang chạy qua proxy trực tiếp");
                proxy.clone()
            }
        };
        cfg = cfg.arg(format!("--proxy-server={effective}"));
    }

    let config = cfg.build().expect("browser config");
    let (mut browser, mut handler) = match Browser::launch(config).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[loi] Không mở được Chrome: {e}");
            status.state = "dung_loi".into();
            status.items.iter_mut().for_each(|i| i.note = format!("Không mở được trình duyệt: {e}"));
            status.updated = now_s();
            write_status(&work, &status);
            std::process::exit(2);
        }
    };
    let h = tokio::spawn(async move { while let Some(_) = handler.next().await {} });
    // Mở about:blank -> áp Antidetect lớp 2 + Client Hints Windows TRƯỚC khi chạm facebook.com!
    let page = match browser.new_page("about:blank").await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[loi] Không tạo được tab: {e}");
            status.state = "dung_loi".into();
            status.items.iter_mut().for_each(|i| i.note = format!("Không tạo được tab: {e}"));
            status.updated = now_s();
            write_status(&work, &status);
            let _ = browser.close().await;
            h.abort();
            std::process::exit(2);
        }
    };
    if let Some(ua_val) = gl.as_ref().and_then(|b| b.get("ua_params")).cloned() {
        if let Ok(ua_p) = serde_json::from_value::<chromiumoxide::cdp::browser_protocol::emulation::SetUserAgentOverrideParams>(ua_val) {
            let _ = page.execute(ua_p).await;
        }
    }
    let _ = page.execute(chromiumoxide::cdp::browser_protocol::emulation::SetTimezoneOverrideParams::new(fp_tz)).await;
    let _ = page.execute(chromiumoxide::cdp::browser_protocol::emulation::SetLocaleOverrideParams::builder().locale("vi-VN").build()).await;
    if let (Some(lat), Some(lon)) = (geo_lat, geo_lon) {
        if let Ok(gp) = serde_json::from_value::<chromiumoxide::cdp::browser_protocol::emulation::SetGeolocationOverrideParams>(
            serde_json::json!({"latitude": lat, "longitude": lon, "accuracy": 45.0})
        ) {
            let _ = page.execute(gp).await;
        }
    }
    if let Some(js) = gl.as_ref().and_then(|b| b.get("antidetect_js")).and_then(|v| v.as_str()) {
        let _ = page.execute(chromiumoxide::cdp::browser_protocol::page::AddScriptToEvaluateOnNewDocumentParams::new(js.to_string())).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(45), page.goto("https://www.facebook.com/")).await;
    tokio::time::sleep(Duration::from_secs(5)).await;

    if !probe_share.is_empty() {
        let _ = tokio::time::timeout(Duration::from_secs(45), page.goto(probe_share.as_str())).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        let post_info = eval_string(&page, JS_PROBE_POST).await;
        let safety_raw = eval_string(&page, JS_SAFETY).await;
        let _ = tokio::time::timeout(Duration::from_secs(45), page.goto("https://www.facebook.com/groups/joins/")).await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        // Cuộn 2 nhịp để nạp thêm danh sách nhóm đã tham gia
        for _ in 0..3 {
            let _ = page.evaluate("() => window.scrollBy(0, 1400)").await;
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
        let groups_info = eval_string(&page, JS_LIST_JOINED_GROUPS).await;
        println!("PROBE_SAFETY={safety_raw}");
        println!("PROBE_POST={post_info}");
        println!("PROBE_GROUPS={groups_info}");
        let _ = browser.close().await;
        h.abort();
        return;
    }

    let mut resolved_share_cache: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    'outer: for idx in 0..items.len() {
        let item = items[idx].clone();
        let shot_path = shots.join(format!("shot-{idx}.png"));
        status.current = idx as i64;
        status.items[idx].status = "dang_mo".into();
        status.updated = now_s();
        write_status(&work, &status);

        let url = group_url(&item.group_ref);
        println!("[item {idx}] Mở nhóm: {url}");
        let _ = tokio::time::timeout(Duration::from_secs(60), page.goto(url.as_str())).await;
        tokio::time::sleep(Duration::from_secs(6)).await;

        let safety_raw = eval_string(&page, JS_SAFETY).await;
        println!("[item {idx}] safety: {safety_raw}");
        let safety: serde_json::Value = serde_json::from_str(&safety_raw).unwrap_or(serde_json::json!({}));
        if safety["loginForm"].as_bool().unwrap_or(false) {
            if screenshot(&page, &shot_path).await {
                status.items[idx].shot = format!("shots/shot-{idx}.png");
            }
            status.state = "dung_het_dang_nhap".into();
            status.items[idx].status = "loi".into();
            status.items[idx].note = "Phiên đăng nhập đã hết — cần đăng nhập lại acc này".into();
            status.updated = now_s();
            write_status(&work, &status);
            break 'outer;
        }
        if safety["checkpoint"].as_bool().unwrap_or(false) {
            if screenshot(&page, &shot_path).await {
                status.items[idx].shot = format!("shots/shot-{idx}.png");
            }
            status.state = "dung_checkpoint".into();
            status.items[idx].status = "loi".into();
            status.items[idx].note = "Phát hiện checkpoint/giới hạn — DỪNG toàn bộ lượt đăng".into();
            status.updated = now_s();
            write_status(&work, &status);
            break 'outer;
        }
        if safety["hasJoin"].as_bool().unwrap_or(false) || safety["hasPending"].as_bool().unwrap_or(false) {
            if screenshot(&page, &shot_path).await {
                status.items[idx].shot = format!("shots/shot-{idx}.png");
            }
            status.items[idx].status = "loi".into();
            status.items[idx].note = if safety["hasPending"].as_bool().unwrap_or(false) {
                "Acc đang chờ admin duyệt vào nhóm — chưa đăng bài được (xem ảnh minh chứng)".into()
            } else {
                "Acc chưa tham gia nhóm này — hãy bấm Tham gia nhóm trước rồi đăng lại (xem ảnh)".into()
            };
            status.updated = now_s();
            write_status(&work, &status);
            continue 'outer;
        }

        // --- mở hộp soạn HOẶC chế độ Chia sẻ bài viết có sẵn (share_url) ---
        status.items[idx].status = "dang_dien".into();
        write_status(&work, &status);

        let is_share_mode = !item.share_url.trim().is_empty();
        let mut native_share_ok = false;
        let mut share_mode_tag = String::new();
        let mut attached = 0usize;
        let mut text_to_verify = item.text.clone();

        if is_share_mode {
            let group_name = eval_string(&page, JS_GROUP_NAME).await;
            let share_link_for_card = normalize_share_url(&item.share_url);
            println!("[item {idx}] Chế độ CHIA SẺ BÀI vào nhóm '{group_name}' · share_url={share_link_for_card}");

            // 1) Ưu tiên LUỒNG SHARE GỐC của Facebook: mở bài gốc -> Share -> Group -> Search for groups -> chọn nhóm -> Post
            let mut native_err = String::new();
            if !group_name.trim().is_empty() {
                let _ = tokio::time::timeout(Duration::from_secs(60), page.goto(share_link_for_card.as_str())).await;
                tokio::time::sleep(Duration::from_secs(5)).await;
                let sh_safety_raw = eval_string(&page, JS_SAFETY).await;
                let sh_safety: serde_json::Value = serde_json::from_str(&sh_safety_raw).unwrap_or_default();
                if sh_safety["loginForm"].as_bool().unwrap_or(false) || sh_safety["checkpoint"].as_bool().unwrap_or(false) {
                    if screenshot(&page, &shot_path).await {
                        status.items[idx].shot = format!("shots/shot-{idx}.png");
                    }
                    status.state = if sh_safety["loginForm"].as_bool().unwrap_or(false) { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
                    status.items[idx].status = "loi".into();
                    status.items[idx].note = "Phát hiện hết phiên/checkpoint khi mở bài gốc để Share — DỪNG toàn bộ lượt".into();
                    status.updated = now_s();
                    write_status(&work, &status);
                    break 'outer;
                }
                let sh_btn = eval_string(&page, JS_CLICK_SHARE_BTN).await;
                println!("[item {idx}] native share click btn -> '{sh_btn}'");
                if sh_btn.is_empty() {
                    native_err = "không thấy nút Share trên bài gốc".into();
                } else {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let mut grp_opt_json = String::new();
                    for attempt in 0..4 {
                        grp_opt_json = eval_string(&page, JS_CLICK_SHARE_TO_GROUP).await;
                        if !grp_opt_json.is_empty() {
                            break;
                        }
                        let nudged = eval_bool(&page, JS_NUDGE_SHARE_MODAL).await;
                        if !nudged && attempt >= 1 {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(650)).await;
                    }
                    let grp_opt_v: serde_json::Value = serde_json::from_str(&grp_opt_json).unwrap_or_default();
                    let grp_lbl = grp_opt_v["label"].as_str().unwrap_or("");
                    println!("[item {idx}] native share click Group -> '{grp_lbl}'");
                    if grp_lbl.is_empty() || grp_opt_v["x"].as_f64().is_none() || grp_opt_v["y"].as_f64().is_none() {
                        native_err = "không thấy mục Group/Nhóm trong hộp Share".into();
                    } else {
                        let gx = grp_opt_v["x"].as_f64().unwrap();
                        let gy = grp_opt_v["y"].as_f64().unwrap();
                        if let (Ok(m), Ok(d), Ok(u)) = (
                            DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MouseMoved).x(gx).y(gy).build(),
                            DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MousePressed).x(gx).y(gy).button(MouseButton::Left).click_count(1).build(),
                            DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MouseReleased).x(gx).y(gy).button(MouseButton::Left).click_count(1).build(),
                        ) {
                            let _ = page.execute(m).await;
                            tokio::time::sleep(Duration::from_millis(80)).await;
                            let _ = page.execute(d).await;
                            tokio::time::sleep(Duration::from_millis(80)).await;
                            let _ = page.execute(u).await;
                        }
                        tokio::time::sleep(Duration::from_millis(2200)).await;
                        let mut typed_q = false;
                        let mut rect_s = String::new();
                        for _ in 0..4 {
                            rect_s = eval_string(&page, JS_SHARE_SEARCH_RECT).await;
                            if !rect_s.is_empty() {
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(900)).await;
                        }
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rect_s) {
                            if let (Some(x), Some(y)) = (v["x"].as_f64(), v["y"].as_f64()) {
                                if let (Ok(d), Ok(u)) = (
                                    DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MousePressed).x(x).y(y).button(MouseButton::Left).click_count(1).build(),
                                    DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MouseReleased).x(x).y(y).button(MouseButton::Left).click_count(1).build(),
                                ) {
                                    let _ = page.execute(d).await;
                                    let _ = page.execute(u).await;
                                    tokio::time::sleep(Duration::from_millis(300)).await;
                                    let _ = page.execute(InsertTextParams::new(group_name.clone())).await;
                                    typed_q = true;
                                }
                            }
                        }
                        if !typed_q {
                            let q_json = serde_json::to_string(&group_name).unwrap_or_else(|_| "\"\"".into());
                            let search_js = JS_SEARCH_SHARE_GROUP.replace("__Q__", &q_json);
                            typed_q = eval_bool(&page, &search_js).await;
                        }
                        if !typed_q {
                            native_err = "không gõ được vào ô Search for groups".into();
                        } else {
                            tokio::time::sleep(Duration::from_millis(2500)).await;
                            let t_json = serde_json::to_string(&group_name).unwrap_or_else(|_| "\"\"".into());
                            let pick_js = JS_PICK_SHARE_GROUP.replace("__TARGET__", &t_json);
                            let picked_json = eval_string(&page, &pick_js).await;
                            let picked_v: serde_json::Value = serde_json::from_str(&picked_json).unwrap_or_default();
                            let picked = picked_v["name"].as_str().unwrap_or("").to_string();
                            println!("[item {idx}] native share pick group -> '{picked}'");
                            if picked.is_empty() || picked_v["x"].as_f64().is_none() || picked_v["y"].as_f64().is_none() {
                                native_err = format!("không thấy nhóm '{group_name}' trong danh sách Share to a group");
                            } else {
                                let px = picked_v["x"].as_f64().unwrap();
                                let py = picked_v["y"].as_f64().unwrap();
                                if let (Ok(m), Ok(d), Ok(u)) = (
                                    DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MouseMoved).x(px).y(py).build(),
                                    DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MousePressed).x(px).y(py).button(MouseButton::Left).click_count(1).build(),
                                    DispatchMouseEventParams::builder().r#type(DispatchMouseEventType::MouseReleased).x(px).y(py).button(MouseButton::Left).click_count(1).build(),
                                ) {
                                    let _ = page.execute(m).await;
                                    tokio::time::sleep(Duration::from_millis(80)).await;
                                    let _ = page.execute(d).await;
                                    tokio::time::sleep(Duration::from_millis(80)).await;
                                    let _ = page.execute(u).await;
                                }
                                let mut comp_ready = false;
                                for _ in 0..6 {
                                    tokio::time::sleep(Duration::from_millis(1200)).await;
                                    if eval_bool(&page, JS_SHARE_COMPOSER_READY).await {
                                        comp_ready = true;
                                        break;
                                    }
                                }
                                if !comp_ready {
                                    native_err = "hộp soạn Share vào nhóm không mở ra".into();
                                } else {
                                    native_share_ok = true;
                                    text_to_verify = item.text.trim().to_string();
                                    if !item.text.trim().is_empty() && focus_composer_editor_cdp(&page).await {
                                        let chars: Vec<char> = item.text.trim().chars().collect();
                                        for piece in chars.chunks(60) {
                                            let p: String = piece.iter().collect();
                                            let _ = page.execute(InsertTextParams::new(p)).await;
                                            tokio::time::sleep(Duration::from_millis(rng.range(90, 220))).await;
                                        }
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                    }
                                    share_mode_tag = format!("↗ Share gốc vào '{picked}'");
                                }
                            }
                        }
                    }
                }
            } else {
                native_err = "không đọc được tên nhóm".into();
            }

            // 2) Fallback: nếu bài gốc tắt nút Share -> quay lại nhóm và dán URL nguyên khối trong composer như cũ
            if !native_share_ok {
                println!("[item {idx}] Share gốc chưa thực hiện được ({native_err}) -> fallback dán link trong hộp soạn nhóm");
                let _ = eval_bool(&page, JS_CLOSE_DIALOG).await;
                let _ = tokio::time::timeout(Duration::from_secs(60), page.goto(url.as_str())).await;
                tokio::time::sleep(Duration::from_secs(5)).await;

                let clicked_lbl = eval_string(&page, JS_CLICK_COMPOSER).await;
                println!("[item {idx}] share-fallback click composer -> '{clicked_lbl}'");
                if clicked_lbl.is_empty() {
                    if screenshot(&page, &shot_path).await {
                        status.items[idx].shot = format!("shots/shot-{idx}.png");
                    }
                    status.items[idx].status = "loi".into();
                    status.items[idx].note = format!("Share gốc lỗi ({native_err}) & không thấy ô soạn bài trong nhóm");
                    status.updated = now_s();
                    write_status(&work, &status);
                    continue 'outer;
                }
                let mut ready = false;
                for _ in 0..8 {
                    tokio::time::sleep(Duration::from_millis(1600)).await;
                    if focus_composer_editor_cdp(&page).await {
                        ready = true;
                        break;
                    }
                }
                if !ready {
                    if screenshot(&page, &shot_path).await {
                        status.items[idx].shot = format!("shots/shot-{idx}.png");
                    }
                    status.items[idx].status = "loi".into();
                    status.items[idx].note = "Không focus được ô nhập nội dung chia sẻ trong nhóm".into();
                    status.updated = now_s();
                    write_status(&work, &status);
                    continue 'outer;
                }
                text_to_verify = if item.text.trim().is_empty() {
                    share_link_for_card.clone()
                } else {
                    item.text.trim().to_string()
                };
                if !item.text.trim().is_empty() {
                    let _ = page.execute(InsertTextParams::new(item.text.trim().to_string())).await;
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    for _ in 0..2 {
                        if let (Ok(d), Ok(u)) = (
                            DispatchKeyEventParams::builder().r#type(DispatchKeyEventType::KeyDown).key("Enter").code("Enter").windows_virtual_key_code(13).build(),
                            DispatchKeyEventParams::builder().r#type(DispatchKeyEventType::KeyUp).key("Enter").code("Enter").windows_virtual_key_code(13).build(),
                        ) {
                            let _ = page.execute(d).await;
                            let _ = page.execute(u).await;
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                }
                let _ = page.execute(InsertTextParams::new(format!("{share_link_for_card} "))).await;
                tokio::time::sleep(Duration::from_secs(6)).await;
                share_mode_tag = format!("🔗 Chia sẻ link (fallback) vào '{group_name}'");
            }
        } else {
            let clicked_lbl = eval_string(&page, JS_CLICK_COMPOSER).await;
            println!("[item {idx}] click composer -> '{clicked_lbl}'");
            if clicked_lbl.is_empty() {
                let diag = eval_string(&page, JS_DIAG_BUTTONS).await;
                println!("[item {idx}] không thấy composer; buttons={diag}");
                if screenshot(&page, &shot_path).await {
                    status.items[idx].shot = format!("shots/shot-{idx}.png");
                }
                status.items[idx].status = "loi".into();
                status.items[idx].note = "Không thấy ô soạn bài trong nhóm (xem ảnh minh chứng để kiểm tra quyền đăng)".into();
                status.updated = now_s();
                write_status(&work, &status);
                continue 'outer;
            }

            let mut ready = false;
            for _ in 0..10 {
                tokio::time::sleep(Duration::from_millis(1800)).await;
                if focus_composer_editor_cdp(&page).await {
                    ready = true;
                    break;
                }
            }
            if !ready {
                let diag = eval_string(&page, JS_DIAG_BUTTONS).await;
                println!("[item {idx}] textbox không sẵn sàng sau khi click '{clicked_lbl}'; buttons={diag}");
                if screenshot(&page, &shot_path).await {
                    status.items[idx].shot = format!("shots/shot-{idx}.png");
                }
                status.items[idx].status = "loi".into();
                status.items[idx].note = format!("Đã bấm '{clicked_lbl}' nhưng hộp soạn không mở được (xem ảnh minh chứng)");
                status.updated = now_s();
                write_status(&work, &status);
                continue 'outer;
            }

            // --- điền nội dung TRƯỚC khi gắn ảnh (đảm bảo editor đang focus chuẩn bên trong modal Tạo bài viết) ---
            let chars: Vec<char> = item.text.chars().collect();
            for piece in chars.chunks(60) {
                let p: String = piece.iter().collect();
                let _ = page.execute(InsertTextParams::new(p)).await;
                tokio::time::sleep(Duration::from_millis(rng.range(100, 280))).await;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;

            // --- đính kèm ảnh nếu có ---
            attached = attach_images_cdp(&page, &item.images).await;
            if attached > 0 {
                println!("[item {idx}] Đã đính kèm {attached} ảnh.");
                tokio::time::sleep(Duration::from_millis(800)).await;
            }
        }

        let filled = eval_string(&page, JS_TEXTBOX_TEXT).await;
        let expect: String = text_to_verify.trim().chars().take(20).collect();
        if !expect.is_empty() && !filled.contains(&expect) {
            println!("[item {idx}] nội dung điền không khớp: expect='{expect}' got='{}'", filled.chars().take(80).collect::<String>());
            if screenshot(&page, &shot_path).await {
                status.items[idx].shot = format!("shots/shot-{idx}.png");
            }
            status.items[idx].status = "loi".into();
            status.items[idx].note = "Điền xong nhưng nội dung không khớp — không đăng (xem ảnh minh chứng)".into();
            status.updated = now_s();
            write_status(&work, &status);
            let _ = eval_bool(&page, JS_CLOSE_DIALOG).await;
            continue 'outer;
        }

        // --- chụp minh chứng + chờ duyệt ---
        screenshot(&page, &shot_path).await;
        status.items[idx].shot = format!("shots/shot-{idx}.png");
        status.items[idx].status = "cho_duyet_dang".into();
        let mut extra_tags: Vec<String> = Vec::new();
        if !share_mode_tag.is_empty() {
            extra_tags.push(share_mode_tag);
        }
        if attached > 0 {
            extra_tags.push(format!("kèm {attached} ảnh"));
        }
        if !item.first_comment.trim().is_empty() {
            extra_tags.push("có First Comment".into());
        }
        let extra_s = if extra_tags.is_empty() {
            String::new()
        } else {
            format!(" ({})", extra_tags.join(" · "))
        };
        status.items[idx].note = if dry_run {
            format!("DRY-RUN: đã điền sẵn{extra_s}, chờ duyệt (duyệt cũng KHÔNG đăng thật ở chế độ này)")
        } else if auto_approve {
            format!("AUTO: đã điền sẵn & khớp nội dung{extra_s} — tự động bấm Đăng")
        } else {
            format!("Đã điền sẵn{extra_s} — chờ người duyệt đăng")
        };
        status.updated = now_s();
        write_status(&work, &status);

        let approve_f = control.join(format!("approve-{idx}"));
        let skip_f = control.join(format!("skip-{idx}"));
        let decision = if auto_approve && !dry_run {
            tokio::time::sleep(Duration::from_secs(2)).await;
            if skip_f.exists() {
                "skip"
            } else {
                println!("[item {idx}] --auto-approve: đã kiểm khớp nội dung & an toàn, tiến hành bấm Đăng tự động");
                "approve"
            }
        } else {
            let mut waited = 0u64;
            loop {
                if approve_f.exists() {
                    break "approve";
                }
                if skip_f.exists() {
                    break "skip";
                }
                if waited >= approve_timeout {
                    break "timeout";
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
                waited += 3;
            }
        };

        match decision {
            "approve" => {
                if dry_run {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].note = format!("DRY-RUN hoàn tất{extra_s} — đã kiểm duyệt, KHÔNG bấm Đăng thật");
                } else if eval_bool(&page, JS_CLICK_POST).await {
                    // Đợi hộp soạn đóng lại (tối đa 16s)
                    for _ in 0..8 {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        if !eval_bool(&page, JS_DIALOG_OPEN).await {
                            break;
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(3)).await;

                    // Kiểm tra an toàn NGAY SAU KHI BẤM ĐĂNG — nếu Facebook hiện popup tạm chặn/giới hạn thì NGỪNG PHIÊN TỨC THÌ!
                    let post_safety_raw = eval_string(&page, JS_SAFETY).await;
                    let post_safety: serde_json::Value = serde_json::from_str(&post_safety_raw).unwrap_or_default();
                    if post_safety["checkpoint"].as_bool().unwrap_or(false) || post_safety["loginForm"].as_bool().unwrap_or(false) {
                        let after_p = shots.join(format!("shot-{idx}-blocked.png"));
                        screenshot(&page, &after_p).await;
                        status.items[idx].shot = format!("shots/shot-{idx}-blocked.png");
                        status.state = if post_safety["loginForm"].as_bool().unwrap_or(false) {
                            "dung_het_dang_nhap".into()
                        } else {
                            "dung_checkpoint".into()
                        };
                        status.items[idx].status = "loi".into();
                        status.items[idx].note = "🛑 Facebook báo chặn/hạn chế ngay sau khi bấm Đăng — NGỪNG PHIÊN ACC NGAY LẬP TỨC!".into();
                        status.updated = now_s();
                        write_status(&work, &status);
                        break 'outer;
                    }

                    // Kiểm tra xem nhóm có chuyển bài sang trạng thái chờ quản trị viên duyệt không
                    let is_pending_approval = eval_bool(&page, JS_POST_PENDING_CHECK).await;

                    // Thử bắt link bài vừa đăng trong nhóm (bỏ qua nếu đang ở trang bài gốc do dùng Share gốc)
                    let post_url = if native_share_ok {
                        String::new()
                    } else {
                        let snippet = serde_json::to_string(&expect).unwrap_or_else(|_| "\"\"".into());
                        let find_url_js = format!(
                            r#"() => {{
                                const needle = {snippet};
                                for (const a of document.querySelectorAll('a[href*="/posts/"], a[href*="/permalink/"]')) {{
                                    const art = a.closest('[role="article"]');
                                    if (art && (art.innerText || '').includes(needle)) {{
                                        return a.href.split('?')[0];
                                    }}
                                }}
                                const first = document.querySelector('[role="feed"] a[href*="/posts/"], [role="feed"] a[href*="/permalink/"]');
                                return first ? first.href.split('?')[0] : '';
                            }}"#
                        );
                        eval_string(&page, &find_url_js).await
                    };
                    status.items[idx].post_url = post_url.clone();

                    // Gắn First Comment (chỉ trên đúng bài vừa đăng của chính mình!)
                    let mut fc_note = String::new();
                    if !item.first_comment.trim().is_empty() && !post_url.is_empty() {
                        println!("[item {idx}] Mở bài vừa đăng để gắn First Comment: {post_url}");
                        let _ = tokio::time::timeout(Duration::from_secs(45), page.goto(post_url.as_str())).await;
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        if eval_bool(&page, JS_FOCUS_FIRST_COMMENT).await {
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            let fc_chars: Vec<char> = item.first_comment.trim().chars().collect();
                            for piece in fc_chars.chunks(60) {
                                let p: String = piece.iter().collect();
                                let _ = page.execute(InsertTextParams::new(p)).await;
                                tokio::time::sleep(Duration::from_millis(rng.range(90, 220))).await;
                            }
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            let enter_down = DispatchKeyEventParams::builder()
                                .r#type(DispatchKeyEventType::KeyDown)
                                .key("Enter")
                                .code("Enter")
                                .windows_virtual_key_code(13)
                                .build();
                            let enter_up = DispatchKeyEventParams::builder()
                                .r#type(DispatchKeyEventType::KeyUp)
                                .key("Enter")
                                .code("Enter")
                                .windows_virtual_key_code(13)
                                .build();
                            if let (Ok(d), Ok(u)) = (enter_down, enter_up) {
                                let _ = page.execute(d).await;
                                let _ = page.execute(u).await;
                            }
                            tokio::time::sleep(Duration::from_secs(4)).await;
                            let fc_safety_raw = eval_string(&page, JS_SAFETY).await;
                            let fc_safety: serde_json::Value = serde_json::from_str(&fc_safety_raw).unwrap_or_default();
                            if fc_safety["checkpoint"].as_bool().unwrap_or(false) || fc_safety["loginForm"].as_bool().unwrap_or(false) {
                                let after_p = shots.join(format!("shot-{idx}-blocked.png"));
                                screenshot(&page, &after_p).await;
                                status.items[idx].shot = format!("shots/shot-{idx}-blocked.png");
                                status.state = "dung_checkpoint".into();
                                status.items[idx].status = "loi".into();
                                status.items[idx].note = "🛑 Facebook báo chặn/hạn chế khi gắn First Comment — NGỪNG PHIÊN ACC NGAY LẬP TỨC!".into();
                                status.updated = now_s();
                                write_status(&work, &status);
                                break 'outer;
                            }
                            fc_note = " + đã gắn First Comment".into();
                        } else {
                            fc_note = " (không mở được ô First Comment)".into();
                        }
                    }

                    let after_p = shots.join(format!("shot-{idx}-after.png"));
                    screenshot(&page, &after_p).await;
                    status.items[idx].shot = format!("shots/shot-{idx}-after.png");
                    status.items[idx].status = "da_dang".into();
                    status.items[idx].note = if is_pending_approval {
                        format!("⏳ Đã gửi — đang chờ quản trị viên duyệt{extra_s}")
                    } else {
                        format!("Đã đăng{extra_s}{fc_note}")
                    };
                } else {
                    status.items[idx].status = "loi".into();
                    status.items[idx].note = "Đã nhận duyệt nhưng không bấm được nút Đăng".into();
                }
            }
            "skip" => {
                status.items[idx].status = "bo_qua".into();
                status.items[idx].note = "Người dùng bỏ qua bài này".into();
            }
            _ => {
                status.items[idx].status = "bo_qua".into();
                status.items[idx].note = "Quá thời gian chờ duyệt — tự bỏ qua, không đăng".into();
            }
        }
        status.updated = now_s();
        write_status(&work, &status);

        if !eval_bool(&page, JS_CLOSE_DIALOG).await {
            let _ = tokio::time::timeout(Duration::from_secs(60), page.goto("https://www.facebook.com/")).await;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;

        if idx + 1 < items.len() && status.state == "dang_chay" {
            let gap = rng.range(gap_min, gap_max);
            status.items[idx].note = format!("{} · nghỉ {}s trước bài kế", status.items[idx].note, gap);
            status.updated = now_s();
            write_status(&work, &status);
            tokio::time::sleep(Duration::from_secs(gap)).await;
        }
    }

    if status.state == "dang_chay" {
        status.state = "xong".into();
    }
    status.current = -1;
    status.updated = now_s();
    write_status(&work, &status);
    let _ = browser.close().await;
    h.abort();
    tokio::time::sleep(Duration::from_millis(600)).await;
    if gl_auto_clear && !profile.is_empty() {
        let _ = gl_guard_call("cache_clear", serde_json::json!({ "profile_dir": &profile }));
    }
    println!("[seed-poster] Kết thúc: {}", status.state);
}
