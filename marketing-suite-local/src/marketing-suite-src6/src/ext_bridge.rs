//! Marketing Suite — Extension Companion & 2-Way Browser Bridge (`/api/ext/*`).
//!
//! Tích hợp trực tiếp tiện ích Chrome `extension/` vào Marketing Suite:
//! - Lưu phiên đồng bộ (FB / TikTok / Zalo) quyền 0600 (API chỉ trả metadata đã che cookie).
//! - Nhận Lead quét từ feed/bình luận (GraphQL + DOM), lọc HeySoft/HeyBay & chạy chống trùng 4 lớp.
//! - Đẩy thẳng kho Lead Extension lên Google Sheet (`DATA FB CÀO`) hoặc tải CSV.
//! - Nhập danh sách nhóm đã join vào Bộ nhóm (`group_sets.json`) của Marketing Suite.
//! - Hàng đợi Bridge 2 chiều: giao việc (Quét nhóm, Quét bình luận, Lấy nhóm, Đẩy bài, Gửi DM có xác minh) xuống Chrome thật.

use super::*;
use std::sync::OnceLock;

static EXT_LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
fn ext_lock() -> &'static std::sync::Mutex<()> {
    EXT_LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

fn ext_dir() -> PathBuf {
    let d = data_dir().join("extension");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub(super) fn write_json_atomic<T: Serialize + ?Sized>(path: &PathBuf, value: &T, private_600: bool) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static EXT_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let body = serde_json::to_string_pretty(value).map_err(|e| format!("[ext_bridge:serialize] {e}"))?;
    let seq = EXT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("ext.json");
    let tmp = path.with_file_name(format!(".{fname}.tmp.{}.{seq}", std::process::id()));
    let mut f = std::fs::File::create(&tmp).map_err(|e| format!("[ext_bridge:create] {e}"))?;
    if let Err(e) = f.write_all(body.as_bytes()).and_then(|_| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("[ext_bridge:write] {e}"));
    }
    drop(f);
    #[cfg(unix)]
    if private_600 {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    if path.exists() {
        if let Ok(prev) = std::fs::read_to_string(path) {
            if serde_json::from_str::<serde_json::Value>(&prev).is_ok() {
                let bak = path.with_file_name(format!("{fname}.bak"));
                let _ = std::fs::copy(path, &bak);
                #[cfg(unix)]
                if private_600 {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&bak, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("[ext_bridge:rename] {e}"));
    }
    Ok(())
}

fn read_json_or<T: for<'de> Deserialize<'de> + Default>(path: &PathBuf) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<T>(&s).ok())
        .unwrap_or_default()
}

/* ------------------------------ Data Models ------------------------------ */

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ExtMeta {
    last_ping_at: u64,
    last_ext_version: String,
    last_sync_at: u64,
    total_received: u64,
    total_deduped: u64,
    total_filtered_out: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ExtSession {
    id: String,
    platform: String,
    label: String,
    user_id: String,
    cookies: HashMap<String, String>,
    missing: Vec<String>,
    user_agent: String,
    synced_at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ExtLead {
    id: String,
    received_at: u64,
    source: String,
    group_id: String,
    group_name: String,
    author: String,
    author_link: String,
    post_url: String,
    phones: Vec<String>,
    zalo_url: String,
    text: String,
    intent: String,
    in_comments: bool,
    filter_preset: String,
    tier: String,
    category: String,
    creation_time: Option<u64>,
    dm_status: String,
}

const EXPECTED_EXT_VERSION: &str = "2.0.1";

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct BridgeTask {
    id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    client_job_id: String,
    kind: String, // "dm" | "scan" | "fetch"
    #[serde(skip_serializing_if = "String::is_empty")]
    action: String, // "feed" | "comments" | "groups" | "bump"
    #[serde(skip_serializing_if = "String::is_empty")]
    platform: String,
    #[serde(default)]
    profile: String, // "auto" | "<ubuntu_profile_id>" | "extension"
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dm: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    request: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "String::is_empty")]
    lead_id: String,
    status: String, // "queued" | "running" | "done" | "failed"
    created_at: u64,
    claimed_at: u64,
    finished_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<serde_json::Value>,
}

fn ext_queue_counts(tasks: &[BridgeTask]) -> serde_json::Value {
    let queued = tasks.iter().filter(|t| t.status == "queued").count();
    let running = tasks.iter().filter(|t| t.status == "running").count();
    let done = tasks.iter().filter(|t| t.status == "done").count();
    let failed = tasks.iter().filter(|t| t.status == "failed").count();
    serde_json::json!({
        "queued": queued,
        "running": running,
        "done": done,
        "failed": failed,
        "total": tasks.len(),
    })
}

fn ext_connection_diagnostics(meta: &ExtMeta, now: u64) -> serde_json::Value {
    let connected = meta.last_ping_at > 0 && now.saturating_sub(meta.last_ping_at) <= 420;
    let last_ver = meta.last_ext_version.trim();
    let version_mismatch = !last_ver.is_empty() && last_ver != EXPECTED_EXT_VERSION;
    let (disconnect_reason, recovery_action) = if !connected {
        (
            if meta.last_ping_at == 0 {
                "Tiện ích Chrome chưa từng ping tới Panel."
            } else {
                "Tiện ích Chrome mất kết nối quá 7 phút."
            },
            format!(
                "Mở Chrome → chrome://extensions → tải lại thư mục C:\\TOOL\\marketing-suite-local\\extension (v{EXPECTED_EXT_VERSION}), kiểm tra Panel Token rồi bấm Kiểm tra lại kết nối."
            ),
        )
    } else if version_mismatch {
        (
            "Phiên bản Tiện ích Chrome đang lệch so với Panel.",
            format!(
                "Tiện ích đang chạy v{last_ver}, bản chuẩn là v{EXPECTED_EXT_VERSION}. Vào chrome://extensions bấm Reload tiện ích để đồng bộ."
            ),
        )
    } else {
        ("", String::new())
    };
    serde_json::json!({
        "connected": connected,
        "expected_ext_version": EXPECTED_EXT_VERSION,
        "last_ext_version": last_ver,
        "version_mismatch": version_mismatch,
        "last_ping_at": meta.last_ping_at,
        "disconnect_reason": disconnect_reason,
        "recovery_action": recovery_action,
    })
}

fn enqueue_bridge_task_idempotent(tasks: &mut Vec<BridgeTask>, new_task: BridgeTask) -> (BridgeTask, bool) {
    let cid = new_task.client_job_id.trim();
    if !cid.is_empty() {
        if let Some(existing) = tasks.iter().find(|t| t.client_job_id.trim() == cid) {
            return (existing.clone(), true);
        }
    }
    tasks.insert(0, new_task.clone());
    if tasks.len() > 200 {
        tasks.truncate(200);
    }
    (new_task, false)
}

fn record_bridge_result_idempotent(tasks: &mut [BridgeTask], task_id: &str, result: &serde_json::Value) -> (bool, bool, String) {
    let ok = result.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    for t in tasks.iter_mut() {
        if t.id == task_id {
            if matches!(t.status.as_str(), "done" | "failed") {
                return (true, true, String::new());
            }
            t.status = if ok { "done".into() } else { "failed".into() };
            t.finished_at = now_s();
            t.result = Some(result.clone());
            return (true, false, t.lead_id.clone());
        }
    }
    (false, false, String::new())
}

fn ubuntu_worker_py() -> String {
    env_or("EXT_UBUNTU_WORKER_PY", "/home/ethan/marketing-suite/ext_ubuntu_worker.py")
}

fn ubuntu_profiles_view() -> Vec<serde_json::Value> {
    let proxies = load_proxies();
    let blocks: HashMap<String, serde_json::Value> = std::fs::read_to_string(data_dir().join("account_blocks.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    profiles()
        .into_iter()
        .filter(|p| std::path::Path::new(&p.dir).exists())
        .map(|p| {
            let has_proxy = proxies.get(&p.id).map(|s| !s.trim().is_empty()).unwrap_or(false);
            let blocked = blocks.contains_key(&p.id);
            serde_json::json!({
                "id": p.id,
                "name": p.name,
                "has_proxy": has_proxy,
                "blocked": blocked,
            })
        })
        .collect()
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ExtMember {
    id: String,
    received_at: u64,
    group_id: String,
    group_name: String,
    uid: String,
    name: String,
    profile_url: String,
    sub: String,
    source: String,
}

fn meta_file() -> PathBuf { ext_dir().join("meta.json") }
fn sessions_file() -> PathBuf { ext_dir().join("sessions.json") }
fn leads_file() -> PathBuf { ext_dir().join("leads.json") }
fn members_file() -> PathBuf { ext_dir().join("members.json") }
fn bridge_file() -> PathBuf { ext_dir().join("bridge_tasks.json") }
fn ops_file() -> PathBuf { ext_dir().join("custom_ops.json") }

fn next_id(prefix: &str) -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{prefix}-{}-{n}", now_s())
}

/* ----------------------------- Filtering Helpers ------------------------- */

fn normalize_vn_phone(raw: &str) -> String {
    let mut digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.starts_with("840") && digits.len() == 12 {
        digits = format!("0{}", &digits[3..]);
    } else if digits.starts_with("84") && digits.len() == 11 {
        digits = format!("0{}", &digits[2..]);
    }
    if digits.len() == 10 && digits.starts_with('0') && matches!(digits.as_bytes()[1], b'3' | b'5' | b'7' | b'8' | b'9') {
        digits
    } else {
        String::new()
    }
}

/// Lọc nhanh theo preset của Marketing Suite (HeySoft / HeyBay / none).
/// Trả về `Some((tier, category))` nếu giữ lại, `None` nếu loại bỏ.
fn evaluate_ext_lead(preset: &str, text: &str, intent: &str, phones: &[String], in_comments: bool) -> Option<(String, String)> {
    let norm = dedup_strip_vn(text);
    match preset {
        "heysoft" => {
            const INCLUDE: &[&str] = &[
                "can lam web", "can lam website", "can thiet ke web", "can thue lam web",
                "can lam app", "can lam phan mem", "can viet phan mem", "can lam landing",
                "muon lam web", "muon lam website", "muon lam app", "can don vi lam web",
                "tim don vi lam web", "tim ben lam web", "ai lam web", "co ai lam web",
                "bao gia lam web", "bao gia website", "xin bao gia web", "xin bao gia app",
                "trien khai odoo", "trien khai erp", "can lam erp", "tim chuyen gia odoo",
                "can lam chatbot", "can tim dev", "tim dev", "can thue code",
                "hoan thien appsheet", "google appsheet", "looking for odoo", "need someone to build",
            ];
            const EXCLUDE: &[&str] = &[
                "ben minh nhan", "ben em nhan", "team em nhan", "chuyen thiet ke web",
                "dich vu thiet ke", "tron goi chi", "gia chi tu", "khuyen mai",
                "tuyen dung", "tuyen nhan vien", "tuyen lap trinh", "gui cv", "nop cv",
                "do an", "tieu luan", "sinh vien", "ban khoa hoc", "guest post", "backlink",
                "hitclub", "sunwin", "go88", "tai xiu", "no hu",
            ];
            if EXCLUDE.iter().any(|w| norm.contains(w)) {
                return None;
            }
            let hit_inc = INCLUDE.iter().any(|w| norm.contains(w));
            let has_need_pair = (norm.contains("can ") || norm.contains("muon ") || norm.contains("tim ") || norm.contains("bao gia"))
                && (norm.contains("web") || norm.contains("app") || norm.contains("erp") || norm.contains("odoo") || norm.contains("phan mem"));
            if !hit_inc && !has_need_pair && !(in_comments && !phones.is_empty()) {
                return None;
            }
            let tier = if !phones.is_empty() { "Hạng S" } else { "Hạng A" };
            let cat = if norm.contains("odoo") || norm.contains("erp") {
                "ERP / Odoo"
            } else if norm.contains("app") {
                "Mobile App"
            } else {
                "Website / Phần mềm"
            };
            Some((tier.into(), cat.into()))
        }
        "heybay" => {
            const INCLUDE: &[&str] = &[
                "ve may bay", "dat ve", "ve doan", "san ve", "ve khu hoi", "ve tet",
                "du hoc", "xkld", "xuat khau lao dong", "visa", "chau au", "duc", "phap",
                "phan lan", "ha lan", "uc", "nhat ban", "han quoc", "bay thang", "qua canh",
                "hanh ly ky gui", "dai ly ve", "ve gia re",
            ];
            if !INCLUDE.iter().any(|w| norm.contains(w)) && !(in_comments && !phones.is_empty()) {
                return None;
            }
            let tier = if !phones.is_empty() && (norm.contains("doan") || norm.contains("du hoc") || norm.contains("xkld")) {
                "Hạng S"
            } else if !phones.is_empty() {
                "Hạng A"
            } else {
                "Hạng B"
            };
            Some((tier.into(), "HeyBay · Vé / Du học / Visa".into()))
        }
        _ => {
            let tier = if !phones.is_empty() && intent == "buyer" {
                "Hạng S"
            } else if !phones.is_empty() {
                "Hạng A"
            } else if intent == "buyer" {
                "Hạng B"
            } else {
                "Ext"
            };
            let cat = if in_comments {
                "Extension · Bình luận"
            } else if intent == "buyer" {
                "Extension · Ý định mua"
            } else if intent == "seller" {
                "Extension · Người bán"
            } else {
                "Extension · Feed"
            };
            Some((tier.into(), cat.into()))
        }
    }
}

pub(crate) fn normalize_fb_post_ref(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(String::new());
    }
    // 1) Graph API ID: <page_id>_<post_id>
    if let Some((a, b)) = s.split_once('_') {
        let a_ok = (6..=22).contains(&a.len()) && a.bytes().all(|c| c.is_ascii_digit());
        let b_num = (6..=22).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_digit());
        let b_pfb = b.starts_with("pfbid") && b.len() >= 14 && b.bytes().all(|c| c.is_ascii_alphanumeric());
        if a_ok && (b_num || b_pfb) {
            return Ok(format!("https://www.facebook.com/{a}/posts/{b}"));
        }
    }
    // 2) reel:<id> hoặc reel/<id>
    let low = s.to_ascii_lowercase();
    if let Some(rest) = low.strip_prefix("reel:").or_else(|| low.strip_prefix("reel/")) {
        let id = rest.trim_end_matches('/');
        if (6..=22).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit()) {
            return Ok(format!("https://www.facebook.com/reel/{id}/"));
        }
    }
    // 3) ID số thuần (8–22 chữ số)
    if (8..=22).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()) {
        return Ok(format!("https://www.facebook.com/{s}"));
    }
    // 4) pfbid0...
    if s.starts_with("pfbid") && s.len() >= 14 && s.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Ok(format!("https://www.facebook.com/{s}"));
    }
    // 5) Đường dẫn không có scheme
    let with_scheme = if low.starts_with("http://") || low.starts_with("https://") {
        s.to_string()
    } else if low.starts_with("www.facebook.com/")
        || low.starts_with("facebook.com/")
        || low.starts_with("m.facebook.com/")
        || low.starts_with("mbasic.facebook.com/")
        || low.starts_with("web.facebook.com/")
        || low.starts_with("fb.watch/")
    {
        format!("https://{s}")
    } else {
        return Err("Hãy nhập Post ID (vd: 1161934023411730_1181921401412992, 1181921401412992, pfbid0...) hoặc link https://www.facebook.com/...".into());
    };

    // Rửa sạch tham số tracking (__cft__, __tn__, mibextid, rdid, sfnsn, share_url, ref...) và chuẩn hoá host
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
        return Ok(clean_base);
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
        Ok(clean_base)
    } else {
        Ok(format!("{clean_base}?{}", kept.join("&")))
    }
}

pub(crate) fn extract_messenger_target(author_link: &str) -> Option<String> {
    let raw = author_link.trim();
    if raw.is_empty() {
        return None;
    }
    if !raw.contains('/') && !raw.contains(':') {
        return Some(raw.to_string());
    }
    if let Some(idx) = raw.find("id=") {
        let rest = &raw[idx + 3..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 5 {
            return Some(digits);
        }
    }
    let clean = raw.split(['?', '#']).next().unwrap_or(raw).trim_end_matches('/');
    let parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(pos) = parts.iter().position(|&p| p == "user" || p == "t") {
        if let Some(&cand) = parts.get(pos + 1) {
            if !cand.is_empty() {
                return Some(cand.to_string());
            }
        }
    }
    if let Some(&last) = parts.last() {
        let lo = last.to_ascii_lowercase();
        if !matches!(
            lo.as_str(),
            "facebook.com" | "www.facebook.com" | "m.facebook.com" | "profile.php" | "groups" | "posts" | "permalink" | "messages"
        ) {
            return Some(last.to_string());
        }
    }
    None
}

fn release_stale_tasks(tasks: &mut [BridgeTask]) -> bool {
    let now = now_s();
    let mut changed = false;
    for t in tasks.iter_mut() {
        let timeout_s = if t.action == "share_group" { 660 } else if !t.profile.is_empty() && t.profile != "extension" { 300 } else { 180 };
        if t.status == "running" && t.claimed_at > 0 && now.saturating_sub(t.claimed_at) > timeout_s {
            t.status = "queued".into();
            t.claimed_at = 0;
            changed = true;
        }
    }
    changed
}

/* ------------------------------ API Handlers ----------------------------- */

#[derive(Deserialize)]
pub(crate) struct HealthQuery {
    #[serde(default)]
    v: Option<String>,
}

pub(crate) async fn api_ext_health(Query(q): Query<HealthQuery>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut meta: ExtMeta = read_json_or(&meta_file());
    if let Some(ver) = q.v {
        if !ver.trim().is_empty() {
            meta.last_ping_at = now_s();
            meta.last_ext_version = ver.trim().to_string();
            let _ = write_json_atomic(&meta_file(), &meta, false);
        }
    }
    let leads: Vec<ExtLead> = read_json_or(&leads_file());
    let tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    let q_counts = ext_queue_counts(&tasks);
    let diag = ext_connection_diagnostics(&meta, now_s());
    Json(serde_json::json!({
        "ok": true,
        "service": "marketing-suite",
        "pid": std::process::id(),
        "ext_leads": leads.len(),
        "queued_bridge": q_counts["queued"],
        "queue_counts": q_counts,
        "connected": diag["connected"],
        "expected_ext_version": diag["expected_ext_version"],
        "version_mismatch": diag["version_mismatch"],
        "disconnect_reason": diag["disconnect_reason"],
        "recovery_action": diag["recovery_action"],
        "last_ping_at": meta.last_ping_at,
        "last_ext_version": meta.last_ext_version,
    }))
}

/// Trả Panel Token cho chính người dùng đã xác thực trong giao diện Panel (nút Copy Token).
pub(crate) async fn api_ext_token() -> Response {
    let (status, payload) = match read_panel_token() {
        Ok(token) => (StatusCode::OK, serde_json::json!({"ok": true, "token": token})),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({"ok": false, "error": "Không đọc được token xác thực của panel."}),
        ),
    };
    (status, [(axum::http::header::CACHE_CONTROL, "no-store")], Json(payload)).into_response()
}

pub(crate) async fn api_ext_state() -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let meta: ExtMeta = read_json_or(&meta_file());
    let sessions: Vec<ExtSession> = read_json_or(&sessions_file());
    let leads: Vec<ExtLead> = read_json_or(&leads_file());
    let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    if release_stale_tasks(&mut tasks) {
        let _ = write_json_atomic(&bridge_file(), &tasks, false);
    }
    let ops: Vec<serde_json::Value> = read_json_or(&ops_file());

    // Tuyệt đối không gửi giá trị cookie ra UI trình duyệt!
    let masked_sessions: Vec<serde_json::Value> = sessions
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.id,
                "platform": s.platform,
                "label": s.label,
                "user_id": s.user_id,
                "cookie_count": s.cookies.len(),
                "missing": s.missing,
                "logged_in": s.missing.is_empty(),
                "synced_at": s.synced_at,
            })
        })
        .collect();

    let now = now_s();
    let diag = ext_connection_diagnostics(&meta, now);
    let connected = diag["connected"].as_bool().unwrap_or(false);
    let q_counts = ext_queue_counts(&tasks);
    let ubuntu_profiles = ubuntu_profiles_view();
    let ubuntu_ready_count = ubuntu_profiles
        .iter()
        .filter(|p| p.get("blocked").and_then(|v| v.as_bool()) != Some(true))
        .count();
    let ubuntu_caps: serde_json::Value = read_json_or(&ext_dir().join("ubuntu_caps.json"));
    let all_members: Vec<ExtMember> = read_json_or(&members_file());
    let members_total = all_members.len();
    let members_preview: Vec<ExtMember> = all_members.into_iter().take(400).collect();

    Json(serde_json::json!({
        "ok": true,
        "connected": connected,
        "expected_ext_version": diag["expected_ext_version"],
        "version_mismatch": diag["version_mismatch"],
        "disconnect_reason": diag["disconnect_reason"],
        "recovery_action": diag["recovery_action"],
        "queue_counts": q_counts,
        "ubuntu_ready": ubuntu_ready_count > 0 && std::path::Path::new(&ubuntu_worker_py()).exists(),
        "ubuntu_ready_count": ubuntu_ready_count,
        "ubuntu_profiles": ubuntu_profiles,
        "ubuntu_caps": ubuntu_caps,
        "meta": meta,
        "sessions": masked_sessions,
        "leads": leads,
        "members": members_preview,
        "members_total": members_total,
        "bridge_tasks": tasks,
        "custom_ops": ops,
        "ext_path_windows": r"C:\TOOL\marketing-suite-local\extension",
    }))
}

#[derive(Deserialize)]
pub(crate) struct ExtSyncReq {
    platform: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    cookies: HashMap<String, String>,
    #[serde(default)]
    missing: Vec<String>,
    #[serde(default, rename = "userAgent")]
    user_agent: Option<String>,
}

pub(crate) async fn api_ext_sync(Json(req): Json<ExtSyncReq>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let plat = req.platform.trim().to_ascii_lowercase();
    if !matches!(plat.as_str(), "facebook" | "tiktok" | "zalo") {
        return Json(serde_json::json!({"ok": false, "error": "Nền tảng không hỗ trợ"}));
    }
    let user_id = req
        .cookies
        .get("c_user")
        .or_else(|| req.cookies.get("uid"))
        .cloned()
        .unwrap_or_default();
    let label = req
        .label
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if !user_id.is_empty() {
                format!("{} ({})", plat.to_uppercase(), user_id)
            } else {
                format!("{} (Chrome)", plat.to_uppercase())
            }
        });

    let mut sessions: Vec<ExtSession> = read_json_or(&sessions_file());
    let mut updated = false;
    let mut saved_id = String::new();
    for s in sessions.iter_mut() {
        let same = s.platform == plat && ((!user_id.is_empty() && s.user_id == user_id) || s.label.eq_ignore_ascii_case(&label));
        if same {
            s.label = label.clone();
            s.cookies = req.cookies.clone();
            s.missing = req.missing.clone();
            s.user_agent = req.user_agent.clone().unwrap_or_default();
            s.synced_at = now_s();
            updated = true;
            saved_id = s.id.clone();
            break;
        }
    }
    if !updated {
        saved_id = next_id("sess");
        sessions.insert(
            0,
            ExtSession {
                id: saved_id.clone(),
                platform: plat.clone(),
                label: label.clone(),
                user_id: user_id.clone(),
                cookies: req.cookies,
                missing: req.missing,
                user_agent: req.user_agent.unwrap_or_default(),
                synced_at: now_s(),
            },
        );
    }
    let _ = write_json_atomic(&sessions_file(), &sessions, true);

    let mut meta: ExtMeta = read_json_or(&meta_file());
    meta.last_ping_at = now_s();
    meta.last_sync_at = now_s();
    let _ = write_json_atomic(&meta_file(), &meta, false);

    Json(serde_json::json!({
        "ok": true,
        "updated": updated,
        "account": {
            "id": saved_id,
            "platform": plat,
            "label": label,
            "user_id": user_id,
        }
    }))
}

pub(crate) async fn api_ext_delete_session(Path(id): Path<String>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut sessions: Vec<ExtSession> = read_json_or(&sessions_file());
    sessions.retain(|s| s.id != id);
    let _ = write_json_atomic(&sessions_file(), &sessions, true);
    Json(serde_json::json!({"ok": true}))
}

#[derive(Deserialize)]
pub(crate) struct ExtLeadInput {
    #[serde(default)]
    author: String,
    #[serde(default, alias = "authorUrl", alias = "author_link")]
    author_url: Option<String>,
    #[serde(default)]
    text: String,
    #[serde(default, alias = "postUrl", alias = "post_url")]
    post_url: Option<String>,
    #[serde(default)]
    phones: Vec<String>,
    #[serde(default, alias = "groupId", alias = "group_id")]
    group_id: Option<String>,
    #[serde(default, alias = "groupName", alias = "group_name")]
    group_name: Option<String>,
    #[serde(default)]
    intent: Option<String>,
    #[serde(default, alias = "inComments", alias = "in_comments")]
    in_comments: bool,
    #[serde(default, alias = "creationTime", alias = "creation_time")]
    creation_time: Option<u64>,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ExtLeadsPushReq {
    #[serde(default, alias = "groupId")]
    group_id: Option<String>,
    #[serde(default, alias = "groupName")]
    group_name: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default, alias = "filterPreset")]
    filter_preset: Option<String>,
    #[serde(default = "default_true")]
    dedup: bool,
    #[serde(default)]
    leads: Vec<ExtLeadInput>,
}

pub(crate) async fn api_ext_push_leads(Json(req): Json<ExtLeadsPushReq>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let preset = req.filter_preset.as_deref().unwrap_or("none").trim().to_ascii_lowercase();
    let default_src = req.source.as_deref().unwrap_or("extension-feed");
    let default_gid = req.group_id.as_deref().unwrap_or("");
    let default_gname = req.group_name.as_deref().unwrap_or("");

    let mut stored: Vec<ExtLead> = read_json_or(&leads_file());
    let mut dedup_idx = load_dedup_index();
    let use_dedup = req.dedup && dedup_idx.enabled;
    if use_dedup {
        merge_gsheet_ledger_into(&mut dedup_idx);
    }

    let mut received = 0usize;
    let mut filtered_out = 0usize;
    let mut skipped_dup = 0usize;
    let mut created = 0usize;

    // Thu thập nhanh các khóa đã có trong kho Extension để tránh trùng cục bộ kể cả khi tắt dedup global.
    let mut local_posts: HashSet<String> = stored.iter().map(|l| dedup_norm_post_key(&l.post_url)).filter(|s| !s.is_empty()).collect();
    let mut local_fps: HashSet<String> = stored.iter().map(|l| dedup_text_fp(&l.text)).filter(|s| s.len() >= 20).collect();

    for item in req.leads {
        received += 1;
        let text = item.text.trim().to_string();
        let post_url = item.post_url.unwrap_or_default().trim().to_string();
        if text.is_empty() && post_url.is_empty() {
            continue;
        }
        let mut phones: Vec<String> = Vec::new();
        for p in &item.phones {
            let n = normalize_vn_phone(p);
            if !n.is_empty() && !phones.contains(&n) {
                phones.push(n);
            }
        }
        let intent = item.intent.unwrap_or_else(|| "unknown".into());
        let Some((tier, category)) = evaluate_ext_lead(&preset, &text, &intent, &phones, item.in_comments) else {
            filtered_out += 1;
            continue;
        };

        let pk = dedup_norm_post_key(&post_url);
        let fp = dedup_text_fp(&text);

        let is_dup = if use_dedup {
            // Bình luận nhiều khách cùng dưới 1 bài → không chặn theo post_url chung của bài, chỉ chặn theo SĐT & vân tay nội dung!
            let dup_post = !item.in_comments && dedup_idx.dedup_by_post_url && !pk.is_empty() && dedup_idx.seen_posts.contains(&pk);
            let dup_phone = dedup_idx.dedup_by_phone && phones.iter().any(|ph| dedup_idx.seen_phones.contains(ph));
            let dup_fp = dedup_idx.dedup_by_content && fp.len() >= 20 && dedup_idx.seen_fps.contains(&fp);
            dup_post || dup_phone || dup_fp
        } else {
            (!item.in_comments && !pk.is_empty() && local_posts.contains(&pk))
                || (fp.len() >= 20 && local_fps.contains(&fp))
        };

        if is_dup {
            skipped_dup += 1;
            continue;
        }

        if use_dedup {
            if !item.in_comments && !pk.is_empty() {
                dedup_idx.seen_posts.insert(pk.clone());
            }
            for ph in &phones {
                dedup_idx.seen_phones.insert(ph.clone());
            }
            if fp.len() >= 20 {
                dedup_idx.seen_fps.insert(fp.clone());
            }
        }
        if !item.in_comments && !pk.is_empty() {
            local_posts.insert(pk);
        }
        if fp.len() >= 20 {
            local_fps.insert(fp);
        }

        let zalo_url = phones.first().map(|p| format!("https://zalo.me/{p}")).unwrap_or_default();
        let gid = item.group_id.unwrap_or_else(|| default_gid.to_string());
        let gname = item
            .group_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| if !default_gname.is_empty() { default_gname.to_string() } else { gid.clone() });

        stored.insert(
            0,
            ExtLead {
                id: next_id("xlead"),
                received_at: now_s(),
                source: item.source.unwrap_or_else(|| default_src.to_string()),
                group_id: gid,
                group_name: gname,
                author: item.author.trim().to_string(),
                author_link: item.author_url.unwrap_or_default().trim().to_string(),
                post_url,
                phones,
                zalo_url,
                text,
                intent,
                in_comments: item.in_comments,
                filter_preset: preset.clone(),
                tier,
                category,
                creation_time: item.creation_time,
                dm_status: String::new(),
            },
        );
        created += 1;
    }

    // Giới hạn tối đa 2000 lead gần nhất trong kho Extension để UI luôn mượt.
    if stored.len() > 2000 {
        stored.truncate(2000);
    }

    let _ = write_json_atomic(&leads_file(), &stored, false);
    if use_dedup && (created > 0 || skipped_dup > 0) {
        dedup_idx.total_blocked += skipped_dup as u64;
        dedup_idx.last_updated = now_s();
        save_dedup_index(&dedup_idx);
    }

    let mut meta: ExtMeta = read_json_or(&meta_file());
    meta.last_ping_at = now_s();
    meta.total_received += received as u64;
    meta.total_deduped += skipped_dup as u64;
    meta.total_filtered_out += filtered_out as u64;
    let _ = write_json_atomic(&meta_file(), &meta, false);

    Json(serde_json::json!({
        "ok": true,
        "received": received,
        "filtered_out": filtered_out,
        "skipped_dup": skipped_dup,
        "created": created,
        "total": stored.len(),
    }))
}

pub(crate) async fn api_ext_delete_lead(Path(id): Path<String>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut stored: Vec<ExtLead> = read_json_or(&leads_file());
    stored.retain(|l| l.id != id);
    let _ = write_json_atomic(&leads_file(), &stored, false);
    Json(serde_json::json!({"ok": true, "total": stored.len()}))
}

pub(crate) async fn api_ext_clear_leads() -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let empty: Vec<ExtLead> = Vec::new();
    let _ = write_json_atomic(&leads_file(), &empty, false);
    Json(serde_json::json!({"ok": true}))
}

pub(crate) async fn api_ext_leads_csv() -> Response {
    let stored: Vec<ExtLead> = {
        let _g = ext_lock().lock().unwrap();
        read_json_or(&leads_file())
    };
    let mut csv = String::from("\u{feff}group,tier,category,source,author,phone,zalo_url,post_url,author_link,text\n");
    for r in &stored {
        let phones = r.phones.join(" ");
        let phone_cell = if phones.is_empty() { String::new() } else { format!("'{phones}") };
        let line = [
            csv_escape(&r.group_name),
            csv_escape(&r.tier),
            csv_escape(&r.category),
            csv_escape(&r.source),
            csv_escape(&r.author),
            csv_escape(&phone_cell),
            csv_escape(&r.zalo_url),
            csv_escape(&r.post_url),
            csv_escape(&r.author_link),
            csv_escape(&r.text),
        ]
        .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", "attachment; filename=\"extension-leads.csv\"".parse().unwrap());
    (headers, csv).into_response()
}

pub(crate) async fn api_ext_leads_sync_sheet() -> Json<serde_json::Value> {
    let stored: Vec<ExtLead> = {
        let _g = ext_lock().lock().unwrap();
        read_json_or(&leads_file())
    };
    if stored.is_empty() {
        return Json(serde_json::json!({"ok": true, "added": 0, "skipped_dup": 0, "note": "Chưa có lead nào từ Extension để đẩy"}));
    }
    let rows: Vec<serde_json::Value> = stored
        .iter()
        .map(|r| {
            serde_json::json!({
                "group_name": r.group_name,
                "tier": r.tier,
                "category": r.category,
                "age_label": "Mới quét (Extension)",
                "author": r.author,
                "phones": r.phones,
                "contacts": r.phones,
                "zalo_url": r.zalo_url,
                "emails": [],
                "post_url": r.post_url,
                "link": r.post_url,
                "author_link": r.author_link,
                "text": r.text,
                "opening_script": "",
            })
        })
        .collect();
    let payload_path = ext_dir().join("gsheet_payload.json");
    let Ok(json_txt) = serde_json::to_string(&rows) else {
        return Json(serde_json::json!({"ok": false, "error": "Không mã hoá được dữ liệu đồng bộ"}));
    };
    if let Err(e) = tokio::fs::write(&payload_path, json_txt).await {
        return Json(serde_json::json!({"ok": false, "error": e.to_string()}));
    }
    let res = run_gsheet_python(Some(&payload_path), "fb", false, None).await;
    let _ = tokio::fs::remove_file(&payload_path).await;
    match res {
        Ok(v) => Json(v),
        Err(e) => Json(serde_json::json!({"ok": false, "error": e})),
    }
}

/* ----------------------------- Group Sets Import ------------------------- */

#[derive(Deserialize)]
pub(crate) struct ExtGroupItem {
    #[serde(default, alias = "groupId")]
    group_id: String,
    #[serde(default)]
    url: String,
}

#[derive(Deserialize)]
pub(crate) struct ExtGroupsImportReq {
    #[serde(default)]
    name: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    groups: Vec<ExtGroupItem>,
}

pub(crate) async fn api_ext_groups_import(Json(req): Json<ExtGroupsImportReq>) -> Json<serde_json::Value> {
    let mut urls: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for g in req.groups {
        let u = if !g.url.trim().is_empty() {
            g.url.trim().trim_end_matches('/').to_string()
        } else if !g.group_id.trim().is_empty() {
            format!("https://www.facebook.com/groups/{}", g.group_id.trim())
        } else {
            continue;
        };
        if seen.insert(u.clone()) {
            urls.push(u);
        }
    }
    if urls.is_empty() {
        return Json(serde_json::json!({"ok": false, "error": "Danh sách nhóm rỗng"}));
    }
    let name = if req.name.trim().is_empty() {
        format!("🧩 Nhóm từ Extension ({} nhóm)", urls.len())
    } else {
        req.name.trim().to_string()
    };
    let filter = if req.filter.trim().is_empty() {
        "heysoft".to_string()
    } else {
        req.filter.trim().to_string()
    };
    let mut list = load_group_sets();
    let id = format!("gset-ext-{}", now_s());
    list.push(GroupSet {
        id: id.clone(),
        name: name.clone(),
        filter,
        links_text: urls.join("\n"),
        created: now_s(),
    });
    save_group_sets(&list);
    Json(serde_json::json!({"ok": true, "id": id, "name": name, "count": urls.len()}))
}

/* ---------------------------- 2-Way Bridge Queue ------------------------- */

#[derive(Deserialize)]
pub(crate) struct BridgeNextQuery {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    platform: Option<String>,
}

pub(crate) async fn api_ext_bridge_next(Query(q): Query<BridgeNextQuery>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut meta: ExtMeta = read_json_or(&meta_file());
    meta.last_ping_at = now_s();
    let _ = write_json_atomic(&meta_file(), &meta, false);

    let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    let mut changed = release_stale_tasks(&mut tasks);
    let mut picked: Option<BridgeTask> = None;

    for t in tasks.iter_mut() {
        if t.status != "queued" {
            continue;
        }
        // Tác vụ gán cho Ubuntu worker thì Chrome Extension trên Windows không tranh lấy.
        if !t.profile.is_empty() && t.profile != "extension" {
            continue;
        }
        if let Some(ref k) = q.kind {
            if !k.is_empty() && t.kind != *k {
                continue;
            }
        }
        if let Some(ref p) = q.platform {
            if !p.is_empty() && t.platform != *p {
                continue;
            }
        }
        t.status = "running".into();
        t.claimed_at = now_s();
        picked = Some(t.clone());
        changed = true;
        break;
    }

    if changed {
        let _ = write_json_atomic(&bridge_file(), &tasks, false);
    }

    Json(serde_json::json!({"ok": true, "task": picked}))
}

#[derive(Deserialize)]
pub(crate) struct BridgeEnqueueReq {
    kind: String, // "dm" | "scan" | "fetch"
    #[serde(default)]
    action: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    profile: String, // "" | "auto" | "<ubuntu_profile_id>" | "extension"
    #[serde(default)]
    label: String,
    #[serde(default, alias = "clientJobId", alias = "idempotencyKey", alias = "idempotency_key", alias = "job_id", alias = "jobId")]
    client_job_id: String,
    #[serde(default)]
    options: Option<serde_json::Value>,
    #[serde(default)]
    dm: Option<serde_json::Value>,
    #[serde(default)]
    request: Option<serde_json::Value>,
    #[serde(default, alias = "leadId")]
    lead_id: String,
}

fn spawn_ubuntu_worker(task_id: String) {
    tokio::spawn(async move {
        let worker = ubuntu_worker_py();
        let out = Command::new("python3")
            .arg(&worker)
            .arg("run")
            .arg(&task_id)
            .output()
            .await;
        // Nếu worker chết trước khi kịp báo /api/ext/bridge/result -> chốt failed để UI không treo.
        let err_msg = match out {
            Ok(o) if o.status.success() => None,
            Ok(o) => {
                let s = String::from_utf8_lossy(&o.stderr).trim().to_string();
                let so = String::from_utf8_lossy(&o.stdout).trim().to_string();
                Some(if !s.is_empty() { s } else if !so.is_empty() { so } else { format!("Ubuntu worker thoát mã {:?}", o.status.code()) })
            }
            Err(e) => Some(format!("Không chạy được Ubuntu worker: {e}")),
        };
        if let Some(msg) = err_msg {
            let _g = ext_lock().lock().unwrap();
            let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
            if let Some(t) = tasks.iter_mut().find(|x| x.id == task_id && x.status == "running") {
                t.status = "failed".into();
                t.finished_at = now_s();
                t.result = Some(serde_json::json!({"ok": false, "error": msg}));
                let _ = write_json_atomic(&bridge_file(), &tasks, false);
            }
        }
    });
}

pub(crate) async fn api_ext_bridge_enqueue(Json(mut req): Json<BridgeEnqueueReq>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    if !matches!(req.kind.as_str(), "dm" | "scan" | "fetch") {
        return Json(serde_json::json!({"ok": false, "error": "kind phải là dm | scan | fetch"}));
    }

    // Tự chuẩn hoá userId từ authorUrl nếu người gọi truyền authorUrl thay vì userId trần.
    if req.kind == "dm" {
        if let Some(ref mut dm) = req.dm {
            let has_id = dm.get("userId").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false)
                || dm.get("threadId").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            if !has_id {
                if let Some(au) = dm.get("authorUrl").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                    if let Some(uid) = extract_messenger_target(&au) {
                        dm["userId"] = serde_json::Value::String(uid);
                    }
                }
            }
            let text_ok = dm.get("text").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            let target_ok = dm.get("userId").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false)
                || dm.get("threadId").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            if !text_ok || !target_ok {
                return Json(serde_json::json!({"ok": false, "error": "Gửi DM cần đủ link/ID người nhận và nội dung tin nhắn"}));
            }
        } else {
            return Json(serde_json::json!({"ok": false, "error": "Thiếu thông tin dm"}));
        }
    }

    if req.kind == "scan" && matches!(req.action.as_str(), "share_group" | "bump" | "comments") {
        if let Some(ref mut opts) = req.options {
            let key = if req.action == "share_group" {
                if opts.get("postUrl").is_some() { "postUrl" } else { "url" }
            } else {
                "url"
            };
            if let Some(raw_v) = opts.get(key).and_then(|v| v.as_str()).map(|s| s.to_string()) {
                if !raw_v.trim().is_empty() {
                    match normalize_fb_post_ref(&raw_v) {
                        Ok(clean) => {
                            opts[key] = serde_json::Value::String(clean);
                        }
                        Err(e) => {
                            return Json(serde_json::json!({"ok": false, "error": e}));
                        }
                    }
                }
            }
        }
    }

    let label = if !req.label.trim().is_empty() {
        req.label.trim().to_string()
    } else if req.kind == "dm" {
        let who = req.dm.as_ref().and_then(|d| d.get("author").and_then(|x| x.as_str())).unwrap_or("Khách");
        format!("📩 Nhắn Messenger: {who}")
    } else if req.kind == "scan" {
        match req.action.as_str() {
            "feed" => "◎ Quét nhóm (GraphQL/DOM)".into(),
            "comments" => "💬 Quét bình luận bắt SĐT".into(),
            "groups" => "👥 Lấy danh sách nhóm đã join".into(),
            "members" => "👤 Cào thành viên nhóm (GraphQL + DOM)".into(),
            "share_group" => "↗ Chia sẻ bài vào nhóm (Share → Group)".into(),
            "bump" => "↑ Đẩy bài (spin-text)".into(),
            _ => format!("Scan: {}", req.action),
        }
    } else {
        "🌐 Chạy request trong tab".into()
    };

    let use_profile = if req.profile.trim().is_empty() {
        if req.kind == "fetch" { "extension".to_string() } else { "auto".to_string() }
    } else {
        req.profile.trim().to_string()
    };
    let run_on_ubuntu = use_profile != "extension" && matches!(req.kind.as_str(), "dm" | "scan");

    let new_task = BridgeTask {
        id: next_id("brg"),
        client_job_id: req.client_job_id.trim().to_string(),
        kind: req.kind,
        action: req.action,
        platform: if req.platform.is_empty() { "facebook".into() } else { req.platform },
        profile: use_profile,
        label,
        options: req.options,
        dm: req.dm,
        request: req.request,
        lead_id: req.lead_id.clone(),
        status: if run_on_ubuntu { "running".into() } else { "queued".into() },
        created_at: now_s(),
        claimed_at: if run_on_ubuntu { now_s() } else { 0 },
        finished_at: 0,
        result: None,
    };

    let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    let (task, deduped) = enqueue_bridge_task_idempotent(&mut tasks, new_task);
    if !deduped {
        let _ = write_json_atomic(&bridge_file(), &tasks, false);

        if !req.lead_id.is_empty() {
            let mut leads: Vec<ExtLead> = read_json_or(&leads_file());
            if let Some(l) = leads.iter_mut().find(|x| x.id == req.lead_id) {
                l.dm_status = "queued".into();
                let _ = write_json_atomic(&leads_file(), &leads, false);
            }
        }

        if run_on_ubuntu {
            spawn_ubuntu_worker(task.id.clone());
        }
    }

    Json(serde_json::json!({
        "ok": true,
        "deduped": deduped,
        "task": task,
        "runner": if run_on_ubuntu { "ubuntu" } else { "extension" }
    }))
}

#[derive(Deserialize)]
pub(crate) struct BridgeResultReq {
    #[serde(alias = "taskId")]
    task_id: String,
    result: serde_json::Value,
}

pub(crate) async fn api_ext_bridge_result(Json(req): Json<BridgeResultReq>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    let ok = req.result.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    let (found, already_recorded, lead_to_update) =
        record_bridge_result_idempotent(&mut tasks, &req.task_id, &req.result);
    if found && !already_recorded {
        let _ = write_json_atomic(&bridge_file(), &tasks, false);
    }

    if !already_recorded && !lead_to_update.is_empty() {
        let mut leads: Vec<ExtLead> = read_json_or(&leads_file());
        if let Some(l) = leads.iter_mut().find(|x| x.id == lead_to_update) {
            l.dm_status = if ok { "sent".into() } else { "failed".into() };
            let _ = write_json_atomic(&leads_file(), &leads, false);
        }
    }

    Json(serde_json::json!({"ok": true, "found": found, "already_recorded": already_recorded}))
}

pub(crate) async fn api_ext_bridge_delete(Path(id): Path<String>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut tasks: Vec<BridgeTask> = read_json_or(&bridge_file());
    tasks.retain(|t| t.id != id);
    let _ = write_json_atomic(&bridge_file(), &tasks, false);
    Json(serde_json::json!({"ok": true}))
}

/* ----------------------------- Ext Members ------------------------------- */

#[derive(Deserialize)]
pub(crate) struct ExtMemberInput {
    #[serde(default)]
    uid: String,
    #[serde(default)]
    name: String,
    #[serde(default, alias = "url", alias = "profileUrl", alias = "profile_url")]
    profile_url: String,
    #[serde(default)]
    sub: String,
}

#[derive(Deserialize)]
pub(crate) struct ExtMembersPushReq {
    #[serde(default, alias = "groupId")]
    group_id: String,
    #[serde(default, alias = "groupName")]
    group_name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    members: Vec<ExtMemberInput>,
}

pub(crate) async fn api_ext_push_members(Json(req): Json<ExtMembersPushReq>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut stored: Vec<ExtMember> = read_json_or(&members_file());
    let mut seen: HashSet<String> = stored
        .iter()
        .map(|m| if !m.uid.is_empty() { format!("uid:{}", m.uid) } else { m.profile_url.to_lowercase() })
        .collect();

    let src = if req.source.trim().is_empty() { "ubuntu-members".to_string() } else { req.source.trim().to_string() };
    let gname = if req.group_name.trim().is_empty() { req.group_id.trim().to_string() } else { req.group_name.trim().to_string() };
    let received = req.members.len();
    let mut created = 0usize;
    let mut skipped_dup = 0usize;

    for m in req.members {
        let uid = m.uid.trim().to_string();
        let url = if !uid.is_empty() {
            format!("https://www.facebook.com/profile.php?id={uid}")
        } else {
            m.profile_url.trim().to_string()
        };
        if uid.is_empty() && url.is_empty() {
            continue;
        }
        let key = if !uid.is_empty() { format!("uid:{uid}") } else { url.to_lowercase() };
        if !seen.insert(key) {
            skipped_dup += 1;
            continue;
        }
        stored.insert(
            0,
            ExtMember {
                id: next_id("xmem"),
                received_at: now_s(),
                group_id: req.group_id.trim().to_string(),
                group_name: gname.clone(),
                uid,
                name: m.name.trim().to_string(),
                profile_url: url,
                sub: m.sub.trim().to_string(),
                source: src.clone(),
            },
        );
        created += 1;
    }

    if stored.len() > 10000 {
        stored.truncate(10000);
    }
    let _ = write_json_atomic(&members_file(), &stored, false);
    Json(serde_json::json!({
        "ok": true,
        "received": received,
        "created": created,
        "skipped_dup": skipped_dup,
        "total": stored.len(),
    }))
}

pub(crate) async fn api_ext_delete_member(Path(id): Path<String>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut stored: Vec<ExtMember> = read_json_or(&members_file());
    stored.retain(|m| m.id != id);
    let _ = write_json_atomic(&members_file(), &stored, false);
    Json(serde_json::json!({"ok": true, "total": stored.len()}))
}

pub(crate) async fn api_ext_clear_members() -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let empty: Vec<ExtMember> = Vec::new();
    let _ = write_json_atomic(&members_file(), &empty, false);
    Json(serde_json::json!({"ok": true}))
}

pub(crate) async fn api_ext_members_csv() -> Response {
    let stored: Vec<ExtMember> = {
        let _g = ext_lock().lock().unwrap();
        read_json_or(&members_file())
    };
    let mut csv = String::from("\u{feff}group,uid,name,profile_url,subtitle,source\n");
    for m in &stored {
        let uid_cell = if m.uid.is_empty() { String::new() } else { format!("'{}", m.uid) };
        let line = [
            csv_escape(&m.group_name),
            csv_escape(&uid_cell),
            csv_escape(&m.name),
            csv_escape(&m.profile_url),
            csv_escape(&m.sub),
            csv_escape(&m.source),
        ]
        .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "text/csv; charset=utf-8".parse().unwrap());
    headers.insert("content-disposition", "attachment; filename=\"extension-members.csv\"".parse().unwrap());
    (headers, csv).into_response()
}

/* ----------------------------- Fanpage Posts (by ID) --------------------- */

#[derive(Deserialize)]
pub(crate) struct FanpagePostsQuery {
    #[serde(default)]
    page_id: Option<String>,
    #[serde(default)]
    limit: Option<u32>,
}

pub(crate) async fn api_ext_fanpage_posts(Query(q): Query<FanpagePostsQuery>) -> Json<serde_json::Value> {
    let worker = ubuntu_worker_py();
    let pid = q.page_id.unwrap_or_default();
    let lim = q.limit.unwrap_or(15).clamp(1, 30).to_string();
    let out = Command::new("python3")
        .arg(&worker)
        .arg("fanpage-posts")
        .arg(&pid)
        .arg(&lim)
        .output()
        .await;
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout);
            match serde_json::from_str::<serde_json::Value>(s.trim()) {
                Ok(v) => Json(v),
                Err(e) => Json(serde_json::json!({"ok": false, "error": format!("Lỗi đọc danh sách bài Fanpage: {e}")})),
            }
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            Json(serde_json::json!({"ok": false, "error": if err.is_empty() { "Không lấy được bài Fanpage".into() } else { err }}))
        }
        Err(e) => Json(serde_json::json!({"ok": false, "error": format!("Không gọi được worker lấy bài Fanpage: {e}")})),
    }
}

/* ----------------------------- Custom Ops -------------------------------- */

pub(crate) async fn api_ext_custom_ops_list() -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let ops: Vec<serde_json::Value> = read_json_or(&ops_file());
    Json(serde_json::json!({"ok": true, "ops": ops}))
}

pub(crate) async fn api_ext_custom_ops_save(Json(mut op): Json<serde_json::Value>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let id = next_id("op");
    if let Some(obj) = op.as_object_mut() {
        obj.insert("id".into(), serde_json::Value::String(id.clone()));
        obj.insert("saved_at".into(), serde_json::Value::Number(now_s().into()));
    }
    let mut ops: Vec<serde_json::Value> = read_json_or(&ops_file());
    ops.insert(0, op.clone());
    if ops.len() > 200 {
        ops.truncate(200);
    }
    let _ = write_json_atomic(&ops_file(), &ops, false);
    Json(serde_json::json!({"ok": true, "id": id, "op": op}))
}

pub(crate) async fn api_ext_custom_ops_delete(Path(id): Path<String>) -> Json<serde_json::Value> {
    let _g = ext_lock().lock().unwrap();
    let mut ops: Vec<serde_json::Value> = read_json_or(&ops_file());
    ops.retain(|o| o.get("id").and_then(|v| v.as_str()) != Some(id.as_str()));
    let _ = write_json_atomic(&ops_file(), &ops, false);
    Json(serde_json::json!({"ok": true}))
}

#[cfg(test)]
mod ext_bridge_tests {
    use super::*;

    #[test]
    fn duplicate_client_job_id_writes_only_once() {
        let mut tasks: Vec<BridgeTask> = Vec::new();
        let t1 = BridgeTask {
            id: "brg-1".into(),
            client_job_id: "ext-job-dup-001".into(),
            kind: "scan".into(),
            action: "feed".into(),
            platform: "facebook".into(),
            profile: "extension".into(),
            label: "Quet nhom lan 1".into(),
            status: "queued".into(),
            created_at: 1000,
            ..Default::default()
        };
        let t2 = BridgeTask {
            id: "brg-2".into(),
            client_job_id: "ext-job-dup-001".into(),
            kind: "scan".into(),
            action: "feed".into(),
            platform: "facebook".into(),
            profile: "extension".into(),
            label: "Quet nhom lan 2".into(),
            status: "queued".into(),
            created_at: 1005,
            ..Default::default()
        };

        let (saved1, dedup1) = enqueue_bridge_task_idempotent(&mut tasks, t1);
        assert!(!dedup1);
        assert_eq!(saved1.id, "brg-1");
        assert_eq!(tasks.len(), 1);

        let (saved2, dedup2) = enqueue_bridge_task_idempotent(&mut tasks, t2);
        assert!(dedup2);
        assert_eq!(saved2.id, "brg-1");
        assert_eq!(tasks.len(), 1);
    }

    #[test]
    fn finalized_bridge_result_is_idempotent() {
        let mut tasks = vec![BridgeTask {
            id: "brg-10".into(),
            status: "running".into(),
            lead_id: "xl-1".into(),
            ..Default::default()
        }];
        let res1 = serde_json::json!({"ok": true, "sent": true});
        let (found1, already1, lead1) = record_bridge_result_idempotent(&mut tasks, "brg-10", &res1);
        assert!(found1);
        assert!(!already1);
        assert_eq!(lead1, "xl-1");
        assert_eq!(tasks[0].status, "done");

        let res2 = serde_json::json!({"ok": false, "error": "duplicate late retry"});
        let (found2, already2, lead2) = record_bridge_result_idempotent(&mut tasks, "brg-10", &res2);
        assert!(found2);
        assert!(already2);
        assert!(lead2.is_empty());
        assert_eq!(tasks[0].status, "done");
    }

    #[test]
    fn ext_diagnostics_detects_disconnect_and_version_mismatch() {
        let disconnected = ExtMeta { last_ping_at: 100, last_ext_version: "2.0.1".into(), ..Default::default() };
        let d1 = ext_connection_diagnostics(&disconnected, 1000);
        assert_eq!(d1["connected"], false);
        assert!(!d1["recovery_action"].as_str().unwrap_or("").is_empty());

        let mismatch = ExtMeta { last_ping_at: 990, last_ext_version: "1.9.0".into(), ..Default::default() };
        let d2 = ext_connection_diagnostics(&mismatch, 1000);
        assert_eq!(d2["connected"], true);
        assert_eq!(d2["version_mismatch"], true);
        assert!(d2["recovery_action"].as_str().unwrap_or("").contains(EXPECTED_EXT_VERSION));
    }
}
