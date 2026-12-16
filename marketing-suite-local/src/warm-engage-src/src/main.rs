// warm-engage — script LIKE + COMMENT nuôi tương tác cho acc Facebook (chạy trong nhóm).
//
// NGUYÊN TẮC AN TOÀN (bắt buộc, theo quy định của user):
// - 2 pha tách bạch: `--plan` chỉ QUÉT và lập kế hoạch (không bấm gì), `--run` chỉ chạy
//   đúng kế hoạch đã lập sau khi người gõ mã duyệt. Không có đường nào để tool tự
//   tương tác ngoài kế hoạch đã duyệt.
// - Comment lấy từ kho người dùng soạn (comments.txt, hỗ trợ spintax {a|b}) — tool
//   không tự bịa nội dung, không giả làm khách hàng, không chèn chào bán dịch vụ.
// - Trần cứng: tổng số hành động/lượt (--max-actions), số bài/nhóm (--per-group),
//   giãn cách ngẫu nhiên giữa 2 hành động (--gap-min/--gap-max), chỉ chạy 08:00–21:30 ICT.
// - Gặp checkpoint / bị giới hạn / văng đăng nhập ở BẤT KỲ điểm nào → DỪNG TOÀN BỘ.
// - Bỏ qua: bài đã thích, bài được tài trợ (quảng cáo), bài không có chữ, bài của
//   chính acc (--self-name), bài đã tương tác ở các lượt trước (work/seen.json).
// - Mỗi hành động đều chụp ảnh minh chứng vào work/shots/ và ghi status.json.
use base64::Engine;
use chromiumoxide::cdp::browser_protocol::dom::{
    GetDocumentParams, QuerySelectorParams, SetFileInputFilesParams,
};
use chromiumoxide::cdp::browser_protocol::emulation::{
    SetGeolocationOverrideParams, SetLocaleOverrideParams, SetTimezoneOverrideParams,
    SetUserAgentOverrideParams,
};
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchKeyEventParams, DispatchKeyEventType, DispatchMouseEventParams,
    DispatchMouseEventType, InsertTextParams, MouseButton,
};
use chromiumoxide::cdp::browser_protocol::page::{
    AddScriptToEvaluateOnNewDocumentParams, CaptureScreenshotFormat, CaptureScreenshotParams,
};
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ----------------------------- kiểu dữ liệu -----------------------------

#[derive(Clone, Serialize, Deserialize)]
struct PlanItem {
    group_ref: String,
    post_key: String, // id bài viết trích từ permalink (/posts/<id> hoặc story_fbid)
    post_url: String,
    author: String,
    snippet: String,
    action: String, // "like" | "like_comment" | "comment"
    comment: String, // rỗng nếu action == "like"
    #[serde(default)]
    draft_from_smart_commenter: bool,
    #[serde(default)]
    is_b2b: bool,
    #[serde(default)]
    need_summary: String,
    #[serde(default)]
    guide_id: String,
    #[serde(default)]
    brand: String,
    #[serde(default)]
    allow_phone_fallback: bool,
    #[serde(default)]
    fallback_image_path: String,
}

impl PlanItem {
    fn wants_reaction(&self) -> bool {
        matches!(self.action.as_str(), "like" | "like_comment")
    }

    fn wants_comment(&self) -> bool {
        matches!(self.action.as_str(), "comment" | "like_comment") && !self.comment.trim().is_empty()
    }
}

#[cfg(test)]
mod plan_item_tests {
    use super::{is_heybay_smart_draft, PlanItem};

    #[test]
    fn comment_only_runs_no_reaction_and_old_plans_keep_their_actions() {
        for (action, comment, reaction, sends_comment) in [
            ("comment", "a relevant draft", false, true),
            ("comment", " ", false, false),
            ("like", "", true, false),
            ("like_comment", "a relevant draft", true, true),
            ("like_comment", "", true, false),
        ] {
            let item: PlanItem = serde_json::from_value(serde_json::json!({
                "group_ref": "test", "post_key": "123", "post_url": "",
                "author": "", "snippet": "", "action": action, "comment": comment,
            })).unwrap();
            assert_eq!(item.wants_reaction(), reaction);
            assert_eq!(item.wants_comment(), sends_comment);
            assert!(!item.draft_from_smart_commenter);
        }
    }

    #[test]
    fn selected_heybay_drafts_are_marked() {
        assert!(is_heybay_smart_draft("HeyBay", "like_comment", "a relevant draft"));
        assert!(!is_heybay_smart_draft("HeyBay", "like", "a like-only row"));
        assert!(!is_heybay_smart_draft("HeyBay", "like_comment", " "));
        assert!(!is_heybay_smart_draft("Green Power Sài Gòn", "like_comment", "other brand"));
    }
}

#[derive(Serialize, Deserialize)]
struct Plan {
    code: String, // mã duyệt 8 ký tự — --run phải khớp mã này
    created: u64,
    profile: String,
    #[serde(default)]
    profile_id: String,
    #[serde(default)]
    author_name: String,
    items: Vec<PlanItem>,
}

#[derive(Clone, Serialize)]
struct ItemStatus {
    post_key: String,
    group_ref: String,
    action: String,
    status: String, // cho|dang_lam|xong|bo_qua|khong_chac|can_tham_gia|cho_duyet|tu_choi|loi
    note: String,
    shot: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    comment: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    run_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    verification_status: String,
    verified_full_text: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    verified_author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    verified_comment_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    verified_comment_permalink: String,
    tag_expected: bool,
    tag_verified: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    tag_href: String,
    used_phone_fallback: bool,
    #[serde(default)]
    used_image_fallback: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    fallback_image_file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    verification_reason: String,
}

#[derive(Serialize)]
struct RunStatus {
    state: String, // dang_chay|xong|dung_checkpoint|dung_het_dang_nhap|dung_loi
    profile: String,
    plan_code: String,
    dry_run: bool,
    current: i64,
    items: Vec<ItemStatus>,
    updated: u64,
}

impl RunStatus {
    fn from_plan(plan: &Plan, dry_run: bool) -> Self {
        Self {
            state: "dang_chay".into(),
            profile: plan.profile.clone(),
            plan_code: plan.code.clone(),
            dry_run,
            current: -1,
            items: plan
                .items
                .iter()
                .map(|item| ItemStatus {
                    post_key: item.post_key.clone(),
                    group_ref: item.group_ref.clone(),
                    action: item.action.clone(),
                    status: "cho".into(),
                    note: String::new(),
                    shot: String::new(),
                    comment: String::new(),
                    run_id: String::new(),
                    verification_status: String::new(),
                    verified_full_text: false,
                    verified_author: String::new(),
                    verified_comment_id: String::new(),
                    verified_comment_permalink: String::new(),
                    tag_expected: false,
                    tag_verified: false,
                    tag_href: String::new(),
                    used_phone_fallback: false,
                    used_image_fallback: false,
                    fallback_image_file: String::new(),
                    verification_reason: String::new(),
                })
                .collect(),
            updated: now_s(),
        }
    }
}

#[cfg(test)]
#[test]
fn run_status_serializes_its_own_plan_identity() {
    let plan = Plan {
        code: "testcode".into(),
        created: 1,
        profile: "/tmp/test-profile/".into(),
        profile_id: "acc02".into(),
        author_name: "Nion Ethan".into(),
        items: vec![],
    };
    let mut status = RunStatus::from_plan(&plan, false);
    status.state = "dung_checkpoint".into();
    let json = serde_json::to_value(status).unwrap();
    assert_eq!(json["profile"], plan.profile);
    assert_eq!(json["plan_code"], plan.code);
    assert_eq!(json["state"], "dung_checkpoint");
}

#[derive(Default, Serialize, Deserialize)]
struct Seen {
    posts: HashSet<String>,              // post_key đã tương tác
    comment_counts: HashMap<String, u32>, // số lần đã dùng từng mẫu comment (đã expand)
    #[serde(default)]
    reacted_posts: HashMap<String, HashSet<String>>, // đã có cảm xúc từ trước, theo profile
}

// ----------------------------- tiện ích -----------------------------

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
    fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() {
            None
        } else {
            Some(&v[(self.next() % v.len() as u64) as usize])
        }
    }
}

fn group_url(g: &str) -> String {
    if g.starts_with("http") {
        g.to_string()
    } else if !g.is_empty() && g.chars().all(|c| c.is_ascii_digit()) {
        format!("https://www.facebook.com/groups/{g}")
    } else if g.contains("facebook.com") {
        format!("https://{g}")
    } else {
        format!("https://www.facebook.com/groups/{g}")
    }
}

fn arg_val(args: &[String], k: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone())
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

fn plan_code(created: u64, n: usize) -> String {
    // mã duyệt ngắn suy từ thời gian tạo + số item — đủ để người đối chiếu đúng kế hoạch
    let mut x = created ^ ((n as u64) << 32) ^ 0x9e37_79b9_7f4a_7c15;
    let mut s = String::new();
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        let c = (x % 36) as u8;
        s.push(if c < 10 { (b'0' + c) as char } else { (b'a' + (c - 10)) as char });
    }
    s
}

/// expand spintax {a|b|c} — chọn ngẫu nhiên 1 biến thể cho mỗi cụm.
fn expand_spintax(tpl: &str, rng: &mut Rng) -> String {
    let mut out = String::new();
    let mut rest = tpl;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let inner = &after[..close];
                let opts: Vec<&str> = inner.split('|').collect();
                out.push_str(rng.pick(&opts).copied().unwrap_or(""));
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

// ----------------------------- proxy relay -----------------------------
// (giống fb-group-crawler) Chromium không dùng được proxy http://user:pass@
// trực tiếp → relay TCP ở 127.0.0.1 chèn Proxy-Authorization. Trả về
// "127.0.0.1:<port>"; proxy không có đăng nhập → None (dùng thẳng).

fn find_subseq(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

async fn start_proxy_relay(proxy: &str) -> Option<String> {
    let (scheme, rest) = proxy.split_once("://")?;
    if scheme.starts_with("socks") {
        return None;
    }
    let (userinfo, hostport) = rest.rsplit_once('@')?;
    let auth = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(userinfo.as_bytes())
    );
    let upstream = hostport.trim_end_matches('/').to_string();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.ok()?;
    let local = listener.local_addr().ok()?;
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((mut client, _)) => {
                    let upstream = upstream.clone();
                    let auth = auth.clone();
                    tokio::spawn(async move {
                        let _ = relay_conn(&mut client, &upstream, &auth).await;
                    });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    });
    Some(local.to_string())
}

async fn relay_conn(
    client: &mut tokio::net::TcpStream,
    upstream: &str,
    auth: &str,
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
    let mut server = tokio::net::TcpStream::connect(upstream).await?;
    if method.eq_ignore_ascii_case("CONNECT") {
        let req = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Authorization: {auth}\r\nProxy-Connection: keep-alive\r\n\r\n");
        server.write_all(req.as_bytes()).await?;
        let mut rbuf: Vec<u8> = Vec::with_capacity(4096);
        let mut t2 = [0u8; 2048];
        let ok = loop {
            if let Some(pos) = find_subseq(&rbuf, b"\r\n\r\n") {
                let h = String::from_utf8_lossy(&rbuf[..pos]).to_string();
                break h.contains(" 200");
            }
            match server.read(&mut t2).await {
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
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = tokio::io::copy_bidirectional(client, &mut server).await;
    } else {
        let mut fwd = String::new();
        fwd.push_str(&first);
        fwd.push_str("\r\n");
        for l in lines {
            if l.is_empty() {
                continue;
            }
            if l.to_ascii_lowercase().starts_with("proxy-authorization:") {
                continue;
            }
            fwd.push_str(l);
            fwd.push_str("\r\n");
        }
        fwd.push_str(&format!("Proxy-Authorization: {auth}\r\n\r\n"));
        server.write_all(fwd.as_bytes()).await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = tokio::io::copy_bidirectional(client, &mut server).await;
    }
    Ok(())
}

// ----------------------------- trình duyệt -----------------------------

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

async fn screenshot(page: &chromiumoxide::Page, path: &Path) {
    let params = CaptureScreenshotParams::builder()
        .format(CaptureScreenshotFormat::Png)
        .build();
    if let Ok(Ok(resp)) = tokio::time::timeout(Duration::from_secs(20), page.execute(params)).await {
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&resp.result.data) {
            let _ = std::fs::write(path, bytes);
        }
    }
}

const JS_SAFETY: &str = r#"() => {
  const t = (document.body ? document.body.innerText : '').slice(0, 6000);
  const url = location.href;
  const loginForm = (!!document.querySelector('input[name="email"]') && !!document.querySelector('input[name="pass"]')) || /\/login\b/i.test(url);
  const checkpoint =
    url.includes('/checkpoint') ||
    /xác minh danh tính|verify your identity|confirm your identity|tài khoản.*bị khóa|account has been locked|tạm thời bị chặn|temporarily blocked|bạn đang bị hạn chế|account is restricted|chúng tôi đã giới hạn|we limit how often|hành động bị chặn|action blocked|không thể đăng bài|không thể bình luận|không thể thích|không thể tham gia|can't post|can't comment|vi phạm tiêu chuẩn cộng đồng|goes against our community standards|để ngăn chặn mọi hành vi sử dụng sai|prevent any misuse|bạn hiện không thể sử dụng tính năng này|you can't use this feature right now/i.test(t);
  return JSON.stringify({ loginForm, checkpoint });
}"#;

// Thu thập bài ở feed nhóm (bản v3 — chẩn đoán DIAG 29/11 tối):
// - KHÔNG lọc theo nhãn "Bình luận dưới tên..." nữa: DIAG chứng minh ở biến thể
//   feed hiện tại, article MANG key bài duy nhất lại chính là các article bị
//   gắn nhãn đó (withKey=0 nhưng withKeyAny=2, withBarAny=2) → cổng nhãn cũ
//   giết sạch bài thật. Article không có key bài vẫn bị bỏ ở bước key; pha run
//   xác minh lại trên permalink trước khi tương tác.
// - Tác giả ưu tiên trích từ nhãn nút "…về bài viết của <tác giả>", fallback
//   link /user/ đầu tiên có chữ trong article.
// - Permalink ưu tiên link KHÔNG chứa comment_id, chuẩn hoá bỏ query.
// - Trạng thái đã-thả-cảm-xúc đọc từ nút "Bày tỏ cảm xúc <X> về bài viết của..."
//   (X rỗng = chưa thả). Ở feed nút này có thể vắng → liked=false tạm, pha run
//   sẽ xác nhận lại chính xác trên trang permalink.
const JS_EXPAND_SEE_MORE: &str = r#"() => {
  const arts = Array.from(document.querySelectorAll('[role="article"]'))
    .filter(a => !a.parentElement.closest('[role="article"]'));
  let clicked = 0;
  for (const a of arts) {
    const btns = Array.from(a.querySelectorAll('[role="button"], div[dir="auto"] [role="button"]'));
    for (const b of btns) {
      if (b.closest('[role="article"]') !== a) continue;
      const t = (b.innerText || '').trim();
      if (t === 'Xem thêm' || t === 'See more') {
        try { b.click(); clicked++; } catch(e) {}
      }
    }
  }
  return clicked > 0;
}"#;

const JS_POST_REACTION_STATE: &str = r#"(button) => {
  const rawAria = (button.getAttribute('aria-label') || '').trim();
  const rawTxt = ((button.innerText || '').replace(/\s+/g, ' ').trim());
  const label = rawAria || rawTxt;
  if (!label) return null;
  if (/\bcomment\b|\breply\b|bình luận|phản hồi|trả lời|comentario|commentaire|kommentar|تعليق|رد/i.test(label)) return null;
  const rmVi = label.match(/^(?:Gỡ\s+(Thích|Yêu thích|Thương thương|Haha|Wow|Buồn|Phẫn nộ|cảm xúc)|Bỏ\s+thích)(?:\s|$)/i);
  if (rmVi) {
    const r = (rmVi[1] || '').trim();
    return (r && r.toLowerCase() !== 'cảm xúc') ? r : 'Thích';
  }
  const rmEn = label.match(/^(?:Remove|Quitar|Supprimer|Entfernen|إزالة)\s+(Like|Love|Care|Haha|Wow|Sad|Angry|reaction|Me gusta|Me encanta|J'aime|Gefällt mir|أعجبني|تفاعل)(?:\s|$)/i);
  if (rmEn) {
    const r = (rmEn[1] || '').trim();
    return (r && !/^(reaction|تفاعل)$/i.test(r)) ? r : 'Like';
  }
  if (button.getAttribute('aria-pressed') === 'true' && /^(?:Thích|Yêu thích|Thương thương|Haha|Wow|Buồn|Phẫn nộ|Like|Love|Care|Sad|Angry|Me gusta|Me encanta|J'aime|Gefällt mir|أعجبني)$/i.test(label)) {
    return label;
  }
  if (!/^(?:(?:Thích|Like|Me gusta|J'aime|Gefällt mir|أعجبني)$|(?:Bày tỏ cảm xúc|React|Reaccionar|Réagir|Reagieren|تفاعل)(?:\s|$))/i.test(label)) return null;
  if (button.getAttribute('aria-pressed') === 'true') return 'Thích';
  return '';
}"#;

const JS_COLLECT_POSTS: &str = r#"() => {
  const readReaction = __POST_REACTION_STATE__;
  const ARTICLE = '[role="article"]';
  const MESSAGE = '[data-ad-rendering-role="story_message"],[data-ad-preview="message"],[data-ad-comet-preview="message"]';
  const isReply = el => /^(Bình luận|Comment|Trả lời|Reply|Phản hồi)(?:\s|[:.…]|$)/i.test(el.getAttribute('aria-label') || '');
  const text = el => (el.innerText || '').replace(/\s+/g, ' ').trim();
  const roots = new Set(Array.from(document.querySelectorAll(ARTICLE))
    .filter(a => !a.parentElement?.closest(ARTICLE) && !isReply(a)));
  // Feed nhóm có thể đặt nội dung bài ngoài article, chỉ đánh role=article cho bình luận nổi bật.
  for (const feed of document.querySelectorAll('[role="feed"]')) {
    for (const card of feed.children) if (card.querySelector(MESSAGE)) roots.add(card);
  }
  const out = new Map();
  for (const root of roots) {
    if (root.matches(ARTICLE) && isReply(root)) continue;
    const belongsToPost = el => {
      const owner = el.closest(ARTICLE);
      return !owner || (!isReply(owner) && (owner === root
        || (root.contains(owner) && !owner.parentElement?.closest(ARTICLE))));
    };
    const messages = Array.from(root.querySelectorAll(MESSAGE))
      .filter(el => belongsToPost(el) && !el.parentElement?.closest(MESSAGE));
    const buttons = Array.from(root.querySelectorAll('[role="button"],button')).filter(belongsToPost);
    const hasPostBar = buttons.some(b => {
      const label = (b.getAttribute('aria-label') || text(b)).trim();
      return /bài viết của|post by/i.test(label) || /^(Chia sẻ|Share)$/i.test(label);
    });
    if (!messages.length && !hasPostBar) continue;

    let key = '', url = '', fallback = null;
    for (const el of root.querySelectorAll('a[href]')) {
      let link;
      try { link = new URL(el.getAttribute('href'), 'https://www.facebook.com'); } catch { continue; }
      if (!/^https?:$/.test(link.protocol) || !/(^|\.)facebook\.com$/i.test(link.hostname)) continue;
      const pathKey = link.pathname.match(/\/(?:posts|permalink)\/(\d+)(?:\/|$)/)?.[1];
      const queryKey = link.searchParams.has('story_fbid') ? 'story_fbid' : 'multi_permalinks';
      const postKey = pathKey || link.searchParams.get(queryKey) || '';
      if (!/^\d+$/.test(postKey) || el.closest(MESSAGE)) continue;
      const canonical = new URL('https://www.facebook.com');
      canonical.pathname = link.pathname;
      if (!pathKey) {
        canonical.searchParams.set(queryKey, postKey);
        if (link.searchParams.has('id')) canonical.searchParams.set('id', link.searchParams.get('id'));
      }
      if (link.searchParams.has('comment_id') || link.searchParams.has('reply_comment_id')) {
        if (!fallback && messages.length) fallback = [postKey, canonical.href];
        continue;
      }
      if (!belongsToPost(el)) continue;
      key = postKey;
      url = canonical.href;
      break;
    }
    if (!key && fallback) [key, url] = fallback;
    if (!key) continue;

    let snippet = messages.map(text).filter(Boolean).join(' ');
    if (snippet.length < 20 && hasPostBar) {
      const copy = root.cloneNode(true);
      copy.querySelectorAll(ARTICLE).forEach(a => { if (isReply(a)) a.remove(); });
      const fallbackText = (copy.innerText || copy.textContent || '').replace(/\s+/g, ' ').trim();
      if (fallbackText.length > snippet.length) snippet = fallbackText;
    }
    if (snippet.length < 20) continue;
    const liked = buttons.some(b => Boolean(readReaction(b))
      && b.getClientRects().length > 0 && getComputedStyle(b).visibility === 'visible');
    const previous = out.get(key);
    if (previous) {
      previous.liked ||= liked;
      continue;
    }
    const authorEl = Array.from(root.querySelectorAll('a[href*="/user/"]'))
      .find(el => belongsToPost(el) && !el.closest(MESSAGE) && text(el));
    const reactionButton = buttons.find(b => /^Bày tỏ cảm xúc.*về bài viết của/i.test(b.getAttribute('aria-label') || ''));
    const namedAuthor = (reactionButton?.getAttribute('aria-label') || '').match(/về bài viết của\s+(.+)$/i)?.[1];
    const author = namedAuthor?.trim() || (authorEl ? text(authorEl) : '');
    const sponsored = /Được tài trợ|Sponsored/.test(snippet.slice(0, 300));
    out.set(key, { key, url, author, snippet: snippet.slice(0, 1500), sponsored, liked });
  }
  return JSON.stringify(Array.from(out.values()));
}"#;

// ---------- Tương tác trên TRANG PERMALINK của bài (v2) ----------
// Bài viết KHÔNG nằm trong [role=article] ở trang này; thanh hành động của nó
// gồm các nút aria-label dạng "Bày tỏ cảm xúc [X] về bài viết của <tác giả>",
// "Bình luận về bài viết của <tác giả>", "Chia sẻ bài viết của <tác giả>".
// Bình luận thì nằm trong [role=article] có aria-label "Bình luận dưới tên..."
// → loại trừ mọi nút/ô nhập nằm trong các article đó.

fn js_react_info(author: &str) -> String {
    format!(
        r#"() => {{
  const AUTHOR = '{author}';
  const readReaction = {JS_POST_REACTION_STATE};
  const isCommentBtn = b => {{
    let el = b;
    while (el) {{
      if (el.getAttribute && el.getAttribute('role') === 'article') {{
        const al = el.getAttribute('aria-label') || '';
        if (/^(Bình luận|Comment|Trả lời|Reply|Phản hồi|Comentario|Commentaire|Kommentar|تعليق|رد)/i.test(al)) return true;
      }}
      el = el.parentElement;
    }}
    return false;
  }};
  const hasActionBarSibling = b => {{
    let p = b.parentElement;
    for (let d = 0; d < 5 && p; d++, p = p.parentElement) {{
      const txt = ((p.innerText || '') + ' ' + Array.from(p.querySelectorAll('[aria-label]')).map(x => x.getAttribute('aria-label') || '').join(' '));
      if (/\b(Bình luận|Comment|Comentar|Commenter|Kommentieren|تعليق|Chia sẻ|Share|Compartir|Partager|Teilen|مشاركة)\b/i.test(txt)) {{
        return true;
      }}
    }}
    return false;
  }};
  const visible = b => b.getClientRects().length > 0 && getComputedStyle(b).visibility === 'visible';
  const scope = document.querySelector('[role="dialog"]') || document.querySelector('[role="main"]') || document.body;
  const allBtns = Array.from(scope.querySelectorAll('[role="button"]')).filter(b => !isCommentBtn(b) && visible(b));
  const cands = allBtns.filter(b => {{
    const lab = (b.getAttribute('aria-label') || b.innerText || '').trim();
    const state = readReaction(b);
    if (state === null) return false;
    const isPostLabel = /bài viết của|post by|publicación de|publication de|منشور/i.test(lab);
    if (isPostLabel) {{
      if (AUTHOR && !lab.includes(AUTHOR)) return false;
      return true;
    }}
    return Boolean(state) || hasActionBarSibling(b);
  }});
  if (!cands.length) return JSON.stringify({{ found: false }});
  const button = cands.find(b => Boolean(readReaction(b)))
    || cands.find(b => /bài viết của|post by|publicación de|publication de/i.test(b.getAttribute('aria-label') || ''))
    || cands.find(b => b.getBoundingClientRect().width > 24)
    || cands[0];
  const lab = button.getAttribute('aria-label') || (button.innerText || '').trim();
  return JSON.stringify({{ found: true, reacted: readReaction(button) || '', label: lab }});
}}"#,
        author = js_escape(author)
    )
}

// Tâm của nút cảm xúc của bài (để di chuột hover mở popup chọn cảm xúc).
fn js_react_btn_center(author: &str) -> String {
    format!(
        r#"() => {{
  const AUTHOR = '{author}';
  const readReaction = {JS_POST_REACTION_STATE};
  const isCommentBtn = b => {{
    let el = b;
    while (el) {{
      if (el.getAttribute && el.getAttribute('role') === 'article') {{
        const al = el.getAttribute('aria-label') || '';
        if (/^(Bình luận|Comment|Trả lời|Reply|Phản hồi|Comentario|Commentaire|Kommentar|تعليق|رد)/i.test(al)) return true;
      }}
      el = el.parentElement;
    }}
    return false;
  }};
  const hasActionBarSibling = b => {{
    let p = b.parentElement;
    for (let d = 0; d < 5 && p; d++, p = p.parentElement) {{
      const txt = ((p.innerText || '') + ' ' + Array.from(p.querySelectorAll('[aria-label]')).map(x => x.getAttribute('aria-label') || '').join(' '));
      if (/\b(Bình luận|Comment|Comentar|Commenter|Kommentieren|تعليق|Chia sẻ|Share|Compartir|Partager|Teilen|مشاركة)\b/i.test(txt)) return true;
    }}
    return false;
  }};
  const scope = document.querySelector('[role="dialog"]') || document.querySelector('[role="main"]') || document.body;
  const cands = Array.from(scope.querySelectorAll('[role="button"]')).filter(b => {{
    if (isCommentBtn(b)) return false;
    if (!(b.getClientRects().length > 0 && getComputedStyle(b).visibility === 'visible')) return false;
    const state = readReaction(b);
    if (state !== '') return false;
    const lab = b.getAttribute('aria-label') || '';
    if (/bài viết của|post by|publicación de|publication de/i.test(lab)) {{
      return !AUTHOR || lab.includes(AUTHOR);
    }}
    return hasActionBarSibling(b);
  }});
  if (!cands.length) return JSON.stringify({{ found: false }});
  const target = cands.find(b => b.getBoundingClientRect().width > 24) || cands[0];
  target.scrollIntoView({{ block: 'center' }});
  const r = target.getBoundingClientRect();
  return JSON.stringify({{ found: true, x: r.x + r.width / 2, y: r.y + r.height / 2 }});
}}"#,
        author = js_escape(author)
    )
}

// Bấm nút "Yêu thích" (tim) trong popup cảm xúc hiện sau khi hover nút cảm xúc.
const JS_CLICK_LOVE_POPUP: &str = r#"() => {
  const btns = Array.from(document.querySelectorAll('[role="button"]'));
  for (const b of btns) {
    const lab = (b.getAttribute('aria-label') || '').trim();
    if (/^(Yêu thích|Love|Me encanta|J'adore|أحببته|أعجبني بشدة)$/i.test(lab)) {
      const r = b.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      b.click();
      return true;
    }
  }
  return false;
}"#;

// Thử thả TIM: hover nút cảm xúc của bài → popup hiện → bấm "Yêu thích".
// Trả true nếu đã bấm được nút tim (trạng thái sẽ được xác nhận riêng bằng
// js_react_info). Không được thì caller tự rơi về Like thường.
async fn try_love(page: &chromiumoxide::Page, author: &str) -> bool {
    let raw = eval_string(page, &js_react_btn_center(author)).await;
    let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
    if !v["found"].as_bool().unwrap_or(false) {
        return false;
    }
    let (x, y) = (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0));
    if x <= 0.0 || y <= 0.0 {
        return false;
    }
    // di chuột tới nút theo 2 nấc cho giống người, rồi giữ yên để popup nở
    for (mx, my) in [(x - 30.0, y + 10.0), (x, y)] {
        let m = DispatchMouseEventParams::new(DispatchMouseEventType::MouseMoved, mx, my);
        let _ = page.execute(m).await;
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    tokio::time::sleep(Duration::from_millis(1600)).await;
    eval_bool(page, JS_CLICK_LOVE_POPUP).await
}

const WARMUP_DETOUR_KINDS: &[&str] = &[
    "feed_reader",
    "watch_glance",
    "notif_and_feed",
    "feed_and_search",
];

const NURTURE_ARCHETYPES: &[&str] = &[
    "feed_notif_chill",
    "watch_heavy",
    "group_and_search",
    "friends_profile_stroll",
    "pure_feed_reader",
];

const LIFESTYLE_SEARCH_QUERIES: &[&str] = &[
    "%E1%BA%A9m+th%E1%BB%B1c+%C4%91%C3%A0+l%E1%BA%A1t",
    "review+du+l%E1%BB%8Bch+sapa",
    "c%C3%A0+ph%C3%AA+s%C3%A0i+g%C3%B2n",
    "kinh+nghi%E1%BB%87m+%C4%91i+nh%E1%BA%ADt",
    "du+l%E1%BB%8Bch+ph%C3%BA+qu%E1%BB%91c",
    "m%C3%B3n+ngon+h%C3%A0+n%E1%BB%99i",
    "th%E1%BB%9Di+ti%E1%BA%BFt+h%C3%B4m+nay",
];

fn hash_profile_seed(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn pick_warmup_detour_kind(seed: u64) -> &'static str {
    WARMUP_DETOUR_KINDS[(seed as usize) % WARMUP_DETOUR_KINDS.len()]
}

fn pick_nurture_archetype(seed: u64) -> &'static str {
    NURTURE_ARCHETYPES[(seed as usize) % NURTURE_ARCHETYPES.len()]
}

async fn human_scroll_step(page: &chromiumoxide::Page, rng: &mut Rng, allow_back: bool) {
    let mx = rng.range(180, 1180) as f64;
    let my = rng.range(140, 720) as f64;
    let _ = page
        .execute(DispatchMouseEventParams::new(
            DispatchMouseEventType::MouseMoved,
            mx,
            my,
        ))
        .await;
    let dy: i64 = if allow_back && rng.range(0, 100) < 22 {
        -(rng.range(90, 260) as i64)
    } else {
        rng.range(180, 880) as i64
    };
    let _ = page
        .evaluate(format!("() => window.scrollBy({{top: {dy}, behavior: 'smooth'}})"))
        .await;
}

// Lướt làm nóng đa dạng theo 4 kịch bản người thật ngẫu nhiên mỗi phiên (chống trùng khuôn hành vi giữa các lượt/acc):
// - feed_reader: lướt Newsfeed phi tuyến tính, thỉnh thoảng dừng đọc dài + cuộn ngược
// - watch_glance: ghé Newsfeed ngắn rồi xem lướt 1-2 video trên Watch
// - notif_and_feed: lướt Newsfeed + mở nhẹ chuông Thông báo đọc lướt
// - feed_and_search: lướt Newsfeed + ghé tìm kiếm đời sống vô hại (ẩm thực/du lịch)
async fn browse_feed(sess: &Session, secs: u64, rng: &mut Rng) {
    if secs == 0 {
        return;
    }
    let kind = if secs < 14 {
        "feed_reader"
    } else {
        pick_warmup_detour_kind(rng.next())
    };
    let _ = tokio::time::timeout(
        Duration::from_secs(60),
        sess.page.goto("https://www.facebook.com/"),
    )
    .await;
    tokio::time::sleep(Duration::from_secs(rng.range(3, 6))).await;
    println!("[run] làm nóng người thật ({kind} · {secs}s)");

    let feed_budget = match kind {
        "feed_reader" => secs,
        "watch_glance" => (secs * rng.range(35, 50)) / 100,
        "notif_and_feed" => (secs * rng.range(60, 75)) / 100,
        _ => (secs * rng.range(50, 65)) / 100,
    };
    let mut left = feed_budget;
    let mut step = 0u32;
    while left > 0 {
        step += 1;
        human_scroll_step(&sess.page, rng, step > 2).await;
        let pause = if rng.range(0, 100) < 22 {
            rng.range(8, 15)
        } else {
            rng.range(3, 8)
        }
        .min(left);
        tokio::time::sleep(Duration::from_secs(pause)).await;
        left = left.saturating_sub(pause + 1);
    }

    let rem = secs.saturating_sub(feed_budget);
    if rem < 5 {
        return;
    }
    match kind {
        "watch_glance" => {
            let _ = tokio::time::timeout(
                Duration::from_secs(35),
                sess.page.goto("https://www.facebook.com/watch/"),
            )
            .await;
            tokio::time::sleep(Duration::from_secs(rng.range(3, 5))).await;
            let mut wleft = rem;
            while wleft > 0 {
                human_scroll_step(&sess.page, rng, false).await;
                let nap = rng.range(7, 15).min(wleft);
                tokio::time::sleep(Duration::from_secs(nap)).await;
                wleft = wleft.saturating_sub(nap + 1);
            }
        }
        "notif_and_feed" => {
            let _ = eval_bool(
                &sess.page,
                r#"() => {
  const b = document.querySelector('[aria-label*="Thông báo"], [aria-label*="Notifications"]');
  if (b && b.offsetParent !== null) { b.click(); return true; }
  return false;
}"#,
            )
            .await;
            tokio::time::sleep(Duration::from_secs(rem.min(11))).await;
            // Đóng nhẹ bảng thông báo trước khi rời đi
            let _ = eval_bool(
                &sess.page,
                r#"() => {
  const b = document.querySelector('[aria-label*="Thông báo"][aria-expanded="true"], [aria-label*="Notifications"][aria-expanded="true"]');
  if (b) { b.click(); return true; }
  return false;
}"#,
            )
            .await;
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        "feed_and_search" => {
            let q = LIFESTYLE_SEARCH_QUERIES[(rng.next() as usize) % LIFESTYLE_SEARCH_QUERIES.len()];
            let url = format!("https://www.facebook.com/search/top/?q={q}");
            let _ = tokio::time::timeout(Duration::from_secs(35), sess.page.goto(url.as_str())).await;
            tokio::time::sleep(Duration::from_secs(rng.range(3, 5))).await;
            let mut sleft = rem;
            while sleft > 0 {
                human_scroll_step(&sess.page, rng, false).await;
                let nap = rng.range(5, 10).min(sleft);
                tokio::time::sleep(Duration::from_secs(nap)).await;
                sleft = sleft.saturating_sub(nap + 1);
            }
        }
        _ => {}
    }
}

fn split_comment_mentions(text: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut buf = String::new();
    while i < chars.len() {
        let prev_is_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_' || chars[i - 1] == '.');
        if chars[i] == '@' && !prev_is_word && i + 1 < chars.len() && chars[i + 1].is_ascii_alphanumeric() {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '.') {
                j += 1;
            }
            while j > i + 1 && chars[j - 1] == '.' {
                j -= 1;
            }
            let handle: String = chars[i + 1..j].iter().collect();
            if handle.len() >= 2 {
                if !buf.is_empty() {
                    out.push((false, std::mem::take(&mut buf)));
                }
                out.push((true, handle));
                i = j;
                continue;
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    if !buf.is_empty() {
        out.push((false, buf));
    }
    out
}

fn heybay_fallback_phone() -> String {
    let raw = std::env::var("HEYBAY_FALLBACK_PHONE").unwrap_or_else(|_| "0365 036 006".to_string());
    let phone = raw.trim();
    if phone.is_empty() {
        "0365 036 006".to_string()
    } else {
        phone.to_string()
    }
}

fn heybay_fallback_contact() -> String {
    format_heybay_fallback_contact(&heybay_fallback_phone())
}

fn format_heybay_fallback_contact(raw_phone: &str) -> String {
    let phone = raw_phone.trim();
    if phone.is_empty() {
        "HeyBay (0365 036 006)".to_string()
    } else {
        format!("HeyBay ({phone})")
    }
}

// ---------- Gói A: Sổ kết quả gửi dùng chung + Xác minh đủ câu & tag chính thức ----------

#[cfg(unix)]
extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

const OFFICIAL_HEYBAY_PAGE_IDS: &[&str] = &[
    "100087854289960",
    "1161934023411730",
    "109150128681056",
];

fn canonical_brand_key(brand: &str) -> String {
    let out: String = brand
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if out.is_empty() { "heybay".to_string() } else { out }
}

fn canonical_post_id_str(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 5 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return trimmed.to_string();
    }
    for marker in ["/posts/", "/permalink/", "story_fbid=", "multi_permalinks="] {
        if let Some(idx) = trimmed.find(marker) {
            let rest = &trimmed[idx + marker.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 5 {
                return digits;
            }
        }
    }
    String::new()
}

fn make_target_key_str(brand: &str, post_ref: &str) -> String {
    let b = canonical_brand_key(brand);
    let pid = canonical_post_id_str(post_ref);
    if pid.is_empty() {
        format!("{b}:{}", post_ref.trim())
    } else {
        format!("{b}:{pid}")
    }
}

fn norm_group_slug_str(raw: &str) -> String {
    let s = raw.trim();
    if let Some(idx) = s.find("/groups/") {
        let rest = &s[idx + "/groups/".len()..];
        let slug = rest.split(['/', '?', '#']).next().unwrap_or("");
        return slug.trim().to_ascii_lowercase();
    }
    s.trim_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn data_dir_for_work(work: &Path) -> PathBuf {
    if let Ok(env_dir) = std::env::var("PANEL_DATA") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir.trim());
        }
    }
    work.parent().unwrap_or(work).to_path_buf()
}

fn ledger_path_for_work(work: &Path) -> PathBuf {
    data_dir_for_work(work).join("comment-delivery-ledger.json")
}

fn group_allows_phone_from_work(work: &Path, group_ref: &str, item_allow: bool) -> bool {
    if item_allow {
        return true;
    }
    let slug = norm_group_slug_str(group_ref);
    if slug.is_empty() {
        return false;
    }
    let policy_path = data_dir_for_work(work).join("group-contact-policy.json");
    let Ok(raw) = std::fs::read_to_string(&policy_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let groups = val.get("groups").filter(|v| v.is_object()).unwrap_or(&val);
    if let Some(entry) = groups.get(&slug) {
        if let Some(b) = entry.as_bool() {
            return b;
        }
        if let Some(b) = entry.as_object().and_then(|m| m.get("allow_phone")).and_then(|v| v.as_bool()) {
            return b;
        }
    }
    val.get("default_allow_phone").and_then(|v| v.as_bool()).unwrap_or(false)
}

fn group_comment_mode_from_work(work: &Path, group_ref: &str) -> String {
    let slug = norm_group_slug_str(group_ref);
    if slug.is_empty() {
        return String::new();
    }
    let policy_path = data_dir_for_work(work).join("group-contact-policy.json");
    let Ok(raw) = std::fs::read_to_string(&policy_path) else {
        return String::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return String::new();
    };
    let groups = val.get("groups").filter(|v| v.is_object()).unwrap_or(&val);
    groups
        .get(&slug)
        .and_then(|entry| entry.as_object())
        .and_then(|m| m.get("comment_mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn policy_requires_heybay_contact_from_work(work: &Path) -> bool {
    let policy_path = data_dir_for_work(work).join("group-contact-policy.json");
    let Ok(raw) = std::fs::read_to_string(&policy_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    val.get("require_heybay_contact").and_then(|v| v.as_bool()).unwrap_or(false)
}

fn infer_profile_id_and_author(plan: &Plan) -> (String, String) {
    let p = plan.profile.trim_end_matches('/').to_ascii_lowercase();
    let (inferred_id, inferred_name) = if p.ends_with("/fb-profile-acc3") || p.ends_with("/fb-profile-acc02") {
        ("acc02", "Nion Ethan")
    } else if p.ends_with("/fb-profile-acc8") || p.ends_with("/fb-profile-acc04") {
        ("acc04", "Adasd Sadadsad")
    } else if p.ends_with("/fb-profile-acc9") || p.ends_with("/fb-profile-acc05") {
        ("acc05", "Adad Ada")
    } else if p.ends_with("/fb-profile-acc4") || p.ends_with("/fb-profile-acc03") {
        ("acc03", "Crawl Lloo")
    } else if p.ends_with("/fb-profile-acc30") {
        ("acc30", "Ngô Gioa")
    } else if p.ends_with("/fb-profile") {
        ("main", "Allinone Crawl")
    } else {
        ("", "")
    };
    let pid = if !plan.profile_id.trim().is_empty() {
        plan.profile_id.trim().to_string()
    } else {
        inferred_id.to_string()
    };
    let author = if !plan.author_name.trim().is_empty() {
        plan.author_name.trim().to_string()
    } else {
        inferred_name.to_string()
    };
    (pid, author)
}

fn with_locked_ledger<T, F>(ledger_path: &Path, f: F) -> Result<T, String>
where
    F: FnOnce(&mut serde_json::Value) -> Result<(T, bool), String>,
{
    if let Some(parent) = ledger_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let lock_path = ledger_path.with_extension("lock");
    let lock_file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&lock_path)
        .map_err(|e| format!("lock open err: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { flock(lock_file.as_raw_fd(), 2 /* LOCK_EX */) };
        if rc != 0 {
            return Err("flock LOCK_EX failed".into());
        }
    }
    let mut data: serde_json::Value = std::fs::read_to_string(ledger_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &serde_json::Value| v.get("entries").and_then(|e| e.as_object()).is_some())
        .unwrap_or_else(|| serde_json::json!({ "version": 1, "entries": {} }));
    let res = f(&mut data);
    let out = match res {
        Ok((val, dirty)) => {
            if dirty {
                data["version"] = serde_json::json!(1);
                data["updated_at"] = serde_json::json!(now_s());
                let tmp = ledger_path.with_extension(format!("tmp.{}.{}", std::process::id(), now_s()));
                let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".into());
                if let Ok(mut fh) = std::fs::File::create(&tmp) {
                    use std::io::Write;
                    let _ = fh.write_all(text.as_bytes());
                    let _ = fh.sync_all();
                    drop(fh);
                    let _ = std::fs::rename(&tmp, ledger_path);
                }
            }
            Ok(val)
        }
        Err(e) => Err(e),
    };
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        unsafe { flock(lock_file.as_raw_fd(), 8 /* LOCK_UN */) };
    }
    out
}

fn ledger_reserve(
    ledger_path: &Path,
    brand: &str,
    post_ref: &str,
    profile: &str,
    author_name: &str,
    run_id: &str,
    post_url: &str,
    group_ref: &str,
    expected_text: &str,
) -> (bool, String, String) {
    let tkey = make_target_key_str(brand, post_ref);
    let ts = now_s();
    let res = with_locked_ledger(ledger_path, |data| {
        let entries = data["entries"].as_object_mut().ok_or("missing entries")?;
        if let Some(cur) = entries.get(&tkey).and_then(|v| v.as_object()) {
            let st = cur.get("status").and_then(|v| v.as_str()).unwrap_or("");
            if st == "dang_xu_ly" {
                let owner = cur.get("run_id").and_then(|v| v.as_str()).unwrap_or("");
                if owner == run_id {
                    return Ok(((true, "already_owned_by_run".to_string()), false));
                }
                let updated = cur.get("updated_at").and_then(|v| v.as_u64()).unwrap_or(0);
                if ts.saturating_sub(updated) < 1200 {
                    let who = cur.get("profile").and_then(|v| v.as_str()).unwrap_or("other");
                    return Ok(((false, format!("locked_by_{who}:{st}")), false));
                }
            } else if matches!(
                st,
                "cho_xac_minh" | "da_gui" | "chua_xac_minh" | "cho_duyet_binh_luan" | "bi_chan_hoac_khoa"
            ) {
                return Ok(((false, format!("target_blocked:{st}")), false));
            }
        }
        let mut hist = entries
            .get(&tkey)
            .and_then(|v| v.get("history"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        hist.push(serde_json::json!({
            "at": ts, "status": "dang_xu_ly", "profile": profile, "run_id": run_id, "reason": "reserved"
        }));
        if hist.len() > 20 {
            let drain = hist.len() - 20;
            hist.drain(0..drain);
        }
        entries.insert(
            tkey.clone(),
            serde_json::json!({
                "target_key": tkey,
                "brand": if brand.trim().is_empty() { "HeyBay" } else { brand.trim() },
                "post_id": canonical_post_id_str(post_ref),
                "parent_comment_id": "",
                "post_url": post_url,
                "group": norm_group_slug_str(group_ref),
                "profile": profile,
                "author_name": author_name,
                "run_id": run_id,
                "status": "dang_xu_ly",
                "reason": "reserved_before_composer",
                "expected_text": expected_text,
                "actual_text": "",
                "comment_id": "",
                "comment_permalink": "",
                "tag_expected": has_heybay_mention(expected_text),
                "tag_verified": false,
                "tag_href": "",
                "used_phone_fallback": false,
                "report_synced": false,
                "updated_at": ts,
                "history": hist,
            }),
        );
        Ok(((true, "reserved".to_string()), true))
    });
    match res {
        Ok((ok, reason)) => (ok, reason, tkey),
        Err(e) => (false, format!("ledger_err:{e}"), tkey),
    }
}

fn ledger_mark_submitting(
    ledger_path: &Path,
    target_key: &str,
    run_id: &str,
    expected_text: &str,
    author_name: &str,
    tag_expected: bool,
    used_phone_fallback: bool,
) -> (bool, String) {
    let ts = now_s();
    let res = with_locked_ledger(ledger_path, |data| {
        let entries = data["entries"].as_object_mut().ok_or("missing entries")?;
        let Some(cur) = entries.get_mut(target_key).and_then(|v| v.as_object_mut()) else {
            return Ok(((false, "target_not_found".to_string()), false));
        };
        if cur.get("run_id").and_then(|v| v.as_str()).unwrap_or("") != run_id {
            return Ok(((false, "run_id_mismatch".to_string()), false));
        }
        cur.insert("status".into(), serde_json::json!("cho_xac_minh"));
        cur.insert("reason".into(), serde_json::json!("about_to_submit"));
        cur.insert("expected_text".into(), serde_json::json!(expected_text));
        if !author_name.is_empty() {
            cur.insert("author_name".into(), serde_json::json!(author_name));
        }
        cur.insert("tag_expected".into(), serde_json::json!(tag_expected));
        cur.insert("used_phone_fallback".into(), serde_json::json!(used_phone_fallback));
        cur.insert("updated_at".into(), serde_json::json!(ts));
        let prof = cur.get("profile").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut hist = cur.get("history").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        hist.push(serde_json::json!({
            "at": ts, "status": "cho_xac_minh", "profile": prof, "run_id": run_id, "reason": "about_to_submit"
        }));
        if hist.len() > 20 {
            let drain = hist.len() - 20;
            hist.drain(0..drain);
        }
        cur.insert("history".into(), serde_json::json!(hist));
        Ok(((true, "marked_awaiting_verify".to_string()), true))
    });
    res.unwrap_or_else(|e| (false, format!("ledger_err:{e}")))
}

#[allow(clippy::too_many_arguments)]
fn ledger_record_outcome(
    ledger_path: &Path,
    target_key: &str,
    run_id: &str,
    status: &str,
    reason: &str,
    author_name: &str,
    actual_text: &str,
    comment_id: &str,
    comment_permalink: &str,
    tag_expected: bool,
    tag_verified: bool,
    tag_href: &str,
    used_phone_fallback: bool,
) -> (bool, String) {
    let ts = now_s();
    let res = with_locked_ledger(ledger_path, |data| {
        let entries = data["entries"].as_object_mut().ok_or("missing entries")?;
        let Some(cur) = entries.get_mut(target_key).and_then(|v| v.as_object_mut()) else {
            return Ok(((false, "target_not_found".to_string()), false));
        };
        if cur.get("run_id").and_then(|v| v.as_str()).unwrap_or("") != run_id {
            return Ok(((false, "run_id_mismatch".to_string()), false));
        }
        let eff_tag_verified = if used_phone_fallback { false } else { tag_verified };
        let mut final_st = status.to_string();
        let mut final_rsn = reason.to_string();
        if final_st == "da_gui" {
            if actual_text.trim().is_empty() {
                final_st = "chua_xac_minh".into();
                if final_rsn.is_empty() {
                    final_rsn = "downgraded_missing_actual_text".into();
                }
            } else if tag_expected && !used_phone_fallback && !eff_tag_verified {
                final_st = "chua_xac_minh".into();
                if final_rsn.is_empty() {
                    final_rsn = "downgraded_tag_not_verified".into();
                }
            }
        }
        cur.insert("status".into(), serde_json::json!(final_st));
        cur.insert("reason".into(), serde_json::json!(final_rsn));
        if !author_name.is_empty() {
            cur.insert("author_name".into(), serde_json::json!(author_name));
        }
        if !actual_text.is_empty() {
            cur.insert("actual_text".into(), serde_json::json!(actual_text));
        }
        if !comment_id.is_empty() {
            cur.insert("comment_id".into(), serde_json::json!(comment_id));
        }
        if !comment_permalink.is_empty() {
            cur.insert("comment_permalink".into(), serde_json::json!(comment_permalink));
        }
        cur.insert("tag_expected".into(), serde_json::json!(tag_expected));
        cur.insert("tag_verified".into(), serde_json::json!(eff_tag_verified));
        cur.insert("tag_href".into(), serde_json::json!(if eff_tag_verified { tag_href } else { "" }));
        cur.insert("used_phone_fallback".into(), serde_json::json!(used_phone_fallback));
        cur.insert("updated_at".into(), serde_json::json!(ts));
        let prof = cur.get("profile").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut hist = cur.get("history").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        hist.push(serde_json::json!({
            "at": ts, "status": final_st, "profile": prof, "run_id": run_id, "reason": final_rsn
        }));
        if hist.len() > 20 {
            let drain = hist.len() - 20;
            hist.drain(0..drain);
        }
        cur.insert("history".into(), serde_json::json!(hist));
        Ok(((true, final_st), true))
    });
    res.unwrap_or_else(|e| (false, format!("ledger_err:{e}")))
}

fn has_heybay_mention(text: &str) -> bool {
    split_comment_mentions(text).iter().any(|(is_m, seg)| {
        *is_m && matches!(seg.to_ascii_lowercase().as_str(), "heybay" | "heybayfanpage")
    })
}

fn is_official_heybay_href(href: &str) -> bool {
    let raw = href.trim();
    if raw.is_empty() {
        return false;
    }
    let low = raw.to_ascii_lowercase();
    let without_scheme = if let Some(r) = low.strip_prefix("https://") {
        r
    } else if let Some(r) = low.strip_prefix("http://") {
        r
    } else {
        low.as_str()
    };
    let (host_and_path, query) = match without_scheme.split_once('?') {
        Some((hp, q)) => (hp, q),
        None => (without_scheme, ""),
    };
    let host_and_path = host_and_path.split('#').next().unwrap_or(host_and_path);
    let (host, path) = if without_scheme.starts_with('/') {
        ("", host_and_path)
    } else {
        match host_and_path.split_once('/') {
            Some((h, p)) => (h, p),
            None => (host_and_path, ""),
        }
    };
    if !host.is_empty()
        && !matches!(host, "facebook.com" | "www.facebook.com" | "m.facebook.com" | "web.facebook.com")
    {
        return false;
    }
    let parts: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return false;
    }
    if parts[0] == "heybayfanpage" && (parts.len() == 1 || matches!(parts[1], "posts" | "about" | "reviews")) {
        return true;
    }
    if OFFICIAL_HEYBAY_PAGE_IDS.contains(&parts[0]) {
        return true;
    }
    if parts.len() >= 4 && parts[0] == "groups" && parts[2] == "user" && OFFICIAL_HEYBAY_PAGE_IDS.contains(&parts[3]) {
        return true;
    }
    if parts[0] == "profile.php" {
        for kv in query.split('&') {
            if let Some(id_val) = kv.strip_prefix("id=") {
                if OFFICIAL_HEYBAY_PAGE_IDS.contains(&id_val.trim()) {
                    return true;
                }
            }
        }
    }
    if let Some(last) = parts.last() {
        if OFFICIAL_HEYBAY_PAGE_IDS.contains(last) {
            return true;
        }
        for pid in OFFICIAL_HEYBAY_PAGE_IDS {
            if last.ends_with(&format!("-{pid}")) {
                return true;
            }
        }
    }
    false
}

fn strip_zero_width(text: &str) -> String {
    text.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{200e}' | '\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{feff}' | '\u{2060}'
            )
        })
        .collect()
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let h_chars: Vec<char> = haystack.chars().collect();
    let n_lower: Vec<char> = needle.to_lowercase().chars().collect();
    let h_lower: Vec<char> = haystack.to_lowercase().chars().collect();
    if h_chars.len() != h_lower.len() || n_lower.is_empty() {
        return haystack.to_string();
    }
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0usize;
    while i < h_chars.len() {
        if i + n_lower.len() <= h_lower.len() && h_lower[i..i + n_lower.len()] == n_lower[..] {
            out.push_str(replacement);
            i += n_lower.len();
        } else {
            out.push(h_chars[i]);
            i += 1;
        }
    }
    out
}

fn normalize_comment_text(text: &str, verified_tag_display: Option<&str>) -> String {
    let mut s = strip_zero_width(text);
    if let Some(disp) = verified_tag_display {
        let clean_disp = strip_zero_width(disp)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !clean_disp.is_empty() {
            s = replace_case_insensitive(&s, &clean_disp, "HeyBay");
        }
    }
    // Chuẩn hóa @HeyBay / @heybayfanpage về HeyBay
    let parts = split_comment_mentions(&s);
    let mut rebuilt = String::with_capacity(s.len());
    for (is_m, seg) in parts {
        if is_m && matches!(seg.to_ascii_lowercase().as_str(), "heybay" | "heybayfanpage") {
            rebuilt.push_str("HeyBay");
        } else if is_m {
            rebuilt.push('@');
            rebuilt.push_str(&seg);
        } else {
            rebuilt.push_str(&seg);
        }
    }
    rebuilt.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn resolve_untagged_heybay_comment(
    text: &str,
    allow_phone: bool,
    phone: &str,
) -> Result<(String, bool), &'static str> {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return Err("empty_comment");
    }
    if !has_heybay_mention(&clean) {
        return Ok((clean, false));
    }
    if allow_phone {
        let contact = format_heybay_fallback_contact(phone);
        let parts = split_comment_mentions(&clean);
        let mut out = String::with_capacity(clean.len() + 24);
        for (is_m, seg) in parts {
            if is_m && matches!(seg.to_ascii_lowercase().as_str(), "heybay" | "heybayfanpage") {
                out.push_str(&contact);
            } else if is_m {
                out.push('@');
                out.push_str(&seg);
            } else {
                out.push_str(&seg);
            }
        }
        return Ok((out.split_whitespace().collect::<Vec<_>>().join(" "), true));
    }
    // Nhóm cấm số hoặc chưa rõ quy định: bỏ câu chứa @HeyBay nếu phần tư vấn còn lại trọn ý (>= 25 ký tự)
    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in clean.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?' | '…') {
            let s = cur.trim().to_string();
            if !s.is_empty() {
                sentences.push(s);
            }
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }
    let kept: Vec<String> = sentences
        .into_iter()
        .filter(|s| !has_heybay_mention(s))
        .collect();
    if !kept.is_empty() {
        let candidate = kept.join(" ");
        if candidate.chars().count() >= 25 {
            return Ok((candidate, false));
        }
    }
    Err("phone_not_allowed_needs_redraft")
}

fn build_image_fallback_caption(comment: &str) -> String {
    if let Ok((advice, _)) = resolve_untagged_heybay_comment(comment, false, &heybay_fallback_phone()) {
        if advice.chars().count() >= 20 {
            return advice;
        }
    }
    let clean = comment.split_whitespace().collect::<Vec<_>>().join(" ");
    let parts = split_comment_mentions(&clean);
    let mut stripped = String::with_capacity(clean.len());
    for (is_m, seg) in parts {
        if is_m && matches!(seg.to_ascii_lowercase().as_str(), "heybay" | "heybayfanpage") {
            continue;
        } else if is_m {
            stripped.push('@');
            stripped.push_str(&seg);
        } else {
            stripped.push_str(&seg);
        }
    }
    let compact = stripped
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '-'))
        .trim()
        .to_string();
    if compact.chars().count() >= 20 && !has_heybay_mention(&compact) {
        return compact;
    }
    "Mình gửi thêm thông tin tham khảo ở ảnh dưới cho bạn tiện xem nhé.".to_string()
}

fn pick_heybay_fallback_image(work: &Path, explicit_path: &str, seed_hint: &str) -> Option<PathBuf> {
    let exp = explicit_path.trim();
    if !exp.is_empty() {
        let p = PathBuf::from(exp);
        if p.is_file() && p.metadata().map(|m| m.len() > 2048).unwrap_or(false) {
            return Some(p);
        }
    }
    let idx_path = data_dir_for_work(work).join("heybay-fanpage-photos").join("index.json");
    let raw = std::fs::read_to_string(&idx_path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let photos = val.get("photos")?.as_array()?;
    let mut valid: Vec<PathBuf> = Vec::new();
    for item in photos {
        if let Some(pstr) = item.get("path").and_then(|v| v.as_str()) {
            let p = PathBuf::from(pstr);
            if p.is_file() && p.metadata().map(|m| m.len() > 2048).unwrap_or(false) {
                valid.push(p);
            }
        }
    }
    if valid.is_empty() {
        return None;
    }
    let mut h: usize = 5381;
    for b in seed_hint.as_bytes() {
        h = h.wrapping_mul(33).wrapping_add(*b as usize);
    }
    Some(valid[h % valid.len()].clone())
}

async fn attach_comment_image(page: &chromiumoxide::Page, img_path: &Path) -> bool {
    let abs_path = match std::fs::canonicalize(img_path) {
        Ok(p) => p,
        Err(_) => img_path.to_path_buf(),
    };
    if !abs_path.is_file() {
        return false;
    }
    let js_mark_input = r#"() => {
  for (const old of document.querySelectorAll('input[data-hb-cmt-file]')) {
    old.removeAttribute('data-hb-cmt-file');
  }
  const ae = document.activeElement;
  const ed = (ae && ae.closest && ae.closest('[contenteditable="true"]'))
    || Array.from(document.querySelectorAll('[contenteditable="true"]')).find(e => {
      const r = e.getBoundingClientRect();
      return r.width > 12 && r.height > 12;
    });
  if (!ed) return 'NO_EDITOR';
  let box = ed.closest('form') || ed.parentElement;
  for (let d = 0; d < 7 && box; d++) {
    const inp = Array.from(box.querySelectorAll('input[type="file"]'))
      .find(i => /image|\*/i.test(i.getAttribute('accept') || '') || !i.getAttribute('accept'));
    if (inp) {
      inp.setAttribute('data-hb-cmt-file', '1');
      return 'READY';
    }
    if (box.tagName === 'FORM') break;
    box = box.parentElement;
  }
  let cbox = ed.closest('form') || ed.parentElement;
  for (let d = 0; d < 6 && cbox; d++) {
    const btn = Array.from(cbox.querySelectorAll('[role="button"], button, div[aria-label]')).find(b => {
      const lab = (b.getAttribute('aria-label') || '').toLowerCase();
      return /đính kèm.*ảnh|attach a photo|chèn.*ảnh|photo or video|ảnh hoặc video/.test(lab);
    });
    if (btn) {
      try { btn.click(); } catch {}
      return 'CLICKED_CAMERA';
    }
    if (cbox.tagName === 'FORM') break;
    cbox = cbox.parentElement;
  }
  return 'NO_INPUT';
}"#;

    let mut state = eval_string(page, js_mark_input).await;
    if state == "CLICKED_CAMERA" {
        tokio::time::sleep(Duration::from_millis(500)).await;
        state = eval_string(page, js_mark_input).await;
    }
    if state != "READY" {
        return false;
    }

    let doc = match page.execute(GetDocumentParams::builder().depth(1).build()).await {
        Ok(d) => d,
        Err(_) => return false,
    };
    let q = match page
        .execute(QuerySelectorParams::new(
            doc.result.root.node_id,
            "input[data-hb-cmt-file=\"1\"]",
        ))
        .await
    {
        Ok(r) => r,
        Err(_) => return false,
    };
    let node_id = q.result.node_id;
    if *node_id.inner() == 0 {
        return false;
    }
    let file_str = abs_path.to_string_lossy().to_string();
    let set_res = page
        .execute(
            SetFileInputFilesParams::builder()
                .files(vec![file_str])
                .node_id(node_id)
                .build()
                .unwrap(),
        )
        .await;
    let _ = eval_bool(
        page,
        r#"() => { for (const x of document.querySelectorAll('input[data-hb-cmt-file]')) x.removeAttribute('data-hb-cmt-file'); return true; }"#,
    )
    .await;
    if set_res.is_err() {
        return false;
    }

    // Đợi Facebook tải xong ảnh đính kèm trong khung bình luận (tối đa 8 giây)
    let js_preview_ready = r#"() => {
  const ae = document.activeElement;
  const ed = (ae && ae.closest && ae.closest('[contenteditable="true"]'))
    || Array.from(document.querySelectorAll('[contenteditable="true"]')).find(e => {
      const r = e.getBoundingClientRect();
      return r.width > 12 && r.height > 12;
    });
  let box = ed ? (ed.closest('form') || ed.parentElement) : null;
  for (let d = 0; d < 7 && box; d++) {
    const rmBtn = Array.from(box.querySelectorAll('[role="button"], button')).some(b => {
      const lab = (b.getAttribute('aria-label') || '').toLowerCase();
      return /xóa ảnh|gỡ ảnh|gỡ bỏ|remove photo|remove attachment|delete photo/.test(lab);
    });
    const hasImg = Array.from(box.querySelectorAll('img')).some(im => {
      const src = im.getAttribute('src') || '';
      const r = im.getBoundingClientRect();
      return r.width >= 36 && r.height >= 36 && (src.startsWith('blob:') || src.startsWith('data:image') || src.includes('scontent'));
    });
    if (rmBtn || hasImg) return true;
    if (box.tagName === 'FORM') break;
    box = box.parentElement;
  }
  return false;
}"#;
    for _ in 0..16 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if eval_bool(page, js_preview_ready).await {
            tokio::time::sleep(Duration::from_millis(600)).await;
            return true;
        }
    }
    false
}

fn ledger_record_image_fallback_meta(
    ledger_path: &Path,
    target_key: &str,
    run_id: &str,
    image_file: &str,
) {
    let _ = with_locked_ledger(ledger_path, |data| {
        let Some(entries) = data["entries"].as_object_mut() else {
            return Ok(((), false));
        };
        let Some(cur) = entries.get_mut(target_key).and_then(|v| v.as_object_mut()) else {
            return Ok(((), false));
        };
        if cur.get("run_id").and_then(|v| v.as_str()).unwrap_or("") != run_id {
            return Ok(((), false));
        }
        cur.insert("used_image_fallback".into(), serde_json::json!(true));
        cur.insert("fallback_image_file".into(), serde_json::json!(image_file));
        Ok(((), true))
    });
}

#[derive(Clone, Debug, Deserialize)]
struct ObservedLink {
    #[serde(default)]
    text: String,
    #[serde(default)]
    href: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ObservedComment {
    #[serde(default)]
    author: String,
    #[serde(default)]
    aria_label: String,
    #[serde(default)]
    comment_id: String,
    #[serde(default)]
    permalink: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    links: Vec<ObservedLink>,
    #[serde(default)]
    has_image: bool,
}

#[derive(Clone, Debug)]
struct VerifyOutcome {
    ok: bool,
    status: String,
    reason: String,
    author: String,
    actual_text: String,
    comment_id: String,
    permalink: String,
    tag_verified: bool,
    tag_href: String,
}

fn author_matches_expected(expected_author: &str, actual_author: &str, aria_label: &str) -> bool {
    let exp = strip_zero_width(expected_author)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if exp.is_empty() {
        return true;
    }
    let act = strip_zero_width(actual_author)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let aria = strip_zero_width(aria_label)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    act == exp || (!act.is_empty() && act.contains(&exp)) || aria.contains(&exp)
}

fn sanitize_fb_href(href: &str) -> String {
    href.split("&__cft__").next().unwrap_or(href).trim().to_string()
}

fn verify_comment_candidates(
    expected_text: &str,
    expected_author: &str,
    tag_expected: bool,
    used_phone_fallback: bool,
    before_ids: &HashSet<String>,
    before_match_count: usize,
    after_comments: &[ObservedComment],
) -> VerifyOutcome {
    verify_comment_candidates_with_image(
        expected_text,
        expected_author,
        tag_expected,
        used_phone_fallback,
        false,
        before_ids,
        before_match_count,
        after_comments,
    )
}

#[allow(clippy::too_many_arguments)]
fn verify_comment_candidates_with_image(
    expected_text: &str,
    expected_author: &str,
    tag_expected: bool,
    used_phone_fallback: bool,
    used_image_fallback: bool,
    before_ids: &HashSet<String>,
    before_match_count: usize,
    after_comments: &[ObservedComment],
) -> VerifyOutcome {
    let mut matched_new_count = 0usize;
    let mut matched_total_count = 0usize;
    let mut best_match: Option<VerifyOutcome> = None;
    let mut diag_reason = "comment_not_found_after_reload".to_string();
    let mut diag_text = String::new();
    let mut diag_author = String::new();
    let mut diag_cid = String::new();
    let mut diag_perm = String::new();

    for c in after_comments {
        if !author_matches_expected(expected_author, &c.author, &c.aria_label) {
            continue;
        }
        let is_preexisting_id = !c.comment_id.is_empty() && before_ids.contains(&c.comment_id);
        let mut tag_verified = false;
        let mut tag_href = String::new();
        let mut verified_display: Option<String> = None;
        if !used_phone_fallback {
            for lnk in &c.links {
                if is_official_heybay_href(&lnk.href) {
                    tag_verified = true;
                    tag_href = sanitize_fb_href(&lnk.href);
                    let d = lnk.text.trim();
                    verified_display = Some(if d.is_empty() {
                        "Tổng Đại Lý Vé Máy Bay Heybay".to_string()
                    } else {
                        d.to_string()
                    });
                    break;
                }
            }
        }

        let exp_norm = normalize_comment_text(expected_text, verified_display.as_deref()).to_lowercase();
        let act_norm = normalize_comment_text(&c.text, verified_display.as_deref()).to_lowercase();

        if act_norm == exp_norm && !exp_norm.is_empty() {
            if used_image_fallback && !c.has_image {
                if !is_preexisting_id {
                    diag_reason = "image_fallback_missing_after_reload".into();
                    diag_text = c.text.clone();
                    diag_author = c.author.clone();
                    diag_cid = c.comment_id.clone();
                    diag_perm = sanitize_fb_href(&c.permalink);
                }
                continue;
            }
            if tag_expected && !used_phone_fallback && !used_image_fallback && !tag_verified {
                if !is_preexisting_id {
                    diag_reason = "tag_href_not_official_heybay".into();
                    diag_text = c.text.clone();
                    diag_author = c.author.clone();
                    diag_cid = c.comment_id.clone();
                    diag_perm = sanitize_fb_href(&c.permalink);
                }
                continue;
            }
            matched_total_count += 1;
            if is_preexisting_id {
                if diag_reason == "comment_not_found_after_reload" {
                    diag_reason = "preexisting_comment_id_not_new".into();
                }
                continue;
            }
            matched_new_count += 1;
            if best_match.is_none() {
                best_match = Some(VerifyOutcome {
                    ok: true,
                    status: "da_gui".into(),
                    reason: if used_image_fallback {
                        "verified_image_fallback".into()
                    } else if used_phone_fallback {
                        "verified_phone_fallback_full_text".into()
                    } else if tag_verified {
                        "verified_full_text_and_tag".into()
                    } else {
                        "verified_full_text".into()
                    },
                    author: if c.author.trim().is_empty() { expected_author.to_string() } else { c.author.clone() },
                    actual_text: c.text.clone(),
                    comment_id: c.comment_id.clone(),
                    permalink: sanitize_fb_href(&c.permalink),
                    tag_verified,
                    tag_href,
                });
            }
        } else if !is_preexisting_id && !act_norm.is_empty() {
            let reason = if let Some(ref disp) = verified_display {
                let d_norm = normalize_comment_text(disp, Some(disp)).to_lowercase();
                if act_norm == "heybay" || act_norm == d_norm {
                    "tag_only_missing_body"
                } else if exp_norm.starts_with(&act_norm) && act_norm.len() < exp_norm.len() {
                    "truncated_body"
                } else {
                    "full_text_mismatch"
                }
            } else if exp_norm.starts_with(&act_norm) && act_norm.len() < exp_norm.len() {
                "truncated_body"
            } else {
                "full_text_mismatch"
            };
            if diag_reason == "comment_not_found_after_reload" || reason == "tag_only_missing_body" || reason == "truncated_body" {
                diag_reason = reason.into();
                diag_text = c.text.clone();
                diag_author = c.author.clone();
                diag_cid = c.comment_id.clone();
                diag_perm = sanitize_fb_href(&c.permalink);
            }
        }
    }

    if let Some(m) = best_match {
        // Nếu không lấy được comment_id từ DOM, bắt buộc tổng số bình luận khớp của chính tác giả phải tăng lên!
        if m.comment_id.is_empty() && matched_total_count <= before_match_count {
            return VerifyOutcome {
                ok: false,
                status: "chua_xac_minh".into(),
                reason: "preexisting_duplicate_not_new".into(),
                author: m.author,
                actual_text: m.actual_text,
                comment_id: String::new(),
                permalink: m.permalink,
                tag_verified: m.tag_verified,
                tag_href: m.tag_href,
            };
        }
        if matched_new_count > 0 {
            return m;
        }
    }

    VerifyOutcome {
        ok: false,
        status: "chua_xac_minh".into(),
        reason: diag_reason,
        author: diag_author,
        actual_text: diag_text,
        comment_id: diag_cid,
        permalink: diag_perm,
        tag_verified: false,
        tag_href: String::new(),
    }
}

fn composer_text_matches(composer_text: &str, expected_text: &str, tagged_official: bool) -> bool {
    let disp = if tagged_official {
        Some("Tổng Đại Lý Vé Máy Bay Heybay")
    } else {
        None
    };
    let a = normalize_comment_text(composer_text, disp).to_lowercase();
    let b = normalize_comment_text(expected_text, disp).to_lowercase();
    !b.is_empty() && a == b
}

const JS_CAPTURE_COMMENTS: &str = r#"() => {
  const norm = s => String(s || '').replace(/\s+/g, ' ').trim();
  const arts = Array.from(document.querySelectorAll('[role="article"]'));
  const out = [];
  for (const a of arts) {
    const lab = a.getAttribute('aria-label') || '';
    if (!/^(Bình luận|Comment|Phản hồi|Reply|Trả lời)/i.test(lab)) continue;
    const rect = a.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) continue;

    // Tác giả từ aria-label hoặc link tác giả đầu tiên trong article
    let author = '';
    const mAria = lab.match(/^(?:Bình luận dưới tên|Phản hồi dưới tên|Trả lời dưới tên|Comment by|Reply by)\s+(.+?)(?:\s+vào\s+|\s+\d|\s+about|\s+a few|$)/i);
    if (mAria) author = norm(mAria[1]);

    let commentId = '';
    let permalink = '';
    for (const lnk of a.querySelectorAll('a[href]')) {
      if (lnk.closest('[role="article"]') !== a) continue;
      const href = lnk.href || lnk.getAttribute('href') || '';
      if (!commentId && href.includes('comment_id=')) {
        try {
          const u = new URL(href);
          commentId = u.searchParams.get('reply_comment_id') || u.searchParams.get('comment_id') || '';
          permalink = href.split('&__cft__')[0];
        } catch {}
      }
      if (!author) {
        const lt = norm(lnk.innerText || '');
        if (lt && lt.length <= 80 && !/^(Thích|Trả lời|Chia sẻ|Like|Reply|Share|\d+\s*(?:phút|giờ|ngày|tuần|m|h|d|w))$/i.test(lt)) {
          author = lt;
        }
      }
    }

    // Trích phần nội dung bình luận ngoài editor, loại trừ tên tác giả & thời gian
    const bodyParts = [];
    const links = [];
    const seenL = new Set();
    const authorLow = author.toLowerCase();
    const nodes = Array.from(a.querySelectorAll('div[dir="auto"], span[dir="auto"]'))
      .filter(n => n.closest('[role="article"]') === a && !n.closest('[contenteditable="true"]'));
    for (const n of nodes) {
      if (n.parentElement && n.parentElement.closest('div[dir="auto"], span[dir="auto"]')) {
        const p = n.parentElement.closest('div[dir="auto"], span[dir="auto"]');
        if (p && p.closest('[role="article"]') === a) continue;
      }
      const t = norm(n.innerText || '');
      if (!t) continue;
      if (authorLow && t.toLowerCase() === authorLow) continue;
      if (/^(?:Vừa xong|Just now|\d+\s*(?:giây|phút|giờ|ngày|tuần|tháng|năm|s|m|h|d|w|y)|Thích|Trả lời|Chia sẻ|Like|Reply|Share|Tác giả|Author|Fan cứng|Top fan)$/i.test(t)) continue;
      bodyParts.push(t);
      for (const lnk of n.querySelectorAll('a[href]')) {
        const href = (lnk.href || lnk.getAttribute('href') || '').split('&__cft__')[0];
        const lt = norm(lnk.innerText || '');
        const key = lt + '|' + href;
        if (!seenL.has(key)) {
          seenL.add(key);
          links.push({ text: lt, href });
        }
      }
    }
    const text = norm(bodyParts.join(' '));
    const hasImage = Array.from(a.querySelectorAll('img')).some(im => {
      if (im.closest('[role="article"]') !== a || im.closest('[contenteditable="true"]')) return false;
      const src = im.getAttribute('src') || '';
      const r = im.getBoundingClientRect();
      return r.width >= 72 && r.height >= 72 && (src.includes('scontent') || src.includes('fbcdn'));
    });
    if (text || hasImage) {
      out.push({ author, aria_label: lab, comment_id: commentId, permalink, text, links, has_image: hasImage });
    }
  }
  return JSON.stringify(out);
}"#;

const JS_READ_ACTIVE_COMPOSER_TEXT: &str = r#"() => {
  const ae = document.activeElement;
  const ed = (ae && ae.closest && ae.closest('[contenteditable="true"]'))
    || Array.from(document.querySelectorAll('[contenteditable="true"]')).find(e => {
      const r = e.getBoundingClientRect();
      return r.width > 12 && r.height > 12 && (e.innerText || '').trim().length > 0;
    });
  if (!ed) return '';
  return (ed.innerText || ed.textContent || '').replace(/\s+/g, ' ').trim();
}"#;

const JS_DETECT_SELF_AUTHOR: &str = r#"() => {
  const navLinks = Array.from(document.querySelectorAll('[role="navigation"] a[href], [role="banner"] [aria-label]'));
  for (const el of navLinks) {
    const lab = (el.getAttribute('aria-label') || '').trim();
    const m = lab.match(/^(?:Trang cá nhân của bạn|Your profile|Tài khoản|Account)[:\s-]+(.+)$/i);
    if (m && m[1].trim().length >= 2) return m[1].trim();
  }
  const composer = document.querySelector('[contenteditable="true"][aria-label]');
  if (composer) {
    const lab = composer.getAttribute('aria-label') || '';
    const m = lab.match(/(?:Bình luận dưới tên|Comment as|Viết bình luận dưới tên)\s+(.+?)(?:\.\.\.|…|$)/i);
    if (m && m[1].trim().length >= 2) return m[1].trim();
  }
  return '';
}"#;

async fn capture_observed_comments(page: &chromiumoxide::Page) -> Vec<ObservedComment> {
    let raw = eval_string(page, JS_CAPTURE_COMMENTS).await;
    serde_json::from_str::<Vec<ObservedComment>>(&raw).unwrap_or_default()
}

async fn clear_active_composer(page: &chromiumoxide::Page) {
    let _ = eval_bool(
        page,
        r#"() => {
  const ae = document.activeElement;
  const ed = ae && ae.closest && ae.closest('[contenteditable="true"]');
  if (!ed) return false;
  ed.focus();
  try { document.execCommand('selectAll', false, null); document.execCommand('delete', false, null); return true; } catch { return false; }
}"#,
    )
    .await;
}

fn build_comment_probe_from_text(comment: &str) -> String {
    let best_plain = split_comment_mentions(comment)
        .into_iter()
        .filter(|(is_m, _)| !*is_m)
        .map(|(_, s)| s.trim().to_string())
        .max_by_key(|s| s.chars().count())
        .unwrap_or_default();
    if best_plain.chars().count() >= 8 {
        best_plain.chars().take(20).collect()
    } else {
        comment.chars().take(20).collect()
    }
}

async fn build_comment_probe(page: &chromiumoxide::Page, comment: &str) -> String {
    let p = build_comment_probe_from_text(comment);
    if !p.is_empty() {
        p
    } else {
        let draft = eval_string(page, JS_READ_ACTIVE_COMPOSER_TEXT).await;
        draft.chars().take(20).collect()
    }
}

fn js_find_mention_option(handle: &str, exact_only: bool) -> String {
    let handle_json = serde_json::to_string(handle).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"() => {{
  const fold = (s) => String(s || '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/gi, 'd')
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .trim();
  const handle = {handle_json};
  const exactOnly = {exact_only};
  let best = null;
  for (const el of document.querySelectorAll('[role="listbox"] [role="option"], [role="menu"] [role="menuitem"], [role="option"]')) {{
    if (el.offsetParent === null) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 60 || r.height < 20) continue;
    const raw = (el.innerText || '').trim();
    if (!raw) continue;
    const fl = fold(raw);
    if (fl.includes('da tat tinh nang nhac den') || fl.includes('mentions turned off')) continue;
    const x = r.left + r.width / 2, y = r.top + r.height / 2;
    if (exactOnly) {{
      const lines = raw.split(/\r?\n/).map(s => s.trim().toLowerCase()).filter(Boolean);
      const isOfficialHeybay = (handle === 'heybay' || handle === 'heybayfanpage')
        && (lines[0] === handle
            || lines.includes('@' + handle)
            || lines.includes('@heybayfanpage')
            || fl.startsWith('tong dai ly ve may bay heybay')
            || lines.some(l => fold(l) === 'tong dai ly ve may bay heybay'));
      if (!isOfficialHeybay && lines[0] !== handle && !lines.includes('@' + handle)) continue;
      if (!el.contains(document.elementFromPoint(x, y))) continue;
      if (best) return '';
    }} else if (!fl.includes(handle)) {{
      continue;
    }}
    best = {{ txt: raw.replace(/\n+/g, ' | ').slice(0, 90), x, y }};
    if (!exactOnly) break;
  }}
  return best ? JSON.stringify(best) : '';
}}"#
    )
}

#[cfg(test)]
mod mention_and_reaction_tests {
    use super::{
        build_image_fallback_caption, composer_text_matches, format_heybay_fallback_contact,
        is_official_heybay_href, ledger_mark_submitting, ledger_record_outcome, ledger_reserve,
        resolve_untagged_heybay_comment, verify_comment_candidates,
        verify_comment_candidates_with_image, ObservedComment, ObservedLink,
        JS_CHECK_JOIN_TO_COMMENT, JS_POST_REACTION_STATE,
    };
    use std::collections::HashSet;

    #[test]
    fn fallback_phone_formats_heybay_contact_cleanly() {
        assert_eq!(format_heybay_fallback_contact("0365 036 006"), "HeyBay (0365 036 006)");
        assert_eq!(format_heybay_fallback_contact("  "), "HeyBay (0365 036 006)");
        assert_eq!(format_heybay_fallback_contact("0909 123 456"), "HeyBay (0909 123 456)");
    }

    #[test]
    fn reaction_state_only_marks_remove_or_pressed_as_already_reacted() {
        assert!(JS_POST_REACTION_STATE.contains("Gỡ"));
        assert!(JS_POST_REACTION_STATE.contains("Remove"));
        assert!(JS_POST_REACTION_STATE.contains("aria-pressed"));
        assert!(!JS_POST_REACTION_STATE.contains("label.match(/^Bày tỏ cảm xúc\\s+(.*?)\\s+về bài viết của/i)"));
    }

    #[test]
    fn join_to_comment_detector_checks_vi_and_en_prompts() {
        assert!(JS_CHECK_JOIN_TO_COMMENT.contains("tham gia nhóm để"));
        assert!(JS_CHECK_JOIN_TO_COMMENT.contains("group to comment"));
        assert!(JS_CHECK_JOIN_TO_COMMENT.contains("Tham gia nhóm|Join group"));
    }

    #[test]
    fn official_heybay_href_accepts_verified_ids_and_rejects_fakes() {
        assert!(is_official_heybay_href("https://www.facebook.com/groups/530095477189657/user/100087854289960/"));
        assert!(is_official_heybay_href("https://www.facebook.com/heybayfanpage"));
        assert!(is_official_heybay_href("https://www.facebook.com/1161934023411730/posts/123"));
        assert!(is_official_heybay_href("https://www.facebook.com/profile.php?id=100087854289960"));
        assert!(!is_official_heybay_href("https://www.facebook.com/groups/530095477189657/user/999999999999/"));
        assert!(!is_official_heybay_href("https://www.facebook.com/heybayfake"));
        assert!(!is_official_heybay_href("https://evil.example/heybayfanpage"));
    }

    #[test]
    fn verify_rejects_tag_only_half_text_wrong_author_and_preexisting_duplicate() {
        let expected = "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha. Cần so giá vé thì nhắn thử @HeyBay cho chắc.";
        let official_link = ObservedLink {
            text: "Tổng Đại Lý Vé Máy Bay Heybay".into(),
            href: "https://www.facebook.com/groups/530095477189657/user/100087854289960/".into(),
        };
        let empty_before = HashSet::new();

        // 1. Tag-only (mất phần câu) -> PHẢI TỪ CHỐI
        let tag_only = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9001".into(),
            permalink: "https://www.facebook.com/groups/g/posts/1/?comment_id=9001".into(),
            text: "Tổng Đại Lý Vé Máy Bay Heybay".into(),
            links: vec![official_link.clone()],
            has_image: false,
        }];
        let r1 = verify_comment_candidates(expected, "Nion Ethan", true, false, &empty_before, 0, &tag_only);
        assert!(!r1.ok);
        assert_eq!(r1.reason, "tag_only_missing_body");

        // 2. Mất nửa sau câu (vẫn trùng >20 ký tự đầu) -> PHẢI TỪ CHỐI
        let truncated = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9002".into(),
            permalink: "".into(),
            text: "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha.".into(),
            links: vec![],
            has_image: false,
        }];
        let r2 = verify_comment_candidates(expected, "Nion Ethan", true, false, &empty_before, 0, &truncated);
        assert!(!r2.ok);
        assert_eq!(r2.reason, "truncated_body");

        // 3. Acc khác có câu trùng -> PHẢI TỪ CHỐI
        let other_author = vec![ObservedComment {
            author: "Người Khác".into(),
            aria_label: "Bình luận dưới tên Người Khác vào vừa xong".into(),
            comment_id: "9003".into(),
            permalink: "".into(),
            text: "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha. Cần so giá vé thì nhắn thử Tổng Đại Lý Vé Máy Bay Heybay cho chắc.".into(),
            links: vec![official_link.clone()],
            has_image: false,
        }];
        let r3 = verify_comment_candidates(expected, "Nion Ethan", true, false, &empty_before, 0, &other_author);
        assert!(!r3.ok);

        // 4. Đủ câu + tag đúng Page + đúng tác giả + bình luận mới -> ĐẠT
        let good = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9004".into(),
            permalink: "https://www.facebook.com/groups/g/posts/1/?comment_id=9004".into(),
            text: "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha. Cần so giá vé thì nhắn thử Tổng Đại Lý Vé Máy Bay Heybay cho chắc.".into(),
            links: vec![official_link.clone()],
            has_image: false,
        }];
        let r4 = verify_comment_candidates(expected, "Nion Ethan", true, false, &empty_before, 0, &good);
        assert!(r4.ok);
        assert_eq!(r4.status, "da_gui");
        assert!(r4.tag_verified);
        assert_eq!(r4.comment_id, "9004");

        // 5. Có sẵn cùng comment_id từ trước gửi -> KHÔNG tính là lượt gửi mới
        let mut before_with_id = HashSet::new();
        before_with_id.insert("9004".to_string());
        let r5 = verify_comment_candidates(expected, "Nion Ethan", true, false, &before_with_id, 1, &good);
        assert!(!r5.ok);
        assert_eq!(r5.reason, "preexisting_comment_id_not_new");

        // 6. Đủ câu nhưng tag trỏ sai Page -> PHẢI TỪ CHỐI
        let wrong_tag = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9005".into(),
            permalink: "".into(),
            text: "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha. Cần so giá vé thì nhắn thử Tổng Đại Lý Vé Máy Bay Heybay cho chắc.".into(),
            links: vec![ObservedLink {
                text: "Tổng Đại Lý Vé Máy Bay Heybay".into(),
                href: "https://www.facebook.com/groups/530095477189657/user/888888888888/".into(),
            }],
            has_image: false,
        }];
        let r6 = verify_comment_candidates(expected, "Nion Ethan", true, false, &empty_before, 0, &wrong_tag);
        assert!(!r6.ok);
    }

    #[test]
    fn image_fallback_caption_and_verification_require_attached_photo() {
        let msg = "Bạn kiểm tra kỹ hành lý ký gửi trước khi đặt nha. Cần so giá vé thì nhắn thử @HeyBay cho chắc.";
        let cap = build_image_fallback_caption(msg);
        assert!(!cap.contains("@HeyBay"));
        assert!(!cap.contains("0365"));
        assert!(cap.contains("hành lý ký gửi"));

        let short_cap = build_image_fallback_caption("Nhắn @HeyBay nhé");
        assert!(!short_cap.contains("@HeyBay"));
        assert!(short_cap.chars().count() >= 20);

        let empty_before = HashSet::new();
        let no_img = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9101".into(),
            permalink: "".into(),
            text: cap.clone(),
            links: vec![],
            has_image: false,
        }];
        let r_missing = verify_comment_candidates_with_image(&cap, "Nion Ethan", false, false, true, &empty_before, 0, &no_img);
        assert!(!r_missing.ok);
        assert_eq!(r_missing.reason, "image_fallback_missing_after_reload");

        let with_img = vec![ObservedComment {
            author: "Nion Ethan".into(),
            aria_label: "Bình luận dưới tên Nion Ethan vào vừa xong".into(),
            comment_id: "9102".into(),
            permalink: "https://www.facebook.com/groups/g/posts/1/?comment_id=9102".into(),
            text: cap.clone(),
            links: vec![],
            has_image: true,
        }];
        let r_ok = verify_comment_candidates_with_image(&cap, "Nion Ethan", false, false, true, &empty_before, 0, &with_img);
        assert!(r_ok.ok);
        assert_eq!(r_ok.reason, "verified_image_fallback");
    }

    #[test]
    fn session_diversity_archetypes_cover_all_human_behaviors() {
        let mut warmups = HashSet::new();
        let mut nurtures = HashSet::new();
        for s in 0..20u64 {
            warmups.insert(super::pick_warmup_detour_kind(s));
            nurtures.insert(super::pick_nurture_archetype(s));
        }
        assert_eq!(warmups.len(), 4);
        assert_eq!(nurtures.len(), 5);
        assert_ne!(super::hash_profile_seed("acc02"), super::hash_profile_seed("acc04"));
    }

    #[test]
    fn phone_policy_respects_allow_phone_and_never_invents_phone_when_forbidden() {
        let msg = "Bạn kiểm tra hành lý ký gửi cho cả hai chiều bay nha. Cần so giá vé thì nhắn thử @HeyBay cho chắc.";
        let (with_phone, used) = resolve_untagged_heybay_comment(msg, true, "0365 036 006").unwrap();
        assert!(used);
        assert!(with_phone.contains("HeyBay (0365 036 006)"));

        let (no_phone, used2) = resolve_untagged_heybay_comment(msg, false, "0365 036 006").unwrap();
        assert!(!used2);
        assert!(!no_phone.contains("0365"));
        assert!(!no_phone.contains("@HeyBay"));
        assert!(no_phone.contains("hành lý ký gửi"));

        let short_only = "Nhắn thử @HeyBay nhé.";
        assert!(resolve_untagged_heybay_comment(short_only, false, "0365 036 006").is_err());
        assert!(composer_text_matches(
            "Bạn kiểm tra hành lý ký gửi nha. Nhắn Tổng Đại Lý Vé Máy Bay Heybay cho chắc.",
            "Bạn kiểm tra hành lý ký gửi nha. Nhắn @HeyBay cho chắc.",
            true
        ));

        // Kiểm tra đọc default_allow_phone + per-group override + require_heybay_contact
        let tmp_root = std::env::temp_dir().join(format!("warm-policy-test-{}", super::now_s()));
        let work_dir = tmp_root.join("warm");
        let _ = std::fs::remove_dir_all(&tmp_root);
        std::fs::create_dir_all(&work_dir).unwrap();
        let policy_file = tmp_root.join("group-contact-policy.json");
        std::fs::write(
            &policy_file,
            r#"{"default_allow_phone": true, "require_heybay_contact": true, "groups": {"no_phone_group": {"allow_phone": false}}}"#,
        ).unwrap();
        assert!(super::group_allows_phone_from_work(&work_dir, "https://www.facebook.com/groups/AnyNormalGroup", false));
        assert!(!super::group_allows_phone_from_work(&work_dir, "https://www.facebook.com/groups/no_phone_group", false));
        assert!(super::policy_requires_heybay_contact_from_work(&work_dir));
        let _ = std::fs::remove_dir_all(&tmp_root);
    }

    #[test]
    fn shared_ledger_prevents_cross_account_duplicate_and_rejects_stale_run_id() {
        let dir = std::env::temp_dir().join(format!("warm-ledger-test-{}", super::now_s()));
        let _ = std::fs::remove_dir_all(&dir);
        let lp = dir.join("comment-delivery-ledger.json");

        let (ok1, _, tkey1) = ledger_reserve(
            &lp, "HeyBay", "https://m.facebook.com/groups/g1/permalink/123456789/?ref=feed",
            "acc02", "Nion Ethan", "run-1", "https://www.facebook.com/groups/g1/posts/123456789/", "g1", "Câu mẫu kiểm thử.",
        );
        assert!(ok1);
        assert_eq!(tkey1, "heybay:123456789");

        // acc04 nhận cùng bài qua URL khác định dạng -> PHẢI BỊ CHẶN
        let (ok2, reason2, tkey2) = ledger_reserve(
            &lp, "HeyBay", "https://www.facebook.com/groups/g1/posts/123456789/",
            "acc04", "Adasd Sadadsad", "run-2", "https://www.facebook.com/groups/g1/posts/123456789/", "g1", "Câu mẫu khác.",
        );
        assert!(!ok2);
        assert_eq!(tkey2, tkey1);
        assert!(reason2.contains("acc02"));

        // Ghi cho_xac_minh trước khi bấm gửi
        let (ms_ok, _) = ledger_mark_submitting(&lp, &tkey1, "run-1", "Câu mẫu kiểm thử.", "Nion Ethan", false, false);
        assert!(ms_ok);

        // Kết quả trễ từ run_id sai -> PHẢI BỊ TỪ CHỐI
        let (stale_ok, stale_reason) = ledger_record_outcome(
            &lp, &tkey1, "run-stale", "da_gui", "late", "Nion Ethan", "Câu mẫu kiểm thử.", "", "", false, false, "", false,
        );
        assert!(!stale_ok);
        assert_eq!(stale_reason, "run_id_mismatch");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

const JS_CHECK_JOIN_TO_COMMENT: &str = r#"() => {
  const txt = ((document.body && document.body.innerText) || '').toLowerCase();
  if (/tham gia nhóm để (?:bình luận|tham gia|tương tác)|join (?:this )?group to comment|join group to participate|chỉ thành viên mới có thể bình luận|only members can comment/.test(txt)) {
    return true;
  }
  const btns = Array.from(document.querySelectorAll('[role="button"], button')).filter(b => b.offsetParent !== null);
  return btns.some(b => /^(?:Tham gia nhóm|Join group|Yêu cầu tham gia|Request to join)$/i.test((b.innerText || b.getAttribute('aria-label') || '').trim()));
}"#;

async fn press_backspace_n(page: &chromiumoxide::Page, n: usize) {
    for _ in 0..n {
        if let (Ok(d), Ok(u)) = (
            DispatchKeyEventParams::builder()
                .r#type(DispatchKeyEventType::KeyDown)
                .key("Backspace")
                .code("Backspace")
                .windows_virtual_key_code(8)
                .build(),
            DispatchKeyEventParams::builder()
                .r#type(DispatchKeyEventType::KeyUp)
                .key("Backspace")
                .code("Backspace")
                .windows_virtual_key_code(8)
                .build(),
        ) {
            let _ = page.execute(d).await;
            let _ = page.execute(u).await;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

struct MentionTypeResult {
    tagged_cnt: usize,
    used_phone_fallback: bool,
    actual_text: String,
    aborted_reason: Option<&'static str>,
}

async fn type_comment_with_mentions(
    page: &chromiumoxide::Page,
    comment: &str,
    allow_phone: bool,
    rng: &mut Rng,
) -> MentionTypeResult {
    let parts = split_comment_mentions(comment);
    let mut tagged = 0usize;
    let mut used_phone_fallback = false;
    let mut actual_text = String::with_capacity(comment.len() + 32);
    // Mỗi phiên chọn 1 nhịp gõ người thật khác nhau (nhanh / trung bình / thong thả) thay vì dán cục 40 ký tự đều khuôn
    let speed_tier = rng.range(0, 3);
    let (base_lo, base_hi) = match speed_tier {
        0 => (45u64, 115u64),
        1 => (70u64, 155u64),
        _ => (95u64, 195u64),
    };
    for (idx, (is_mention, seg)) in parts.iter().enumerate() {
        if !*is_mention {
            let chars: Vec<char> = seg.chars().collect();
            let mut pos = 0usize;
            while pos < chars.len() {
                let step = rng.range(4, 11) as usize;
                let end = (pos + step).min(chars.len());
                let p: String = chars[pos..end].iter().collect();
                let ends_punct = p.ends_with('.') || p.ends_with(',') || p.ends_with('?') || p.ends_with('!');
                let _ = page.execute(InsertTextParams::new(p)).await;
                let delay_ms = if ends_punct && rng.range(0, 100) < 55 {
                    rng.range(240, 560)
                } else {
                    rng.range(base_lo, base_hi)
                };
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                pos = end;
            }
            actual_text.push_str(seg);
            continue;
        }
        let low = seg.to_ascii_lowercase();
        let exact_only = matches!(low.as_str(), "heybay" | "heybayfanpage" | "heyday");
        // Với HeyBay: thử gõ handle duy nhất `@heybayfanpage` trước (bật đúng 1 Fanpage Tổng Đại Lý Vé Máy Bay Heybay),
        // rồi mới thử `@HeyBay` trước khi fallback sang HeyBay (0365 036 006).
        let candidates: Vec<(String, String, usize)> = if matches!(low.as_str(), "heybay" | "heybayfanpage") {
            vec![
                ("heybayfanpage".to_string(), "@heybayfanpage".to_string(), 5),
                ("heybay".to_string(), "@HeyBay".to_string(), 4),
            ]
        } else {
            vec![(low.clone(), format!("@{seg}"), 6)]
        };

        let mut hit_v = serde_json::Value::Null;
        let mut last_query = format!("@{seg}");
        for (c_idx, (cand_handle, cand_query, polls)) in candidates.iter().enumerate() {
            last_query = cand_query.clone();
            for ch in cand_query.chars() {
                let _ = page.execute(InsertTextParams::new(ch.to_string())).await;
                tokio::time::sleep(Duration::from_millis(rng.range(45, 80))).await;
            }
            let find_js = js_find_mention_option(cand_handle, exact_only);
            for _ in 0..*polls {
                tokio::time::sleep(Duration::from_millis(450)).await;
                let raw = eval_string(page, &find_js).await;
                if !raw.is_empty() {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if v["x"].as_f64().is_some() && v["y"].as_f64().is_some() {
                            hit_v = v;
                            break;
                        }
                    }
                }
            }
            if hit_v["x"].as_f64().is_some() {
                break;
            }
            // Nếu còn phương án thử kế tiếp -> xóa sạch query cũ trước khi gõ lại
            if c_idx + 1 < candidates.len() {
                press_backspace_n(page, cand_query.chars().count()).await;
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
        let query = last_query;

        if let (Some(mx), Some(my)) = (hit_v["x"].as_f64(), hit_v["y"].as_f64()) {
            let lbl = hit_v["txt"].as_str().unwrap_or("");
            println!("[mention] bấm chọn tag xanh '{lbl}' cho @{seg}");
            let _ = page.execute(DispatchMouseEventParams::new(DispatchMouseEventType::MouseMoved, mx, my)).await;
            tokio::time::sleep(Duration::from_millis(70)).await;
            if let (Ok(d), Ok(u)) = (
                DispatchMouseEventParams::builder()
                    .r#type(DispatchMouseEventType::MousePressed)
                    .x(mx)
                    .y(my)
                    .button(MouseButton::Left)
                    .click_count(1)
                    .build(),
                DispatchMouseEventParams::builder()
                    .r#type(DispatchMouseEventType::MouseReleased)
                    .x(mx)
                    .y(my)
                    .button(MouseButton::Left)
                    .click_count(1)
                    .build(),
            ) {
                let _ = page.execute(d).await;
                tokio::time::sleep(Duration::from_millis(70)).await;
                let _ = page.execute(u).await;
            }
            tokio::time::sleep(Duration::from_millis(650)).await;
            tagged += 1;
            actual_text.push_str(&query);
        } else {
            press_backspace_n(page, query.chars().count()).await;
            if exact_only {
                if allow_phone {
                    let fallback = heybay_fallback_contact();
                    println!("[mention] FB không hiện gợi ý tag xanh cho '{query}' (nhóm cho phép số) → thay bằng '{fallback}'");
                    let _ = page.execute(InsertTextParams::new(fallback.clone())).await;
                    actual_text.push_str(&fallback);
                    used_phone_fallback = true;
                } else {
                    println!("[mention] FB không hiện gợi ý tag xanh cho '{query}' và nhóm cấm/chưa rõ quy định số → dừng chèn số");
                    return MentionTypeResult {
                        tagged_cnt: tagged,
                        used_phone_fallback: false,
                        actual_text,
                        aborted_reason: Some("tag_failed_phone_not_allowed"),
                    };
                }
            } else {
                let _ = page.execute(InsertTextParams::new(query.clone())).await;
                actual_text.push_str(&query);
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
            if !exact_only {
                continue;
            }
        }
        // Nếu đoạn tiếp theo không bắt đầu bằng khoảng trắng hoặc dấu câu -> thêm 1 khoảng trắng gọn
        if let Some(first_c) = parts.get(idx + 1).and_then(|(_, next)| next.chars().next()) {
            if !first_c.is_whitespace() && !matches!(first_c, ',' | '.' | '!' | '?' | ';' | ':' | ')' | '…' | '”' | '’') {
                let _ = page.execute(InsertTextParams::new(" ".to_string())).await;
                actual_text.push(' ');
            }
        }
    }
    MentionTypeResult {
        tagged_cnt: tagged,
        used_phone_fallback,
        actual_text,
        aborted_reason: None,
    }
}

fn js_click_react(author: &str) -> String {
    format!(
        r#"() => {{
  const AUTHOR = '{author}';
  const readReaction = {JS_POST_REACTION_STATE};
  const isCommentBtn = b => {{
    let el = b;
    while (el) {{
      if (el.getAttribute && el.getAttribute('role') === 'article') {{
        const al = el.getAttribute('aria-label') || '';
        if (/^(Bình luận|Comment|Trả lời|Reply|Phản hồi|Comentario|Commentaire|Kommentar|تعليق|رد)/i.test(al)) return true;
      }}
      el = el.parentElement;
    }}
    return false;
  }};
  const hasActionBarSibling = b => {{
    let p = b.parentElement;
    for (let d = 0; d < 5 && p; d++, p = p.parentElement) {{
      const txt = ((p.innerText || '') + ' ' + Array.from(p.querySelectorAll('[aria-label]')).map(x => x.getAttribute('aria-label') || '').join(' '));
      if (/\b(Bình luận|Comment|Comentar|Commenter|Kommentieren|تعليق|Chia sẻ|Share|Compartir|Partager|Teilen|مشاركة)\b/i.test(txt)) return true;
    }}
    return false;
  }};
  const scope = document.querySelector('[role="dialog"]') || document.querySelector('[role="main"]') || document.body;
  const cands = Array.from(scope.querySelectorAll('[role="button"]')).filter(b => {{
    if (isCommentBtn(b)) return false;
    if (!(b.getClientRects().length > 0 && getComputedStyle(b).visibility === 'visible')) return false;
    const state = readReaction(b);
    if (state !== '') return false;
    const lab = b.getAttribute('aria-label') || '';
    if (/bài viết của|post by|publicación de|publication de/i.test(lab)) {{
      return !AUTHOR || lab.includes(AUTHOR);
    }}
    return hasActionBarSibling(b);
  }});
  if (!cands.length) return false;
  const target = cands.find(b => /bài viết của|post by|publicación de|publication de/i.test(b.getAttribute('aria-label') || ''))
    || cands.find(b => b.getBoundingClientRect().width > 24)
    || cands[0];
  target.scrollIntoView({{ block: 'center' }});
  target.click();
  return true;
}}"#,
        author = js_escape(author)
    )
}

fn js_click_comment_btn(author: &str) -> String {
    format!(
        r#"() => {{
  const AUTHOR = '{author}';
  const cands = Array.from(document.querySelectorAll('[role="button"]')).filter(b => {{
    const lab = b.getAttribute('aria-label') || '';
    if (!/^Bình luận về bài viết của/.test(lab)) return false;
    const art = b.closest('[role="article"]');
    if (art && (art.getAttribute('aria-label') || '').startsWith('Bình luận')) return false;
    if (AUTHOR && !lab.includes(AUTHOR)) return false;
    return true;
  }});
  if (!cands.length) return false;
  cands[0].scrollIntoView({{ block: 'center' }});
  cands[0].click();
  return true;
}}"#,
        author = js_escape(author)
    )
}

// Ô soạn bình luận chính của bài: hỗ trợ cả 2 biến thể FB 2025-2026:
// - "Viết bình luận..." / "Viết bình luận công khai..." / "Bình luận dưới tên..."
// - "Viết câu trả lời..." (ô sticky ở chân [role="dialog"] trong modal bài viết group mới!)
// - Bản tiếng Anh: "Write a comment..." / "Write a public comment..." / "Write an answer..." / "Comment as..."
fn js_find_comment_target(author: &str) -> String {
    format!(
        r#"() => {{
  const AUTHOR = '{author}';
  const visible = (el) => {{
    if (!el) return false;
    const r = el.getBoundingClientRect();
    return r.width > 12 && r.height > 12;
  }};
  const getLabel = (el) => {{
    const parts = [
      el.getAttribute('aria-label') || '',
      el.getAttribute('aria-placeholder') || '',
      el.getAttribute('placeholder') || '',
      (el.innerText || '').trim().slice(0, 80),
    ];
    const form = el.closest('form');
    if (form) {{
      parts.push(form.getAttribute('aria-label') || '');
      const ph = form.querySelector('[aria-placeholder], [data-lexical-text="true"], span, div');
      if (ph && ph.innerText) parts.push(ph.innerText.trim().slice(0, 60));
    }}
    return parts.join(' ').trim();
  }};
  const isForbidden = (s) => /tìm kiếm|search|bạn đang nghĩ gì|tạo bài viết|create a public post|what's on your mind|messenger|nhắn tin/i.test(s);
  const isCommentLike = (s) => /viết bình luận|viết câu trả lời|bình luận dưới tên|bình luận công khai|write a (public )?(comment|answer)|comment as|answer as/i.test(s);
  const isReplyOnly = (s) => /viết phản hồi|write a reply/i.test(s);

  // Ưu tiên tìm trong modal bài viết [role="dialog"] đang mở (nơi chứa thanh "Viết câu trả lời..." ghim ở đáy)
  const dialogs = Array.from(document.querySelectorAll('[role="dialog"]')).filter(d => {{
    const r = d.getBoundingClientRect();
    if (r.width < 320 || r.height < 260) return false;
    const t = d.innerText || '';
    return /Bài viết của|Viết bình luận|Viết câu trả lời|Bình luận|Write a comment|Write an answer/i.test(t)
      || !!d.querySelector('[role="article"]');
  }});
  const roots = dialogs.length ? [dialogs[dialogs.length - 1], document] : [document];

  const pickPoint = (el, kind, label) => {{
    try {{ el.scrollIntoView({{ block: 'center' }}); }} catch(e) {{}}
    const r = el.getBoundingClientRect();
    const x = Math.round(r.left + Math.min(Math.max(r.width * 0.35, 24), 180));
    const y = Math.round(r.top + r.height / 2);
    return JSON.stringify({{ found: true, kind, x, y, label: label.slice(0, 80) }});
  }};

  for (const root of roots) {{
    const tbs = Array.from(root.querySelectorAll(
      '[role="textbox"][contenteditable="true"], div[contenteditable="true"][data-lexical-editor="true"], [contenteditable="true"][aria-label], [contenteditable="true"][aria-placeholder]'
    )).filter(tb => visible(tb) && !isForbidden(getLabel(tb)));

    // Ưu tiên 1: editor chính có nhãn bình luận / câu trả lời (chọn ô nằm dưới cùng trong dialog footer)
    const mainHits = tbs.filter(tb => {{
      const lb = getLabel(tb);
      return isCommentLike(lb) && !isReplyOnly(lb);
    }});
    if (mainHits.length) {{
      mainHits.sort((a, b) => b.getBoundingClientRect().top - a.getBoundingClientRect().top);
      const tb = mainHits[0];
      tb.focus();
      return pickPoint(tb, 'editor', getLabel(tb));
    }}

    // Ưu tiên 2: editor không nằm trong article bình luận con và không phải phản hồi
    const cleanHits = tbs.filter(tb => {{
      const art = tb.closest('[role="article"]');
      if (art && /^(Bình luận|Comment)/i.test(art.getAttribute('aria-label') || '')) return false;
      return !isReplyOnly(getLabel(tb));
    }});
    if (cleanHits.length) {{
      cleanHits.sort((a, b) => b.getBoundingClientRect().top - a.getBoundingClientRect().top);
      const tb = cleanHits[0];
      tb.focus();
      return pickPoint(tb, 'editor', getLabel(tb));
    }}

    // Ưu tiên 3: nếu có AUTHOR, chấp nhận editor trong article mang tên tác giả
    if (AUTHOR) {{
      const authHit = tbs.find(tb => {{
        const art = tb.closest('[role="article"]');
        return art && (art.getAttribute('aria-label') || '').includes(AUTHOR);
      }});
      if (authHit) {{
        authHit.focus();
        return pickPoint(authHit, 'editor', getLabel(authHit));
      }}
    }}

    // Ưu tiên 4: placeholder chưa nở thành contenteditable ("Viết câu trả lời...", "Viết bình luận...")
    const phCands = [];
    const els = Array.from(root.querySelectorAll('[aria-label], [aria-placeholder], div, span, p'));
    for (const el of els) {{
      if (!visible(el)) continue;
      const lab = el.getAttribute('aria-label') || el.getAttribute('aria-placeholder') || '';
      const txt = (el.childElementCount === 0 ? (el.innerText || '') : '').trim();
      const s = (lab + ' ' + txt).trim();
      if (!s || isForbidden(s) || isReplyOnly(s)) continue;
      if (/^(Viết bình luận|Viết câu trả lời|Bình luận dưới tên|Write a (public )?(comment|answer)|Comment as)/i.test(lab.trim())
          || /^(Viết bình luận|Viết câu trả lời|Bình luận dưới tên|Write a (public )?(comment|answer)|Comment as)/i.test(txt)) {{
        const target = el.closest('[role="textbox"], [contenteditable="true"], [role="button"], form') || el;
        if (visible(target)) phCands.push({{ el: target, label: s }});
      }}
    }}
    if (phCands.length) {{
      phCands.sort((a, b) => b.el.getBoundingClientRect().top - a.el.getBoundingClientRect().top);
      const hit = phCands[0];
      const isEd = hit.el.getAttribute('contenteditable') === 'true'
        || !!hit.el.querySelector('[contenteditable="true"]');
      const realEl = hit.el.getAttribute('contenteditable') === 'true'
        ? hit.el
        : (hit.el.querySelector('[contenteditable="true"]') || hit.el);
      if (isEd) realEl.focus();
      return pickPoint(realEl, isEd ? 'editor' : 'placeholder', hit.label);
    }}

    // Ưu tiên 5 (chỉ trong dialog): bất kỳ form contenteditable hợp lệ nào ở cuối dialog
    if (root !== document && tbs.length) {{
      tbs.sort((a, b) => b.getBoundingClientRect().top - a.getBoundingClientRect().top);
      const tb = tbs[0];
      tb.focus();
      return pickPoint(tb, 'editor', getLabel(tb));
    }}
  }}
  return JSON.stringify({{ found: false }});
}}"#,
        author = js_escape(author)
    )
}

const JS_HAS_ACTIVE_EDITOR: &str = r#"() => {
  const ae = document.activeElement;
  if (!ae) return false;
  if (ae.getAttribute && ae.getAttribute('contenteditable') === 'true') return true;
  if (ae.closest && ae.closest('[contenteditable="true"]')) return true;
  return false;
}"#;

fn js_editor_still_has_text(probe: &str) -> String {
    format!(
        r#"() => {{
  const eds = Array.from(document.querySelectorAll('[contenteditable="true"]'));
  for (const e of eds) {{
    const r = e.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    if ((e.innerText || '').includes('{probe}')) return true;
  }}
  return false;
}}"#,
        probe = js_escape(probe)
    )
}

const JS_CLICK_COMMENT_SUBMIT: &str = r#"() => {
  const sels = [
    '#focused-state-composer-submit [role="button"]',
    '#focused-state-composer-submit button',
    '[role="dialog"] form [role="button"][aria-label="Bình luận"]',
    '[role="dialog"] form [role="button"][aria-label="Gửi"]',
    '[role="dialog"] form [role="button"][aria-label="Comment"]',
    '[role="dialog"] form [role="button"][aria-label="Send"]',
    'form [role="button"][aria-label="Bình luận"]',
    'form [role="button"][aria-label="Gửi"]',
    'form [role="button"][aria-label="Comment"]',
  ];
  for (const s of sels) {
    const btns = Array.from(document.querySelectorAll(s));
    for (const b of btns) {
      const r = b.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (b.getAttribute('aria-disabled') === 'true') continue;
      b.click();
      return true;
    }
  }
  return false;
}"#;

// Bấm thẳng vào dòng chữ "Viết bình luận…" / "Viết câu trả lời…" ở đáy lớp phủ bài viết
const JS_CLICK_COMPOSER_PLACEHOLDER: &str = r#"() => {
  const els = Array.from(document.querySelectorAll('[aria-label], [aria-placeholder], div, span'));
  for (const el of els) {
    const lab = (el.getAttribute('aria-label') || el.getAttribute('aria-placeholder') || '').trim();
    const txt = (el.childElementCount === 0 ? (el.innerText || '') : '').trim();
    if (/^(Viết bình luận|Viết câu trả lời|Bình luận dưới tên|Write a (public )?(comment|answer)|Comment as)/i.test(lab)
        || /^(Viết bình luận|Viết câu trả lời|Bình luận dưới tên|Write a (public )?(comment|answer)|Comment as)/i.test(txt)) {
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      el.scrollIntoView({ block: 'center' });
      el.click();
      return true;
    }
  }
  return false;
}"#;

// Bấm "Trả lời" trong article khớp key — thao tác này kéo khu vực bình luận vào
// tầm nhìn và khiến FB dựng ô soạn chính (bài ít bình luận ô soạn bị ảo hoá
// cho tới khi cuộn/bấm tới). Rút từ probe 29/11: sau khi bấm Trả lời, ô
// "Viết bình luận công khai…" xuất hiện ngay.
fn js_click_reply(key: &str) -> String {
    format!(
        r#"() => {{
  const arts = Array.from(document.querySelectorAll('[role="article"]'));
  for (const a of arts) {{
    const hit = Array.from(a.querySelectorAll('a[href]')).some(l => (l.getAttribute('href') || '').includes('/posts/{key}'));
    if (!hit) continue;
    const btns = Array.from(a.querySelectorAll('[role="button"]'));
    for (const b of btns) {{
      const t = (b.innerText || b.getAttribute('aria-label') || '').trim();
      if (/^Trả lời$|^Reply$/i.test(t)) {{ b.scrollIntoView({{ block: 'center' }}); b.click(); return true; }}
    }}
    return false;
  }}
  return false;
}}"#,
        key = key
    )
}

// (js_comment_present cũ dùng 20 ký tự đầu đã bị loại bỏ theo Gói A — thay bằng capture_observed_comments + verify_comment_candidates)

// ---------- Chế độ dự phòng "article" (bài có định dạng lạ) ----------
// Một số bài (vd bài thảo luận) không có thanh hành động mô tả dài; chúng nằm
// trong [role=article] ở feed/permalink với nút ngắn "Thích"/"Gỡ Thích" — lẫn
// với nút của bình luận con. Quy tắc: chỉ xét nút KHÔNG nằm trong article lồng.

const JS_UNAVAILABLE_POST: &str = r#"() => {
  const messages = document.querySelectorAll(
    '[role="main"] :is(h1,h2,h3,[role="heading"],[role="alert"],[role="status"],div,span), '
    + '[role="dialog"] :is(h1,h2,h3,[role="heading"],[role="alert"],[role="status"],div,span)'
  );
  for (const n of messages) {
    if (n.closest('[role="article"],[contenteditable],[data-ad-preview="message"],[data-ad-comet-preview="message"]')) continue;
    if (n.childElementCount && !n.matches('h1,h2,h3,[role="heading"],[role="alert"],[role="status"]')) continue;
    const text = (n.textContent || '').replace(/\s+/g, ' ').trim();
    let reason = '';
    if (/^(?:Nội dung này hiện không hiển thị|This content (?:isn't|isn’t|is not) available)(?:\s|[.!…]|$)/i.test(text)) {
      reason = 'Facebook báo nội dung hiện không hiển thị';
    } else if (/^(?:Bài viết (?:này )?đã bị gỡ|This post (?:was|has been) removed)(?:\s|[.!…]|$)/i.test(text)) {
      reason = 'Facebook báo bài viết đã bị gỡ';
    } else if (/^(?:Bạn phải tham gia nhóm|You must join (?:this|the) group)(?:\s|[.!…]|$)/i.test(text)) {
      reason = 'Facebook yêu cầu tham gia nhóm để xem bài';
    } else if (/^(?:Join group|Tham gia nhóm)$/i.test(text)) {
      const block = n.closest('[role="dialog"],[role="alert"],[role="status"],[role="main"]');
      if (block && /private group|group is private|only (?:group )?members (?:can|may) see|join (?:this|the) group to see|nhóm riêng tư|chỉ thành viên.*(?:xem|nhìn thấy)|tham gia nhóm để xem/i.test(block.innerText || '')) {
        reason = 'Facebook yêu cầu tham gia nhóm để xem bài';
      }
    }
    if (reason && n.getClientRects().length && getComputedStyle(n).visibility === 'visible') return reason;
  }
  return '';
}"#;

fn js_article_react(key: &str, click: bool) -> String {
    format!(
        r#"() => {{
  const KEY = {key};
  const readReaction = {JS_POST_REACTION_STATE};
  const ARTICLE = '[role="article"]';
  const COMMENT = /^(Bình luận|Comment|Trả lời|Reply)/i;
  const isPostLink = (href) => {{
    const m = (href || '').match(/\/(?:posts|permalink)\/(\d+)|[?&](?:story_fbid|multi_permalinks)=(\d+)/);
    return !!m && (m[1] || m[2]) === KEY;
  }};
  const visible = el => el.getClientRects().length && getComputedStyle(el).visibility === 'visible';
  const dialogs = Array.from(document.querySelectorAll('[role="dialog"]')).filter(visible);
  const dialog = dialogs[dialogs.length - 1];
  const articles = Array.from((dialog || document).querySelectorAll(ARTICLE))
    .filter(a => !a.parentElement.closest(ARTICLE) && !COMMENT.test(a.getAttribute('aria-label') || '') && visible(a));
  const roots = articles.filter(a => Array.from(a.querySelectorAll('a[href]'))
    .some(l => l.closest(ARTICLE) === a && isPostLink(l.getAttribute('href'))));
  const mainEl = document.querySelector('[role="main"]');
  if (dialog && (roots.length || isPostLink(location.href))) {{
    roots.push(dialog);
  }} else if (!roots.length && isPostLink(location.href) && mainEl) {{
    roots.push(mainEl);
  }}
  for (const root of roots) {{
    const selector = '[role="button"]';
    const buttons = Array.from(root.querySelectorAll(selector)).filter(b => {{
      const ca = b.closest(ARTICLE);
      if (ca && COMMENT.test(ca.getAttribute('aria-label') || '')) return false;
      if (root !== dialog && root !== mainEl && ca !== root) return false;
      return b.getAttribute('aria-disabled') !== 'true' && visible(b);
    }});
    let target = null;
    for (const b of buttons) {{
      const reacted = readReaction(b);
      if (reacted === null) continue;
      if (reacted) return {click} ? 'already' : JSON.stringify({{ found: true, reacted }});
      if (!target || (target.getBoundingClientRect().width <= 24 && b.getBoundingClientRect().width > 24)) target = b;
    }}
    if (target) {{
      if (!{click}) return JSON.stringify({{ found: true, reacted: '' }});
      target.scrollIntoView({{ block: 'center' }});
      target.click();
      return 'clicked';
    }}
  }}
  return {click} ? 'notfound' : JSON.stringify({{ found: false }});
}}"#,
        key = serde_json::to_string(key).unwrap(),
    )
}

fn js_article_open_comment(key: &str) -> String {
    format!(
        r#"() => {{
  const arts = Array.from(document.querySelectorAll('[role="article"]'))
    .filter(a => !a.parentElement.closest('[role="article"]'));
  for (const a of arts) {{
    const hit = Array.from(a.querySelectorAll('a[href]')).some(l => {{
      const h = l.getAttribute('href') || '';
      return h.includes('/posts/{key}') || h.includes('story_fbid={key}');
    }});
    if (!hit) continue;
    const tb = Array.from(a.querySelectorAll('[role="textbox"][contenteditable="true"], div[contenteditable="true"][data-lexical-editor="true"]'))
      .find(t => t.closest('[role="article"]') === a);
    if (tb) {{ tb.focus(); tb.click(); return true; }}
    const btns = Array.from(a.querySelectorAll('[role="button"]'))
      .filter(b => b.closest('[role="article"]') === a);
    for (const b of btns) {{
      const lab = (b.getAttribute('aria-label') || b.innerText || '').trim();
      if (/^(Bình luận|Comment)$/i.test(lab)) {{ b.click(); return true; }}
    }}
    return false;
  }}
  return false;
}}"#,
        key = key
    )
}

fn js_article_composer_ready(key: &str) -> String {
    format!(
        r#"() => {{
  const arts = Array.from(document.querySelectorAll('[role="article"]'))
    .filter(a => !a.parentElement.closest('[role="article"]'));
  for (const a of arts) {{
    const hit = Array.from(a.querySelectorAll('a[href]')).some(l => {{
      const h = l.getAttribute('href') || '';
      return h.includes('/posts/{key}') || h.includes('story_fbid={key}');
    }});
    if (!hit) continue;
    const tb = Array.from(a.querySelectorAll('[role="textbox"][contenteditable="true"], div[contenteditable="true"][data-lexical-editor="true"]'))
      .find(t => t.closest('[role="article"]') === a && t.getBoundingClientRect().width > 0 && t.getBoundingClientRect().height > 0);
    if (tb) {{ tb.focus(); tb.click(); return true; }}
    return false;
  }}
  return false;
}}"#,
        key = key
    )
}

fn js_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', " ").replace('\r', " ")
}

// ----------------------------- Genlogin-grade Antidetect Fingerprint -----------------------------

struct ProfileFingerprint {
    width: u32,
    height: u32,
    hc: u32,
    dm: u32,
    webgl_vendor: &'static str,
    webgl_renderer: &'static str,
    canvas_noise: i32,
    ua: &'static str,
}

fn fnv1a_64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fingerprint_for_profile(profile_path: &str) -> ProfileFingerprint {
    let seed_name = Path::new(profile_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(profile_path);
    let h = fnv1a_64(seed_name);
    let screens: &[(u32, u32)] = &[
        (1920, 1080),
        (1536, 864),
        (1366, 768),
        (1600, 900),
        (1440, 900),
        (1500, 950),
    ];
    let cpus: &[u32] = &[4, 6, 8, 8, 12];
    let mems: &[u32] = &[4, 8, 8, 16];
    let gpus: &[(&str, &str)] = &[
        ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) UHD Graphics 630 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce GTX 1650 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon(TM) Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) Iris(R) Xe Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3050 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
    ];
    let (width, height) = screens[(h as usize) % screens.len()];
    let hc = cpus[((h >> 8) as usize) % cpus.len()];
    let dm = mems[((h >> 16) as usize) % mems.len()];
    let (webgl_vendor, webgl_renderer) = gpus[((h >> 24) as usize) % gpus.len()];
    let canvas_noise = (((h >> 32) % 3) as i32) + 1;
    ProfileFingerprint {
        width,
        height,
        hc,
        dm,
        webgl_vendor,
        webgl_renderer,
        canvas_noise,
        ua: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36",
    }
}

fn genlogin_guard_call(cmd: &str, payload: serde_json::Value) -> Option<serde_json::Value> {
    let script = std::env::var("GENLOGIN_GUARD_PY")
        .unwrap_or_else(|_| "/home/ethan/marketing-suite/genlogin_guard.py".to_string());
    if !Path::new(&script).exists() {
        return None;
    }
    let out = std::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .arg(payload.to_string())
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{'))?;
    serde_json::from_str::<serde_json::Value>(last).ok()
}

fn build_antidetect_js(fp: &ProfileFingerprint, tz: &str, settings: &serde_json::Value) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{}:{}:{}:{}", fp.webgl_renderer, fp.width, fp.hc, fp.dm).bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let rect_dx = (((h % 700) as i64 - 350) as f64) / 1_000_000.0;
    let rect_dx = if rect_dx == 0.0 { 0.00013 } else { rect_dx };
    let rect_dy = ((((h >> 12) % 700) as i64 - 350) as f64) / 1_000_000.0;
    let rect_dy = if rect_dy == 0.0 { -0.00017 } else { rect_dy };
    let audio_delta = ((((h >> 24) % 900) as i64 - 450) as f64) / 1_000_000_000.0;
    let audio_delta = if audio_delta == 0.0 { 0.00000011 } else { audio_delta };
    let font_scale = 1.0 + ((((h >> 36) % 500) as i64 - 250) as f64) / 1_000_000.0;

    let canvas_mode = settings.get("canvas_mode").and_then(|v| v.as_str()).unwrap_or("off");
    let rects = settings.get("client_rects_noise").and_then(|v| v.as_bool()).unwrap_or(true);
    let audio = settings.get("audio_noise").and_then(|v| v.as_bool()).unwrap_or(true);
    let fonts = settings.get("fonts_noise").and_then(|v| v.as_bool()).unwrap_or(true);
    let webrtc = settings.get("webrtc_mode").and_then(|v| v.as_str()).unwrap_or("altered");

    let payload = serde_json::json!({
        "w": fp.width,
        "h": fp.height,
        "hc": fp.hc,
        "dm": fp.dm,
        "vendor": fp.webgl_vendor,
        "renderer": fp.webgl_renderer,
        "noise": fp.canvas_noise,
        "tz": tz,
        "lang": "vi-VN",
        "canvas_mode": canvas_mode,
        "rects": rects,
        "rect_dx": rect_dx,
        "rect_dy": rect_dy,
        "audio": audio,
        "audio_delta": audio_delta,
        "fonts": fonts,
        "font_scale": font_scale,
        "webrtc": webrtc,
    });
    format!(
        r#"(() => {{
  const P = {payload};
  try {{ Object.defineProperty(navigator, 'webdriver', {{ get: () => undefined }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'platform', {{ get: () => 'Win32' }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'hardwareConcurrency', {{ get: () => P.hc }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'deviceMemory', {{ get: () => P.dm }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'language', {{ get: () => P.lang }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'languages', {{ get: () => [P.lang, 'vi', 'en-US', 'en'] }}); }} catch {{}}
  try {{
    const uad = {{
      brands: [
        {{ brand: 'Google Chrome', version: '158' }},
        {{ brand: 'Chromium', version: '158' }},
        {{ brand: 'Not_A Brand', version: '24' }}
      ],
      mobile: false,
      platform: 'Windows',
      getHighEntropyValues: async (hints) => ({{
        architecture: 'x86', bitness: '64', mobile: false, model: '',
        platform: 'Windows', platformVersion: '10.0.0', uaFullVersion: '158.0.0.0',
        fullVersionList: [
          {{ brand: 'Google Chrome', version: '158.0.0.0' }},
          {{ brand: 'Chromium', version: '158.0.0.0' }},
          {{ brand: 'Not_A Brand', version: '24.0.0.0' }}
        ]
      }}),
      toJSON: () => ({{ brands: [{{ brand: 'Google Chrome', version: '158' }}], mobile: false, platform: 'Windows' }})
    }};
    Object.defineProperty(navigator, 'userAgentData', {{ get: () => uad }});
  }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'width', {{ get: () => P.w }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'height', {{ get: () => P.h }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'availWidth', {{ get: () => P.w }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'availHeight', {{ get: () => P.h - 40 }}); }} catch {{}}
  try {{
    const ro = Intl.DateTimeFormat.prototype.resolvedOptions;
    Intl.DateTimeFormat.prototype.resolvedOptions = function() {{
      const o = ro.call(this); o.timeZone = P.tz; return o;
    }};
  }} catch {{}}
  const patchWebGL = (proto) => {{
    if (!proto) return;
    const orig = proto.getParameter;
    proto.getParameter = function(p) {{
      if (p === 37445) return P.vendor;
      if (p === 37446) return P.renderer;
      return orig.call(this, p);
    }};
  }};
  try {{ patchWebGL(WebGLRenderingContext.prototype); patchWebGL(WebGL2RenderingContext.prototype); }} catch {{}}
  if (P.canvas_mode === 'noise') {{
    try {{
      const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
      CanvasRenderingContext2D.prototype.getImageData = function(x, y, w, h) {{
        const img = origGetImageData.call(this, x, y, w, h);
        if (img && img.data && img.data.length >= 4) {{
          img.data[0] = (img.data[0] ^ P.noise) & 255;
        }}
        return img;
      }};
    }} catch {{}}
  }}
  if (P.rects) {{
    try {{
      const shiftRect = (r) => {{
        if (!r || (r.width === 0 && r.height === 0)) return r;
        if (typeof DOMRect === 'function') {{
          return new DOMRect(r.x + P.rect_dx, r.y + P.rect_dy, r.width + P.rect_dx, r.height + P.rect_dy);
        }}
        return r;
      }};
      const origEBCR = Element.prototype.getBoundingClientRect;
      Element.prototype.getBoundingClientRect = function() {{ return shiftRect(origEBCR.call(this)); }};
      const origRBCR = Range.prototype.getBoundingClientRect;
      Range.prototype.getBoundingClientRect = function() {{ return shiftRect(origRBCR.call(this)); }};
    }} catch {{}}
  }}
  if (P.audio) {{
    try {{
      const patchedBufs = new WeakSet();
      const origCD = AudioBuffer.prototype.getChannelData;
      AudioBuffer.prototype.getChannelData = function(ch) {{
        const arr = origCD.call(this, ch);
        if (arr && arr.length > 0 && !patchedBufs.has(arr)) {{
          patchedBufs.add(arr);
          const step = Math.max(1, Math.floor(arr.length / 64));
          for (let i = 0; i < arr.length; i += step) {{ arr[i] = arr[i] + P.audio_delta * (((i % 5) - 2) || 1); }}
        }}
        return arr;
      }};
    }} catch {{}}
  }}
  if (P.fonts) {{
    try {{
      const origMT = CanvasRenderingContext2D.prototype.measureText;
      CanvasRenderingContext2D.prototype.measureText = function(txt) {{
        const m = origMT.call(this, txt);
        try {{
          const w = m.width;
          if (typeof w === 'number' && w > 0) {{
            Object.defineProperty(m, 'width', {{ value: w * P.font_scale, configurable: true }});
          }}
        }} catch {{}}
        return m;
      }};
    }} catch {{}}
  }}
  if (P.webrtc === 'altered' || P.webrtc === 'disabled') {{
    try {{
      const isPrivateIce = (s) => /(?:^|\s)(?:10\.|127\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|fe80:|::1|[a-f0-9-]{{8,}}\.local)/i.test(String(s || ''));
      const OrigRTC = window.RTCPeerConnection || window.webkitRTCPeerConnection;
      if (OrigRTC) {{
        const WrappedRTC = function(cfg, constraints) {{
          const nextCfg = Object.assign({{}}, cfg || {{}});
          if (P.webrtc === 'disabled') nextCfg.iceServers = [];
          const pc = new OrigRTC(nextCfg, constraints);
          const origAdd = pc.addEventListener.bind(pc);
          pc.addEventListener = function(type, fn, opts) {{
            if (type === 'icecandidate' && typeof fn === 'function') {{
              return origAdd(type, function(ev) {{
                if (ev && ev.candidate && isPrivateIce(ev.candidate.candidate)) return;
                return fn.call(this, ev);
              }}, opts);
            }}
            return origAdd(type, fn, opts);
          }};
          return pc;
        }};
        WrappedRTC.prototype = OrigRTC.prototype;
        window.RTCPeerConnection = WrappedRTC;
        if (window.webkitRTCPeerConnection) window.webkitRTCPeerConnection = WrappedRTC;
      }}
    }} catch {{}}
  }}
}})();"#
    )
}

// ----------------------------- khóa phiên chung theo thư mục profile chuẩn hóa (Mục 1) -----------------------------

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

fn find_live_chrome_for_canonical_dir(profile_dir: &str) -> Option<u32> {
    let norm = canonical_profile_dir_str(profile_dir);
    let lock_path = Path::new(&norm).join("SingletonLock");
    if let Ok(target) = std::fs::read_link(&lock_path) {
        let s = target.to_string_lossy();
        if let Some(pid_str) = s.rsplit('-').next() {
            if let Ok(pid) = pid_str.parse::<u32>() {
                if let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) {
                    if String::from_utf8_lossy(&raw).to_ascii_lowercase().contains("chrom") {
                        return Some(pid);
                    }
                }
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for ent in entries.flatten() {
            let name = ent.file_name();
            let ns = name.to_string_lossy();
            if !ns.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Ok(raw) = std::fs::read(ent.path().join("cmdline")) {
                if chrome_process_uses_profile(&raw, &norm) {
                    if let Ok(pid) = ns.parse::<u32>() {
                        return Some(pid);
                    }
                }
            }
        }
    }
    None
}

fn profile_sessions_path_for_work(work: Option<&Path>) -> PathBuf {
    if let Some(w) = work {
        return data_dir_for_work(w).join("profile-sessions.json");
    }
    if let Ok(env_dir) = std::env::var("PANEL_DATA") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir.trim()).join("profile-sessions.json");
        }
    }
    PathBuf::from("/home/ethan/marketing-suite/data/profile-sessions.json")
}

fn with_profile_sessions_locked<T, F>(sessions_path: &Path, f: F) -> Result<T, String>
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
        .map_err(|e| format!("Không mở được khóa phiên {lock_path:?}: {e}"))?;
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
    let mut r = Rng(now_s() ^ ((std::process::id() as u64) << 17) ^ 0x517c_c1b7_2722_0a95);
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
    fn acquire_with<FPid, FChr>(
        sessions_path: &Path,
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
            let mut stale_reclaimed = false;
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
                stale_reclaimed = true;
            }
            if stale_reclaimed {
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
        if !self.released && find_live_chrome_for_canonical_dir(&self.canonical_dir).is_none() {
            self.release();
        }
    }
}

fn profile_session_release_explicit(sessions_path: &Path, profile_or_dir: &str, job_id: &str, token: &str) -> bool {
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

#[cfg(test)]
mod profile_session_lock_tests {
    use super::*;

    #[test]
    fn canonical_alias_and_single_lock_enforcement() {
        assert_eq!(canonical_profile_dir_str("main"), canonical_profile_dir_str("acc01"));
        assert_eq!(canonical_profile_dir_str("nion"), canonical_profile_dir_str("acc02"));
        assert_eq!(
            canonical_profile_dir_str("/home/ethan/fb-crawler/data/fb-profile-acc3/"),
            canonical_profile_dir_str("acc02")
        );

        let dir = std::env::temp_dir().join(format!("we-psl-{}", now_s()));
        let _ = std::fs::create_dir_all(&dir);
        let sp = dir.join("profile-sessions.json");

        let mut g1 = ProfileSessionGuard::acquire_with(
            &sp, "acc02", "job-1", "comment", 1111, false,
            |p| p == 1111, |_| None,
        ).expect("first lock should succeed");

        // Second job using alias `nion` MUST be rejected
        let err = ProfileSessionGuard::acquire_with(
            &sp, "nion", "job-2", "manual_browser", 2222, true,
            |p| p == 1111, |_| None,
        ).err().expect("second lock on alias must fail");
        assert!(err.contains("job-1"), "error should mention holder job-1: {err}");

        // Late/wrong release callback MUST NOT clear job-1's lock
        assert!(!profile_session_release_explicit(&sp, "acc02", "job-old", "badtok"));
        assert!(!profile_session_release_explicit(&sp, "acc02", "job-1", "wrongtok"));

        // Crash with Chrome still alive MUST NOT reclaim
        let err_chr = ProfileSessionGuard::acquire_with(
            &sp, "acc02", "job-3", "comment", 3333, false,
            |_| false, |_| Some(9999),
        ).err().expect("must not reclaim while chrome is alive");
        assert!(err_chr.contains("job-1"));

        // Once BOTH owner and Chrome are dead -> safe reclaim succeeds!
        let mut g3 = ProfileSessionGuard::acquire_with(
            &sp, "acc02", "job-3", "comment", 3333, false,
            |_| false, |_| None,
        ).expect("should reclaim after both owner and chrome exit");

        // Old g1.release() MUST NOT clear g3's lock!
        assert!(!g1.release());
        assert!(g3.release());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ----------------------------- khởi động trình duyệt -----------------------------

struct Session {
    browser: Browser,
    handler_task: tokio::task::JoinHandle<()>,
    page: chromiumoxide::Page,
    session_lock: ProfileSessionGuard,
}

fn chrome_process_uses_profile(cmdline: &[u8], profile: &str) -> bool {
    let mut args = cmdline.split(|b| *b == 0).filter_map(|arg| std::str::from_utf8(arg).ok());
    let Some(executable) = args.next().and_then(|s| Path::new(s).file_name()) else {
        return false;
    };
    if !executable.to_string_lossy().to_ascii_lowercase().contains("chrom") {
        return false;
    }
    let mut next_is_profile = false;
    for arg in args {
        let path = if next_is_profile { Some(arg) } else { arg.strip_prefix("--user-data-dir=") };
        if path.is_some_and(|p| p.trim_end_matches('/') == profile.trim_end_matches('/')) {
            return true;
        }
        next_is_profile = arg == "--user-data-dir";
    }
    false
}

#[cfg(test)]
mod chrome_profile_tests {
    use super::chrome_process_uses_profile;

    #[test]
    fn detects_only_the_chrome_process_using_the_exact_profile() {
        let profile = "/tmp/nion";
        assert!(chrome_process_uses_profile(b"/usr/bin/chrome\0--user-data-dir=/tmp/nion/\0", profile));
        assert!(chrome_process_uses_profile(b"/usr/bin/chromium\0--user-data-dir\0/tmp/nion\0", profile));
        assert!(!chrome_process_uses_profile(b"/usr/bin/chrome\0--user-data-dir=/tmp/nion-backup\0", profile));
        assert!(!chrome_process_uses_profile(b"/usr/bin/python3\0--user-data-dir=/tmp/nion\0", profile));
    }
}

async fn launch(profile: &str, proxy: &str) -> Result<Session, String> {
    launch_with_lock(profile, proxy, None, "", "warm_engage").await
}

async fn launch_with_lock(
    profile: &str,
    proxy: &str,
    work: Option<&Path>,
    job_id: &str,
    role: &str,
) -> Result<Session, String> {
    let sessions_path = profile_sessions_path_for_work(work);
    let jid = if job_id.trim().is_empty() {
        format!("{role}-{}-{}", std::process::id(), now_s())
    } else {
        job_id.to_string()
    };
    let mut session_lock = ProfileSessionGuard::acquire_with(
        &sessions_path,
        profile,
        &jid,
        role,
        std::process::id(),
        false,
        is_pid_alive_os,
        find_live_chrome_for_canonical_dir,
    )?;

    let browser_settings = genlogin_guard_call("settings_get", serde_json::json!({}))
        .and_then(|v| v.get("settings").cloned())
        .unwrap_or_else(|| serde_json::json!({}));

    let mut tz = "Asia/Ho_Chi_Minh".to_string();
    let mut geo_lat: Option<f64> = None;
    let mut geo_lon: Option<f64> = None;
    if !proxy.is_empty() {
        if let Some(pf) = genlogin_guard_call("preflight", serde_json::json!({ "proxy": proxy })) {
            if pf.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                session_lock.release();
                let err = pf.get("error").and_then(|v| v.as_str()).unwrap_or("Proxy không phản hồi");
                return Err(format!("Proxy chết ({err}) — chặn mở Chrome chống lộ IP gốc VPS"));
            }
            if browser_settings.get("auto_timezone_from_ip").and_then(|v| v.as_bool()).unwrap_or(true) {
                if let Some(t) = pf.get("timezone").and_then(|v| v.as_str()).filter(|s| s.contains('/')) {
                    tz = t.to_string();
                }
            }
            if browser_settings.get("auto_geolocation_from_ip").and_then(|v| v.as_bool()).unwrap_or(true) {
                geo_lat = pf.get("latitude").and_then(|v| v.as_f64());
                geo_lon = pf.get("longitude").and_then(|v| v.as_f64());
            }
        }
    }
    if browser_settings.get("auto_seed_bookmarks").and_then(|v| v.as_bool()).unwrap_or(true) {
        let _ = genlogin_guard_call("bookmarks_seed", serde_json::json!({ "profile_dir": profile }));
    }

    let fp = fingerprint_for_profile(profile);
    println!(
        "[antidetect] {}x{} · {} CPU · {}GB RAM · {} · tz={} · canvas={} · rects/audio/fonts=noise",
        fp.width,
        fp.height,
        fp.hc,
        fp.dm,
        fp.webgl_vendor,
        tz,
        browser_settings.get("canvas_mode").and_then(|v| v.as_str()).unwrap_or("off")
    );
    // Chỉ dọn khóa cũ sau khi xác nhận profile không còn được Chrome dùng.
    let processes = std::fs::read_dir("/proc")
        .map_err(|_| {
            session_lock.release();
            "Không kiểm tra được phiên Chrome của profile".to_string()
        })?;
    if processes.flatten().any(|entry| {
        std::fs::read(entry.path().join("cmdline"))
            .is_ok_and(|cmdline| chrome_process_uses_profile(&cmdline, profile))
    }) {
        session_lock.release();
        return Err("Profile đang có Chrome hoạt động".into());
    }
    for lf in ["SingletonLock", "SingletonSocket", "SingletonCookie"] {
        let p = Path::new(profile).join(lf);
        if p.symlink_metadata().is_ok() {
            let _ = std::fs::remove_file(&p);
        }
    }
    let mut cfg = BrowserConfig::builder()
        .with_head()
        .user_data_dir(profile)
        .arg("--no-sandbox")
        .arg("--use-gl=angle")
        .arg("--use-angle=gl")
        .arg("--enable-webgl")
        .arg("--ignore-gpu-blocklist")
        .arg("--disable-dev-shm-usage")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--disable-features=AutomationControlled,WebRtcHideLocalIpsWithMdns")
        .arg("--force-webrtc-ip-handling-policy=disable_non_proxied_udp")
        .arg("--enforce-webrtc-ip-permission-check")
        .arg("--lang=vi-VN")
        .arg(format!("--user-agent={}", fp.ua))
        .arg(format!("--window-size={},{}", fp.width, fp.height));
    if !proxy.is_empty() {
        match start_proxy_relay(proxy).await {
            Some(local) => {
                println!("[proxy] Proxy có xác thực — đã bật relay nội bộ {local}");
                cfg = cfg.arg(format!("--proxy-server={local}"));
            }
            None => {
                cfg = cfg.arg(format!("--proxy-server={proxy}"));
            }
        }
    }
    let config = match cfg.build() {
        Ok(c) => c,
        Err(_) => {
            session_lock.release();
            return Err("Cấu hình Chrome không hợp lệ".to_string());
        }
    };
    let (mut browser, mut handler) = match tokio::time::timeout(
        Duration::from_secs(45),
        Browser::launch(config),
    )
    .await
    {
        Ok(Ok(pair)) => pair,
        Ok(Err(_)) => {
            if find_live_chrome_for_canonical_dir(&session_lock.canonical_dir).is_none() {
                session_lock.release();
            }
            return Err("Không mở được trình duyệt Chrome".to_string());
        }
        Err(_) => {
            if find_live_chrome_for_canonical_dir(&session_lock.canonical_dir).is_none() {
                session_lock.release();
            }
            return Err("Quá 45 giây khi mở Chrome".to_string());
        }
    };
    if let Some(bpid) = find_live_chrome_for_canonical_dir(&session_lock.canonical_dir) {
        session_lock.update_browser_pid(bpid);
    }
    let h = tokio::spawn(async move { while let Some(_) = handler.next().await {} });
    // Mở about:blank -> tiêm Antidetect Fingerprint + Emulation TRƯỚC khi chạm facebook.com!
    let page = match tokio::time::timeout(Duration::from_secs(15), browser.new_page("about:blank")).await {
        Ok(Ok(page)) => page,
        _ => {
            let _ = tokio::time::timeout(Duration::from_secs(5), browser.close()).await;
            h.abort();
            for _ in 0..10 {
                if find_live_chrome_for_canonical_dir(&session_lock.canonical_dir).is_none() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            if find_live_chrome_for_canonical_dir(&session_lock.canonical_dir).is_none() {
                session_lock.release();
            }
            return Err("Không tạo được tab Chrome".into());
        }
    };
    let ua_val = serde_json::json!({
        "userAgent": fp.ua,
        "acceptLanguage": "vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7",
        "platform": "Win32",
        "userAgentMetadata": {
            "brands": [
                {"brand": "Chromium", "version": "158"},
                {"brand": "Google Chrome", "version": "158"},
                {"brand": "Not_A Brand", "version": "24"}
            ],
            "fullVersionList": [
                {"brand": "Chromium", "version": "158.0.0.0"},
                {"brand": "Google Chrome", "version": "158.0.0.0"},
                {"brand": "Not_A Brand", "version": "24.0.0.0"}
            ],
            "fullVersion": "158.0.0.0",
            "platform": "Windows",
            "platformVersion": "10.0.0",
            "architecture": "x86",
            "model": "",
            "mobile": false,
            "bitness": "64",
            "wow64": false
        }
    });
    if let Ok(ua_params) = serde_json::from_value::<SetUserAgentOverrideParams>(ua_val) {
        let _ = page.execute(ua_params).await;
    } else {
        let mut ua_params = SetUserAgentOverrideParams::new(fp.ua.to_string());
        ua_params.accept_language = Some("vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7".into());
        ua_params.platform = Some("Win32".into());
        let _ = page.execute(ua_params).await;
    }
    let _ = page.execute(SetTimezoneOverrideParams::new(tz.clone())).await;
    let _ = page.execute(SetLocaleOverrideParams::builder().locale("vi-VN").build()).await;
    if let (Some(lat), Some(lon)) = (geo_lat, geo_lon) {
        if let Ok(geo_params) = serde_json::from_value::<SetGeolocationOverrideParams>(serde_json::json!({
            "latitude": lat,
            "longitude": lon,
            "accuracy": 45.0
        })) {
            let _ = page.execute(geo_params).await;
        }
    }
    let _ = page
        .execute(AddScriptToEvaluateOnNewDocumentParams::new(build_antidetect_js(&fp, &tz, &browser_settings)))
        .await;
    let _ = tokio::time::timeout(Duration::from_secs(45), page.goto("https://www.facebook.com/")).await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    // Khởi động giống người thật chuẩn Genlogin: lướt nhẹ Newsfeed 2 nhịp trước khi vào nhóm
    let mut r = Rng(now_s() ^ 0x9e3779b97f4a7c15);
    for _ in 0..2 {
        let dy = r.range(280, 620) as i64;
        let _ = page.evaluate(format!("() => window.scrollBy({{top: {dy}, behavior: 'smooth'}})")).await;
        tokio::time::sleep(Duration::from_secs(r.range(3, 6))).await;
    }
    Ok(Session { browser, handler_task: h, page, session_lock })
}

impl Session {
    async fn close(mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(5), self.browser.close()).await;
        let _ = tokio::time::timeout(Duration::from_secs(3), self.browser.wait()).await;
        self.handler_task.abort();
        for _ in 0..10 {
            if find_live_chrome_for_canonical_dir(&self.session_lock.canonical_dir).is_none() {
                break;
            }
            let _ = tokio::time::timeout(Duration::from_millis(200), self.browser.wait()).await;
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let _ = self.browser.kill().await;
        let _ = tokio::time::timeout(Duration::from_secs(2), self.browser.wait()).await;
        let auto_clear = genlogin_guard_call("settings_get", serde_json::json!({}))
            .and_then(|v| v.get("settings")?.get("auto_clear_cache_on_close")?.as_bool())
            .unwrap_or(true);
        if auto_clear {
            let _ = genlogin_guard_call(
                "cache_clear",
                serde_json::json!({ "profile_dir": self.session_lock.canonical_dir }),
            );
        }
        self.session_lock.release();
    }
    /// Ok(()) = an toàn; Err("login") = hết phiên; Err("checkpoint") = bị chặn.
    async fn safety(&self) -> Result<(), &'static str> {
        let raw = eval_string(&self.page, JS_SAFETY).await;
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
        if v["loginForm"].as_bool().unwrap_or(false) {
            return Err("login");
        }
        if v["checkpoint"].as_bool().unwrap_or(false) {
            return Err("checkpoint");
        }
        Ok(())
    }
    async fn goto_group(&self, group_ref: &str) {
        let url = group_url(group_ref);
        let _ = tokio::time::timeout(Duration::from_secs(60), self.page.goto(url.as_str())).await;
        tokio::time::sleep(Duration::from_secs(7)).await;
    }
}

#[derive(Serialize, Deserialize)]
struct RawPost {
    key: String,
    url: String,
    author: String,
    snippet: String,
    sponsored: bool,
    liked: bool,
}

async fn collect_posts(page: &chromiumoxide::Page) -> Vec<RawPost> {
    if eval_bool(page, JS_EXPAND_SEE_MORE).await {
        tokio::time::sleep(Duration::from_millis(550)).await;
    }
    let js = JS_COLLECT_POSTS.replace("__POST_REACTION_STATE__", JS_POST_REACTION_STATE);
    let raw = eval_string(page, &js).await;
    serde_json::from_str(&raw).unwrap_or_default()
}

fn is_heybay_smart_draft(brand: &str, action: &str, comment: &str) -> bool {
    brand == "HeyBay" && matches!(action, "comment" | "like_comment") && !comment.trim().is_empty()
}

fn smart_commenter_plan(
    group_ref: &str,
    candidates: &[RawPost],
    max_pick: usize,
    comment_ratio: u64,
) -> Option<Vec<PlanItem>> {
    let script = std::env::var("SMART_COMMENTER_PY")
        .unwrap_or_else(|_| "/home/ethan/marketing-suite/smart_commenter.py".to_string());
    if !Path::new(&script).exists() {
        return None;
    }
    let payload = serde_json::json!({
        "group_ref": group_ref,
        "posts": candidates,
        "max_pick": max_pick,
        "comment_ratio": comment_ratio,
    });
    let out = std::process::Command::new("python3")
        .arg(&script)
        .arg("plan_batch")
        .arg(payload.to_string())
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{'))?;
    let v: serde_json::Value = serde_json::from_str(last).ok()?;
    if !v["ok"].as_bool().unwrap_or(false) {
        return None;
    }
    let arr = v["picked"].as_array()?;
    let mut res = Vec::new();
    for it in arr {
        let action = it["action"].as_str().unwrap_or("like");
        let comment = it["comment"].as_str().unwrap_or("");
        res.push(PlanItem {
            group_ref: group_ref.to_string(),
            post_key: it["key"].as_str().unwrap_or("").to_string(),
            post_url: it["url"].as_str().unwrap_or("").to_string(),
            author: it["author"].as_str().unwrap_or("").to_string(),
            snippet: it["snippet"].as_str().unwrap_or("").chars().take(220).collect(),
            action: action.to_string(),
            comment: comment.to_string(),
            draft_from_smart_commenter: is_heybay_smart_draft(it["brand"].as_str().unwrap_or(""), action, comment),
            is_b2b: it["is_b2b"].as_bool().unwrap_or(false),
            need_summary: it["need_summary"].as_str().unwrap_or("").to_string(),
            guide_id: it["guide_id"].as_str().unwrap_or("").to_string(),
            brand: it["brand"].as_str().unwrap_or("HeyBay").to_string(),
            allow_phone_fallback: it["allow_phone_fallback"].as_bool().unwrap_or(false),
            fallback_image_path: it["fallback_image_path"].as_str().unwrap_or("").to_string(),
        });
    }
    Some(res)
}

fn mark_group_nolink(group_ref: &str) {
    let script = std::env::var("SMART_COMMENTER_PY")
        .unwrap_or_else(|_| "/home/ethan/marketing-suite/smart_commenter.py".to_string());
    if Path::new(&script).exists() {
        let _ = std::process::Command::new("python3")
            .arg(&script)
            .arg("mark_nolink")
            .arg(serde_json::json!({"group_ref": group_ref}).to_string())
            .output();
    }
}

fn mark_group_rejected(group_ref: &str, reason: &str) {
    let script = std::env::var("SMART_COMMENTER_PY")
        .unwrap_or_else(|_| "/home/ethan/marketing-suite/smart_commenter.py".to_string());
    if Path::new(&script).exists() {
        let _ = std::process::Command::new("python3")
            .arg(&script)
            .arg("mark_rejected_group")
            .arg(serde_json::json!({"group_ref": group_ref, "reason": reason}).to_string())
            .output();
    }
}

const JS_EXTRACT_GROUP_RULES_WARM: &str = r#"() => {
  const main = document.querySelector('[role="main"]') || document.body;
  const h1 = main.querySelector('h1');
  const group_name = h1 ? (h1.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 120) : '';
  const bodyTxt = (main ? main.innerText : '') || '';
  const lines = bodyTxt.split(/\r?\n/).map(s => s.replace(/\s+/g, ' ').trim()).filter(Boolean);
  const rules = [];
  let inRules = false;
  for (let i = 0; i < lines.length; i++) {
    const ln = lines[i];
    if (/^(Group rules from the admins|Nội quy nhóm từ quản trị viên|Nội quy nhóm của quản trị viên|Quy tắc nhóm từ quản trị viên|Quy tắc nhóm của quản trị viên|Quy tắc của quản trị viên|Quy tắc nhóm|Nội quy nhóm|Group rules)$/i.test(ln)) {
      inRules = true;
      continue;
    }
    if (inRules) {
      if (/^(Xem thêm|See more|Thành viên|Members|Hoạt động|Activity|Lịch sử|History|Quản trị viên|Admins|Giới thiệu|About)$/i.test(ln) && rules.length > 0) break;
      const numOnly = ln.match(/^(\d{1,2})\.?$/);
      if (numOnly) {
        const title = lines[i + 1] || '';
        const next2 = lines[i + 2] || '';
        const desc = (next2 && !/^\d{1,2}\.?$/.test(next2) && !/^(Rule options|Tùy chọn quy tắc|Xem thêm|See more)$/i.test(next2)) ? next2 : '';
        if (title && title.length >= 3) {
          rules.push((desc ? `${numOnly[1]}. ${title}: ${desc}` : `${numOnly[1]}. ${title}`).slice(0, 240));
          i += desc ? 2 : 1;
          if (rules.length >= 12) break;
          continue;
        }
      }
      const m = ln.match(/^(\d{1,2})\.?\s+(.{4,220})$/);
      if (m) {
        rules.push(`${m[1]}. ${m[2]}`.slice(0, 240));
        if (rules.length >= 12) break;
      }
    }
  }
  if (rules.length === 0) {
    const optBtns = Array.from(main.querySelectorAll('[aria-label="Rule options"], [aria-label="Tùy chọn quy tắc"]'));
    for (const btn of optBtns.slice(0, 12)) {
      const box = btn.closest('div')?.parentElement;
      if (box) {
        const txt = (box.innerText || '').replace(/\s+/g, ' ').trim();
        if (txt.length >= 5 && txt.length <= 260) rules.push(txt);
      }
    }
  }
  const dedup = Array.from(new Set(rules)).slice(0, 12);
  const privacy = /Nhóm riêng tư|Private group/i.test(bodyTxt.slice(0, 1200))
    ? 'Riêng tư'
    : (/Nhóm công khai|Public group/i.test(bodyTxt.slice(0, 1200)) ? 'Công khai' : '');
  return JSON.stringify({ group_name, privacy, rules_count: dedup.length, rules: dedup });
}"#;

async fn ensure_group_rules_checked(sess: &Session, group_ref: &str) -> Result<String, &'static str> {
    let script = std::env::var("SMART_COMMENTER_PY")
        .unwrap_or_else(|_| "/home/ethan/marketing-suite/smart_commenter.py".to_string());
    if !Path::new(&script).exists() {
        return Ok(String::new());
    }
    let slug = norm_group_slug_str(group_ref);
    if slug.is_empty() {
        return Ok(String::new());
    }
    let cur_pol: Option<serde_json::Value> = std::process::Command::new("python3")
        .arg(&script)
        .arg("group_policy")
        .arg(serde_json::json!({"group_ref": &slug}).to_string())
        .output()
        .ok()
        .and_then(|o| {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{'))?;
            serde_json::from_str::<serde_json::Value>(last).ok()
        });
    let pol_obj = cur_pol.as_ref().and_then(|v| v.get("policy"));
    let needs_read = pol_obj
        .and_then(|p| p.get("needs_read"))
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if !needs_read {
        let mode = pol_obj
            .and_then(|p| p.get("comment_mode"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        return Ok(mode);
    }

    let raw1 = eval_string(&sess.page, JS_EXTRACT_GROUP_RULES_WARM).await;
    let mut parsed: serde_json::Value = serde_json::from_str(&raw1).unwrap_or_else(|_| serde_json::json!({}));
    let mut visited_about = false;
    if parsed["rules_count"].as_u64().unwrap_or(0) == 0 {
        let about_url = format!("https://www.facebook.com/groups/{slug}/about");
        let _ = tokio::time::timeout(Duration::from_secs(45), sess.page.goto(about_url.as_str())).await;
        tokio::time::sleep(Duration::from_secs(4)).await;
        visited_about = true;
        sess.safety().await?;
        let raw2 = eval_string(&sess.page, JS_EXTRACT_GROUP_RULES_WARM).await;
        let mut p2: serde_json::Value = serde_json::from_str(&raw2).unwrap_or_else(|_| serde_json::json!({}));
        for _ in 0..2 {
            let _ = eval_bool(&sess.page, "() => { window.scrollTo(0, document.body.scrollHeight); return true; }").await;
            tokio::time::sleep(Duration::from_millis(1600)).await;
        }
        let raw3 = eval_string(&sess.page, JS_EXTRACT_GROUP_RULES_WARM).await;
        let p3: serde_json::Value = serde_json::from_str(&raw3).unwrap_or_else(|_| serde_json::json!({}));
        if p3["rules_count"].as_u64().unwrap_or(0) >= p2["rules_count"].as_u64().unwrap_or(0) {
            if p3["group_name"].as_str().unwrap_or("").is_empty() {
                let mut p3m = p3;
                p3m["group_name"] = p2["group_name"].clone();
                p2 = p3m;
            } else {
                p2 = p3;
            }
        }
        if p2["rules_count"].as_u64().unwrap_or(0) > 0 || parsed["group_name"].as_str().unwrap_or("").is_empty() {
            if p2["group_name"].as_str().unwrap_or("").is_empty() {
                p2["group_name"] = parsed["group_name"].clone();
            }
            parsed = p2;
        }
    }

    let payload = serde_json::json!({
        "group_ref": slug,
        "group_name": parsed["group_name"].as_str().unwrap_or(""),
        "privacy": parsed["privacy"].as_str().unwrap_or(""),
        "rules": parsed["rules"].as_array().cloned().unwrap_or_default(),
    });
    let rec_mode = std::process::Command::new("python3")
        .arg(&script)
        .arg("record_rules")
        .arg(payload.to_string())
        .output()
        .ok()
        .and_then(|o| {
            let txt = String::from_utf8_lossy(&o.stdout);
            let last = txt.lines().rev().find(|l| l.trim_start().starts_with('{'))?;
            let v = serde_json::from_str::<serde_json::Value>(last).ok()?;
            let mode = v["policy"]["comment_mode"].as_str().unwrap_or("").to_string();
            let summary = v["policy"]["summary"].as_str().unwrap_or("");
            let cnt = v["policy"]["rules_count"].as_u64().unwrap_or(0);
            println!("[rules] Đã đọc nội quy nhóm {slug} ({cnt} mục · mode={mode}): {summary}");
            Some(mode)
        })
        .unwrap_or_default();

    if visited_about {
        sess.goto_group(group_ref).await;
        sess.safety().await?;
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
    Ok(rec_mode)
}

async fn scroll_feed(page: &chromiumoxide::Page) {
    let _ = eval_bool(
        page,
        "() => { window.scrollBy(0, Math.floor(window.innerHeight * 1.6)); return true; }",
    )
    .await;
    tokio::time::sleep(Duration::from_secs(3)).await;
}

fn load_seen(work: &Path) -> Seen {
    let p = work.join("seen.json");
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_seen(work: &Path, seen: &Seen) {
    if let Ok(s) = serde_json::to_string_pretty(seen) {
        let _ = std::fs::write(work.join("seen.json"), s);
    }
}

// ----------------------------- PHA PLAN -----------------------------

#[allow(clippy::too_many_arguments)]
async fn do_plan(
    profile: &str,
    proxy: &str,
    groups: &[String],
    comments: &[String],
    work: &Path,
    per_group: usize,
    max_actions: usize,
    comment_ratio: u64,
    self_name: &str,
) -> Result<(), String> {
    let seen = load_seen(work);
    let mut rng = Rng(now_s() ^ 0x9e37_79b9_7f4a_7c15_u64);
    let plan_job_id = format!("warm-plan-{}-{}", infer_profile_id_from_dir(profile), now_s());
    let sess = launch_with_lock(profile, proxy, Some(work), &plan_job_id, "warm_plan").await?;
    let mut items: Vec<PlanItem> = Vec::new();
    let mut used_comments: HashMap<String, u32> = seen.comment_counts.clone();
    let already_reacted = seen.reacted_posts.get(profile);
    let eligible = |p: &RawPost| {
        !p.sponsored
            && !p.liked
            && p.snippet.chars().count() >= 20
            && !seen.posts.contains(&p.key)
            && (comment_ratio != 0 || !already_reacted.is_some_and(|posts| posts.contains(&p.key)))
            && (self_name.is_empty() || p.author.trim() != self_name)
    };

    'groups: for g in groups {
        if items.len() >= max_actions {
            break;
        }
        sess.goto_group(g).await;
        if let Err(e) = sess.safety().await {
            sess.close().await;
            return Err(match e {
                "login" => "Phiên đăng nhập đã hết — cần đăng nhập lại acc này".into(),
                _ => "Phát hiện checkpoint/giới hạn ngay khi lập kế hoạch — DỪNG".into(),
            });
        }
        // chờ feed hydrate (article khung rỗng xuất hiện trước, nội dung nạp sau)
        tokio::time::sleep(Duration::from_secs(6)).await;
        match ensure_group_rules_checked(&sess, g).await {
            Ok(mode) if mode == "blocked_commercial" && comment_ratio > 0 => {
                println!("[rules] Bỏ qua nhóm {g} vì nội quy cấm đại lý/dịch vụ ({mode})");
                continue 'groups;
            }
            Ok(_) => {}
            Err(e) => {
                sess.close().await;
                return Err(match e {
                    "login" => "Phiên đăng nhập đã hết — cần đăng nhập lại acc này".into(),
                    _ => "Phát hiện checkpoint/giới hạn khi đọc nội quy nhóm — DỪNG".into(),
                });
            }
        }
        let mut got: Vec<RawPost> = Vec::new();
        let mut got_by_key: HashMap<String, usize> = HashMap::new();
        let mut idle = 0;
        let min_raw_pool = (per_group * 5).max(8).min(14);
        for _ in 0..24 {
            for p in collect_posts(&sess.page).await {
                if let Some(&idx) = got_by_key.get(&p.key) {
                    got[idx].liked |= p.liked;
                } else {
                    got_by_key.insert(p.key.clone(), got.len());
                    got.push(p);
                }
            }
            let fresh = got.iter().filter(|p| eligible(p)).count();
            if fresh >= min_raw_pool {
                break;
            }
            let before = got.len();
            scroll_feed(&sess.page).await;
            let after = collect_posts(&sess.page).await.len();
            if after <= before {
                idle += 1;
                // feed nhóm có thể dẫn đầu bằng loạt "câu chuyện bình luận" —
                // kiên nhẫn cuộn sâu hơn trước khi kết luận hết bài
                if idle >= 10 {
                    break;
                }
            } else {
                idle = 0;
            }
        }
        let raw_count = got.len();
        let filtered_cands: Vec<RawPost> = got.into_iter().filter(|p| eligible(p)).collect();
        let quota = per_group.min(max_actions.saturating_sub(items.len()));
        if quota > 0 && !filtered_cands.is_empty() {
            if let Some(ai_items) = smart_commenter_plan(g, &filtered_cands, quota, comment_ratio) {
                for ai_it in ai_items {
                    if items.len() >= max_actions {
                        break 'groups;
                    }
                    items.push(ai_it);
                }
            } else {
                for p in filtered_cands.into_iter().take(quota) {
                    if items.len() >= max_actions {
                        break 'groups;
                    }
                    let want_comment = !comments.is_empty() && rng.range(0, 99) < comment_ratio;
                    let (action, comment) = if want_comment {
                        let mut best: Option<(String, u32)> = None;
                        for c in comments {
                            let n = *used_comments.get(c).unwrap_or(&0);
                            if best.as_ref().map(|(_, bn)| n < *bn).unwrap_or(true) {
                                best = Some((c.clone(), n));
                            }
                        }
                        let (tpl, _) = best.unwrap();
                        *used_comments.entry(tpl.clone()).or_insert(0) += 1;
                        ("like_comment".to_string(), expand_spintax(&tpl, &mut rng))
                    } else {
                        ("like".to_string(), String::new())
                    };
                    items.push(PlanItem {
                        group_ref: g.clone(),
                        post_key: p.key,
                        post_url: p.url,
                        author: p.author,
                        snippet: p.snippet.chars().take(180).collect(),
                        action,
                        comment,
                        draft_from_smart_commenter: false,
                        is_b2b: false,
                        need_summary: String::new(),
                        guide_id: String::new(),
                        brand: "HeyBay".to_string(),
                        allow_phone_fallback: false,
                        fallback_image_path: String::new(),
                    });
                }
            }
        }
        println!("[plan] nhóm {g}: thu thô {raw_count} bài, đã chọn {} bài ưu tiên B2B (tổng {})", items.iter().filter(|i| &i.group_ref == g).count(), items.len());
    }
    sess.close().await;

    if items.is_empty() {
        return Err("Không tìm được bài phù hợp nào (hết bài mới / đã thích hết / feed rỗng)".into());
    }
    let created = now_s();
    let plan = Plan {
        code: plan_code(created, items.len()),
        created,
        profile: profile.to_string(),
        profile_id: String::new(),
        author_name: self_name.to_string(),
        items,
    };
    let path = work.join("plan.json");
    std::fs::write(&path, serde_json::to_string_pretty(&plan).unwrap())
        .map_err(|e| format!("không ghi được plan.json: {e}"))?;

    println!("\n===== KẾ HOẠCH TƯƠNG TÁC ({} hành động) =====", plan.items.len());
    for (i, it) in plan.items.iter().enumerate() {
        println!(
            "{}. [{}] {} — {}: {}",
            i + 1,
            it.group_ref,
            it.author,
            match it.action.as_str() {
                "like_comment" => "LIKE + COMMENT",
                "comment" => "COMMENT",
                _ => "LIKE",
            },
            it.snippet
        );
        if !it.comment.is_empty() {
            println!("    comment: {}", it.comment);
        }
        println!("    {}", it.post_url);
    }
    println!("\nMã duyệt: {}", plan.code);
    println!("Chạy thật: warm-engage --run {} --profile <profile> --work <work> --confirm {}", path.display(), plan.code);
    Ok(())
}

// ----------------------------- PHA RUN -----------------------------

async fn cdp_click(page: &chromiumoxide::Page, x: f64, y: f64) {
    let mv = DispatchMouseEventParams::new(DispatchMouseEventType::MouseMoved, x, y);
    let _ = page.execute(mv).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    let mut dn = DispatchMouseEventParams::new(DispatchMouseEventType::MousePressed, x, y);
    dn.button = Some(MouseButton::Left);
    dn.click_count = Some(1);
    let _ = page.execute(dn).await;
    tokio::time::sleep(Duration::from_millis(70)).await;
    let mut up = DispatchMouseEventParams::new(DispatchMouseEventType::MouseReleased, x, y);
    up.button = Some(MouseButton::Left);
    up.click_count = Some(1);
    let _ = page.execute(up).await;
}

async fn press_enter(page: &chromiumoxide::Page) {
    // API chromiumoxide 0.7: new(type) + gán field Option (đối chiếu code panel Suite đang chạy thật)
    let mut d = DispatchKeyEventParams::new(DispatchKeyEventType::KeyDown);
    d.key = Some("Enter".to_string());
    d.code = Some("Enter".to_string());
    d.windows_virtual_key_code = Some(13);
    let _ = page.execute(d).await;
    tokio::time::sleep(Duration::from_millis(120)).await;
    let mut u = DispatchKeyEventParams::new(DispatchKeyEventType::KeyUp);
    u.key = Some("Enter".to_string());
    u.code = Some("Enter".to_string());
    u.windows_virtual_key_code = Some(13);
    let _ = page.execute(u).await;
}

async fn do_run(
    plan: &Plan,
    work: &Path,
    proxy: &str,
    dry_run: bool,
    ignore_hours: bool,
    gap_min: u64,
    gap_max: u64,
    love_ratio: u64,
    warm_min: u64,
    warm_max: u64,
) -> Result<(), String> {
    let shots = work.join("shots");
    std::fs::create_dir_all(&shots).unwrap();
    let mut seen = load_seen(work);
    let seed_mix = now_s()
        ^ ((std::process::id() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        ^ hash_profile_seed(&plan.profile)
        ^ hash_profile_seed(&plan.code);
    let mut rng = Rng(if seed_mix == 0 { 0xc001_d00d_u64 } else { seed_mix });
    let mut status = RunStatus::from_plan(plan, dry_run);
    write_status(work, &status);

    if !ignore_hours {
        while !in_window(now_s()) {
            status.items.iter_mut().for_each(|i| {
                if i.status == "cho" {
                    i.note = "Ngoài giờ chạy (08:00–21:30) — đang chờ".into();
                }
            });
            status.updated = now_s();
            write_status(work, &status);
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }

    let run_job_id = format!("warm-run-{}", plan.code);
    let sess = launch_with_lock(&plan.profile, proxy, Some(work), &run_job_id, "comment").await.map_err(|e| {
        status.state = "dung_loi".into();
        if let Some(item) = status.items.first_mut() {
            item.note = e.clone();
        }
        status.updated = now_s();
        write_status(work, &status);
        e
    })?;
    if let Err(e) = sess.safety().await {
        status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
        status.updated = now_s();
        write_status(work, &status);
        sess.close().await;
        return Ok(());
    }

    // Làm nóng acc trước hành động đầu tiên: lướt newsfeed trang chủ như
    // người dùng thật (học theo phần mềm nuôi acc: acc phải "sống" trước khi
    // tương tác, không vào thẳng bài đích).
    if warm_max > 0 && !dry_run {
        let w = rng.range(warm_min.min(warm_max), warm_max + 1);
        browse_feed(&sess, w, &mut rng).await;
        if let Err(e) = sess.safety().await {
            status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
            status.updated = now_s();
            write_status(work, &status);
            sess.close().await;
            return Ok(());
        }
    }

    let ledger_path = ledger_path_for_work(work);
    let (profile_id, mut expected_author) = infer_profile_id_and_author(plan);
    if expected_author.is_empty() {
        let detected = eval_string(&sess.page, JS_DETECT_SELF_AUTHOR).await;
        if !detected.trim().is_empty() {
            expected_author = detected.trim().to_string();
        }
    }

    let mut acted_on_post = false;
    'outer: for idx in 0..plan.items.len() {
        // Đặt nhịp nghỉ trước item kế tiếp để cả các nhánh bỏ qua sớm đều đi qua đây.
        if idx > 0 {
            let gap = if acted_on_post { rng.range(gap_min, gap_max) } else { rng.range(4, 8) };
            println!("[run] đã xử lý {}/{} — nghỉ {}s", idx, plan.items.len(), gap);
            let mut rest = gap;
            if acted_on_post && warm_max > 0 && !dry_run {
                let w = rng.range(warm_min.min(warm_max), warm_max + 1).min(gap);
                if w > 0 {
                    browse_feed(&sess, w, &mut rng).await;
                    rest = gap.saturating_sub(w);
                    if let Err(e) = sess.safety().await {
                        status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
                        status.updated = now_s();
                        write_status(work, &status);
                        break 'outer;
                    }
                }
            }
            if rest > 0 {
                tokio::time::sleep(Duration::from_secs(rest)).await;
            }
        }
        acted_on_post = false;
        let item = plan.items[idx].clone();
        let wants_comment = item.wants_comment();
        let wants_reaction = item.wants_reaction();
        status.current = idx as i64;
        if !wants_comment && !wants_reaction {
            status.items[idx].status = "bo_qua".into();
            status.items[idx].note = "Không có bình luận hợp lệ hoặc hành động không được hỗ trợ".into();
            status.updated = now_s();
            write_status(work, &status);
            continue 'outer;
        }
        status.items[idx].status = "dang_lam".into();
        status.updated = now_s();
        write_status(work, &status);

        // v2: đi thẳng tới TRANG PERMALINK của bài — ở đó thanh hành động của bài
        // có aria-label đầy đủ "…về bài viết của <tác giả>", phân biệt rạch ròi
        // với nút của bình luận (bài học từ lượt chạy đầu: ở feed, nút Like của
        // bình luận nằm lẫn trong article của bài).
        let url = if item.post_url.starts_with("http") {
            item.post_url.clone()
        } else {
            format!("https://www.facebook.com/groups/{}/posts/{}/", item.group_ref, item.post_key)
        };
        let navigation = tokio::time::timeout(Duration::from_secs(28), sess.page.goto(url.as_str())).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        if let Err(e) = sess.safety().await {
            status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
            status.items[idx].status = "loi".into();
            status.items[idx].note = "Phát hiện checkpoint/hết phiên giữa lượt — DỪNG toàn bộ".into();
            status.updated = now_s();
            write_status(work, &status);
            break 'outer;
        }
        let unavailable = eval_string(&sess.page, JS_UNAVAILABLE_POST).await;
        let dom_loaded = matches!(navigation, Ok(Ok(_)))
            || eval_bool(&sess.page, r#"() => !!(document.body && (document.body.innerText || '').length > 180 && /\/posts\/|\/permalink\/|story_fbid=/.test(location.href))"#).await;
        if !unavailable.is_empty() || !dom_loaded {
            status.items[idx].status = "bo_qua".into();
            status.items[idx].note = if unavailable.is_empty() {
                "Không tải được trang bài viết".into()
            } else {
                unavailable
            };
            status.updated = now_s();
            write_status(work, &status);
            continue 'outer;
        }

        let mut mode = "article";
        if wants_reaction {
            // --- THẢ CẢM XÚC (Like) ---
            // Chế độ chính "postview": nút mô tả dài "Bày tỏ cảm xúc X về bài viết
            // của <tác giả>". Nếu không thấy → dự phòng "article": nút ngắn trong
            // article của bài (bài định dạng thảo luận).
            mode = "postview";
            let mut info = serde_json::json!({});
            for _ in 0..5 {
                let raw = eval_string(&sess.page, &js_react_info(&item.author)).await;
                info = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
                if info["found"].as_bool().unwrap_or(false) {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            if !info["found"].as_bool().unwrap_or(false) {
                mode = "article";
                for _ in 0..3 {
                    let raw = eval_string(&sess.page, &js_article_react(&item.post_key, false)).await;
                    info = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
                    if info["found"].as_bool().unwrap_or(false) {
                        break;
                    }
                    scroll_feed(&sess.page).await;
                }
            }
            let has_reaction_button = info["found"].as_bool().unwrap_or(false);
            if !has_reaction_button && !wants_comment {
                status.items[idx].status = "bo_qua".into();
                status.items[idx].note = "Không tìm thấy nút cảm xúc của bài (cả 2 chế độ tìm) — bài bị gỡ hoặc giao diện đổi".into();
                status.updated = now_s();
                write_status(work, &status);
                continue 'outer;
            }
            let reacted = info["reacted"].as_str().unwrap_or("").to_string();
            let mut already_reacted = !reacted.is_empty();
            if !has_reaction_button {
                status.items[idx].note = "Bỏ qua bước thả cảm xúc (không thấy nút)".into();
            } else if !reacted.is_empty() {
                status.items[idx].note = format!("Bài đã có cảm xúc '{reacted}' từ trước — bỏ qua bước thả");
            } else if dry_run {
                status.items[idx].note = "DRY-RUN: bỏ qua thả cảm xúc thật".into();
            } else if mode == "postview" {
                // Theo tỉ lệ --love-ratio: thả TIM (hover mở popup → bấm Yêu thích)
                // thay cho Like để hành vi đa dạng như người thật; hover hỏng thì
                // rơi về Like thường. Trạng thái thật vẫn xác nhận bằng nhãn nút.
                let want_love = love_ratio > 0 && rng.range(0, 100) < love_ratio;
                let mut acted = false;
                if want_love {
                    acted = try_love(&sess.page, &item.author).await;
                }
                if !acted {
                    acted = eval_bool(&sess.page, &js_click_react(&item.author)).await;
                }
                if !acted {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].note = "Nút cảm xúc biến mất trước khi bấm".into();
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
                acted_on_post = true;
                tokio::time::sleep(Duration::from_secs(2)).await;
                let raw2 = eval_string(&sess.page, &js_react_info(&item.author)).await;
                let info2: serde_json::Value = serde_json::from_str(&raw2).unwrap_or(serde_json::json!({}));
                let reacted2 = info2["reacted"].as_str().unwrap_or("");
                if reacted2.is_empty() {
                    status.items[idx].status = "khong_chac".into();
                    status.items[idx].note = "Đã bấm thả cảm xúc nhưng không xác nhận được trạng thái — KHÔNG bấm lại".into();
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
                status.items[idx].note = format!("Đã thả '{reacted2}' (đã xác nhận)");
            } else {
                let r = eval_string(&sess.page, &js_article_react(&item.post_key, true)).await;
                if r == "clicked" {
                    acted_on_post = true;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let raw2 = eval_string(&sess.page, &js_article_react(&item.post_key, false)).await;
                    let info2: serde_json::Value = serde_json::from_str(&raw2).unwrap_or(serde_json::json!({}));
                    if info2["reacted"].as_str().unwrap_or("").is_empty() {
                        status.items[idx].status = "khong_chac".into();
                        status.items[idx].note = "Đã bấm Thích (chế độ article) nhưng không xác nhận được — KHÔNG bấm lại".into();
                        status.updated = now_s();
                        write_status(work, &status);
                        continue 'outer;
                    }
                    status.items[idx].note = "Đã Thích (chế độ article, đã xác nhận)".into();
                } else if r == "already" {
                    already_reacted = true;
                    status.items[idx].note = "Bài đã được Thích từ trước (chế độ article) — bỏ qua".into();
                } else {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].note = "Không bấm được nút Thích (chế độ article)".into();
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
            }
            if item.action == "like" && already_reacted {
                status.items[idx].status = "bo_qua".into();
                if !dry_run && !item.post_key.is_empty() {
                    let keys = seen.reacted_posts.entry(plan.profile.clone()).or_default();
                    if keys.insert(item.post_key.clone()) {
                        save_seen(work, &seen);
                    }
                }
            }
        } else {
            status.items[idx].note = "Chỉ bình luận".into();
        }

        // --- COMMENT ---
        if wants_comment {
            if let Err(e) = sess.safety().await {
                status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
                status.items[idx].status = "loi".into();
                status.items[idx].note = format!("{} · Trước khi comment phát hiện checkpoint/hết phiên — DỪNG", status.items[idx].note);
                status.updated = now_s();
                write_status(work, &status);
                break 'outer;
            }
            if expected_author.is_empty() {
                let detected = eval_string(&sess.page, JS_DETECT_SELF_AUTHOR).await;
                if !detected.trim().is_empty() {
                    expected_author = detected.trim().to_string();
                }
            }
            let brand_str = if item.brand.trim().is_empty() { "HeyBay" } else { item.brand.trim() };
            let post_ref = if !item.post_key.trim().is_empty() { item.post_key.as_str() } else { url.as_str() };
            let run_id = format!("warm-{}-{}-{}-{}", plan.code, idx, std::process::id(), now_s());
            status.items[idx].run_id = run_id.clone();

            // Gói A bước 1: Giữ chỗ nguyên tử theo đích chuẩn hóa TRƯỚC KHI mở ô soạn
            let target_key = if !dry_run {
                let (reserved, r_reason, tkey) = ledger_reserve(
                    &ledger_path,
                    brand_str,
                    post_ref,
                    if profile_id.is_empty() { plan.profile.as_str() } else { profile_id.as_str() },
                    &expected_author,
                    &run_id,
                    &url,
                    &item.group_ref,
                    &item.comment,
                );
                if !reserved {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].verification_status = "da_khoa_dich".into();
                    status.items[idx].verification_reason = r_reason.clone();
                    status.items[idx].note = format!("{} · Bỏ qua vì đích đã được khóa/xử lý ({r_reason})", status.items[idx].note);
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
                tkey
            } else {
                make_target_key_str(brand_str, post_ref)
            };

            let mut ready = false;
            for i in 0..10 {
                // 1) Kiểm tra ngay xem ô soạn bình luận ("Viết bình luận..." / "Viết câu trả lời..." ở chân dialog hoặc trong article) đã có sẵn chưa
                let raw_t = eval_string(&sess.page, &js_find_comment_target(&item.author)).await;
                let tv: serde_json::Value = serde_json::from_str(&raw_t).unwrap_or_default();
                if tv["found"].as_bool().unwrap_or(false) {
                    let kind = tv["kind"].as_str().unwrap_or("");
                    let x = tv["x"].as_f64().unwrap_or(0.0);
                    let y = tv["y"].as_f64().unwrap_or(0.0);
                    if x > 0.0 && y > 0.0 {
                        cdp_click(&sess.page, x, y).await;
                        tokio::time::sleep(Duration::from_millis(900)).await;
                    }
                    if kind == "editor" && eval_bool(&sess.page, JS_HAS_ACTIVE_EDITOR).await {
                        ready = true;
                        break;
                    }
                    // Nếu vừa bấm vào placeholder ("Viết câu trả lời..."), bấm thêm 1 nhịp vào editor vừa nở ra
                    let raw_t2 = eval_string(&sess.page, &js_find_comment_target(&item.author)).await;
                    let tv2: serde_json::Value = serde_json::from_str(&raw_t2).unwrap_or_default();
                    if tv2["found"].as_bool().unwrap_or(false) && tv2["kind"].as_str() == Some("editor") {
                        let x2 = tv2["x"].as_f64().unwrap_or(0.0);
                        let y2 = tv2["y"].as_f64().unwrap_or(0.0);
                        if x2 > 0.0 && y2 > 0.0 {
                            cdp_click(&sess.page, x2, y2).await;
                            tokio::time::sleep(Duration::from_millis(600)).await;
                        }
                        if eval_bool(&sess.page, JS_HAS_ACTIVE_EDITOR).await {
                            ready = true;
                            break;
                        }
                    }
                }
                if mode == "article" && eval_bool(&sess.page, &js_article_composer_ready(&item.post_key)).await {
                    ready = true;
                    break;
                }
                // 2) Nếu chưa mở ô bình luận: bấm nút Bình luận / placeholder / cuộn nhẹ để FB dựng khung soạn
                if i == 0 {
                    if mode != "article" || !eval_bool(&sess.page, &js_article_open_comment(&item.post_key)).await {
                        let _ = eval_bool(&sess.page, &js_click_comment_btn(&item.author)).await;
                    }
                } else if i == 2 || i == 6 {
                    let _ = eval_bool(&sess.page, JS_CLICK_COMPOSER_PLACEHOLDER).await;
                } else if i == 3 || i == 7 {
                    scroll_feed(&sess.page).await;
                } else if i == 5 {
                    let _ = eval_bool(&sess.page, &js_click_reply(&item.post_key)).await;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            if !ready {
                let needs_join = eval_bool(&sess.page, JS_CHECK_JOIN_TO_COMMENT).await;
                if needs_join {
                    status.items[idx].status = "can_tham_gia".into();
                    status.items[idx].verification_status = "can_tham_gia".into();
                    status.items[idx].verification_reason = "join_required_to_comment".into();
                    status.items[idx].note = format!("{} · Cần tham gia nhóm mới được bình luận", status.items[idx].note);
                    if !dry_run {
                        let _ = ledger_record_outcome(
                            &ledger_path, &target_key, &run_id, "can_tham_gia", "join_required_to_comment",
                            &expected_author, "", "", "", has_heybay_mention(&item.comment), false, "", false,
                        );
                    }
                } else {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].verification_status = "chua_bam_gui".into();
                    status.items[idx].verification_reason = "composer_not_found".into();
                    status.items[idx].note = format!("{} · Không mở được ô bình luận (chưa bấm gửi)", status.items[idx].note);
                    if !dry_run {
                        let _ = ledger_record_outcome(
                            &ledger_path, &target_key, &run_id, "chua_bam_gui", "composer_not_found",
                            &expected_author, "", "", "", has_heybay_mention(&item.comment), false, "", false,
                        );
                    }
                }
                let shot_path = shots.join(format!("run-{idx}-fail.png"));
                screenshot(&sess.page, &shot_path).await;
                status.items[idx].shot = format!("shots/run-{idx}-fail.png");
            } else if dry_run {
                status.items[idx].note = format!("{} · DRY-RUN: đã mở ô bình luận, không gửi thật", status.items[idx].note);
                let shot_path = shots.join(format!("run-{idx}.png"));
                screenshot(&sess.page, &shot_path).await;
                status.items[idx].shot = format!("shots/run-{idx}.png");
            } else {
                if group_comment_mode_from_work(work, &item.group_ref) == "blocked_commercial" {
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].verification_status = "chua_bam_gui".into();
                    status.items[idx].verification_reason = "blocked_by_group_rules".into();
                    status.items[idx].note = format!("{} · Nội quy nhóm cấm dịch vụ/đại lý — chặn trước khi gõ", status.items[idx].note);
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
                let allow_phone = group_allows_phone_from_work(work, &item.group_ref, item.allow_phone_fallback);
                let require_contact = policy_requires_heybay_contact_from_work(work);
                let is_heybay_item = item.brand.eq_ignore_ascii_case("heybay")
                    || (item.brand.is_empty() && has_heybay_mention(&item.comment));
                let mut typed = type_comment_with_mentions(&sess.page, &item.comment, allow_phone, &mut rng).await;
                let mut used_image_fallback = false;
                let mut fallback_image_file = String::new();
                // CHỈ kích hoạt dự phòng ĐÍNH KÈM ẢNH kho Fanpage HeyBay khi KHÔNG gắn được `@HeyBay` VÀ KHÔNG được thêm SĐT (`typed.aborted_reason.is_some()`):
                // - Nếu `@HeyBay` thành công hoặc chèn được SĐT (`used_phone_fallback`) -> TUYỆT ĐỐI không đính kèm ảnh.
                // - Nếu là clone OrganicWarm -> TUYỆT ĐỐI không đính kèm ảnh HeyBay.
                if typed.aborted_reason.is_some() {
                    clear_active_composer(&sess.page).await;
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    let mut image_attached = false;
                    if is_heybay_item {
                        let seed_hint = format!("{}|{}|{}", item.post_key, item.group_ref, item.snippet);
                        if let Some(img_path) = pick_heybay_fallback_image(work, &item.fallback_image_path, &seed_hint) {
                            let img_caption = build_image_fallback_caption(&item.comment);
                            println!(
                                "[mention] Không @ được HeyBay & không được thêm SĐT → đính kèm ảnh kho Fanpage HeyBay ({})",
                                img_path.file_name().and_then(|n| n.to_str()).unwrap_or("photo.jpg")
                            );
                            let typed_img = type_comment_with_mentions(&sess.page, &img_caption, false, &mut rng).await;
                            tokio::time::sleep(Duration::from_millis(350)).await;
                            if typed_img.aborted_reason.is_none() && attach_comment_image(&sess.page, &img_path).await {
                                typed = typed_img;
                                used_image_fallback = true;
                                fallback_image_file = img_path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                image_attached = true;
                            } else {
                                clear_active_composer(&sess.page).await;
                                tokio::time::sleep(Duration::from_millis(300)).await;
                            }
                        }
                    }
                    if !image_attached {
                        if require_contact {
                            status.items[idx].status = "bo_qua".into();
                            status.items[idx].verification_status = "chua_bam_gui".into();
                            status.items[idx].verification_reason = "tag_failed_phone_and_image_fallback_unavailable".into();
                            status.items[idx].note = format!("{} · Không @ được HeyBay, nhóm cấm SĐT và không đính kèm được ảnh kho Fanpage — chưa bấm gửi", status.items[idx].note);
                            let _ = ledger_record_outcome(
                                &ledger_path, &target_key, &run_id, "chua_bam_gui", "tag_failed_phone_and_image_fallback_unavailable",
                                &expected_author, "", "", "", has_heybay_mention(&item.comment), false, "", false,
                            );
                            status.updated = now_s();
                            write_status(work, &status);
                            continue 'outer;
                        }
                        match resolve_untagged_heybay_comment(&item.comment, false, &heybay_fallback_phone()) {
                            Ok((advice_only, _)) => {
                                println!("[mention] Giữ phần tư vấn không kèm số/tag do nhóm cấm hoặc chưa rõ quy định số");
                                typed = type_comment_with_mentions(&sess.page, &advice_only, false, &mut rng).await;
                            }
                            Err(abort_rsn) => {
                                status.items[idx].status = "bo_qua".into();
                                status.items[idx].verification_status = "chua_bam_gui".into();
                                status.items[idx].verification_reason = abort_rsn.into();
                                status.items[idx].note = format!("{} · Tag thất bại & nhóm không cho phép số — chưa bấm gửi, đưa lại khâu soạn", status.items[idx].note);
                                let _ = ledger_record_outcome(
                                    &ledger_path, &target_key, &run_id, "chua_bam_gui", abort_rsn,
                                    &expected_author, "", "", "", has_heybay_mention(&item.comment), false, "", false,
                                );
                                status.updated = now_s();
                                write_status(work, &status);
                                continue 'outer;
                            }
                        }
                    }
                }
                let tagged_cnt = typed.tagged_cnt;
                let used_phone_fallback = typed.used_phone_fallback;
                let actual_comment = typed.actual_text.clone();
                let tag_expected = has_heybay_mention(&actual_comment) && !used_phone_fallback && !used_image_fallback;

                status.items[idx].comment = actual_comment.clone();
                status.items[idx].tag_expected = tag_expected;
                status.items[idx].used_phone_fallback = used_phone_fallback;
                status.items[idx].used_image_fallback = used_image_fallback;
                status.items[idx].fallback_image_file = fallback_image_file.clone();

                tokio::time::sleep(Duration::from_millis(800)).await;
                // Gói A bước 2a: Đọc lại TOÀN BỘ nội dung trong ô soạn TRƯỚC KHI bấm gửi
                let composer_now = eval_string(&sess.page, JS_READ_ACTIVE_COMPOSER_TEXT).await;
                if !composer_text_matches(&composer_now, &actual_comment, tagged_cnt > 0) {
                    clear_active_composer(&sess.page).await;
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].verification_status = "chua_bam_gui".into();
                    status.items[idx].verification_reason = "composer_mismatch_before_submit".into();
                    status.items[idx].note = format!("{} · Ô soạn không khớp toàn bộ câu — CHƯA bấm gửi", status.items[idx].note);
                    let _ = ledger_record_outcome(
                        &ledger_path, &target_key, &run_id, "chua_bam_gui", "composer_mismatch_before_submit",
                        &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                    );
                    let shot_path = shots.join(format!("run-{idx}-fail.png"));
                    screenshot(&sess.page, &shot_path).await;
                    status.items[idx].shot = format!("shots/run-{idx}-fail.png");
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }

                // Chụp snapshot các bình luận có sẵn TRƯỚC khi bấm gửi để so mới/cũ
                let before_comments = capture_observed_comments(&sess.page).await;
                let before_ids: HashSet<String> = before_comments
                    .iter()
                    .filter(|c| !c.comment_id.is_empty())
                    .map(|c| c.comment_id.clone())
                    .collect();
                let exp_cmp_before = normalize_comment_text(&actual_comment, Some("Tổng Đại Lý Vé Máy Bay Heybay")).to_lowercase();
                let before_match_count = before_comments
                    .iter()
                    .filter(|c| {
                        author_matches_expected(&expected_author, &c.author, &c.aria_label)
                            && normalize_comment_text(&c.text, Some("Tổng Đại Lý Vé Máy Bay Heybay")).to_lowercase() == exp_cmp_before
                    })
                    .count();

                let shot_path = shots.join(format!("run-{idx}.png"));
                screenshot(&sess.page, &shot_path).await;
                status.items[idx].shot = format!("shots/run-{idx}.png");

                // Gói A bước 2b: Ghi trạng thái `cho_xac_minh` NGAY TRƯỚC LÚC BẤM GỬI (giữ qua crash/timeout/restart)
                let (marked_ok, mark_rsn) = ledger_mark_submitting(
                    &ledger_path, &target_key, &run_id, &actual_comment, &expected_author, tag_expected, used_phone_fallback,
                );
                if !marked_ok {
                    clear_active_composer(&sess.page).await;
                    status.items[idx].status = "bo_qua".into();
                    status.items[idx].verification_status = "chua_bam_gui".into();
                    status.items[idx].verification_reason = mark_rsn.clone();
                    status.items[idx].note = format!("{} · Mất quyền sở hữu lượt trước khi bấm gửi ({mark_rsn})", status.items[idx].note);
                    status.updated = now_s();
                    write_status(work, &status);
                    continue 'outer;
                }
                status.items[idx].verification_status = "cho_xac_minh".into();
                status.updated = now_s();
                write_status(work, &status);

                let probe = build_comment_probe(&sess.page, &actual_comment).await;
                press_enter(&sess.page).await;
                acted_on_post = true;
                tokio::time::sleep(Duration::from_secs(3)).await;
                // Nếu chữ vẫn nằm trong ô soạn (Enter chưa gửi), bấm nút mũi tên Gửi/Bình luận
                if eval_bool(&sess.page, &js_editor_still_has_text(&probe)).await {
                    let _ = eval_bool(&sess.page, JS_CLICK_COMMENT_SUBMIT).await;
                    tokio::time::sleep(Duration::from_secs(4)).await;
                } else {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
                if let Err(e) = sess.safety().await {
                    status.state = if e == "login" { "dung_het_dang_nhap".into() } else { "dung_checkpoint".into() };
                    status.items[idx].status = "loi".into();
                    status.items[idx].verification_status = "chua_xac_minh".into();
                    status.items[idx].verification_reason = format!("safety_triggered_after_submit:{e}");
                    status.items[idx].note = format!("{} · Sau khi bấm gửi phát hiện hạn chế/checkpoint — giữ Chưa xác minh & NGẮT PHIÊN NGAY", status.items[idx].note);
                    let _ = ledger_record_outcome(
                        &ledger_path, &target_key, &run_id, "chua_xac_minh", &format!("safety_triggered_after_submit:{e}"),
                        &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                    );
                    status.updated = now_s();
                    write_status(work, &status);
                    break 'outer;
                }

                // Tách rạch ròi: Chờ phê duyệt bình luận (`cho_duyet_binh_luan`) vs Bị từ chối/khóa (`bi_chan_hoac_khoa`)
                let admin_notice = eval_string(
                    &sess.page,
                    r#"() => {
  const t = (document.body ? document.body.innerText : '');
  const low = t.toLowerCase();
  if (/đang chờ phê duyệt|chờ quản trị viên duyệt|chờ phê duyệt|pending approval|awaiting admin approval|submitted for approval/.test(low)) {
    const m = t.match(/(?:đang chờ phê duyệt|chờ quản trị viên duyệt|chờ phê duyệt|pending approval|awaiting admin approval|submitted for approval)[^\n]{0,90}/i);
    return 'PENDING:' + (m ? m[0].trim() : 'Bình luận đang chờ quản trị viên duyệt');
  }
  if (/bình luận của bạn đã bị từ chối|bình luận.*bị từ chối|your comment was declined|comment.*declined|trang cá nhân mới[\s\S]{0,60}1 tháng|từ khóa trong bình luận|liên kết trong bình luận|không thể đăng bình luận|couldn't post comment|đã tắt tính năng bình luận|turned off commenting/.test(low)) {
    const m = t.match(/(?:Bình luận của bạn đã bị từ chối|Trang cá nhân mới|Liên kết trong bình luận|Từ khóa trong bình luận|declined|không thể đăng bình luận|đã tắt tính năng bình luận|turned off commenting)[^\n]{0,90}/i);
    return 'DECLINED:' + (m ? m[0].trim() : 'Admin Assist từ chối hoặc bài đã khóa bình luận');
  }
  return '';
}"#,
                )
                .await;

                if let Some(pend_msg) = admin_notice.strip_prefix("PENDING:") {
                    status.items[idx].status = "cho_duyet".into();
                    status.items[idx].verification_status = "cho_duyet_binh_luan".into();
                    status.items[idx].verification_reason = pend_msg.trim().to_string();
                    status.items[idx].note = format!("{} · Bình luận đang chờ quản trị viên duyệt ({})", status.items[idx].note, pend_msg.trim());
                    let _ = ledger_record_outcome(
                        &ledger_path, &target_key, &run_id, "cho_duyet_binh_luan", pend_msg.trim(),
                        &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                    );
                } else if let Some(decl_msg) = admin_notice.strip_prefix("DECLINED:") {
                    mark_group_rejected(&item.group_ref, decl_msg.trim());
                    status.items[idx].status = "tu_choi".into();
                    status.items[idx].verification_status = "bi_chan_hoac_khoa".into();
                    status.items[idx].verification_reason = decl_msg.trim().to_string();
                    status.items[idx].note = format!("{} · Nhóm từ chối/khóa bình luận ({})", status.items[idx].note, decl_msg.trim());
                    let _ = ledger_record_outcome(
                        &ledger_path, &target_key, &run_id, "bi_chan_hoac_khoa", decl_msg.trim(),
                        &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                    );
                } else {
                    // Gói A bước 3: Tải lại trang bài viết, mở "Tất cả bình luận", đối chiếu TOÀN BỘ CÂU + TÁC GIẢ + BÌNH LUẬN MỚI + HREF TAG CHÍNH THỨC
                    let mut reload_ok = false;
                    let mut post_reload_notice = String::new();
                    if !url.is_empty() {
                        tokio::time::sleep(Duration::from_secs(4)).await;
                        let nav_reload = tokio::time::timeout(Duration::from_secs(28), sess.page.goto(url.as_str())).await;
                        reload_ok = matches!(nav_reload, Ok(Ok(_)))
                            || eval_bool(&sess.page, r#"() => !!(document.body && (document.body.innerText || '').length > 180 && /\/posts\/|\/permalink\/|story_fbid=/.test(location.href))"#).await;
                        if reload_ok {
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            post_reload_notice = eval_string(
                                &sess.page,
                                r#"() => {
  const t = (document.body ? document.body.innerText : '');
  const low = t.toLowerCase();
  if (/đang chờ phê duyệt|chờ quản trị viên duyệt|pending approval|awaiting admin approval/.test(low)) {
    return 'PENDING:Bình luận chờ phê duyệt sau khi tải lại';
  }
  if (/bình luận của bạn đã bị từ chối|bị từ chối|declined/.test(low)) {
    return 'DECLINED:Bình luận bị từ chối sau khi tải lại';
  }
  return '';
}"#,
                            )
                            .await;
                        }
                    }

                    if let Some(pend_msg) = post_reload_notice.strip_prefix("PENDING:") {
                        status.items[idx].status = "cho_duyet".into();
                        status.items[idx].verification_status = "cho_duyet_binh_luan".into();
                        status.items[idx].verification_reason = pend_msg.into();
                        status.items[idx].note = format!("{} · {pend_msg}", status.items[idx].note);
                        let _ = ledger_record_outcome(
                            &ledger_path, &target_key, &run_id, "cho_duyet_binh_luan", pend_msg,
                            &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                        );
                    } else if let Some(decl_msg) = post_reload_notice.strip_prefix("DECLINED:") {
                        mark_group_rejected(&item.group_ref, decl_msg);
                        status.items[idx].status = "tu_choi".into();
                        status.items[idx].verification_status = "bi_chan_hoac_khoa".into();
                        status.items[idx].verification_reason = decl_msg.into();
                        status.items[idx].note = format!("{} · {decl_msg}", status.items[idx].note);
                        let _ = ledger_record_outcome(
                            &ledger_path, &target_key, &run_id, "bi_chan_hoac_khoa", decl_msg,
                            &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                        );
                    } else if !reload_ok {
                        status.items[idx].status = "khong_chac".into();
                        status.items[idx].verification_status = "chua_xac_minh".into();
                        status.items[idx].verification_reason = "reload_failed_after_submit".into();
                        status.items[idx].note = format!("{} · Mất kết nối khi tải lại để xác minh — giữ Chưa xác minh (KHÔNG tự gửi lại)", status.items[idx].note);
                        let _ = ledger_record_outcome(
                            &ledger_path, &target_key, &run_id, "chua_xac_minh", "reload_failed_after_submit",
                            &expected_author, "", "", "", tag_expected, false, "", used_phone_fallback,
                        );
                    } else {
                        // Mở chế độ "Tất cả bình luận" nếu FB đang ẩn dưới "Phù hợp nhất"
                        let _ = eval_bool(
                            &sess.page,
                            r#"() => {
  const b = Array.from(document.querySelectorAll('[role="button"], span')).find(x => /^(Phù hợp nhất|Most relevant)$/i.test((x.innerText||'').trim()));
  if (b) { try { b.click(); return true; } catch {} }
  return false;
}"#,
                        )
                        .await;
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        let _ = eval_bool(
                            &sess.page,
                            r#"() => {
  const m = Array.from(document.querySelectorAll('[role="menuitem"], [role="option"], span')).find(x => /^(Tất cả bình luận|All comments|Mới nhất|Newest)$/i.test((x.innerText||'').trim()));
  if (m) { try { m.click(); return true; } catch {} }
  return false;
}"#,
                        )
                        .await;
                        tokio::time::sleep(Duration::from_secs(3)).await;

                        let after_comments = capture_observed_comments(&sess.page).await;
                        let outcome = verify_comment_candidates_with_image(
                            &actual_comment,
                            &expected_author,
                            tag_expected,
                            used_phone_fallback,
                            used_image_fallback,
                            &before_ids,
                            before_match_count,
                            &after_comments,
                        );
                        let after_shot = shots.join(format!("run-{idx}-after.png"));
                        screenshot(&sess.page, &after_shot).await;

                        if outcome.ok {
                            status.items[idx].verification_status = "da_gui".into();
                            status.items[idx].verified_full_text = true;
                            status.items[idx].verified_author = outcome.author.clone();
                            status.items[idx].verified_comment_id = outcome.comment_id.clone();
                            status.items[idx].verified_comment_permalink = outcome.permalink.clone();
                            status.items[idx].tag_verified = outcome.tag_verified;
                            status.items[idx].tag_href = outcome.tag_href.clone();
                            status.items[idx].verification_reason = outcome.reason.clone();
                            let tag_note = if used_image_fallback {
                                format!(" · không @ được HeyBay & cấm SĐT → đính kèm ảnh kho Fanpage ({fallback_image_file})")
                            } else if used_phone_fallback {
                                format!(" · thay @HeyBay → {}", heybay_fallback_contact())
                            } else if outcome.tag_verified {
                                " · gắn tag xanh @HeyBay (đã xác minh Page chính thức)".to_string()
                            } else {
                                String::new()
                            };
                            status.items[idx].note = format!("{} · Đã comment LIVE (đã xác minh đủ câu & tác giả sau khi tải lại trang){}", status.items[idx].note, tag_note);
                            let _ = ledger_record_outcome(
                                &ledger_path, &target_key, &run_id, "da_gui", &outcome.reason,
                                &outcome.author, &outcome.actual_text, &outcome.comment_id, &outcome.permalink,
                                tag_expected, outcome.tag_verified, &outcome.tag_href, used_phone_fallback,
                            );
                            if used_image_fallback {
                                ledger_record_image_fallback_meta(&ledger_path, &target_key, &run_id, &fallback_image_file);
                            }
                        } else {
                            if item.comment.contains("http://") || item.comment.contains("https://") {
                                mark_group_nolink(&item.group_ref);
                            }
                            status.items[idx].status = "khong_chac".into();
                            status.items[idx].verification_status = "chua_xac_minh".into();
                            status.items[idx].verified_full_text = false;
                            status.items[idx].verified_author = outcome.author.clone();
                            status.items[idx].verified_comment_id = outcome.comment_id.clone();
                            status.items[idx].verified_comment_permalink = outcome.permalink.clone();
                            status.items[idx].verification_reason = outcome.reason.clone();
                            status.items[idx].note = format!(
                                "{} · Chưa xác minh đủ câu/tag sau khi tải lại ({}) — KHÔNG ghi vào Sheet và KHÔNG tự gửi lại!",
                                status.items[idx].note, outcome.reason
                            );
                            let _ = ledger_record_outcome(
                                &ledger_path, &target_key, &run_id, "chua_xac_minh", &outcome.reason,
                                &outcome.author, &outcome.actual_text, &outcome.comment_id, &outcome.permalink,
                                tag_expected, false, "", used_phone_fallback,
                            );
                        }
                    }
                }
            }
        }

        if status.items[idx].status == "dang_lam" {
            status.items[idx].status = "xong".into();
        }
        // ghi sổ đã tương tác + lượt dùng comment (kể cả dry-run thì KHÔNG ghi; comment bắt buộc verified_full_text!)
        let can_mark_seen = !dry_run
            && status.items[idx].status == "xong"
            && (!wants_comment || status.items[idx].verified_full_text);
        if can_mark_seen {
            seen.posts.insert(item.post_key.clone());
            if !item.comment.is_empty() {
                *seen.comment_counts.entry(item.comment.clone()).or_insert(0) += 1;
            }
            save_seen(work, &seen);
        }
        status.updated = now_s();
        write_status(work, &status);

    }

    if status.state == "dang_chay" {
        // Đuôi phiên tự nhiên (68% xác suất): quay lại lướt nhẹ Newsfeed 8–18s trước khi đóng Chrome, không tắt phắt ngay sau khi bấm gửi
        if acted_on_post && !dry_run && warm_max > 0 && rng.range(0, 100) < 68 {
            let tail_s = rng.range(8, 19);
            println!("[run] lướt nhẹ cuối phiên {tail_s}s trước khi đóng trình duyệt");
            let _ = tokio::time::timeout(
                Duration::from_secs(40),
                sess.page.goto("https://www.facebook.com/"),
            )
            .await;
            tokio::time::sleep(Duration::from_secs(rng.range(3, 5))).await;
            let mut tleft = tail_s;
            while tleft > 0 {
                human_scroll_step(&sess.page, &mut rng, true).await;
                let nap = rng.range(4, 8).min(tleft);
                tokio::time::sleep(Duration::from_secs(nap)).await;
                tleft = tleft.saturating_sub(nap + 1);
            }
        }
        status.state = "xong".into();
    }
    status.current = -1;
    status.updated = now_s();
    write_status(work, &status);
    sess.close().await;
    println!("[warm-engage] Kết thúc: {}", status.state);
    Ok(())
}

// ----------------------------- PHA PROBE (soi cấu trúc trang thật) -----------------------------

const JS_PROBE_POSTS: &str = r#"() => {
  const arts = Array.from(document.querySelectorAll('[role="article"]'))
    .filter(a => !a.parentElement.closest('[role="article"]'));
  const out = [];
  for (const a of arts) {
    const links = Array.from(a.querySelectorAll('a[href]'));
    let key = '';
    for (const l of links) {
      const h = l.getAttribute('href') || '';
      const m = h.match(/\/posts\/(\d+)/) || h.match(/story_fbid=(\d+)/) || h.match(/\/permalink\/(\d+)/);
      if (m) { key = m[1]; break; }
    }
    if (!key) continue;
    const btns = Array.from(a.querySelectorAll('[role="button"]'))
      .filter(b => /thích|like|bình luận|comment|chia sẻ|share/i.test(b.getAttribute('aria-label') || ''))
      .map(b => ({
        label: b.getAttribute('aria-label') || '',
        pressed: b.getAttribute('aria-pressed'),
        html: (b.outerHTML || '').slice(0, 700)
      }));
    const authorCands = Array.from(a.querySelectorAll('a'))
      .slice(0, 8)
      .map(x => ({ text: (x.innerText || '').trim().slice(0, 60), href: (x.getAttribute('href') || '').slice(0, 90) }));
    out.push({ key, btns, authorCands });
  }
  return JSON.stringify(out);
}"#;

const JS_PROBE_POSTVIEW: &str = r#"() => {
  const all = Array.from(document.querySelectorAll('[role="article"]'));
  const tops = all.filter(a => !a.parentElement.closest('[role="article"]'));
  const summarize = (a) => {
    const btns = Array.from(a.querySelectorAll('[role="button"]')).map(b => ({
      label: b.getAttribute('aria-label') || '',
      pressed: b.getAttribute('aria-pressed'),
      nestedArticle: b.closest('[role="article"]') !== a
    })).filter(x => x.label);
    const userLinks = Array.from(a.querySelectorAll('a[href*="/user/"]'))
      .map(x => (x.innerText || '').trim()).filter(Boolean);
    return {
      textStart: (a.innerText || '').replace(/\s+/g, ' ').slice(0, 160),
      btns: btns.slice(0, 18),
      userLinks: userLinks.slice(0, 4)
    };
  };
  // chữ ký thanh hành động của BÀI VIẾT: nút Chia sẻ (role=button) — bình luận không có nút này
  const shareBtns = Array.from(document.querySelectorAll('[role="button"]'))
    .filter(b => /^(Chia sẻ|Share)$/i.test((b.getAttribute('aria-label') || '').trim()));
  const bars = shareBtns.map(sb => {
    let bar = sb.parentElement;
    for (let i = 0; i < 4 && bar; i++) {
      const labels = Array.from(bar.querySelectorAll('[role="button"]'))
        .map(x => x.getAttribute('aria-label') || '').filter(Boolean);
      if (labels.some(l => /bình luận|comment/i.test(l))) {
        return { labels, artText: ((bar.closest('[role="article"]') || {}).innerText || '').replace(/\s+/g, ' ').slice(0, 120) };
      }
      bar = bar.parentElement;
    }
    return { labels: [], artText: '' };
  });
  return JSON.stringify({
    totalArticles: all.length,
    topArticles: tops.length,
    url: location.href,
    shareBars: bars,
    arts: tops.slice(0, 4).map(summarize)
  });
}"#;

async fn do_probe_post(profile: &str, proxy: &str, group: &str, key: &str) -> Result<(), String> {
    let sess = launch(profile, proxy).await?;
    let url = format!("https://www.facebook.com/groups/{group}/posts/{key}/");
    let _ = tokio::time::timeout(Duration::from_secs(60), sess.page.goto(url.as_str())).await;
    tokio::time::sleep(Duration::from_secs(8)).await;
    if let Err(e) = sess.safety().await {
        sess.close().await;
        return Err(format!("probe-post dừng: {e}"));
    }
    // quét mọi phần tử có aria-label liên quan (mọi thẻ) — tìm thanh hành động thật của bài viết
    let raw2 = eval_string(
        &sess.page,
        r#"() => {
  const all = Array.from(document.querySelectorAll('[role="article"]'));
  const els = Array.from(document.querySelectorAll('[aria-label]'))
    .filter(e => /chia sẻ|bình luận|thích/i.test(e.getAttribute('aria-label') || ''))
    .slice(0, 30)
    .map(e => {
      const art = e.closest('[role="article"]');
      return {
        tag: e.tagName, role: e.getAttribute('role'),
        label: e.getAttribute('aria-label'),
        artIdx: art ? all.indexOf(art) : -1,
        text: (e.innerText || '').trim().replace(/\s+/g, ' ').slice(0, 40)
      };
    });
  return JSON.stringify(els);
}"#,
    )
    .await;
    // mọi nút KHÔNG nằm trong article nào = chrome của lớp phủ bài viết (thanh hành động của chính bài)
    tokio::time::sleep(Duration::from_secs(6)).await;
    let raw3 = eval_string(
        &sess.page,
        r#"() => {
  const btns = Array.from(document.querySelectorAll('[role="button"]'))
    .filter(b => !b.closest('[role="article"]'))
    .map(b => ({ label: b.getAttribute('aria-label') || '', text: (b.innerText || '').trim().replace(/\s+/g, ' ').slice(0, 30) }))
    .filter(x => x.label || x.text);
  return JSON.stringify(btns.slice(0, 40));
}"#,
    )
    .await;
    let btns3: Vec<serde_json::Value> = serde_json::from_str(&raw3).unwrap_or_default();
    println!("--- buttons outside articles ({}):", btns3.len());
    for b in &btns3 {
        println!("  BTN label={:?} text={:?}", b["label"], b["text"]);
    }
    let els: Vec<serde_json::Value> = serde_json::from_str(&raw2).unwrap_or_default();
    println!("--- elements with action labels ({}):", els.len());
    for e in &els {
        println!(
            "  <{} role={:?}> label={:?} artIdx={:?} text={:?}",
            e["tag"], e["role"], e["label"], e["artIdx"], e["text"]
        );
    }
    // chờ nạp + cuộn lên đầu để article của bài viết hydrate
    tokio::time::sleep(Duration::from_secs(5)).await;
    let _ = eval_bool(&sess.page, "() => { window.scrollTo(0, 0); return true; }").await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    for _ in 0..4 {
        let raw = eval_string(&sess.page, JS_PROBE_POSTVIEW).await;
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
        if v.get("arts").is_some() {
            println!("===== POSTVIEW {key} =====");
            println!("url: {:?} | articles total={:?} top={:?}", v["url"], v["totalArticles"], v["topArticles"]);
            println!("shareBars: {}", serde_json::to_string_pretty(&v["shareBars"]).unwrap_or_default());
            for (i, a) in v["arts"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                println!("--- article[{i}] text: {:?}", a["textStart"]);
                println!("    userLinks: {:?}", a["userLinks"]);
                for b in a["btns"].as_array().cloned().unwrap_or_default() {
                    println!("    BTN label={:?} pressed={:?} nested={}", b["label"], b["pressed"], b["nestedArticle"]);
                }
            }
            break;
        }
        scroll_feed(&sess.page).await;
    }
    // --- thử bấm "Trả lời" trong article khớp key rồi soi ô soạn + chụp ảnh ---
    let clicked = eval_bool(
        &sess.page,
        &format!(
            r#"() => {{
  const arts = Array.from(document.querySelectorAll('[role="article"]'));
  for (const a of arts) {{
    const hit = Array.from(a.querySelectorAll('a[href]')).some(l => (l.getAttribute('href') || '').includes('/posts/{key}'));
    if (!hit) continue;
    const btns = Array.from(a.querySelectorAll('[role="button"]'));
    for (const b of btns) {{
      const t = (b.innerText || b.getAttribute('aria-label') || '').trim();
      if (/^Trả lời$|^Reply$/i.test(t)) {{ b.scrollIntoView({{ block: 'center' }}); b.click(); return true; }}
    }}
    return false;
  }}
  return false;
}}"#,
            key = key
        ),
    )
    .await;
    println!("--- clicked Trả lời in key article: {clicked}");
    tokio::time::sleep(Duration::from_secs(4)).await;
    let raw4 = eval_string(
        &sess.page,
        r#"() => {
  const tbs = Array.from(document.querySelectorAll('[role="textbox"], [contenteditable="true"]'))
    .map(tb => {
      const art = tb.closest('[role="article"]');
      const r = tb.getBoundingClientRect();
      return {
        artLabel: art ? (art.getAttribute('aria-label') || '') : '',
        w: Math.round(r.width), h: Math.round(r.height),
        ph: tb.getAttribute('aria-label') || '',
        txt: (tb.innerText || '').slice(0, 30)
      };
    });
  return JSON.stringify(tbs);
}"#,
    )
    .await;
    let tbs: Vec<serde_json::Value> = serde_json::from_str(&raw4).unwrap_or_default();
    println!("--- textboxes after Trả lời ({}):", tbs.len());
    for t in &tbs {
        println!("  TB artLabel={:?} {}x{} ph={:?} txt={:?}", t["artLabel"], t["w"], t["h"], t["ph"], t["txt"]);
    }
    screenshot(&sess.page, Path::new("/tmp/probe-comment.png")).await;
    println!("--- screenshot saved: /tmp/probe-comment.png");
    sess.close().await;
    Ok(())
}

async fn do_probe(profile: &str, proxy: &str, group: &str, keys: &[String]) -> Result<(), String> {
    let sess = launch(profile, proxy).await?;
    sess.goto_group(group).await;
    if let Err(e) = sess.safety().await {
        sess.close().await;
        return Err(format!("probe dừng: {e}"));
    }
    for _ in 0..6 {
        let raw = eval_string(&sess.page, JS_PROBE_POSTS).await;
        let posts: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap_or_default();
        let mut printed = 0;
        for p in &posts {
            let k = p["key"].as_str().unwrap_or("");
            if !keys.is_empty() && !keys.iter().any(|x| x == k) {
                continue;
            }
            println!("===== POST {k} =====");
            println!("authorCands: {}", serde_json::to_string_pretty(&p["authorCands"]).unwrap_or_default());
            for b in p["btns"].as_array().cloned().unwrap_or_default() {
                println!("BTN label={:?} pressed={:?}", b["label"], b["pressed"]);
                println!("  html: {}", b["html"].as_str().unwrap_or(""));
            }
            printed += 1;
        }
        if printed >= 2 || (!keys.is_empty() && printed == keys.len()) {
            break;
        }
        scroll_feed(&sess.page).await;
    }
    sess.close().await;
    Ok(())
}

// ----------------------------- Genlogin nurture & main -----------------------------

/// Thu thập thụ động (dùng đúng JS_COLLECT_POSTS đã kiểm chứng, 0 like, 0 comment) các bài viết ổn cho HeyBay khi đang lướt.
async fn collect_good_posts_passive(
    page: &chromiumoxide::Page,
    profile_label: &str,
    source_label: &str,
    save_file: &str,
    saved_urls: &mut HashSet<String>,
) -> usize {
    if save_file.is_empty() {
        return 0;
    }
    let items = collect_posts(page).await;
    let keep_terms: &[(&str, &str)] = &[
        ("đậu visa", "Chúc mừng đậu visa"),
        ("có visa", "Chúc mừng có visa"),
        ("visa", "Visa / Xuất cảnh"),
        ("du học", "Du học"),
        ("ausbildung", "Du học nghề Đức"),
        ("học bổng", "Học bổng"),
        ("xklđ", "XKLĐ / Xuất cảnh"),
        ("xuất khẩu lao động", "XKLĐ / Xuất cảnh"),
        ("xuất cảnh", "Xuất cảnh / Bay"),
        ("định cư", "Định cư / Di trú"),
        ("hành lý", "Kinh nghiệm bay / Hành lý"),
        ("quá cảnh", "Kinh nghiệm quá cảnh"),
        ("nối chuyến", "Kinh nghiệm nối chuyến"),
        ("lịch bay", "Hỏi đáp lịch bay"),
        ("chuyến bay", "Hỏi đáp chuyến bay"),
        ("vé bay", "Nhu cầu vé bay"),
        ("vé máy bay", "Nhu cầu vé bay"),
        ("du lịch", "Du lịch / Tour"),
        ("lữ hành", "Lữ hành / Tour"),
        ("đi đức", "Tuyến Đức / Châu Âu"),
        ("sang đức", "Tuyến Đức / Châu Âu"),
        ("đi úc", "Tuyến Úc"),
        ("sang úc", "Tuyến Úc"),
        ("đi nhật", "Tuyến Nhật"),
        ("đi hàn", "Tuyến Hàn"),
        ("đi thái", "Tuyến Thái Lan"),
        ("đi sing", "Tuyến Singapore"),
        ("đi trung", "Tuyến Trung Quốc"),
        ("thái lan", "Du lịch Thái Lan"),
        ("singapore", "Du lịch Singapore"),
        ("hàn quốc", "Du lịch / Du học Hàn"),
        ("nhật bản", "Du lịch / Du học Nhật"),
        ("trung quốc", "Du lịch Trung Quốc"),
        ("châu âu", "Tuyến Châu Âu"),
        ("tiếng đức", "Học tiếng / Du học Đức"),
        ("sân bay", "Sân bay / Chuyến bay"),
        ("hộ chiếu", "Hộ chiếu / Visa"),
        ("passport", "Hộ chiếu / Visa"),
        ("tour", "Tour / Lữ hành"),
        ("review", "Review du lịch / điểm đến"),
        ("bangkok", "Du lịch Thái Lan"),
        ("phuket", "Du lịch Thái Lan"),
        ("chiang mai", "Du lịch Thái Lan"),
        ("b1", "Học tiếng / Du học Đức"),
        ("b2", "Học tiếng / Du học Đức"),
        ("a1", "Học tiếng / Du học Đức"),
        ("a2", "Học tiếng / Du học Đức"),
        ("đức", "Tuyến Đức / Châu Âu"),
        ("úc", "Tuyến Úc"),
    ];
    let reject_terms: &[&str] = &[
        "phòng vé",
        "đại lý vé",
        "bán vé máy bay",
        "săn vé giá rẻ",
        "xuất vé 24/7",
        "book vé",
        "heybay",
        "heyday global",
    ];

    let mut added = 0usize;
    let now_ict_s = {
        let secs = now_s() + 7 * 3600;
        let rem = secs % 86400;
        let hh = rem / 3600;
        let mm = (rem % 3600) / 60;
        format!("ts:{secs} ({hh:02}:{mm:02} ICT)")
    };
    let mut f = match std::fs::OpenOptions::new().create(true).append(true).open(save_file) {
        Ok(f) => f,
        Err(_) => return 0,
    };
    for it in items {
        if it.sponsored {
            continue;
        }
        let url = it.url.trim().trim_end_matches('/').to_string();
        let author = it.author.trim().to_string();
        let snippet: String = it.snippet.trim().chars().take(280).collect();
        if url.is_empty() || saved_urls.contains(&url) || snippet.chars().count() < 20 {
            continue;
        }
        let low = snippet.to_lowercase();
        if reject_terms.iter().any(|r| low.contains(r)) {
            continue;
        }
        let topic = match keep_terms.iter().find(|(k, _)| low.contains(k)) {
            Some((_, lbl)) => *lbl,
            None => if source_label != "Newsfeed" { "Bài hay trong nhóm mục tiêu" } else { continue },
        };
        saved_urls.insert(url.clone());
        let rec = serde_json::json!({
            "ts": now_s(),
            "time_hint": now_ict_s,
            "profile": profile_label,
            "source": source_label,
            "author": author,
            "post_url": url,
            "topic": topic,
            "snippet": snippet,
        });
        use std::io::Write;
        let _ = writeln!(f, "{}", rec);
        added += 1;
        println!("[save-post] +1 [{topic}] {url} — {}", author);
    }
    added
}

/// Kiểm tra thụ động xem nhóm hiện tại có CẦN ADMIN DUYỆT BÀI hay ĐĂNG HIỆN NGAY (0 đăng bài, 0 spam — chỉ mở khung soạn xem nút Đăng/Gửi rồi đóng Escape).
async fn audit_current_group_approval(
    page: &chromiumoxide::Page,
    group_ref: &str,
    profile_label: &str,
    audit_file: &str,
) -> Option<serde_json::Value> {
    if audit_file.is_empty() {
        return None;
    }
    let meta_raw = eval_string(
        page,
        r#"() => {
  const h1 = document.querySelector('[role="main"] h1') || Array.from(document.querySelectorAll('h1')).find(x => !/^(Thông báo|Notifications|Facebook)$/i.test((x.innerText||'').trim()));
  const title = h1 ? (h1.innerText || '').trim().slice(0, 120) : (document.title || '').replace(/^\(\d+\+?\)\s*/, '').replace(/\s*\|\s*Facebook.*$/i, '').trim().slice(0, 120);
  const topTxt = (document.body ? document.body.innerText : '').slice(0, 3500);
  const privacy = /Nhóm công khai|Public group/i.test(topTxt) ? 'Công khai' : (/Nhóm riêng tư|Private group/i.test(topTxt) ? 'Riêng tư' : 'Không rõ');
  const mMem = topTxt.match(/([\d.,]+\s*(?:K|M|nghìn|triệu)?\s*(?:thành viên|members))/i);
  const members = mMem ? mMem[1].trim() : '';
  const btns = Array.from(document.querySelectorAll('[role="button"], button'));
  const joined = btns.some(b => /^(Đã tham gia|Joined)$/i.test((b.innerText || '').trim()) && b.offsetParent !== null);
  const hasJoinBtn = btns.some(b => /^(Tham gia nhóm|Join group)$/i.test((b.innerText || '').trim()) && b.offsetParent !== null);
  const composerTrigger = btns.find(b => {
    const t = (b.innerText || '').trim();
    return /^(Bạn viết gì đi|Write something|Tạo bài viết công khai|Create a public post|Bắt đầu cuộc thảo luận|Start a discussion)/i.test(t) && b.offsetParent !== null;
  });
  let clicked = false;
  if (composerTrigger) {
    try { composerTrigger.click(); clicked = true; } catch {}
  }
  return JSON.stringify({ title, privacy, members, joined, hasJoinBtn, clicked, url: location.href });
}"#,
    )
    .await;
    let meta: serde_json::Value = serde_json::from_str(&meta_raw).unwrap_or_default();
    let clicked = meta["clicked"].as_bool().unwrap_or(false);
    let mut approval_status = "can_tham_gia".to_string();
    let mut approval_label = "Cần tham gia nhóm trước".to_string();
    let mut submit_btn = String::new();
    let mut dialog_hint = String::new();

    if clicked {
        tokio::time::sleep(Duration::from_millis(2600)).await;
        let dlg_raw = eval_string(
            page,
            r#"() => {
  const dlgs = Array.from(document.querySelectorAll('[role="dialog"]')).filter(d => d.offsetParent !== null);
  const dlg = dlgs.find(d => /Tạo bài viết|Create post|bài viết công khai|public post/i.test(d.innerText || '')) || dlgs[dlgs.length - 1];
  if (!dlg) return JSON.stringify({ open: false });
  const txt = (dlg.innerText || '').replace(/\s+/g, ' ').trim();
  const btns = Array.from(dlg.querySelectorAll('[role="button"], button'));
  let submit = '';
  for (const b of btns) {
    const t = (b.innerText || '').trim();
    const al = (b.getAttribute('aria-label') || '').trim();
    if (/^(Đăng|Post|Gửi|Submit)$/i.test(t) || /^(Đăng|Post|Gửi|Submit)$/i.test(al)) {
      submit = t || al;
    }
  }
  const needApproval = /cần quản trị viên phê duyệt|quản trị viên.*phê duyệt|người kiểm duyệt.*phê duyệt|duyệt bài viết|đợi phê duyệt|chờ phê duyệt|gửi bài viết.*phê duyệt|require.*admin approval|admin approval|moderator approval|posts.*approved|submit a public post/i.test(txt);
  // Đóng khung soạn ngay (KHÔNG gõ, KHÔNG đăng!)
  const closeBtn = dlg.querySelector('[aria-label="Đóng"], [aria-label="Close"]');
  if (closeBtn) { try { closeBtn.click(); } catch {} }
  return JSON.stringify({ open: true, submit, needApproval, hint: txt.slice(0, 260) });
}"#,
        )
        .await;
        let dv: serde_json::Value = serde_json::from_str(&dlg_raw).unwrap_or_default();
        if dv["open"].as_bool().unwrap_or(false) {
            submit_btn = dv["submit"].as_str().unwrap_or("").to_string();
            dialog_hint = dv["hint"].as_str().unwrap_or("").to_string();
            let need_app = dv["needApproval"].as_bool().unwrap_or(false);
            let is_submit = submit_btn.eq_ignore_ascii_case("Gửi") || submit_btn.eq_ignore_ascii_case("Submit");
            let is_post = submit_btn.eq_ignore_ascii_case("Đăng") || submit_btn.eq_ignore_ascii_case("Post");
            if need_app || is_submit {
                approval_status = "can_duyet".into();
                approval_label = "Cần Admin duyệt bài".into();
            } else if is_post {
                approval_status = "mo_o_dang_cong_khai".into();
                approval_label = "Mở ô đăng (nút Đăng · chưa thấy thông báo duyệt)".into();
            } else {
                approval_status = "khong_ro".into();
                approval_label = "Chưa rõ nút đăng".into();
            }
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    } else if meta["joined"].as_bool().unwrap_or(false) {
        approval_status = "khong_co_quyen".into();
        approval_label = "Đã tham gia nhưng tắt ô đăng bài".into();
    }

    let g_url = group_url(group_ref);
    let rec = serde_json::json!({
        "ts": now_s(),
        "profile": profile_label,
        "group_ref": group_ref,
        "group_url": g_url,
        "title": meta["title"].as_str().unwrap_or(group_ref),
        "privacy": meta["privacy"].as_str().unwrap_or(""),
        "members": meta["members"].as_str().unwrap_or(""),
        "joined": meta["joined"].as_bool().unwrap_or(false),
        "approval_status": approval_status,
        "approval_label": approval_label,
        "submit_btn": submit_btn,
        "hint": dialog_hint,
    });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(audit_file) {
        use std::io::Write;
        let _ = writeln!(f, "{}", rec);
    }
    println!(
        "[group-audit] {} | {} | {} | joined={} | btn={} => {}",
        group_ref,
        meta["title"].as_str().unwrap_or(""),
        meta["privacy"].as_str().unwrap_or(""),
        meta["joined"].as_bool().unwrap_or(false),
        submit_btn,
        approval_label
    );
    Some(rec)
}

/// Quét thụ động danh sách nhóm: phân loại nhóm KHÔNG CẦN DUYỆT + lưu luôn link bài viết ổn (0 đăng bài, 0 like, 0 comment).
async fn do_check_groups(
    profile: &str,
    proxy: &str,
    groups: &[String],
    profile_label: &str,
    audit_file: &str,
    save_file: &str,
) -> Result<(), String> {
    println!(
        "[check-groups] Bắt đầu kiểm tra thụ động {} nhóm (0 đăng bài · 0 like · 0 cmt)...",
        groups.len()
    );
    let sess = launch(profile, proxy).await?;
    if let Err(e) = sess.safety().await {
        sess.close().await;
        return Err(format!("Gặp {e} ngay khi mở Facebook — DỪNG"));
    }
    let mut saved_urls: HashSet<String> = HashSet::new();
    if !save_file.is_empty() {
        if let Ok(raw) = std::fs::read_to_string(save_file) {
            for ln in raw.lines() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(ln) {
                    if let Some(u) = v["post_url"].as_str() {
                        saved_urls.insert(u.to_string());
                    }
                }
            }
        }
    }
    let mut rng = Rng(now_s() ^ 0x9e3779b97f4a7c15);
    let mut ok_no_approval = 0usize;
    let mut total_saved = 0usize;
    for (idx, g) in groups.iter().enumerate() {
        println!("[check-groups] ({}/{}) Mở nhóm '{}'...", idx + 1, groups.len(), g);
        sess.goto_group(g).await;
        if let Err(e) = sess.safety().await {
            sess.close().await;
            return Err(format!("Gặp {e} ở nhóm {g} — DỪNG an toàn"));
        }
        if let Some(rec) = audit_current_group_approval(&sess.page, g, profile_label, audit_file).await {
            if rec["approval_status"].as_str() == Some("khong_can_duyet") {
                ok_no_approval += 1;
            }
        }
        // Tiện lướt 3 nhịp qua ảnh bìa nhóm để lưu link bài viết trực tiếp (/posts/...)
        for _ in 0..3 {
            scroll_feed(&sess.page).await;
            total_saved += collect_good_posts_passive(&sess.page, profile_label, g, save_file, &mut saved_urls).await;
            tokio::time::sleep(Duration::from_secs(rng.range(2, 4))).await;
        }
    }
    sess.close().await;
    println!(
        "[check-groups] HOÀN TẤT sạch: kiểm tra {} nhóm · {} nhóm KHÔNG CẦN DUYỆT · lưu +{} link bài viết ổn",
        groups.len(),
        ok_no_approval,
        total_saved
    );
    Ok(())
}

/// Kịch bản Nuôi Nick + Lướt Thu Thập Link Bài Ổn chuẩn Genlogin (CHỈ lưu link bài ổn, KHÔNG comment!).
async fn do_nurture(
    profile: &str,
    proxy: &str,
    stage: u8,
    minutes: u64,
    save_file: &str,
    audit_file: &str,
    profile_label: &str,
    browse_groups: &[String],
) -> Result<(), String> {
    let mins = minutes.clamp(1, 10);
    println!(
        "[nurture] Bắt đầu lướt chuẩn Genlogin (GĐ{stage} · {mins}p · 0 cmt · lưu bài ổn={})...",
        if save_file.is_empty() { "OFF" } else { save_file }
    );
    let sess = launch(profile, proxy).await?;
    if let Err(e) = sess.safety().await {
        sess.close().await;
        return Err(match e {
            "login" => "Phiên đăng nhập đã hết (login) — dừng an toàn".into(),
            _ => "Phát hiện checkpoint/giới hạn ngay khi mở Newsfeed — DỪNG".into(),
        });
    }

    let mut saved_urls: HashSet<String> = HashSet::new();
    if !save_file.is_empty() {
        if let Ok(raw) = std::fs::read_to_string(save_file) {
            for ln in raw.lines() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(ln) {
                    if let Some(u) = v["post_url"].as_str() {
                        saved_urls.insert(u.to_string());
                    }
                }
            }
        }
    }

    let nurture_seed = now_s()
        ^ ((std::process::id() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        ^ hash_profile_seed(profile)
        ^ hash_profile_seed(profile_label);
    let mut rng = Rng(if nurture_seed == 0 { 0x9e3779b97f4a7c15 } else { nurture_seed });
    let archetype = if stage <= 1 {
        if rng.range(0, 100) < 55 { "pure_feed_reader" } else { "feed_notif_chill" }
    } else {
        pick_nurture_archetype(rng.next())
    };
    let total_secs = mins * 60;
    let jitter_pct = rng.range(0, 16);
    let (feed_secs, group_secs, watch_secs, extra_secs) = match archetype {
        "pure_feed_reader" => (total_secs, 0, 0, 0),
        "watch_heavy" => {
            let f = (total_secs * (18 + jitter_pct)) / 100;
            let w = total_secs.saturating_sub(f);
            (f, 0, w, 0)
        }
        "feed_notif_chill" => {
            let f = (total_secs * (58 + jitter_pct / 2)) / 100;
            let ex = (total_secs * 18) / 100;
            let w = total_secs.saturating_sub(f + ex);
            (f, 0, w, ex)
        }
        "friends_profile_stroll" => {
            let f = (total_secs * (40 + jitter_pct / 2)) / 100;
            let ex = (total_secs * 25) / 100;
            let g = if browse_groups.is_empty() { 0 } else { total_secs.saturating_sub(f + ex) };
            (f + if browse_groups.is_empty() { total_secs.saturating_sub(f + ex) } else { 0 }, g, 0, ex)
        }
        _ => {
            // group_and_search
            let f = (total_secs * (24 + jitter_pct / 2)) / 100;
            let ex = (total_secs * 22) / 100;
            let g = if browse_groups.is_empty() { 0 } else { total_secs.saturating_sub(f + ex) };
            (f, g, if browse_groups.is_empty() { total_secs.saturating_sub(f + ex) } else { 0 }, ex)
        }
    };
    let started = std::time::Instant::now();
    let mut likes_done: u8 = 0;
    let max_likes: u8 = if stage >= 2 && rng.range(0, 100) < 75 { rng.range(1, 3) as u8 } else { 0 };
    let mut total_saved = 0usize;

    // Pha 1: Lướt Newsfeed phi tuyến tính theo đúng kịch bản ngẫu nhiên của phiên
    println!("[nurture] Kịch bản '{archetype}' · Pha Feed ({feed_secs}s · max_likes={max_likes})...");
    let mut step = 0u32;
    while started.elapsed().as_secs() < feed_secs {
        step += 1;
        total_saved += collect_good_posts_passive(&sess.page, profile_label, "Newsfeed", save_file, &mut saved_urls).await;
        human_scroll_step(&sess.page, &mut rng, step > 2).await;
        let pause = if rng.range(0, 100) < 22 {
            rng.range(10, 20)
        } else {
            rng.range(4, 10)
        };
        tokio::time::sleep(Duration::from_secs(pause)).await;
        if stage >= 2 && likes_done < max_likes && step >= 2 && rng.range(0, 99) < 30 {
            let liked = eval_string(
                &sess.page,
                r#"() => {
  const btns = Array.from(document.querySelectorAll('[role="article"] [role="button"][aria-label]'));
  for (const b of btns) {
    const lab = (b.getAttribute('aria-label') || '').trim();
    if (lab !== 'Thích' && lab !== 'Like') continue;
    const art = b.closest('[role="article"]');
    if (!art) continue;
    const txt = (art.innerText || '');
    if (/Được tài trợ|Sponsored/i.test(txt)) continue;
    const rc = b.getBoundingClientRect();
    if (rc.top >= 120 && rc.bottom <= window.innerHeight - 80 && rc.width > 0) {
      b.click();
      return 'ok';
    }
  }
  return '';
}"#,
            )
            .await;
            if liked == "ok" {
                likes_done += 1;
                println!("[nurture] Đã thả Like tự nhiên #{likes_done}/{max_likes} trên Newsfeed");
                tokio::time::sleep(Duration::from_secs(rng.range(5, 11))).await;
            }
        }
        if step % 5 == 0 {
            if let Err(e) = sess.safety().await {
                sess.close().await;
                return Err(format!("Gặp {e} giữa phiên lướt Newsfeed — DỪNG"));
            }
        }
    }

    // Pha phụ đa dạng theo từng kịch bản (Thông báo / Trang cá nhân / Bạn bè / Tìm kiếm đời sống vô hại)
    if extra_secs >= 15 {
        match archetype {
            "feed_notif_chill" => {
                println!("[nurture] Pha phụ: Xem nhẹ Thông báo ({extra_secs}s)...");
                let _ = eval_bool(
                    &sess.page,
                    r#"() => {
  const b = document.querySelector('[aria-label*="Thông báo"], [aria-label*="Notifications"]');
  if (b && b.offsetParent !== null) { b.click(); return true; }
  return false;
}"#,
                )
                .await;
                tokio::time::sleep(Duration::from_secs(extra_secs.min(18))).await;
            }
            "friends_profile_stroll" => {
                let target_u = if rng.range(0, 2) == 0 {
                    "https://www.facebook.com/friends/"
                } else {
                    "https://www.facebook.com/me"
                };
                println!("[nurture] Pha phụ: Ghé {target_u} ({extra_secs}s)...");
                let _ = tokio::time::timeout(Duration::from_secs(35), sess.page.goto(target_u)).await;
                tokio::time::sleep(Duration::from_secs(rng.range(4, 7))).await;
                let ex_start = std::time::Instant::now();
                while ex_start.elapsed().as_secs() < extra_secs {
                    human_scroll_step(&sess.page, &mut rng, false).await;
                    tokio::time::sleep(Duration::from_secs(rng.range(5, 10))).await;
                }
            }
            _ => {
                let q = LIFESTYLE_SEARCH_QUERIES[(rng.next() as usize) % LIFESTYLE_SEARCH_QUERIES.len()];
                let surl = format!("https://www.facebook.com/search/top/?q={q}");
                println!("[nurture] Pha phụ: Đọc tìm kiếm đời sống ({extra_secs}s)...");
                let _ = tokio::time::timeout(Duration::from_secs(35), sess.page.goto(surl.as_str())).await;
                tokio::time::sleep(Duration::from_secs(rng.range(4, 7))).await;
                let ex_start = std::time::Instant::now();
                while ex_start.elapsed().as_secs() < extra_secs {
                    human_scroll_step(&sess.page, &mut rng, true).await;
                    tokio::time::sleep(Duration::from_secs(rng.range(5, 11))).await;
                }
            }
        }
        if let Err(e) = sess.safety().await {
            sess.close().await;
            return Err(format!("Gặp {e} ở pha phụ '{archetype}' — DỪNG"));
        }
    }

    // Pha Nhóm (chỉ chạy ở các kịch bản có Group, xáo trộn thứ tự nhóm từng phiên)
    if !browse_groups.is_empty() && group_secs >= 20 {
        let mut g_order: Vec<String> = browse_groups.to_vec();
        for i in (1..g_order.len()).rev() {
            let j = (rng.next() as usize) % (i + 1);
            g_order.swap(i, j);
        }
        let per_g = (group_secs / g_order.len() as u64).max(15);
        for g in &g_order {
            println!("[nurture] Pha Nhóm: Lướt đọc '{g}' ({per_g}s · CHỈ lưu link bài ổn, 0 like/cmt)...");
            sess.goto_group(g).await;
            if let Err(e) = sess.safety().await {
                sess.close().await;
                return Err(format!("Gặp {e} khi lướt nhóm {g} — DỪNG"));
            }
            let _ = audit_current_group_approval(&sess.page, g, profile_label, audit_file).await;
            let g_start = std::time::Instant::now();
            while g_start.elapsed().as_secs() < per_g {
                human_scroll_step(&sess.page, &mut rng, true).await;
                total_saved += collect_good_posts_passive(&sess.page, profile_label, g, save_file, &mut saved_urls).await;
                tokio::time::sleep(Duration::from_secs(rng.range(4, 8))).await;
            }
        }
    }

    // Pha Watch (chỉ chạy ở kịch bản có Watch, thời lượng & nhịp xem khác nhau từng phiên)
    if watch_secs >= 20 {
        println!("[nurture] Pha Watch: Xem Facebook Watch tự nhiên ({watch_secs}s)...");
        let _ = tokio::time::timeout(Duration::from_secs(40), sess.page.goto("https://www.facebook.com/watch/")).await;
        tokio::time::sleep(Duration::from_secs(rng.range(4, 7))).await;
        let watch_start = std::time::Instant::now();
        while watch_start.elapsed().as_secs() < watch_secs {
            let stay = rng.range(9, 27);
            tokio::time::sleep(Duration::from_secs(stay)).await;
            human_scroll_step(&sess.page, &mut rng, false).await;
        }
    }

    if let Err(e) = sess.safety().await {
        sess.close().await;
        return Err(format!("Gặp {e} cuối phiên lướt — DỪNG"));
    }
    sess.close().await;
    println!(
        "[nurture] HOÀN TẤT sạch 100% (GĐ{stage} · {likes_done} like · 0 cmt · đã lưu +{total_saved} link bài ổn · {}s)",
        started.elapsed().as_secs()
    );
    Ok(())
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let work = PathBuf::from(arg_val(&args, "--work").unwrap_or_else(|| "warm-work".into()));
    std::fs::create_dir_all(&work).unwrap();
    let proxy = arg_val(&args, "--proxy").unwrap_or_default();

    if args.iter().any(|a| a == "--check-groups") {
        let profile = arg_val(&args, "--profile").expect("thiếu --profile");
        let audit_file = arg_val(&args, "--audit-groups-file").unwrap_or_default();
        let save_file = arg_val(&args, "--save-file").unwrap_or_default();
        let profile_label = arg_val(&args, "--profile-label").unwrap_or_else(|| {
            Path::new(&profile).file_name().and_then(|s| s.to_str()).unwrap_or("via").to_string()
        });
        let groups: Vec<String> = arg_val(&args, "--groups-inline")
            .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        if let Err(e) = do_check_groups(&profile, &proxy, &groups, &profile_label, &audit_file, &save_file).await {
            eprintln!("[check-groups] LỖI: {e}");
            std::process::exit(2);
        }
        return;
    }

    if args.iter().any(|a| a == "--nurture") {
        let profile = arg_val(&args, "--profile").expect("thiếu --profile");
        let stage: u8 = arg_val(&args, "--stage").and_then(|v| v.parse().ok()).unwrap_or(1);
        let minutes: u64 = arg_val(&args, "--minutes").and_then(|v| v.parse().ok()).unwrap_or(3);
        let save_file = arg_val(&args, "--save-file").unwrap_or_default();
        let audit_file = arg_val(&args, "--audit-groups-file").unwrap_or_default();
        let profile_label = arg_val(&args, "--profile-label").unwrap_or_else(|| {
            Path::new(&profile).file_name().and_then(|s| s.to_str()).unwrap_or("via").to_string()
        });
        let browse_groups: Vec<String> = arg_val(&args, "--groups-inline")
            .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        if let Err(e) = do_nurture(&profile, &proxy, stage, minutes, &save_file, &audit_file, &profile_label, &browse_groups).await {
            eprintln!("[nurture] LỖI: {e}");
            std::process::exit(2);
        }
        return;
    }

    if args.iter().any(|a| a == "--dump-feed") {
        // DEBUG: mở feed nhóm, chạy đúng JS thu thập của pha plan, in thô kết quả
        let profile = arg_val(&args, "--profile").expect("thiếu --profile");
        let group = arg_val(&args, "--group").expect("thiếu --group");
        let sess = launch(&profile, &proxy).await.expect("launch lỗi");
        if args.iter().any(|a| a == "--chrono") {
            let url = format!("https://www.facebook.com/groups/{group}?sorting_setting=CHRONOLOGICAL");
            let _ = tokio::time::timeout(Duration::from_secs(60), sess.page.goto(url.as_str())).await;
        } else {
            sess.goto_group(&group).await;
        }
        tokio::time::sleep(Duration::from_secs(6)).await;
        let diag = eval_string(
            &sess.page,
            r#"() => {
  const all = Array.from(document.querySelectorAll('[role="article"]'));
  const top = all.filter(a => !a.parentElement.closest('[role="article"]'));
  const noComment = top.filter(a => !((a.getAttribute('aria-label') || '').startsWith('Bình luận')));
  const withKey = noComment.filter(a => Array.from(a.querySelectorAll('a[href]')).some(l => /\/posts\/\d+|story_fbid=\d+/.test(l.getAttribute('href') || '')));
  const withKeyAny = top.filter(a => Array.from(a.querySelectorAll('a[href]')).some(l => /\/posts\/\d+|story_fbid=\d+/.test(l.getAttribute('href') || '')));
  const withMp = top.filter(a => Array.from(a.querySelectorAll('a[href]')).some(l => /multi_permalinks=\d+/.test(l.getAttribute('href') || '')));
  const hasBar = a => Array.from(a.querySelectorAll('[role="button"]')).some(b => { const lab = (b.getAttribute('aria-label') || '').trim(); const txt = (b.innerText || '').trim(); return lab.includes('bài viết của') || lab === 'Chia sẻ' || lab === 'Share' || txt === 'Chia sẻ' || txt === 'Share'; });
  const withBar = withKey.filter(hasBar);
  const withBarAny = withKeyAny.filter(hasBar);
  const barLabels = withKey.slice(0, 3).map(a => Array.from(a.querySelectorAll('[role="button"]')).map(b => (b.getAttribute('aria-label') || (b.innerText || '').trim()).slice(0, 45)).filter(Boolean).slice(0, 10));
  const labels = top.slice(0, 8).map(a => (a.getAttribute('aria-label') || '(không nhãn)').slice(0, 50));
  const detail = noComment.slice(0, 4).map(a => ({
    text: (a.innerText || '').replace(/\s+/g, ' ').slice(0, 90),
    hrefs: Array.from(a.querySelectorAll('a[href]')).slice(0, 6).map(l => (l.getAttribute('href') || '').slice(0, 80))
  }));
  return JSON.stringify({ all: all.length, top: top.length, noComment: noComment.length, withKey: withKey.length, withKeyAny: withKeyAny.length, withMp: withMp.length, withBar: withBar.length, withBarAny: withBarAny.length, labels, barLabels, detail, url: location.href });
}"#,
        )
        .await;
        println!("[dump] DIAG: {diag}");
        for round in 0..8 {
            let posts = collect_posts(&sess.page).await;
            println!("[dump] vòng {round}: {} bài", posts.len());
            for p in &posts {
                println!(
                    "[dump] key={} author={:?} liked={} sponsored={} snip_len={} url={}",
                    p.key,
                    p.author,
                    p.liked,
                    p.sponsored,
                    p.snippet.chars().count(),
                    p.url
                );
            }
            scroll_feed(&sess.page).await;
        }
        sess.close().await;
        return;
    }
    if args.iter().any(|a| a == "--probe") {
        let profile = arg_val(&args, "--profile").expect("thiếu --profile");
        let group = arg_val(&args, "--group").expect("thiếu --group");
        let keys: Vec<String> = arg_val(&args, "--keys")
            .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        let r = if let Some(k) = keys.first() {
            do_probe_post(&profile, &proxy, &group, k).await
        } else {
            do_probe(&profile, &proxy, &group, &keys).await
        };
        if let Err(e) = r {
            eprintln!("[probe] LỖI: {e}");
            std::process::exit(2);
        }
    } else if args.iter().any(|a| a == "--plan") {
        let profile = arg_val(&args, "--profile").expect("thiếu --profile");
        let groups_path = arg_val(&args, "--groups").expect("thiếu --groups (file danh sách nhóm)");
        let groups: Vec<String> = std::fs::read_to_string(&groups_path)
            .expect("không đọc được file nhóm")
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .collect();
        let comments: Vec<String> = match arg_val(&args, "--comments") {
            Some(p) => std::fs::read_to_string(&p)
                .expect("không đọc được file comments")
                .lines()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && !s.starts_with('#'))
                .collect(),
            None => Vec::new(),
        };
        let per_group: usize = arg_val(&args, "--per-group").and_then(|v| v.parse().ok()).unwrap_or(5);
        let max_actions: usize = arg_val(&args, "--max-actions").and_then(|v| v.parse().ok()).unwrap_or(20);
        let ratio: u64 = arg_val(&args, "--comment-ratio").and_then(|v| v.parse().ok()).unwrap_or(60);
        let self_name = arg_val(&args, "--self-name").unwrap_or_default();
        if let Err(e) = do_plan(&profile, &proxy, &groups, &comments, &work, per_group, max_actions, ratio.min(100), &self_name).await {
            eprintln!("[plan] LỖI: {e}");
            std::process::exit(2);
        }
    } else if let Some(plan_path) = arg_val(&args, "--run") {
        let plan: Plan = serde_json::from_str(
            &std::fs::read_to_string(&plan_path).expect("không đọc được file plan"),
        )
        .expect("plan sai định dạng");
        // kế hoạch quá 24h thì không chạy — feed đã đổi, phải lập lại
        if now_s().saturating_sub(plan.created) > 24 * 3600 {
            eprintln!("[run] Kế hoạch đã quá 24h — hãy chạy --plan lại");
            std::process::exit(2);
        }
        match arg_val(&args, "--confirm") {
            Some(c) if c == plan.code => {}
            _ => {
                eprintln!("[run] Thiếu/sai mã duyệt. Mã đúng của kế hoạch này: {} — truyền --confirm <mã> để chạy", plan.code);
                std::process::exit(2);
            }
        }
        let dry_run = args.iter().any(|a| a == "--dry-run");
        let ignore_hours = args.iter().any(|a| a == "--ignore-hours");
        let gap_min: u64 = arg_val(&args, "--gap-min").and_then(|v| v.parse().ok()).unwrap_or(120);
        let gap_max: u64 = arg_val(&args, "--gap-max").and_then(|v| v.parse().ok()).unwrap_or(300);
        let love_ratio: u64 = arg_val(&args, "--love-ratio").and_then(|v| v.parse().ok()).unwrap_or(0);
        let warm_min: u64 = arg_val(&args, "--warm-min").and_then(|v| v.parse().ok()).unwrap_or(0);
        let warm_max: u64 = arg_val(&args, "--warm-max").and_then(|v| v.parse().ok()).unwrap_or(0);
        if let Err(e) = do_run(&plan, &work, &proxy, dry_run, ignore_hours, gap_min, gap_max, love_ratio.min(100), warm_min, warm_max).await {
            eprintln!("[run] LỖI: {e}");
            std::process::exit(2);
        }
    } else {
        eprintln!("Cách dùng:\n  Lập kế hoạch: warm-engage --plan --profile <dir> --groups <file> --comments <file> --work <dir> [--per-group 5] [--max-actions 20] [--comment-ratio 60] [--self-name \"Tên acc\"] [--proxy <url>]\n  Chạy kế hoạch: warm-engage --run <plan.json> --work <dir> --confirm <mã> [--dry-run] [--gap-min 120] [--gap-max 300] [--love-ratio 0-100] [--warm-min <giây>] [--warm-max <giây>] [--proxy <url>]");
        std::process::exit(2);
    }
}
