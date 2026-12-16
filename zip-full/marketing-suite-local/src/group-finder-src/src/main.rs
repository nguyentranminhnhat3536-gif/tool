// group-finder — TÌM NHÓM Facebook theo TỪ KHÓA (chỉ đọc, phục vụ Suite tab "Tìm group").
//
// NGUYÊN TẮC AN TOÀN (theo quy định của user):
// - Tool CHỈ tìm và liệt kê nhóm: mở trang tìm kiếm nhóm của Facebook, cuộn,
//   thu thập tên/URL/số thành viên/trạng thái công khai/đã tham gia.
//   TUYỆT ĐỐI không bấm "Tham gia", không bấm vào nhóm, không tương tác gì.
//   Việc join nhóm là hành động riêng, đi qua luồng duyệt sẵn có (fb-join / warm).
// - Dùng đúng profile + proxy riêng của acc như warm-engage (mỗi acc 1 proxy).
// - Gặp checkpoint / văng đăng nhập ở BẤT KỲ điểm nào → DỪNG TOÀN BỘ, ghi
//   status.json state=dung_checkpoint|dung_het_dang_nhap để panel báo người dùng.
// - Giãn cách giống người giữa các vòng cuộn và giữa các từ khóa; trần cứng
//   --max-per-kw và --max-total.
// - Kết quả ghi tăng dần (results.json + status.json sau mỗi vòng) để panel
//   đọc trực tiếp, chết giữa chừng vẫn còn phần đã tìm được.
use base64::Engine;
use chromiumoxide::cdp::browser_protocol::page::{CaptureScreenshotFormat, CaptureScreenshotParams};
use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ----------------------------- kiểu dữ liệu -----------------------------

#[derive(Clone, Serialize, Deserialize)]
struct GroupHit {
    keyword: String,      // từ khóa đã sinh ra kết quả này (lần đầu thấy)
    group_ref: String,    // id số hoặc slug của nhóm (phần sau /groups/)
    name: String,
    url: String,          // https://www.facebook.com/groups/<ref>
    members_text: String, // nguyên văn, ví dụ "12K thành viên"
    members_est: i64,     // ước lượng số thành viên; -1 = không rõ
    privacy: String,      // "cong_khai" | "rieng_tu" | ""
    joined: bool,         // acc đã là thành viên chưa (chỉ true khi có nhãn rõ)
    join_state: String,   // joined|joinable|pending|unknown (4 mức từ thẻ)
    posts_per_day: i64,   // tần suất bài/ngày từ metadata; -1 = không rõ
}

#[derive(Serialize)]
struct FindStatus {
    state: String, // dang_chay|xong|dung_checkpoint|dung_het_dang_nhap|dung_loi
    keyword: String,
    keyword_idx: usize,
    total_keywords: usize,
    found: usize,
    updated: u64,
    note: String,
}

#[derive(Deserialize)]
struct RawHit {
    group_ref: String,
    name: String,
    text: String, // toàn văn thẻ kết quả (đã rút gọn khoảng trắng), tối đa 300 ký tự
    joined: bool,
    #[serde(default)]
    join_state: String, // joined|joinable|pending|unknown; JS cũ không có → ""
}

// ----------------------------- tiện ích -----------------------------

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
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

fn arg_val(args: &[String], k: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone())
}

/// Ghi file kiểu tmp+rename, tmp mang hậu tố pid để 2 tiến trình lỡ chạy
/// trùng không giẫm file tạm của nhau (bài học F-09).
fn write_atomic(work: &Path, name: &str, content: &str) {
    let tmp = work.join(format!(".{name}.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, content).is_ok() {
        let _ = std::fs::rename(&tmp, work.join(name));
    }
}

fn write_status(work: &Path, st: &FindStatus) {
    if let Ok(s) = serde_json::to_string_pretty(st) {
        write_atomic(work, "status.json", &s);
    }
}

fn write_results(work: &Path, hits: &[GroupHit]) {
    if let Ok(s) = serde_json::to_string_pretty(hits) {
        write_atomic(work, "results.json", &s);
    }
    // groups.txt — 1 ref/dòng, sẵn sàng nối vào danh sách nhóm của warm/crawler
    let mut refs = String::new();
    for h in hits {
        refs.push_str(&h.group_ref);
        refs.push('\n');
    }
    write_atomic(work, "groups.txt", &refs);
    // results.csv cho người dùng tải về
    let mut csv = String::from("keyword,group_ref,name,members_est,members_text,privacy,joined,join_state,posts_per_day,url\n");
    for h in hits {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            csv_cell(&h.keyword),
            csv_cell(&h.group_ref),
            csv_cell(&h.name),
            h.members_est,
            csv_cell(&h.members_text),
            csv_cell(&h.privacy),
            h.joined,
            csv_cell(&h.join_state),
            h.posts_per_day,
            csv_cell(&h.url)
        ));
    }
    write_atomic(work, "results.csv", &csv);
}

/// Như write_results nhưng KHÔNG ghi khi danh sách rỗng: một lượt tìm ra
/// 0 nhóm (từ khóa hẹp, hoặc trang bất thường bị chặn muộn) không được
/// phép xóa kết quả tốt của lượt trước (bài học stage5 29/11: lượt acc3
/// 0 nhóm đã ghi đè results.json 14 nhóm của acc4).
fn write_results_guarded(work: &Path, hits: &[GroupHit]) {
    if !hits.is_empty() {
        write_results(work, hits);
    }
}

fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Ước lượng số thành viên từ nguyên văn thẻ kết quả.
/// Bắt mọi dạng: "12K thành viên", "1.2K members", "1,5 nghìn thành viên",
/// "2 triệu thành viên", "1,234 members", "1.234 thành viên", "850 thành viên".
/// Trả (giá trị, nguyên văn đoạn số) hoặc (-1, "") nếu không thấy.
fn parse_members(text: &str) -> (i64, String) {
    let lower = text.to_lowercase();
    // Thu MỌI vị trí anchor rồi thử từ vị trí CUỐI ngược về đầu: metadata
    // "… · 25K thành viên" luôn nằm SAU tên nhóm, mà tên nhóm có thể tự chứa
    // cụm "<số> thành viên" (vd "Nhóm 100 thành viên sáng lập · 25K thành
    // viên") — lấy vị trí đầu tiên sẽ bắt nhầm số trong tên (bài học M14).
    let mut positions: Vec<usize> = Vec::new();
    for anchor in ["thành viên", "members", "member"] {
        let mut from = 0usize;
        while let Some(pos) = lower[from..].find(anchor).map(|p| p + from) {
            positions.push(pos);
            from = pos + anchor.len();
        }
    }
    positions.sort_unstable();
    positions.dedup();
    for pos in positions.iter().rev() {
        // nhìn ngược tối đa 16 ký tự trước anchor để tìm cụm số
        let start = lower[..*pos].char_indices().rev().nth(15).map(|(i, _)| i).unwrap_or(0);
        let before = &lower[start..*pos];
        if let Some((val, seg)) = parse_number_tail(before) {
            // Khôi phục hoa/thường gốc cho đoạn số ("12K" thay vì "12k"):
            // seg là hậu tố liên tục của phần text gốc ngay trước anchor;
            // chỉ dùng khi khớp seg hạ thường tuyệt đối (bài học F-10).
            let seg = if lower.len() == text.len() && text.is_char_boundary(*pos) {
                // bỏ cả dấu '+' trang trí ("10K+ thành viên") khỏi đuôi trước anchor
                let pre = text[..*pos].trim_end().trim_end_matches('+').trim_end();
                let n = seg.chars().count();
                let orig: String = {
                    let cs: Vec<char> = pre.chars().collect();
                    let from = cs.len().saturating_sub(n);
                    cs[from..].iter().collect()
                };
                if orig.to_lowercase() == seg {
                    orig
                } else {
                    seg
                }
            } else {
                seg
            };
            return (val, seg);
        }
    }
    (-1, String::new())
}

/// Tìm cụm số ở CUỐI chuỗi `s` (ngay trước anchor), kèm hậu tố K/M/nghìn/triệu nếu có.
fn parse_number_tail(s: &str) -> Option<(i64, String)> {
    let s = s.trim_end();
    if s.is_empty() {
        return None;
    }
    // dấu '+' trang trí sau số ("10K+ thành viên") — bóc trước khi quét (M21)
    let s = match s.strip_suffix('+') {
        Some(t) => t.trim_end(),
        None => s,
    };
    if s.is_empty() {
        return None;
    }
    // hậu tố chữ đứng sau số: "nghìn" | "triệu" | "ngàn" (xử lý trước vì là từ riêng)
    let lower = s.to_lowercase();
    for (word, mult) in [("nghìn", 1_000f64), ("ngàn", 1_000f64), ("triệu", 1_000_000f64)] {
        if let Some(tail) = lower.strip_suffix(word) {
            let tail = tail.trim_end();
            if let Some((num, raw)) = scan_number(tail) {
                return Some((((num * mult) as i64), format!("{raw} {word}")));
            }
        }
    }
    // hậu tố K/M dính liền số
    let last = s.chars().last()?;
    if last == 'K' || last == 'k' || last == 'M' || last == 'm' {
        let mult = if last == 'K' || last == 'k' { 1_000f64 } else { 1_000_000f64 };
        let body = &s[..s.len() - 1];
        if let Some((num, raw)) = scan_number(body.trim_end()) {
            return Some(((num * mult) as i64, format!("{raw}{last}")));
        }
        return None;
    }
    // số thuần (có thể có dấu phân cách nghìn kiểu 1,234 / 1.234)
    let (num, raw) = scan_number(s)?;
    Some((num as i64, raw))
}

/// Quét ngược từ cuối chuỗi để lấy cụm ký tự số [0-9.,] dài nhất, rồi hiểu giá trị:
/// - có hậu tố chữ/scale ở ngoài (K/nghìn...) → dấu , hoặc . là thập phân
/// - số thuần dạng 1.234 / 1,234 (3 số sau dấu) → dấu phân cách nghìn, bỏ dấu
fn scan_number(s: &str) -> Option<(f64, String)> {
    let mut end = s.len();
    while end > 0 {
        let c = s[..end].chars().last()?;
        if c.is_ascii_digit() || c == '.' || c == ',' {
            end -= c.len_utf8();
        } else {
            break;
        }
    }
    let raw = &s[end..];
    if raw.is_empty() || !raw.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // dạng phân cách nghìn: \d{1,3}([.,]\d{3})+
    let parts: Vec<&str> = raw.split(['.', ',']).collect();
    let is_thousands = parts.len() > 1
        && parts[0].len() <= 3
        && parts[1..].iter().all(|p| p.len() == 3)
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()));
    let val: f64 = if is_thousands {
        raw.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?
    } else {
        raw.replace(',', ".").parse().ok()?
    };
    Some((val, raw.to_string()))
}

fn parse_privacy(text: &str) -> String {
    let lower = text.to_lowercase();
    // Chỉ xét đoạn TRƯỚC cụm số thành viên (nhãn riêng tư/công khai nằm trong
    // dòng metadata "Công khai · 734K thành viên", đứng trước số) để từ ngữ
    // trong tên/mô tả nhóm không lấn nhãn thật (bài học P08).
    let mut seg_end = lower.len();
    for anchor in ["thành viên", "members"] {
        let mut from = 0usize;
        while let Some(pos) = lower[from..].find(anchor).map(|p| p + from) {
            seg_end = pos; // vòng lặp giữ vị trí anchor CUỐI cùng
            from = pos + anchor.len();
        }
    }
    let mut seg = lower[..seg_end].trim_end().to_string();
    // cắt bỏ cụm số + dấu "·" ngay trước anchor, nhãn nằm ngay trước đó
    while let Some(c) = seg.chars().last() {
        if c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | 'k' | 'm' | '·' | ' ') {
            seg.pop();
        } else {
            break;
        }
    }
    // xoá phủ định để "không riêng tư" không bị đọc thành "riêng tư"
    let seg = seg
        .replace("không riêng tư", "")
        .replace("không phải riêng tư", "")
        .replace("not private", "");
    // ưu tiên xét 48 ký tự cuối đoạn (nơi nhãn thật đứng), rồi mới cả đoạn
    let tail_start = seg.char_indices().rev().nth(47).map(|(i, _)| i).unwrap_or(0);
    let tail = &seg[tail_start..];
    for zone in [tail, seg.as_str()] {
        if zone.contains("riêng tư") || zone.contains("private") {
            return "rieng_tu".to_string();
        }
        if zone.contains("công khai") || zone.contains("public") {
            return "cong_khai".to_string();
        }
    }
    String::new()
}

/// Tần suất đăng bài/ngày từ dòng metadata ("90+ bài viết/ngày",
/// "10+ posts a day"). Trả -1 nếu không thấy. Dùng để nhận diện nhóm chết
/// (nhiều thành viên nhưng <1 bài/ngày) ở tầng lọc sau thu thập.
fn parse_posts_per_day(text: &str) -> i64 {
    let lower = text.to_lowercase();
    for anchor in ["bài viết/ngày", "posts a day", "posts per day", "post a day"] {
        if let Some(pos) = lower.find(anchor) {
            let start = lower[..pos].char_indices().rev().nth(11).map(|(i, _)| i).unwrap_or(0);
            let before = lower[start..pos].trim_end().trim_end_matches('+').trim_end();
            if let Some((num, _)) = scan_number(before) {
                return num as i64;
            }
        }
    }
    -1
}

// ----------------------------- proxy relay -----------------------------
// (giống fb-group-crawler / warm-engage) Chromium không dùng được proxy
// http://user:pass@ trực tiếp → relay TCP ở 127.0.0.1 chèn Proxy-Authorization.
// Trả về "127.0.0.1:<port>"; proxy không có đăng nhập → None (dùng thẳng).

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

// Cổng an toàn — cùng bản với warm-engage.
const JS_SAFETY: &str = r#"() => {
  const t = (document.body ? document.body.innerText : '').slice(0, 6000);
  const url = location.href;
  const loginForm = !!document.querySelector('input[name="email"]') && !!document.querySelector('input[name="pass"]');
  const checkpoint = url.includes('/checkpoint') || /xác minh danh tính|verify your identity|Chúng tôi đã giới hạn|temporarily blocked|Bạn đang bị hạn chế|không thể đăng bài|không thể bình luận/i.test(t);
  return JSON.stringify({ loginForm, checkpoint });
}"#;

// Thu thập thẻ kết quả trên trang tìm kiếm nhóm.
// Chiến lược: mọi anchor href chứa /groups/<ref> → leo lên tổ tiên tới khi
// innerText nhắc "thành viên|member" (thẻ kết quả luôn ghi số thành viên)
// hoặc text đủ dài. Tên nhóm = text dài nhất trong các anchor cùng ref.
// Trạng thái đã tham gia đọc từ nút "Đã tham gia|Joined" trong thẻ.
const JS_COLLECT_GROUPS: &str = r#"() => {
  const SKIP = new Set(['feed','discover','yourgroups','joins','create','search','browse','groups','saved','notifications']);
  const JOINED = new Set(['Đã tham gia', 'Joined', 'Xem nhóm', 'View group']);
  const JOINABLE = new Set(['Tham gia', 'Join', 'Tham gia nhóm', 'Join group']);
  const PENDING = new Set(['Hủy yêu cầu', 'Đã gửi yêu cầu', 'Cancel request', 'Request sent', 'Chờ duyệt']);
  // cắt theo code point — slice() thường cắt theo UTF-16, cắt giữa emoji sẽ
  // sinh surrogate cụt làm hỏng JSON, mất cả vòng kết quả (bài học F-01)
  const cut = (s, n) => Array.from(s).slice(0, n).join('');
  const root = document.querySelector('[role="main"]') || document.body;
  // Chỉ anchor CANONICAL /groups/<ref>[/] mới được công nhận — loại
  // /posts/, /members/, /user/, /media/ (hết hit ảo + hết lấy tên từ link bài).
  const canonRef = (a) => {
    const h = a.getAttribute('href') || '';
    const m = h.match(/\/groups\/([^/?#]+)\/?(?:[?#]|$)/);
    if (!m) return '';
    let ref = m[1];
    try { ref = decodeURIComponent(ref); } catch (e) {}
    return SKIP.has(ref) ? '' : ref;
  };
  const anchors = Array.from(root.querySelectorAll('a[href*="/groups/"]'));
  const byRef = new Map();
  for (const a of anchors) {
    const ref = canonRef(a);
    if (!ref) continue;
    if (!byRef.has(ref)) byRef.set(ref, []);
    byRef.get(ref).push(a);
  }
  const refsIn = (el) => {
    const s = new Set();
    for (const a of el.querySelectorAll('a[href*="/groups/"]')) {
      const r = canonRef(a);
      if (r) s.add(r);
    }
    return s;
  };
  const hasMembers = (el) => /thành viên|member/i.test(el.innerText || '');
  const out = [];
  for (const [ref, list] of byRef) {
    // Chọn thẻ: leo từ anchor đầu tiên, chỉ nhận tổ tiên (1) có chữ số thành
    // viên và (2) KHÔNG chứa anchor canonical của nhóm KHÁC — thà thiếu
    // metadata còn hơn lấy metadata của nhóm kề (bài học N1).
    let card = null;
    let el = list[0];
    const art = list[0].closest('[role="article"]');
    const limit = art || root;
    while (el && el !== limit) {
      el = el.parentElement;
      if (!el) break;
      if (hasMembers(el)) {
        const others = refsIn(el);
        others.delete(ref);
        if (others.size === 0) { card = el; break; }
      }
      if (el === limit) break;
    }
    if (!card && art && refsIn(art).size === 1 && hasMembers(art)) card = art;
    if (!card) card = list[0].parentElement;
    const text = card ? (card.innerText || '').replace(/\s+/g, ' ').trim() : '';
    // Tên: chỉ xét anchor canonical của đúng nhóm này trong thẻ; ưu tiên ứng
    // viên là TIỀN TỐ của text thẻ (dòng đầu card = tên nhóm), lấy ngắn nhất;
    // fallback: ứng viên đầu tiên theo thứ tự DOM (bài học T1).
    let name = '';
    if (card) {
      const cands = Array.from(card.querySelectorAll('a[href*="/groups/"]'))
        .filter(a => canonRef(a) === ref)
        .map(a => (a.innerText || '').trim())
        .filter(t => t && !JOINABLE.has(t) && !JOINED.has(t) && !PENDING.has(t));
      const prefixes = cands.filter(t => text.startsWith(t));
      if (prefixes.length) name = prefixes.sort((x, y) => x.length - y.length)[0];
      else if (cands.length) name = cands[0];
    }
    if (!name && text) name = cut(text.split('·')[0].trim(), 120);
    // Trạng thái tham gia 4 mức. joined (bool) chỉ true khi có NHÃN rõ ràng;
    // "mất nút Join" KHÔNG còn được suy thành đã tham gia (false-positive
    // vĩnh viễn qua OR ở các vòng trước — bài học N3) mà thành 'unknown'.
    let join_state = 'unknown';
    if (card) {
      const btns = Array.from(card.querySelectorAll('[role="button"], a'));
      for (const b of btns) {
        const t = (b.innerText || '').trim() || (b.getAttribute('aria-label') || '').trim();
        if (JOINED.has(t)) { join_state = 'joined'; break; }
        if (JOINABLE.has(t)) join_state = 'joinable';
        else if (PENDING.has(t) && join_state === 'unknown') join_state = 'pending';
      }
    }
    out.push({ group_ref: ref, name, text: cut(text, 300), joined: join_state === 'joined', join_state });
  }
  return JSON.stringify(out);
}"#;

// Thăm dò nhanh tính bình thường của trang tìm kiếm (dùng trong do_search).
const JS_PROBE: &str = r#"() => {
  const a = document.querySelectorAll('a[href*="/groups/"]').length;
  const b = document.body ? (document.body.innerText || '').length : 0;
  return JSON.stringify({ anchors: a, bodyLen: b });
}"#;

// Chẩn đoán trang tìm kiếm (chế độ --dump-search): đếm anchor, mẫu thẻ thô.
const JS_DIAG_SEARCH: &str = r#"() => {
  const SKIP = new Set(['feed','discover','yourgroups','joins','create','search','browse','groups','saved','notifications']);
  const anchors = Array.from(document.querySelectorAll('a[href*="/groups/"]'));
  const refsAll = new Set(), refsCanon = new Set();
  for (const a of anchors) {
    const h = a.getAttribute('href') || '';
    const m = h.match(/\/groups\/([^/?#]+)/);
    if (m) refsAll.add(m[1]);
    const c = h.match(/\/groups\/([^/?#]+)\/?(?:[?#]|$)/);
    if (c && !SKIP.has(c[1])) refsCanon.add(c[1]);
  }
  const body = (document.body ? document.body.innerText : '').replace(/\s+/g, ' ').slice(0, 400);
  const arts = Array.from(document.querySelectorAll('[role="article"]'));
  const cards = arts.slice(0, 3).map(c => (c.innerText || '').replace(/\s+/g, ' ').slice(0, 220));
  return JSON.stringify({ url: location.href, anchors: anchors.length, uniqueRefs: refsAll.size, uniqueRefsCanon: refsCanon.size, articles: arts.length, body, cards });
}"#;

fn genlogin_guard_call(cmd: &str, payload: serde_json::Value) -> Option<serde_json::Value> {
    let app_dir = std::env::var("APP_DIR").unwrap_or_else(|_| "/home/ethan/marketing-suite".into());
    let script = format!("{app_dir}/genlogin_guard.py");
    if !std::path::Path::new(&script).exists() {
        return None;
    }
    let out = std::process::Command::new("python3")
        .arg(&script)
        .arg(cmd)
        .arg(payload.to_string())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

struct Session {
    browser: Browser,
    handler_task: tokio::task::JoinHandle<()>,
    page: chromiumoxide::Page,
    profile_dir: String,
    auto_clear_cache: bool,
}

async fn launch(profile: &str, proxy: &str) -> Result<Session, String> {
    let gl = genlogin_guard_call(
        "launch_bundle",
        serde_json::json!({ "profile_dir": profile, "proxy": proxy }),
    );
    if let Some(ref b) = gl {
        if b.get("ok").and_then(|v| v.as_bool()) == Some(false) {
            let reason = b.get("error").and_then(|v| v.as_str()).unwrap_or("Proxy chết (pre-flight)");
            return Err(format!("Chặn mở Chrome để bảo vệ IP: {reason}"));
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
    let auto_clear_cache = gl.as_ref().and_then(|b| b.get("auto_clear_cache_on_close")).and_then(|v| v.as_bool()).unwrap_or(true);
    if let Some(s) = gl.as_ref().and_then(|b| b.get("summary")).and_then(|v| v.as_str()) {
        println!("[antidetect] {s}");
    }

    let mut cfg = BrowserConfig::builder()
        .with_head()
        .user_data_dir(profile)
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
    let config = cfg.build().map_err(|e| format!("browser config: {e}"))?;
    let (mut browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| format!("Không mở được trình duyệt: {e}"))?;
    let h = tokio::spawn(async move { while let Some(_) = handler.next().await {} });
    // Mở about:blank -> áp Antidetect lớp 2 + Client Hints Windows TRƯỚC khi chạm facebook.com!
    let page = browser
        .new_page("about:blank")
        .await
        .map_err(|e| format!("Không tạo được tab: {e}"))?;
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
    tokio::time::sleep(Duration::from_secs(6)).await;
    Ok(Session { browser, handler_task: h, page, profile_dir: profile.to_string(), auto_clear_cache })
}

impl Session {
    async fn close(mut self) {
        let _ = self.browser.close().await;
        self.handler_task.abort();
        tokio::time::sleep(Duration::from_millis(600)).await;
        if self.auto_clear_cache && !self.profile_dir.is_empty() {
            let _ = genlogin_guard_call("cache_clear", serde_json::json!({ "profile_dir": self.profile_dir }));
        }
    }
    /// Ok(()) = an toàn; Err("login") = hết phiên; Err("checkpoint") = bị chặn;
    /// Err("unknown") = KHÔNG đọc được trạng thái trang (evaluate lỗi/timeout,
    /// trang trắng) — cũng phải DỪNG, tuyệt đối không coi là an toàn
    /// (cổng an toàn fail-open là bài học rà soát 29/11).
    async fn safety(&self) -> Result<(), &'static str> {
        let raw = eval_string(&self.page, JS_SAFETY).await;
        if raw.trim().is_empty() {
            return Err("unknown");
        }
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => return Err("unknown"),
        };
        if v["loginForm"].as_bool().unwrap_or(false) {
            return Err("login");
        }
        if v["checkpoint"].as_bool().unwrap_or(false) {
            return Err("checkpoint");
        }
        Ok(())
    }
}

/// None = evaluate lỗi/timeout/JSON hỏng — KHÁC với "trang hết nhóm thật"
/// (bài học F-07: nuốt lỗi thành mảng rỗng làm stall dừng oan từ khóa).
async fn collect_groups(page: &chromiumoxide::Page) -> Option<Vec<RawHit>> {
    let raw = eval_string(page, JS_COLLECT_GROUPS).await;
    if raw.trim().is_empty() {
        return None;
    }
    serde_json::from_str(&raw).ok()
}

async fn scroll_page(page: &chromiumoxide::Page) {
    // Bước cuộn ~0.9× màn hình: DOM bị ảo hóa, bước 1.8× có thể nhảy qua cả
    // một dải thẻ chưa từng xuất hiện trong DOM ở bất kỳ vòng nào (T3).
    let _ = eval_bool(
        page,
        "() => { window.scrollBy(0, Math.floor(window.innerHeight * 0.9)); return true; }",
    )
    .await;
}

// ----------------------------- pha tìm kiếm -----------------------------

fn hit_from_raw(keyword: &str, raw: &RawHit) -> GroupHit {
    let (est, seg) = parse_members(&raw.text);
    let members_text = if seg.is_empty() {
        String::new()
    } else if seg.contains(' ') {
        seg // đã gồm từ scale kiểu "1,5 nghìn"
    } else if raw.text.to_lowercase().contains("thành viên") {
        format!("{seg} thành viên")
    } else {
        format!("{seg} members")
    };
    let join_state = if raw.join_state.is_empty() {
        if raw.joined { "joined".to_string() } else { "unknown".to_string() }
    } else {
        raw.join_state.clone()
    };
    GroupHit {
        keyword: keyword.to_string(),
        group_ref: raw.group_ref.clone(),
        name: raw.name.clone(),
        url: format!("https://www.facebook.com/groups/{}", raw.group_ref),
        members_text,
        members_est: est,
        privacy: parse_privacy(&raw.text),
        joined: join_state == "joined",
        join_state,
        posts_per_day: parse_posts_per_day(&raw.text),
    }
}

/// Độ chắc của trạng thái tham gia: nhãn rõ ràng thắng suy luận yếu hơn,
/// để vòng sau có quyền SỬA trạng thái sai của vòng trước (không OR cứng).
fn join_rank(state: &str) -> u8 {
    match state {
        "joined" => 3,
        "joinable" => 2,
        "pending" => 1,
        _ => 0,
    }
}

/// Gộp 1 kết quả thô vào map theo TỪNG TRƯỜNG: chỉ lấy giá trị mới khi nó
/// giàu hơn ở chính trường đó (bài học F-05 — thay toàn cục làm mất
/// privacy/tên); keyword giữ của lần đầu thấy.
fn merge_hit(map: &mut HashMap<String, GroupHit>, keyword: &str, raw: &RawHit) {
    let new = hit_from_raw(keyword, raw);
    match map.get_mut(&raw.group_ref) {
        None => {
            map.insert(raw.group_ref.clone(), new);
        }
        Some(old) => {
            if new.members_est >= 0 && old.members_est < 0 {
                old.members_est = new.members_est;
                old.members_text = new.members_text.clone();
            }
            if new.name.len() > old.name.len() {
                old.name = new.name.clone();
            }
            if old.privacy.is_empty() && !new.privacy.is_empty() {
                old.privacy = new.privacy.clone();
            }
            if new.posts_per_day >= 0 && old.posts_per_day < 0 {
                old.posts_per_day = new.posts_per_day;
            }
            if join_rank(&new.join_state) > join_rank(&old.join_state) {
                old.join_state = new.join_state.clone();
                old.joined = new.joined;
            }
        }
    }
}

fn sorted_hits(map: &HashMap<String, GroupHit>) -> Vec<GroupHit> {
    let mut v: Vec<GroupHit> = map.values().cloned().collect();
    v.sort_by(|a, b| b.members_est.cmp(&a.members_est).then(a.name.cmp(&b.name)));
    v
}

/// Ánh xạ mã lỗi cổng an toàn → trạng thái dừng cho panel.
fn stop_state(e: &str) -> &'static str {
    match e {
        "login" => "dung_het_dang_nhap",
        "checkpoint" => "dung_checkpoint",
        _ => "dung_loi",
    }
}

/// Bộ lọc "chỉ nhóm công khai" của chính trang search FB, dựng sẵn phía
/// server (khóa public_groups có bằng chứng từ tool đang chạy thật —
/// xem review/filter-quality.md). Thêm vào URL bằng &filters=<base64>.
const PUBLIC_FILTERS_B64: &str = "eyJwdWJsaWNfZ3JvdXBzOjAiOiJ7XCJuYW1lXCI6XCJwdWJsaWNfZ3JvdXBzXCIsXCJhcmdzXCI6XCJcIn0ifQ";

#[allow(clippy::too_many_arguments)]
async fn do_search(
    profile: &str,
    proxy: &str,
    keywords: &[String],
    work: &Path,
    max_per_kw: usize,
    max_total: usize,
    scrolls: usize,
    public_only: bool,
) -> Result<(), String> {
    let mut rng = Rng(now_s() ^ 0x51ab_77c3_9e37_79b9);
    let mut status = FindStatus {
        state: "dang_chay".into(),
        keyword: String::new(),
        keyword_idx: 0,
        total_keywords: keywords.len(),
        found: 0,
        updated: now_s(),
        note: String::new(),
    };
    // Ghi status NGAY trước khi mở phiên: nếu launch thất bại (vd profile bị
    // khóa bởi tool khác đang chạy cùng acc) panel vẫn thấy trạng thái của
    // lượt này thay vì dữ liệu cũ của lượt trước (bài học rà soát 3.2).
    status.note = "Đang mở phiên trình duyệt...".into();
    write_status(work, &status);
    let sess = match launch(profile, proxy).await {
        Ok(s) => s,
        Err(e) => {
            status.state = "dung_loi".into();
            status.note = format!("Mở phiên thất bại (profile bị khóa hoặc lỗi trình duyệt): {e}");
            status.updated = now_s();
            write_status(work, &status);
            return Err(status.note.clone());
        }
    };
    if let Err(e) = sess.safety().await {
        status.state = stop_state(e).into();
        status.note = format!("Cổng an toàn chặn ngay khi mở phiên: {e}");
        status.updated = now_s();
        write_status(work, &status);
        screenshot(&sess.page, &work.join("dung.png")).await;
        sess.close().await;
        return Err(status.note.clone());
    }

    let mut map: HashMap<String, GroupHit> = HashMap::new();
    'keywords: for (ki, kw) in keywords.iter().enumerate() {
        status.keyword = kw.clone();
        status.keyword_idx = ki + 1;
        status.updated = now_s();
        write_status(work, &status);
        println!("[find] từ khóa {}/{}: {kw}", ki + 1, keywords.len());
        let url = if public_only {
            format!(
                "https://www.facebook.com/search/groups?q={}&filters={}",
                url_encode(kw),
                url_encode(PUBLIC_FILTERS_B64)
            )
        } else {
            format!("https://www.facebook.com/search/groups?q={}", url_encode(kw))
        };
        let _ = tokio::time::timeout(Duration::from_secs(60), sess.page.goto(url.as_str())).await;
        tokio::time::sleep(Duration::from_secs(7)).await;
        if let Err(e) = sess.safety().await {
            status.state = stop_state(e).into();
            status.note = format!("Cổng an toàn chặn ở từ khóa '{kw}': {e}");
            status.updated = now_s();
            write_status(work, &status);
            write_results_guarded(work, &sorted_hits(&map));
            screenshot(&sess.page, &work.join("dung.png")).await;
            sess.close().await;
            return Err(status.note.clone());
        }
        // Kiểm tra trang "bình thường": phiên chết/bị gắn cờ có thể nhận
        // trang "Not Found" trơ trọi (0 anchor nhóm, body vài ký tự) mà
        // cổng an toàn KHÔNG bắt được (không có form login, không có dấu
        // checkpoint) — acc3 tối 29/11 bị đúng kiểu này và engine đã báo
        // "xong, 0 nhóm" giả. Trang tìm kiếm thật, kể cả khi từ khóa
        // không có kết quả, luôn có giao diện đầy đủ (body dài).
        let probe_raw = eval_string(&sess.page, JS_PROBE).await;
        if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&probe_raw) {
            let anchors = probe["anchors"].as_u64().unwrap_or(u64::MAX);
            let body_len = probe["bodyLen"].as_u64().unwrap_or(u64::MAX);
            if anchors == 0 && body_len < 200 {
                status.state = "dung_loi".into();
                status.note = format!("Trang tìm kiếm bất thường ở từ khóa '{kw}': 0 liên kết nhóm, nội dung trang chỉ {body_len} ký tự (kiểu trang 'Not Found'). Phiên đăng nhập của acc có thể đã chết hoặc bị hạn chế — kiểm tra acc trước khi chạy lại.");
                status.updated = now_s();
                write_status(work, &status);
                write_results_guarded(work, &sorted_hits(&map));
                screenshot(&sess.page, &work.join("dung.png")).await;
                sess.close().await;
                return Err(status.note.clone());
            }
        }
        let mut per_kw: HashMap<String, ()> = HashMap::new();
        let mut stall = 0usize;
        for round in 0..=scrolls {
            let raws = match collect_groups(&sess.page).await {
                Some(r) => r,
                None => {
                    // Evaluate lỗi/timeout ≠ hết nhóm: chờ, kiểm tra cổng an
                    // toàn, rồi thử lại vòng này mà KHÔNG tăng bộ đếm stall.
                    println!("[find] '{kw}' vòng {round}: không đọc được trang (evaluate lỗi) — chờ 5s, kiểm tra an toàn rồi thử lại");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    if let Err(e) = sess.safety().await {
                        status.state = stop_state(e).into();
                        status.note = format!("Cổng an toàn chặn giữa lượt '{kw}': {e}");
                        status.updated = now_s();
                        write_status(work, &status);
                        write_results_guarded(work, &sorted_hits(&map));
                        screenshot(&sess.page, &work.join("dung.png")).await;
                        sess.close().await;
                        return Err(status.note.clone());
                    }
                    continue;
                }
            };
            let mut new_here = 0usize;
            for r in &raws {
                // new_here = ref lần đầu thấy TRONG từ khóa này (bất kể đã có
                // ở từ khóa trước) — stall và trần per-kw phản ánh đúng việc
                // trang còn nạp thẻ mới hay không (bài học F-04).
                if !per_kw.contains_key(&r.group_ref) {
                    new_here += 1;
                }
                per_kw.insert(r.group_ref.clone(), ());
                merge_hit(&mut map, kw, r);
            }
            println!("[find] '{kw}' vòng {round}: +{new_here} nhóm mới (tổng {})", map.len());
            status.found = map.len();
            status.updated = now_s();
            write_status(work, &status);
            write_results_guarded(work, &sorted_hits(&map));
            if per_kw.len() >= max_per_kw || map.len() >= max_total {
                println!("[find] '{kw}' chạm trần (per-kw {} / tổng {})", per_kw.len(), map.len());
                break;
            }
            if new_here == 0 {
                stall += 1;
                if stall >= 2 {
                    println!("[find] '{kw}' hết kết quả mới sau {round} vòng cuộn");
                    break;
                }
            } else {
                stall = 0;
            }
            if round == scrolls {
                break;
            }
            scroll_page(&sess.page).await;
            tokio::time::sleep(Duration::from_millis(rng.range(3200, 5200))).await;
            // Cổng an toàn kiểm tra MỖI vòng (trước đây mỗi 3 vòng): cùng với
            // safety() fail-closed, checkpoint giữa lượt không thể lọt qua
            // để rồi bị kết luận là "xong" (BLOCKER của QA trưởng).
            if let Err(e) = sess.safety().await {
                status.state = stop_state(e).into();
                status.note = format!("Cổng an toàn chặn giữa lượt '{kw}': {e}");
                status.updated = now_s();
                write_status(work, &status);
                write_results_guarded(work, &sorted_hits(&map));
                screenshot(&sess.page, &work.join("dung.png")).await;
                sess.close().await;
                return Err(status.note.clone());
            }
        }
        if map.len() >= max_total {
            println!("[find] chạm trần tổng {max_total} nhóm — dừng");
            break 'keywords;
        }
        if ki + 1 < keywords.len() {
            let nap = rng.range(20, 45);
            println!("[find] nghỉ {nap}s trước từ khóa tiếp theo");
            tokio::time::sleep(Duration::from_secs(nap)).await;
        }
    }

    let hits = sorted_hits(&map);
    write_results_guarded(work, &hits);
    status.state = "xong".into();
    status.found = hits.len();
    status.updated = now_s();
    status.note = if hits.is_empty() {
        format!("Tìm xong {} từ khóa, 0 nhóm — giữ nguyên kết quả của lượt trước (nếu có)", keywords.len())
    } else {
        format!("Tìm xong {} từ khóa, {} nhóm", keywords.len(), hits.len())
    };
    write_status(work, &status);
    println!("[find] XONG: {} nhóm từ {} từ khóa", hits.len(), keywords.len());
    sess.close().await;
    Ok(())
}

async fn do_dump_search(profile: &str, proxy: &str, keyword: &str, work: &Path) -> Result<(), String> {
    let sess = launch(profile, proxy).await?;
    // Chế độ chẩn đoán cũng phải tôn trọng cổng an toàn tuyệt đối: gặp
    // checkpoint/hết phiên/không đọc được trang → DỪNG, không chạy tiếp
    // (bài học rà soát 1.2 — trước đây chỉ in rồi vẫn cuộn tiếp).
    match sess.safety().await {
        Ok(()) => println!("[dump] cổng an toàn: OK"),
        Err(e) => {
            println!("[dump] cổng an toàn CHẶN: {e} — dừng chẩn đoán");
            sess.close().await;
            return Err(format!("cổng an toàn chặn: {e}"));
        }
    }
    let url = format!("https://www.facebook.com/search/groups?q={}", url_encode(keyword));
    let _ = tokio::time::timeout(Duration::from_secs(60), sess.page.goto(url.as_str())).await;
    tokio::time::sleep(Duration::from_secs(8)).await;
    if let Err(e) = sess.safety().await {
        println!("[dump] cổng an toàn CHẶN sau khi mở trang tìm kiếm: {e} — dừng chẩn đoán");
        sess.close().await;
        return Err(format!("cổng an toàn chặn sau goto: {e}"));
    }
    let diag = eval_string(&sess.page, JS_DIAG_SEARCH).await;
    println!("[dump] DIAG: {diag}");
    // collect_groups trả Option (None = evaluate lỗi) — chế độ chẩn đoán ghi
    // rõ rồi coi như 0 nhóm, không panic (bài học build stage1 29/11: sót
    // unwrap ở đây làm hỏng cả 7 lỗi biên dịch đầu tiên trên VPS).
    let raws = match collect_groups(&sess.page).await {
        Some(r) => r,
        None => {
            println!("[dump] collect vòng 0: evaluate lỗi (None) — coi như 0 nhóm");
            Vec::new()
        }
    };
    println!("[dump] collect vòng 0: {} nhóm", raws.len());
    for r in &raws {
        let (est, _) = parse_members(&r.text);
        println!("[dump] ref={} joined={} members_est={} name={:?} text={:?}", r.group_ref, r.joined, est, r.name, r.text);
    }
    screenshot(&sess.page, &work.join("dump.png")).await;
    scroll_page(&sess.page).await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    let raws2 = match collect_groups(&sess.page).await {
        Some(r) => r,
        None => {
            println!("[dump] collect sau 1 cuộn: evaluate lỗi (None) — coi như 0 nhóm");
            Vec::new()
        }
    };
    println!("[dump] collect sau 1 cuộn: {} nhóm", raws2.len());
    sess.close().await;
    Ok(())
}

// ----------------------------- main -----------------------------

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let work = PathBuf::from(arg_val(&args, "--work").unwrap_or_else(|| "group-finder-work".into()));
    if let Err(e) = std::fs::create_dir_all(&work) {
        eprintln!("[main] Không tạo được thư mục làm việc {}: {e}", work.display());
        std::process::exit(2);
    }
    let proxy = arg_val(&args, "--proxy").unwrap_or_default();
    let Some(profile) = arg_val(&args, "--profile") else {
        eprintln!("[main] Thiếu --profile");
        std::process::exit(2);
    };

    let mut keywords: Vec<String> = Vec::new();
    if let Some(kw) = arg_val(&args, "--keywords") {
        keywords.extend(kw.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
    }
    if let Some(path) = arg_val(&args, "--keywords-file") {
        if let Ok(content) = std::fs::read_to_string(&path) {
            keywords.extend(
                content
                    .lines()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && !s.starts_with('#')),
            );
        }
    }

    if args.iter().any(|a| a == "--dump-search") {
        let kw = keywords.first().cloned().unwrap_or_else(|| "thiết kế website".to_string());
        if let Err(e) = do_dump_search(&profile, &proxy, &kw, &work).await {
            eprintln!("[dump] LỖI: {e}");
            std::process::exit(2);
        }
        return;
    }

    // khử trùng từ khóa (giữ thứ tự, không phân biệt hoa thường) — tránh tìm
    // lại cùng một từ khóa tốn thêm lượt cuộn vô ích (bài học F-13)
    {
        let mut seen = std::collections::HashSet::new();
        keywords.retain(|k| seen.insert(k.to_lowercase()));
    }

    if keywords.is_empty() {
        eprintln!("Cách dùng:\n  group-finder --profile <dir> --keywords \"từ khóa 1,từ khóa 2\" --work <dir> [--max-per-kw 40] [--max-total 200] [--scrolls 8] [--public-only] [--proxy <url>]\n  group-finder --profile <dir> --keywords-file <file> --work <dir> [...]\n  Chẩn đoán: group-finder --dump-search --profile <dir> --keywords \"từ khóa\" --work <dir>");
        std::process::exit(2);
    }
    let max_per_kw: usize = arg_val(&args, "--max-per-kw").and_then(|v| v.parse().ok()).unwrap_or(40);
    let max_total: usize = arg_val(&args, "--max-total").and_then(|v| v.parse().ok()).unwrap_or(200);
    let scrolls: usize = arg_val(&args, "--scrolls").and_then(|v| v.parse().ok()).unwrap_or(8);
    let public_only = args.iter().any(|a| a == "--public-only");

    // Khóa liên tiến trình theo work dir: 2 lượt tìm trùng nhau sẽ giẫm
    // status/results của nhau (pgrep ở panel chỉ là lớp chặn phụ). Lock cũ
    // hơn 2 giờ coi là rác của tiến trình đã chết → dọn và chạy tiếp.
    let lock_path = work.join("run.lock");
    let lock_fresh = std::fs::metadata(&lock_path)
        .and_then(|m| m.modified())
        .map(|t| t.elapsed().map(|d| d.as_secs() < 7200).unwrap_or(false))
        .unwrap_or(false);
    if lock_fresh {
        let st = FindStatus {
            state: "dung_loi".into(),
            keyword: String::new(),
            keyword_idx: 0,
            total_keywords: keywords.len(),
            found: 0,
            updated: now_s(),
            note: "Đang có một lượt tìm khác đang chạy trên cùng thư mục — lượt này bị từ chối (run.lock)".into(),
        };
        write_status(&work, &st);
        eprintln!("[find] LỖI: {}", st.note);
        std::process::exit(2);
    }
    let _ = std::fs::remove_file(&lock_path);
    let _ = std::fs::write(&lock_path, format!("pid {}\n", std::process::id()));
    let result = do_search(&profile, &proxy, &keywords, &work, max_per_kw, max_total, scrolls, public_only).await;
    let _ = std::fs::remove_file(&lock_path);
    if let Err(e) = result {
        eprintln!("[find] LỖI: {e}");
        std::process::exit(2);
    }
}
