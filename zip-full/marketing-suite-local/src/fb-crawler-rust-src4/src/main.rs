// fb-group-crawler — cào BÀI VIẾT + THÀNH VIÊN của một nhóm Facebook bằng Rust (CDP).
// Trần cấu hình: 10.000 bài / 100.000 thành viên mỗi lần chạy cho một nhóm.
// Dữ liệu được gom theo từng mẻ cuộn và ghi dồn xuống đĩa ngay (JSONL) nên cuộn ảo của
// Facebook không làm mất bài cũ, ngắt giữa chừng vẫn giữ được phần đã cào, chạy lại
// với --resume sẽ nối tiếp. Tốc độ đo thật và in ra theo phút; Facebook cấp dữ liệu
// theo mẻ cuộn nên tốc độ thực tế phụ thuộc nhóm + đường truyền, tool in số thật.
// Có module lọc data (--filter): từ khóa gồm/loại trừ (không dấu), trích SĐT/Zalo,
// preset sẵn "heysoft" để lọc bài khách cần làm web/app/phần mềm, và preset "heybay"
// (module heybay.rs) để lọc lead B2B du học/XKLĐ/định cư Châu Âu có chấm hạng A/B/C.
mod heybay;

use chromiumoxide::{Browser, BrowserConfig};
use futures::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;
use std::time::{Duration, Instant};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct PublicComment {
    comment_id: String,
    author: String,
    author_link: String,
    text: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct PostRec {
    author: String,
    author_link: String,
    link: String,
    text: String,
    scraped_at: String,
    // Gợi ý thời gian lấy từ aria-label của link mốc giờ trong DOM (thường là ngày
    // tuyệt đối kiểu "10 Tháng 11 lúc 15:24") — nguồn tuổi bài dự phòng khi mốc
    // tương đối không nằm trong 200 ký tự đầu của text. Rỗng với bài cào trước v6.
    time_hint: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    public_comments: Vec<PublicComment>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct MemberLink {
    #[serde(skip_serializing_if = "String::is_empty")]
    uid: String,
    url: String,
    name: String,
    sub: String, // dòng mô tả phụ dưới tên trong danh sách thành viên (nơi làm việc, giới thiệu ngắn...)
}

fn extract_numeric_uid(url: &str) -> String {
    let raw = url.trim();
    if raw.is_empty() {
        return String::new();
    }
    if raw.len() >= 6 && raw.len() <= 20 && raw.bytes().all(|b| b.is_ascii_digit()) {
        return raw.to_string();
    }
    // profile.php?id=<UID>
    if let Some(idx) = raw.find("id=") {
        let rest = &raw[idx + 3..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 6 && digits.len() <= 20 {
            return digits;
        }
    }
    // /groups/<gid>/user/<UID> or facebook.com/<UID>
    let clean = raw.split('?').next().unwrap_or(raw).trim_end_matches('/');
    let parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty()).collect();
    if let Some(pos) = parts.iter().position(|&p| p == "user") {
        if let Some(&cand) = parts.get(pos + 1) {
            if cand.len() >= 6 && cand.len() <= 20 && cand.bytes().all(|b| b.is_ascii_digit()) {
                return cand.to_string();
            }
        }
    }
    if let Some(&last) = parts.last() {
        if !parts.iter().any(|&p| p == "groups" || p == "posts" || p == "permalink")
            && last.len() >= 6
            && last.len() <= 20
            && last.bytes().all(|b| b.is_ascii_digit())
        {
            return last.to_string();
        }
    }
    String::new()
}

fn member_dedup_key(m: &MemberLink) -> String {
    if !m.uid.is_empty() {
        format!("uid:{}", m.uid)
    } else {
        let u = extract_numeric_uid(&m.url);
        if !u.is_empty() {
            format!("uid:{u}")
        } else {
            m.url.clone()
        }
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct LeadRec {
    author: String,
    author_link: String,
    link: String,
    contacts: Vec<String>,
    matched: Vec<String>,
    text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    tier: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    category: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    age_label: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    emails: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    websites: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    zalo_url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    opening_script: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct FilterCfg {
    include_any: Vec<String>,
    exclude_any: Vec<String>,
    require_contact: bool,
    min_len: usize,
    /// Bật quy tắc "ý định mua theo khoảng cách từ" (buyer_intent_near) khi khớp cụm nguyên văn trượt.
    #[serde(default)]
    proximity_include: bool,
    /// Chỉ giữ bài trong vòng N ngày (mốc thời gian tương đối ở đầu bài). None = không lọc tuổi.
    #[serde(default)]
    fresh_days: Option<u32>,
    /// Bật cổng chặn seller: blocklist UID + bài trích dẫn/bình luận + quảng cáo markdown.
    #[serde(default)]
    seller_block: bool,
}

fn heysoft_filter() -> FilterCfg {
    FilterCfg {
        // v3 Precision Buyer-vs-Seller (27/11): CHỈ giữ câu nhu cầu thật của khách muốn thuê/làm.
        // Đã bổ sung cụm B2B bị lọt/bị giết oan (Odoo Enterprise, AI Agent, Website công ty, Megastory, AppSheet)
        // và tách sạch mọi mẫu seller/backlink/seeder/game-cheat/bài tập sinh viên.
        include_any: [
            "can lam web", "can lam website", "can thiet ke web", "can thue lam web",
            "thue lam website", "can lam app", "can lam phan mem", "can viet phan mem",
            "can lam landing page", "muon lam website", "muon lam web", "muon lam app",
            "muon thiet ke website", "can don vi lam web", "can ben lam website",
            "can nguoi lam web", "co ai lam web", "ai lam website", "ai lam web",
            "tim don vi lam web", "tim ben lam website", "dang tim ben lam web",
            "dang tim don vi lam web", "dang tim nguoi lam web",
            "nho lam web", "nho lam website", "co nhu cau lam web", "co nhu cau lam website",
            "bao gia lam web", "bao gia website",
            "lam web bao nhieu", "lam website bao nhieu", "lam app bao nhieu",
            "lam web o dau", "lam website o dau",
            // Mở rộng B2B: ERP / Odoo / AI / Automation / App / Shopify / WordPress / RFP
            "can trien khai odoo", "trien khai odoo", "tim chuyen gia odoo", "can don vi code erp", "can lam erp",
            "trien khai erp", "can tim nguoi code", "can thue code", "thue chay code",
            "tim dev lam", "tim dev code", "can tim dev",
            "can tao 1 web", "can tao web", "muon tao web", "muon lam trang web", "muon lam trang wed",
            "can thiet ke trang web", "can thiet ke 1 trang web", "can lam chatbot",
            "tong dai ai", "tich hop thanh toan",
            "tim don vi thiet ke", "don vi thiet ke web", "viet code web", "can tim don vi", "can don vi thiet ke", "can don vi xay dung",
            "tim doi tac phat trien", "tim kiem cong ty phan mem",
            "xin bao gia web", "xin bao gia website", "xin bao gia app", "xin bao gia lam web", "xin bao gia thiet ke web",
            "can lam megastory", "hoan thien google appsheet", "hoan thien phan dang ky",
            "can tim nguoi ho tro toc do", "can trien khai web", "can trien khai app", "can trien khai erp", "can trien khai he thong", "tim ben thiet ke", "tim doi thiet ke",
            "tim nguoi viet phan mem", "tim nguoi code web", "tim nguoi code app",
            "looking for odoo", "need odoo developer", "looking to hire", "need someone to build",
        ].iter().map(|s| s.to_string()).collect(),
        exclude_any: [
            // 1. Lời chào bán / tự nhận làm (token-safe, không dính "để nhận", "xem demo", "tìm freelancer nhận thiết kế")
            "ben minh nhan", "ben em nhan", "minh nhan ", "em nhan ",
            "team em nhan", "team minh nhan", "team seo nhan", "con nguon luc de nhan",
            "dich vu thiet ke", "chuyen thiet ke web", "nhan chinh sua",
            "nhan soan", "nhan chuyen", "nhan seo",
            "cung cap dich vu", "toi cung cap", "chung toi cung cap", "ben em cung cap",
            "ben em chuyen", "ben minh thiet ke web", "ben minh thiet ke website", "ben minh thiet ke app", "ben em thiet ke", "ben em nhe", "ib ben minh nhe", "lien he ben minh nhe",
            "minh chuyen lam", "chuyen lam website", "nhan minh tu van", "giai phap thiet ke",
            "em ben", "ib e tu van", "ib e nhe", "ib e nha", " em demo",
            "chuong trinh uu dai", "uu dai dac biet", "uu dai cuoi thang", "sapo fnb",
            "may in bill", "tang them 2 nam", "tang them 1 nam", "combo pro",
            // 2. Quảng cáo khuyến mãi / bảng giá / SaaS / hosting / bán source
            "gia re nhat", "khuyen mai khung", "khuyen mai soc", "uu dai khuyen mai", "khuyen mai thang", "mien phi", "gia chi tu", "chi tu ", "chi phi tu",
            "tron goi chi", "lam web tron goi", "thiet ke web tron goi", "thiet ke website tron goi", "khong coc", "ko coc", "gia linh hoat",
            "demo trong ngay", "ban giao trong ngay", "ban giao nhanh",
            "bao tri mien phi", "bao hanh tron doi", "ho tro 24/7",
            "tang hosting", "tang ten mien", "tang domain", "goi co ban", "goi nang cao",
            "ban template", "kho giao dien", "share mien phi", "mau web dung san",
            "thiet ke website cho moi nganh", "gia tu", "bo suu tap giao dien",
            "nha cung cap ten mien", "mat bao", "dau tu website ngay hom nay",
            "can website lam gi", "kick off du an", "lam moi website tu",
            "vi sao khach hang", "khach hang sapo", "nhom chuyen ve lam website",
            "chiet khau cao cho nguoi gioi thieu", "tim kiem cong su", "moi doanh nghiep tham du",
            // 3. SEO Backlink / Guest Post / Tool affiliate / Seeding review giả
            "dich vu seo", "seo off-page", "guest post", "backlink", "linkbuilding",
            "cong cu ban nen thu", "tham khao thu", "co the tham khao", "co the tim hieu",
            "vua lam xong web o day", "tung lam website o day", "tham khao anh ben duoi",
            "minh co kinh nghiem lam", "anh em vao test", "nho con claude code",
            // 4. Seller câu khách ngôi 2/3 & CTA bán hàng
            "cskh", "inbox em tu van", "ib em tu van", "ib em nhe", "ib em nha", "can tu van ib em", "can lam web ib em", "bao gia nhe", "lien he em", "ben em co", "ben e co",
            "inbox em nha", "dang can thiet ke website chuyen nghiep", "gui ban thong tin zalo",
            "ghe ben minh", "ib hoac", "tag e vao", "ban can lam web gi",
            "de lai binh luan", "inbox nhe", "ib nhe", "inbox ngay", "nhan tin ngay",
            "de lai sdt", "ai dang can", "ai can lam web", "ai can website", "ban nao dang can",
            "ban dang tim kiem", "ban muon cai thien", "ban muon lam website", "ban muon so huu",
            "ban can thi nhan", "thay co can thi nhan", "can thi nhan", "can thi ib",
            "can thi inbox", "can thi lien he", "thi lien he admin", "lien he admin",
            "thi ib minh", "thi inbox minh", "ib minh tu van", "inbox minh tu van",
            "cac bac can lam", "ae can tool", "ai dang muon lam website", "co bac nao dang tim cho lam",
            "b nao can", "ban nao can", "bac nao can", "anh chi can lam web",
            // 5. Tuyển dụng HR, tuyển Freelancer / Part-time / Team dài hạn / JD (lệnh user 27/11)
            "tuyen dung", "tuyen nhan vien", "tuyen lap trinh vien", "tuyen nhan su",
            "viec lam", "ung tuyen", "tim dong doi", "thu nhap up to",
            "nam kinh nghiem", "offer canh tranh", "benefits", "bhxh", "gui cv", "nop cv",
            "luong cung", "thu viec",
            "tim freelancer", "tuyen freelancer", "freelance / part-time", "freelance/part-time",
            "part-time", "part time", "full-time", "full time", "remote-project",
            "tim team hoac freelancer", "team hoac freelancer", "tim team lam", "muon tim team",
            "tim mot ban designer", "tim 1 ban designer", "tim ban designer",
            "link portfolio", "gui kem portfolio", "uu tien ung vien", "ung vien",
            "co kn lap trinh full stack", "kinh nghiem lap trinh full stack",
            "mo ta cong viec", "hinh thuc lam viec", "tuyen ctv", "tim ctv",
            // Nhờ test app miễn phí / dev khoe game / sale hẹn lịch demo ERP
            "ho tro test app", "test app androi", "test app android", "test ung dung",
            "minh moi hoan thien con web", "moi hoan thien con web", "web game",
            "chay thang tren trinh duyet", "em xin lich hen", "xin lich hen demo",
            "demo ngay phan mem", "bac nao dang lam", "factory ai",
            // 6. Bài tập sinh viên / tự học / tìm gia sư
            "do an", "tieu luan", "gia hssv", "tai chinh hssv", "bai tap lon", "bai tap mon",
            "bai tap tren lop", "de an mon", "nhom sinh vien", "em la sinh vien", "luan van",
            "bai cuoi ki", "bai cuoi ky", "du an sinh vien", "em muon hoc de tao",
            "bat dau hoc tu dau", "can nguoi day", "tim nguoi day", "dao tao mmo", "ban khoa hoc", "mo khoa hoc", "khoa hoc lap trinh", "khoa hoc seo", "khoa hoc mmo",
            // 7. Rác phi doanh nghiệp: hack/cheat game, cờ bạc, thuê web đặt banner/GA, tool tiêu dùng lẻ
            "thanh ly", "ai thue lam web", "lam web nua",
            "hitclub", "sunwin", "go88", "kich ban", "cay game", "tool game", "game wed",
            "dich vu game", "delta force", "diablo", "tai xiu", "no hu", "box phone", "boxx phone",
            "thue web co traffic", "dat banner quang cao", "web co ga tot", "dat quang cao",
            "tool dich phim", "tool tai video", "tool tao video ai", "tha hieu ung", "qua tiktok",
            "test app 14 ngay", "chay luot tai cho app", "phan mem lam nhac", "chi dung ca nhan",
            "chay quang cao lau dai", "dang bai + san pham len web",
        ].iter().map(|s| s.to_string()).collect(),
        require_contact: false,
        min_len: 24,
        proximity_include: true,
        fresh_days: Some(3),
        seller_block: true,
    }
}

struct Args {
    profile: String,
    group: String,
    mode: String,
    max_posts: usize,
    max_members: usize,
    out_dir: String,
    scroll_delay_ms: u64,
    max_age_days: i64,
    max_minutes: u64,
    filter: Option<FilterCfg>,
    filter_kind: String,
    state_path: String,
    blocklist_path: String,
    resume: bool,
    fresh: bool, // --fresh: bỏ qua watermark cũ để quét đầy đủ toàn bộ bài mới trong khung ngày
    proxy: String,
    join: bool,
    filter_files: Vec<String>,
}

fn parse_args() -> Result<Args, String> {
    let argv: Vec<String> = std::env::args().collect();
    let mut a = Args {
        profile: String::new(),
        group: String::new(),
        mode: "posts".to_string(),
        max_posts: 10_000,
        max_members: 100_000,
        out_dir: "out".to_string(),
        scroll_delay_ms: 900,
        max_age_days: -1,
        max_minutes: 180,
        filter: None,
        filter_kind: String::new(),
        state_path: String::new(),
        blocklist_path: String::new(),
        resume: false,
        fresh: false,
        proxy: String::new(),
        join: false,
        filter_files: Vec::new(),
    };
    let mut filter_name = String::new();
    let mut i = 1;
    while i < argv.len() {
        let v = argv.get(i + 1).cloned().unwrap_or_default();
        match argv[i].as_str() {
            "--profile" => { a.profile = v; i += 2; }
            "--group" => { a.group = v; i += 2; }
            "--mode" => { a.mode = v; i += 2; }
            "--proxy" => { a.proxy = v.to_string(); i += 2; }
            "--max-posts" => { a.max_posts = v.parse().map_err(|_| "max-posts sai")?; i += 2; }
            "--max-members" => { a.max_members = v.parse().map_err(|_| "max-members sai")?; i += 2; }
            "--out" => { a.out_dir = v; i += 2; }
            "--scroll-delay-ms" => { a.scroll_delay_ms = v.parse().map_err(|_| "delay sai")?; i += 2; }
            "--max-age-days" => { a.max_age_days = v.parse().map_err(|_| "max-age-days sai")?; i += 2; }
            "--max-minutes" => { a.max_minutes = v.parse().map_err(|_| "max-minutes sai")?; i += 2; }
            "--filter" => { filter_name = v; i += 2; }
            "--state" => { a.state_path = v; i += 2; }
            "--seller-blocklist" => { a.blocklist_path = v; i += 2; }
            "--resume" => { a.resume = true; i += 1; }
            "--fresh" => { a.fresh = true; i += 1; }
            "--join" => { a.join = true; i += 1; }
            "--filter-file" => { a.filter_files.push(v); i += 2; }
            "-h" | "--help" => return Err("usage".into()),
            other => return Err(format!("tham số lạ: {other}")),
        }
    }
    if a.filter_files.is_empty() && (a.profile.is_empty() || a.group.is_empty()) { return Err("usage".into()); }
    if a.mode == "both" { a.mode = "all".to_string(); } // Suite gửi "both", crawler hiểu "all"
    if a.max_posts > 10_000 { a.max_posts = 10_000; }
    if a.max_members > 100_000 { a.max_members = 100_000; }
    if !filter_name.is_empty() {
        if filter_name == "heysoft" {
            a.filter = Some(heysoft_filter());
        } else if filter_name == "heybay" {
            a.filter_kind = "heybay".to_string();
        } else {
            let raw = std::fs::read_to_string(&filter_name).map_err(|_| format!("không đọc được file lọc {filter_name}"))?;
            a.filter = Some(serde_json::from_str(&raw).map_err(|e| format!("file lọc sai JSON: {e}"))?);
        }
    }
    if a.max_age_days >= 0 {
        if let Some(ref mut f) = a.filter {
            f.fresh_days = Some(a.max_age_days as u32);
        }
    }
    Ok(a)
}

fn usage() -> &'static str {
    "Cách dùng: fb-group-crawler --profile <user-data-dir> --group <url|id nhóm> [--mode posts|members|all] [--max-posts 10000] [--max-members 100000] [--filter heysoft|heybay|<file.json>] [--out out] [--scroll-delay-ms 900] [--max-minutes 180] [--resume]"
}

fn group_base(group: &str) -> String {
    let g = group.trim().trim_end_matches('/');
    if g.starts_with("http") {
        g.trim_end_matches("/members").to_string()
    } else {
        // ID số hoặc SLUG CHỮ TRẦN đều là định danh nhóm — phải bọc thành URL
        // đầy đủ. Trước đây slug trần bị trả nguyên văn, page.goto("chushopmebe")
        // treo 30 giây rồi "Request timed out" (chế độ join đã vá riêng ở v7b,
        // chế độ cào thì chưa — đây là gốc của các lượt cào sâu slug thất bại).
        format!("https://www.facebook.com/groups/{}", g.trim_end_matches("/members"))
    }
}

fn now_unix() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("unix:{secs}")
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else { s.to_string() }
}

/// Bỏ dấu tiếng Việt + thường hoá để so từ khóa
pub(crate) fn strip_vn(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let c = match ch {
            'à'|'á'|'ạ'|'ả'|'ã'|'â'|'ầ'|'ấ'|'ậ'|'ẩ'|'ẫ'|'ă'|'ằ'|'ắ'|'ặ'|'ẳ'|'ẵ'|'À'|'Á'|'Ạ'|'Ả'|'Ã'|'Â'|'Ầ'|'Ấ'|'Ậ'|'Ẩ'|'Ẫ'|'Ă'|'Ằ'|'Ắ'|'Ặ'|'Ẳ'|'Ẵ' => 'a',
            'è'|'é'|'ẹ'|'ẻ'|'ẽ'|'ê'|'ề'|'ế'|'ệ'|'ể'|'ễ'|'È'|'É'|'Ẹ'|'Ẻ'|'Ẽ'|'Ê'|'Ề'|'Ế'|'Ệ'|'Ể'|'Ễ' => 'e',
            'ì'|'í'|'ị'|'ỉ'|'ĩ'|'Ì'|'Í'|'Ị'|'Ỉ'|'Ĩ' => 'i',
            'ò'|'ó'|'ọ'|'ỏ'|'õ'|'ô'|'ồ'|'ố'|'ộ'|'ổ'|'ỗ'|'ơ'|'ờ'|'ớ'|'ợ'|'ở'|'ỡ'|'Ò'|'Ó'|'Ọ'|'Ỏ'|'Õ'|'Ô'|'Ồ'|'Ố'|'Ộ'|'Ổ'|'Ỗ'|'Ơ'|'Ờ'|'Ớ'|'Ợ'|'Ở'|'Ỡ' => 'o',
            'ù'|'ú'|'ụ'|'ủ'|'ũ'|'ư'|'ừ'|'ứ'|'ự'|'ử'|'ữ'|'Ù'|'Ú'|'Ụ'|'Ủ'|'Ũ'|'Ư'|'Ừ'|'Ứ'|'Ự'|'Ử'|'Ữ' => 'u',
            'ỳ'|'ý'|'ỵ'|'ỷ'|'ỹ'|'Ỳ'|'Ý'|'Ỵ'|'Ỷ'|'Ỹ' => 'y',
            'đ'|'Đ' => 'd',
            _ => ch.to_ascii_lowercase(),
        };
        out.push(c);
    }
    out
}

fn extract_contacts(text: &str, re: &Regex) -> Vec<String> {
    let squashed: String = text.chars().filter(|c| !c.is_whitespace() && *c != '.' && *c != '-').collect();
    let mut found = Vec::new();
    for cap in re.find_iter(&squashed) {
        let m = cap.as_str().to_string();
        if !found.contains(&m) { found.push(m); }
    }
    found
}

/// Ý định mua theo khoảng cách từ: một từ ý định (cần/muốn/tìm/nhờ/đang) xuất hiện
/// trong vòng 5 từ TRƯỚC một từ sản phẩm (web/website/wed/app/landing).
/// Bắt câu người mua thật viết tự nhiên mà khớp cụm nguyên văn bỏ sót, ví dụ
/// "cần thiết kế 1 website" (số chen giữa) hay "muốn làm trang wed" (sai chính tả).
/// Seller đội lốt vẫn bị chặn ở exclude_any + cổng giọng seller phía sau.
fn buyer_intent_near(norm: &str) -> bool {
    const INTENT: &[&str] = &["can", "muon", "tim", "thue", "seeking", "looking", "hire"];
    // Bỏ "seo" và "bot" trần khỏi PRODUCT để tránh khớp spam backlink/SEO; giữ các sản phẩm công nghệ cốt lõi
    const PRODUCT: &[&str] = &[
        "web", "website", "wed", "app", "landing", "ladipage", "erp", "crm", "hrm", "pos",
        "odoo", "chatbot", "automation", "n8n", "tool", "wordpress", "shopify", "appsheet",
    ];
    // Chủ ngữ ngôi 2/3 trước từ ý định ("bạn cần", "anh chị muốn", "ae cần", "ai cần", "doanh nghiệp cần") → giọng seller câu khách!
    const AUDIENCE_SUBJ: &[&str] = &[
        "ban", "anh", "chi", "ac", "ae", "bac", "shop", "nghiep", "khach", "hang",
        "ai", "nao", "thay", "co", "nhung", "cac", "sep", "chu", "nguoi",
    ];
    fn clean(w: &str) -> &str {
        w.trim_matches(|c: char| !c.is_alphanumeric())
    }
    let toks: Vec<&str> = norm.split_whitespace().collect();
    let mut product_at: Vec<usize> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let cw = clean(t);
        if PRODUCT.contains(&cw) {
            if cw == "app" && i > 0 && toks[i - 1].ends_with('.') { continue; }
            product_at.push(i);
        }
        if cw == "mem" && i > 0 && clean(toks[i - 1]) == "phan" { product_at.push(i); }
        if cw == "dung" && i > 0 && clean(toks[i - 1]) == "ung" { product_at.push(i); }
        if cw == "thong" && i > 0 && clean(toks[i - 1]) == "he" { product_at.push(i); }
        if cw == "ai" && i > 0 && matches!(clean(toks[i - 1]), "con" | "dai" | "code" | "lam") { product_at.push(i); }
        if cw == "agent" && i > 0 && clean(toks[i - 1]) == "ai" { product_at.push(i); }
    }
    for i in product_at {
        let from = i.saturating_sub(9);
        for j in from..i {
            let w = clean(toks[j]);
            if INTENT.contains(&w) {
                if w == "thue" && j > 0 && clean(toks[j - 1]) == "cho" { continue; }
                // Bỏ qua nếu là câu hỏi/móc câu ngôi 2-3 ("bạn muốn...", "bác nào cần...", "doanh nghiệp cần...")
                if j > 0 {
                    let prev1 = clean(toks[j - 1]);
                    let prev2 = if j >= 2 { clean(toks[j - 2]) } else { "" };
                    let is_1st = matches!(prev1, "minh" | "em" | "e" | "toi" | "dang" | "cung")
                        && !matches!(prev2, "ban" | "chi" | "anh" | "ai" | "nao" | "bac");
                    if !is_1st && (AUDIENCE_SUBJ.contains(&prev1) || (prev1 == "dang" && AUDIENCE_SUBJ.contains(&prev2))) {
                        continue;
                    }
                    // "nhưng cần giữ nguyên..." trong câu hỏi tu từ của seller
                    if prev1 == "nhung" && j + 1 < toks.len() && clean(toks[j + 1]) == "giu" {
                        continue;
                    }
                }
                return true;
            }
            if w == "nhu" && j + 1 < toks.len() && clean(toks[j + 1]) == "cau" {
                let prev1 = if j > 0 { clean(toks[j - 1]) } else { "" };
                let prev2 = if j >= 2 { clean(toks[j - 2]) } else { "" };
                if matches!(prev2, "ban" | "chi" | "anh" | "khach" | "ai") || prev1 == "theo" {
                    continue;
                }
                return true;
            }
        }
    }
    false
}

/// Phát hiện cấu trúc câu TỰ NHẬN LÀM / CUNG CẤP DỊCH VỤ của seller:
/// (mình/em/bên em/bên mình/team/tôi/chúng tôi) + <=4 từ + (nhận/chuyên/cung cấp) + hành động làm dịch vụ.
fn has_first_person_seller_offer(body: &str) -> bool {
    let btrim = body.trim_start_matches(|c: char| !c.is_alphanumeric());
    if btrim.starts_with("nhan lam") || btrim.starts_with("nhan thiet ke") || btrim.starts_with("nhan code")
        || btrim.starts_with("nhan viet") || btrim.starts_with("nhan trien khai") || btrim.starts_with("nhan xay dung")
        || btrim.starts_with("chuyen thiet ke") || btrim.starts_with("chuyen nhan") || btrim.starts_with("chuyen lam")
    {
        return true;
    }
    let toks: Vec<&str> = body
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    for i in 0..toks.len() {
        let is_self = matches!(toks[i], "minh" | "em" | "e" | "toi" | "team" | "studio" | "agency")
            || (toks[i] == "toi" && i > 0 && toks[i - 1] == "chung");
        if !is_self {
            continue;
        }
        // Bỏ qua khi trước đó là "ai nhận", "bên nào nhận", "tìm người nhận" (giọng khách hỏi!)
        if i > 0 && matches!(toks[i - 1], "ai" | "nao" | "nguoi" | "don" | "vi") {
            continue;
        }
        let end = (i + 6).min(toks.len());
        for j in (i + 1)..end {
            let w = toks[j];
            if w == "nhan" && j + 1 < toks.len() {
                let nxt = toks[j + 1];
                if matches!(
                    nxt,
                    "lam" | "thiet" | "code" | "viet" | "build" | "xay" | "trien"
                        | "chay" | "sua" | "fix" | "chinh" | "toi" | "seo" | "nang"
                        | "du" | "job" | "them" | "soan" | "chuyen" | "tu" | "thau"
                ) {
                    return true;
                }
            }
            if w == "chuyen" && j + 1 < toks.len() {
                let nxt = toks[j + 1];
                if matches!(nxt, "thiet" | "lam" | "nhan" | "lap" | "phat" | "trien" | "xay" | "tu" | "seo" | "code") {
                    return true;
                }
            }
            if w == "cung" && j + 1 < toks.len() && toks[j + 1] == "cap" {
                return true;
            }
        }
    }
    false
}

/// Xác nhận bài viết mang giọng KHÁCH MUA B2B rõ ràng (ngôi 1 nêu nhu cầu tìm đối tác/báo giá).
fn has_strong_buyer_voice(body: &str) -> bool {
    const STRONG: &[&str] = &[
        "minh can", "minh dang can", "minh muon", "minh dang muon", "minh dang tim",
        "em can", "em dang can", "e can", "e dang can", "em muon", "e muon", "em dang tim",
        "ben minh can", "ben minh dang can", "ben minh dang tim", "ben minh muon",
        "cong ty minh can", "cty minh can", "chung toi dang tim", "toi can",
        "can tim don vi", "can don vi", "tim don vi thiet ke", "tim doi tac phat trien",
        "tim chuyen gia", "can tim ben", "can tim doi",
        "can tim nguoi", "can nguoi lam", "can nguoi code", "can 1 ban", "can mot ban",
        "cho em xin bao gia", "cho minh xin bao gia", "xin bao gia",
        "ai lam duoc", "co don vi nao", "co ben nao", "co ai nhan", "ben nao lam",
        "looking for", "need someone to build", "need odoo developer",
    ];
    STRONG.iter().any(|k| body.contains(k))
}

fn enrich_lead_metadata(lead: &mut LeadRec, post_time_hint: &str) {
    let raw = &lead.text;
    let norm = strip_vn(raw);
    let mut cats = Vec::new();
    if norm.contains("odoo") { cats.push("Odoo"); }
    if norm.contains("erp") || norm.contains("crm") || norm.contains("hrm") || norm.contains("pos") || norm.contains("phan mem quan ly") {
        cats.push("ERP / Phần mềm");
    }
    if norm.contains("mobile app") || norm.contains("ung dung") || norm.contains("flutter") || norm.contains("android") || norm.contains("ios") || norm.contains("lam app") || norm.contains("tao app") {
        cats.push("Mobile App");
    }
    if norm.contains("chatbot") || norm.contains("automation") || norm.contains("tu dong hoa") || norm.contains("n8n") || norm.contains("con ai") || norm.contains("tong dai ai") || norm.contains("ai agent") || raw.contains(" AI ") {
        cats.push("AI / Automation");
    }
    if norm.contains("landing") || norm.contains("ladipage") { cats.push("Landing Page"); }
    if norm.contains("web") || norm.contains("wed") || norm.contains("wordpress") || norm.contains("shopify") { cats.push("Website"); }
    if norm.contains("seo") { cats.push("SEO"); }
    if cats.is_empty() { cats.push("Phần mềm / Tool"); }
    lead.category = cats.join(" · ");

    // Extract emails & websites from text if not yet populated
    if lead.emails.is_empty() {
        let em_re = Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,10}").unwrap();
        for m in em_re.find_iter(raw) {
            let em = m.as_str().to_lowercase();
            if !em.contains("facebook.com") && !em.contains("example.com") && !lead.emails.contains(&em) {
                lead.emails.push(em);
            }
        }
    }
    if let Some(p0) = lead.contacts.first() {
        let d: String = p0.chars().filter(|c| c.is_ascii_digit()).collect();
        let norm_p = if d.starts_with("84") && d.len() == 11 { format!("0{}", &d[2..]) } else { d };
        if norm_p.len() == 10 && norm_p.starts_with('0') {
            lead.zalo_url = format!("https://zalo.me/{norm_p}");
        }
    }
    if !post_time_hint.is_empty() {
        lead.age_label = post_time_hint.split('|').next().unwrap_or("").trim().to_string();
    }
    lead.tier = if !lead.contacts.is_empty() {
        "🏆 Hạng S (Có SĐT - Chốt ngay)".to_string()
    } else if !lead.emails.is_empty() || norm.contains("ngan sach") || norm.contains("tai chinh") || norm.contains("cong ty") {
        "⭐ Hạng A (Nhu cầu rõ)".to_string()
    } else {
        "🔥 Hạng B (Tiềm năng)".to_string()
    };

    let greet = if lead.author.is_empty() || strip_vn(&lead.author).contains("an danh") {
        "anh/chị".to_string()
    } else {
        lead.author.split_whitespace().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ")
    };
    lead.opening_script = format!(
        "Chào {greet}, em vừa đọc bài anh/chị đang cần làm {}. Bên em chuyên triển khai hệ thống thực chiến, tối ưu chi phí và bàn giao full source code + bảo hành. Anh/chị tiện chia sẻ thêm yêu cầu để em gửi demo & báo giá chi tiết nhé ạ!",
        lead.category
    );
}

/// Đọc tuổi bài (số ngày) từ mốc thời gian tương đối ở đầu bài Facebook
/// ("· 5 ngày", "· 1 tuần", "Vừa xong", "Hôm qua"...). Chỉ quét 200 ký tự đầu
/// (vùng tiêu đề) để tránh khớp nhầm mốc thời gian nằm trong thân bài.
fn unit_to_days(n: u32, unit: &str) -> Option<u32> {
    match unit {
        "phut" | "min" | "mins" | "minute" | "minutes" | "p" | "m" => Some(0),
        "gio" | "g" | "h" | "hr" | "hrs" | "hour" | "hours" => Some(n / 24),
        "ngay" | "d" | "day" | "days" => Some(n),
        "tuan" | "w" | "week" | "weeks" => Some(n * 7),
        "thang" | "mo" | "month" | "months" => Some(n * 30),
        "nam" | "y" | "yr" | "yrs" | "year" | "years" => Some(n * 365),
        _ => None,
    }
}

fn parse_age_days_slice(s: &str, allow_compact: bool) -> Option<u32> {
    if s.contains("vua xong") || s.contains("just now") { return Some(0); }
    if s.contains("hom kia") { return Some(2); }
    if s.contains("hom qua") || s.contains("yesterday") { return Some(1); }
    let toks: Vec<&str> = s.split_whitespace().collect();
    for (idx, tok) in toks.iter().enumerate() {
        if allow_compact {
            let clean = tok.trim_matches(|c: char| !c.is_alphanumeric());
            let d_end = clean.find(|c: char| !c.is_ascii_digit()).unwrap_or(clean.len());
            if d_end > 0 && d_end < clean.len() {
                let num_s = &clean[..d_end];
                let unit_s = &clean[d_end..];
                if unit_s.chars().all(|c| c.is_ascii_alphabetic()) {
                    if let Ok(n) = num_s.parse::<u32>() {
                        if let Some(days) = unit_to_days(n, unit_s) {
                            return Some(days);
                        }
                    }
                }
            }
        }
        if idx + 1 < toks.len() {
            let num: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
            if num.is_empty() || tok.chars().filter(|c| !c.is_ascii_digit()).count() > 1 { continue; }
            let n: u32 = match num.parse() { Ok(n) => n, Err(_) => continue };
            let unit = toks[idx + 1].trim_matches(|c: char| !c.is_alphabetic());
            if let Some(days) = unit_to_days(n, unit) {
                return Some(days);
            }
        }
    }
    None
}

fn parse_age_days(norm: &str) -> Option<u32> {
    let head: String = norm.chars().take(200).collect();
    // Nếu có dấu '·', ưu tiên quét phần SAU '·' để tránh tên tác giả kiểu "3D Studio" hay "Shop 24h" bị nhận nhầm làm tuổi bài!
    if let Some(dot) = head.find('·') {
        let after = &head[dot + '·'.len_utf8()..];
        if let Some(d) = parse_age_days_slice(after, true) {
            return Some(d);
        }
    }
    parse_age_days_slice(&head, false)
}

/// Số ngày (theo lịch dân sự) của một ngày y-m-d — thuật toán Hinnant, không cần crate ngoài.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// "Hôm nay" theo giờ Việt Nam (UTC+7), đơn vị ngày kể từ 1970-01-01 —
/// cùng hệ quy chiếu với days_from_civil.
fn today_days() -> i64 {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (unix + 7 * 3600).div_euclid(86400)
}

/// Đọc tuổi bài từ ngày tuyệt đối trong chuỗi gợi ý (aria-label): "10 thang 11",
/// "10 thang 11 2025", "november 10", "10 november"... `today` = today_days().
/// Ngày tính ra nằm ở tương lai quá 1 ngày → hiểu là cùng ngày tháng năm ngoái.
fn parse_abs_age_days(norm: &str, today: i64) -> Option<u32> {
    let toks: Vec<&str> = norm.split_whitespace().collect();
    let num_of = |s: &str| -> Option<i64> {
        let t: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
        if t.is_empty() || t.len() > 4 { None } else { t.parse().ok() }
    };
    // Kiểu Việt: <ngày> thang <tháng> [<năm>]
    for i in 1..toks.len().saturating_sub(1) {
        if toks[i] == "thang" {
            if let (Some(d), Some(m)) = (num_of(toks[i - 1]), num_of(toks[i + 1])) {
                if (1..=31).contains(&d) && (1..=12).contains(&m) {
                    let (mut y, mut has_year) = (0i64, false);
                    if i + 2 < toks.len() {
                        if let Some(yy) = num_of(toks[i + 2]) {
                            if yy >= 2000 { y = yy; has_year = true; }
                        }
                    }
                    if !has_year {
                        // Không có năm: suy năm hiện tại (xấp xỉ từ today) rồi lùi dần
                        // cho tới khi ngày không còn nằm ở tương lai quá 1 ngày.
                        let approx_year = 1970 + (today * 400 / 146097);
                        y = approx_year + 1;
                    }
                    let mut age = today - days_from_civil(y, m as u32, d as u32);
                    while age < -1 {
                        y -= 1;
                        age = today - days_from_civil(y, m as u32, d as u32);
                    }
                    if age >= -1 {
                        return Some(age.max(0) as u32);
                    }
                    return None;
                }
            }
        }
    }
    // Kiểu Anh: <tháng chữ> <ngày> hoặc <ngày> <tháng chữ>
    const MONTHS: &[(&str, u32)] = &[
        ("january", 1), ("february", 2), ("march", 3), ("april", 4), ("may", 5),
        ("june", 6), ("july", 7), ("august", 8), ("september", 9), ("october", 10),
        ("november", 11), ("december", 12), ("jan", 1), ("feb", 2), ("mar", 3),
        ("apr", 4), ("jun", 6), ("jul", 7), ("aug", 8), ("sep", 9), ("sept", 9),
        ("oct", 10), ("nov", 11), ("dec", 12),
    ];
    for i in 0..toks.len() {
        let t = toks[i].trim_matches(|c: char| !c.is_alphabetic());
        if let Some(&(_, m)) = MONTHS.iter().find(|(name, _)| *name == t) {
            let d = if i > 0 { num_of(toks[i - 1]) } else { None }
                .or_else(|| if i + 1 < toks.len() { num_of(toks[i + 1]) } else { None });
            if let Some(d) = d {
                if (1..=31).contains(&d) {
                    let approx_year = 1970 + (today * 400 / 146097);
                    let mut y = approx_year + 1;
                    let mut age = today - days_from_civil(y, m, d as u32);
                    while age < -1 {
                        y -= 1;
                        age = today - days_from_civil(y, m, d as u32);
                    }
                    if age >= -1 {
                        return Some(age.max(0) as u32);
                    }
                    return None;
                }
            }
        }
    }
    None
}

/// Tuổi bài đầy đủ: mốc tương đối trong text → mốc trong time_hint (tương đối
/// hoặc ngày tuyệt đối từ aria-label). Đây là nguồn tuổi duy nhất bộ lọc dùng.
fn post_age_days(p: &PostRec) -> Option<u32> {
    if let Some(a) = parse_age_days(&strip_vn(&p.text)) {
        return Some(a);
    }
    if !p.time_hint.is_empty() {
        let hint = strip_vn(&p.time_hint);
        if let Some(a) = parse_age_days(&hint) {
            return Some(a);
        }
        if let Some(a) = parse_abs_age_days(&hint, today_days()) {
            return Some(a);
        }
    }
    None
}

/// Thân bài = phần sau mốc thời gian ở tiêu đề (bỏ "Tên tác giả · 3 ngày · Theo dõi").
fn body_after_header(norm: &str) -> &str {
    let head_len = norm.char_indices().nth(200).map(|(i, _)| i).unwrap_or(norm.len());
    let head = &norm[..head_len];
    let mut end = 0usize;
    for u in [" phut", " gio", " ngay", " tuan", " thang", " nam", "vua xong", "hom qua", "hom kia"] {
        if let Some(pos) = head.find(u) { end = end.max(pos + u.len()); }
    }
    if end == 0 { return norm; }
    let mut body = norm[end..].trim_start_matches([' ', '\u{00b7}', '\n']);
    if let Some(rest) = body.strip_prefix("theo doi") { body = rest; }
    body.trim_start_matches([' ', '\u{00b7}', '\n'])
}

/// Khoá định danh tác giả để đối chiếu blocklist seller: UID/username trong link
/// profile (groups/.../user/<uid>, profile.php?id=<uid>).
fn author_block_key(author_link: &str) -> String {
    if let Some(pos) = author_link.find("/user/") {
        let rest = &author_link[pos + 6..];
        let seg: String = rest.chars().take_while(|c| *c != '/' && *c != '?' && *c != '#').collect();
        if !seg.is_empty() { return seg; }
    }
    if let Some(pos) = author_link.find("id=") {
        let id: String = author_link[pos + 3..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if !id.is_empty() { return id; }
    }
    String::new()
}

/// Khoá "đã thấy" cho watermark: ID số của bài — ổn định giữa các lần cào, không dính
/// tham số __cft__ thay đổi từng lần như link thô. Không có ID thì dùng khoá nội dung.
fn seen_key(p: &PostRec) -> String {
    for pat in ["/posts/", "/permalink/", "multi_permalinks=", "story_fbid="] {
        if let Some(pos) = p.link.find(pat) {
            let id: String = p.link[pos + pat.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if !id.is_empty() { return format!("pid:{id}"); }
        }
    }
    format!("key:{}", post_key(p))
}

/// Nạp blocklist seller: JSON dạng mảng chuỗi UID, mảng object {uid,...} hoặc {uids:[...]}.
/// Thiếu file/sai dạng → danh sách rỗng (không chặn nhầm).
fn load_blocklist(path: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let raw = match std::fs::read_to_string(path) { Ok(r) => r, Err(_) => return out };
    let v: serde_json::Value = match serde_json::from_str(&raw) { Ok(v) => v, Err(_) => return out };
    let items: Vec<&serde_json::Value> = match &v {
        serde_json::Value::Array(a) => a.iter().collect(),
        serde_json::Value::Object(m) => match m.get("uids") {
            Some(serde_json::Value::Array(a)) => a.iter().collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    for it in items {
        match it {
            serde_json::Value::String(s) if !s.is_empty() => { out.insert(s.clone()); }
            serde_json::Value::Object(m) => {
                if let Some(serde_json::Value::String(u)) = m.get("uid") {
                    if !u.is_empty() { out.insert(u.clone()); }
                }
            }
            _ => {}
        }
    }
    out
}

/// Thống kê lý do loại của bộ lọc — ghi vào summary.json để soi được từng lớp chặn.
#[derive(Default, Clone, Copy)]
struct FilterStats {
    stale: usize,
    no_age: usize,
    blocked_uid: usize,
    seller_gate: usize,
    quote_reply: usize,
    author_multi: usize,
    dup_crosspost: usize,
    comment_skip: usize,
}

/// Tín hiệu liên nhóm tích lũy qua các lần cào (lưu ở crawl_signals.json cạnh
/// file watermark): seller thường đăng CÙNG một nội dung quảng cáo ở nhiều
/// nhóm và xuất hiện ở rất nhiều nhóm — khách mua thật thì không.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct FilterSignals {
    text_groups: std::collections::HashMap<String, Vec<String>>,
    author_groups: std::collections::HashMap<String, Vec<String>>,
}

/// Vân tay nội dung: 24 từ đầu của thân bài đã chuẩn hoá → hash hex. Hai bài
/// trùng vân tay coi như cùng một nội dung (seller đăng chéo nhiều nhóm).
fn text_fingerprint(norm: &str) -> String {
    use std::hash::{Hash, Hasher};
    let head: String = norm.split_whitespace().take(24).collect::<Vec<_>>().join(" ");
    let mut h = std::collections::hash_map::DefaultHasher::new();
    head.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn apply_filter(posts: &[PostRec], cfg: &FilterCfg, re: &Regex, blocklist: &HashSet<String>) -> (Vec<LeadRec>, FilterStats) {
    apply_filter_x(posts, cfg, re, blocklist, &FilterSignals::default(), "")
}

fn apply_filter_x(
    posts: &[PostRec],
    cfg: &FilterCfg,
    re: &Regex,
    blocklist: &HashSet<String>,
    signals: &FilterSignals,
    cur_group: &str,
) -> (Vec<LeadRec>, FilterStats) {
    let mut leads = Vec::new();
    let mut stats = FilterStats::default();
    // Tên tác giả mang thương hiệu bán dịch vụ / SaaS / agency → loại ngay
    const SELLER_AUTHOR: &[&str] = &[
        "cskh", "thiet ke web", "thiet ke website", "thiet ke banner", "thiet ke logo",
        "thiet ke ho so", "dich vu", "website chuyen nghiep", "website ban hang",
        "the gioi web", "lam web", "thiet ke app", "designer", "sales",
        "giai phap so", "devix", "la group", "digital", "media", "agency", "labs",
        "web service", "sudi", "moc moc", "ocean", "website solution", "solutions",
        // Bổ sung 27/11 từ corpus 4.278 bài:
        "code cung", "seo", "phan mem", "minipage", "appsheet", "googlesheet", "excel",
        "marketing", "branding", "studio", "software", "one pos", "heysoft",
        ".vn", ".com", "ho so nang luc", "chuyen doi so", "tech ",
    ];
    // Dấu hiệu quảng cáo CHỈ CỦA SELLER (đã GỠ các từ khách B2B thật hay dùng: zalo, bao gia, ben minh, uy tin, chuyen nghiep, demo, theo yeu cau, tu van, giai phap, ib minh)
    const SELLER_PROMO_SIGNALS: &[&str] = &[
        "ben em", "lien he em", "ib em", "inbox em", "em ben", "hotline",
        "gia re", "mau web", "da linh vuc", "giao dien dep", "chuan seo",
        "toi uu mobile", "toc do nhanh", "cam ket", "uu dai", "tu van mien phi",
        "giai phap toan dien", "dong hanh cung", "bao hanh", "hop dong minh bach",
    ];
    let mut seen_lead_keys: HashSet<String> = HashSet::new();
    let mut seen_body_fps: HashSet<String> = HashSet::new();
    for p in posts {
        if p.text.chars().count() < cfg.min_len { continue; }
        // LƯU Ý (đã thử và gỡ 26/11): KHÔNG được chặn theo comment_id trong
        // link — bộ thu thập gắn comment_id vào link của cả bài đăng thật
        // (3 khách thật đã biết đều mang link kiểu đó), chặn là giết hết lead.
        // Muốn phân biệt bình luận phải sửa ở tầng thu thập, không ở bộ lọc.
        // Chuẩn hoá NBSP (U+00A0) về khoảng trắng thường: text Facebook dùng
        // NBSP + xuống dòng làm dấu phân cách tiêu đề/thân bài — không chuẩn
        // hoá thì các cổng so khớp chuỗi (cổng "Chào bạn", cụm từ khóa) trượt.
        let norm = strip_vn(&p.text).replace('\u{00a0}', " ");
        // Cổng TƯƠI (lệnh user 26/11): chỉ lấy bài trong vòng fresh_days ngày.
        // Tuổi bài đọc từ mốc tương đối trong text, không có thì đọc time_hint
        // (aria-label ngày tuyệt đối) — xem post_age_days. Không đọc được → loại.
        if let Some(max_age) = cfg.fresh_days {
            match post_age_days(p) {
                Some(age) if age <= max_age => {}
                Some(_) => { stats.stale += 1; continue; }
                None => { stats.no_age += 1; continue; }
            }
        }
        if cfg.seller_block {
            // Blocklist seller theo UID tác giả (điểm danh thủ công từ các đợt soi tay)
            let key = author_block_key(&p.author_link);
            if !key.is_empty() && blocklist.contains(&key) { stats.blocked_uid += 1; continue; }
            // Tác giả (theo UID) đã đăng ở ≥3 nhóm KHÁC: hành vi của seller/agency
            // đi rải bài, khách mua thật hiếm khi hỏi cùng lúc ở 4+ nhóm. Chỉ áp
            // theo UID — tên hiển thị trùng nhau giữa nhiều người nên không dùng.
            if !key.is_empty() {
                if let Some(gs) = signals.author_groups.get(&key) {
                    let others = gs.iter().filter(|g| g.as_str() != cur_group).count();
                    if others >= 3 { stats.author_multi += 1; continue; }
                }
            }
            // Bài trích dẫn/bình luận đè lên bài người khác (thân bài mở đầu bằng dấu trích)
            // là câu trả lời của seller, không phải bài đăng của khách.
            let body = body_after_header(&norm);
            if body.starts_with('\u{201c}') || body.starts_with('"') { stats.quote_reply += 1; continue; }
            // Bài mở đầu "Chào bạn, ..." là câu TRẢ LỜI dưới bài của người khác
            // (seller/freelancer tư vấn dạo, thường trích lại đúng câu khách hỏi
            // nên khớp ý định mua) — không phải bài đăng của khách.
            if body.starts_with("chao ban") { stats.quote_reply += 1; continue; }
        }
        let author_norm = strip_vn(&p.author);
        if SELLER_AUTHOR.iter().any(|k| author_norm.contains(k)) { continue; }
        let mut matched: Vec<String> = cfg.include_any.iter().filter(|k| norm.contains(*k)).cloned().collect();
        if matched.is_empty() && cfg.proximity_include && buyer_intent_near(&norm) {
            matched.push("[ý định mua: cần/muốn/tìm … web/app]".to_string());
        }
        if matched.is_empty() { continue; }
        let body_norm = body_after_header(&norm);
        if cfg.exclude_any.iter().any(|k| norm.contains(k)) { continue; }
        if cfg.seller_block && has_first_person_seller_offer(&body_norm) {
            stats.seller_gate += 1;
            continue;
        }
        let promo_hits = SELLER_PROMO_SIGNALS.iter().filter(|k| body_norm.contains(**k)).count();
        let strong_buyer = has_strong_buyer_voice(&body_norm);
        // Nếu KHÔNG có giọng khách mua ngôi 1 rõ ràng → ≥2 dấu quảng cáo là loại.
        // Nếu CÓ giọng khách mua ngôi 1 rõ ràng (RFP doanh nghiệp) → chỉ loại khi ≥4 dấu quảng cáo rao bán!
        if (!strong_buyer && promo_hits >= 2) || (strong_buyer && promo_hits >= 4) {
            stats.seller_gate += 1;
            continue;
        }
        const SELLER_VOICE_HARD: &[&str] = &[
            "ib em", "inbox em", "ben em", "ben minh", "hotline", "gia re",
            "mau web", "demo", "theo yeu cau", "lien he em",
        ];
        if cfg.seller_block && SELLER_VOICE_HARD.iter().any(|k| norm.contains(k)) {
            let fp = text_fingerprint(&norm);
            if let Some(gs) = signals.text_groups.get(&fp) {
                if gs.iter().any(|g| g.as_str() != cur_group) { stats.dup_crosspost += 1; continue; }
            }
        }
        // Chỉ chặn markdown ** khi KHÔNG phải bài RFP khách mua rõ ràng
        if cfg.seller_block && !strong_buyer && p.text.contains("**") && promo_hits >= 1 {
            stats.seller_gate += 1;
            continue;
        }
        let contacts = extract_contacts(&p.text, re);
        if cfg.require_contact && contacts.is_empty() { continue; }
        // Khử trùng lead: (1) cùng tác giả + mở đầu, (2) cùng thân bài sau tiêu đề (bắt bài ẩn danh bị render 2 tên khác nhau)
        let lead_key = format!("{}|{}", author_norm, norm.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect::<String>());
        if !seen_lead_keys.insert(lead_key) { continue; }
        let body_fp: String = body_after_header(&norm).chars().filter(|c| c.is_ascii_alphanumeric()).take(70).collect();
        if body_fp.len() >= 20 && !seen_body_fps.insert(body_fp) { continue; }
        let mut rec = LeadRec {
            author: p.author.clone(),
            author_link: p.author_link.clone(),
            link: p.link.clone(),
            contacts,
            matched,
            text: p.text.clone(),
            ..Default::default()
        };
        enrich_lead_metadata(&mut rec, &p.time_hint);
        leads.push(rec);
    }
    (leads, stats)
}

/// Chuẩn hoá link profile: bỏ tham số rác (__cft__, __tn__...), gộp dạng groups/.../user/<id>
/// và profile.php?id=<id> về một dạng để khử trùng lặp lead.
fn canonical_profile_url(u: &str) -> String {
    let base = u.split(['?', '#']).next().unwrap_or(u);
    if u.contains("profile.php") {
        if let Some(pos) = u.find("id=") {
            let id: String = u[pos + 3..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if !id.is_empty() {
                return format!("https://www.facebook.com/profile.php?id={id}");
            }
        }
        return base.trim_end_matches('/').to_string();
    }
    let parts: Vec<&str> = base.split('/').collect();
    // ["https:", "", "www.facebook.com", "groups", "<gid>", "user", "<uid>", ...]
    if parts.len() >= 7 && parts[3] == "groups" && parts[5] == "user" {
        let uid = parts[6];
        if !uid.is_empty() && uid.chars().all(|c| c.is_ascii_digit()) {
            return format!("https://www.facebook.com/profile.php?id={uid}");
        }
        return format!("https://www.facebook.com/groups/{}/user/{}/", parts[4], uid);
    }
    base.trim_end_matches('/').to_string()
}

/// Khoá khử trùng bài: link bài nếu có, không thì nội dung đã chuẩn hoá (bỏ dấu + gộp khoảng trắng)
/// để cùng một bài bị bắt 2 lần với dấu ngắt dòng khác nhau vẫn trùng khoá.
fn post_key(p: &PostRec) -> String {
    if !p.link.is_empty() {
        return p.link.clone();
    }
    strip_vn(&p.text).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect()
}

fn username_from_url(u: &str) -> String {
    let t = u.trim_start_matches("https://www.facebook.com/");
    if t.starts_with("profile.php") {
        return String::new();
    }
    if let Some(rest) = t.strip_prefix("groups/") {
        let parts: Vec<&str> = rest.split('/').collect();
        return if parts.len() >= 3 { parts[2].to_string() } else { String::new() };
    }
    t.split('/').next().unwrap_or("").to_string()
}

/// Preset HeyBay: đánh giá cả thành viên (tên + dòng mô tả) lẫn tác giả bài viết,
/// ghi leads_heybay.csv/json chi tiết + đổ sang LeadRec chuẩn để Suite hiển thị như thường.
const HEYBAY_MEMBER_KEYWORDS: &[&str] = &[
    "du học",
    "visa",
    "xklđ",
    "xkld",
    "định cư",
    "tuyển sinh",
    "education",
    "trung tâm",
    "công ty",
    "tư vấn",
    "travel",
    "nhân lực",
    "tour",
    "lữ hành",
    "ausbildung",
    "học bổng",
    "di trú",
    "migration",
    "giám đốc",
    "trưởng phòng",
    "hành chính",
    "kế toán",
];

fn write_heybay_outputs(hb: &mut Vec<heybay::HbLead>, out_dir: &str) -> Vec<LeadRec> {
    hb.sort_by(|a, b| {
        a.tier
            .cmp(&b.tier)
            .then_with(|| a.phone_mobile.is_empty().cmp(&b.phone_mobile.is_empty()))
            .then_with(|| {
                let ap = a.entity_type.contains("Page");
                let bp = b.entity_type.contains("Page");
                bp.cmp(&ap)
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut csv = String::from("\u{feff}uid,tier,tier_label,company_name,name,profile_url,entity_type,market,vertical,phone_mobile,other_contacts,email,websites,signals,source_text\n");
    let mut lead_uids: Vec<String> = Vec::new();
    let mut seen_lead_uids: HashSet<String> = HashSet::new();
    for l in hb.iter() {
        let uid = extract_numeric_uid(&l.profile_url);
        if !uid.is_empty() && seen_lead_uids.insert(uid.clone()) {
            lead_uids.push(uid.clone());
        }
        csv.push_str(
            &[
                csv_escape(&uid),
                csv_escape(&l.tier),
                csv_escape(&l.tier_label),
                csv_escape(&l.company_name),
                csv_escape(&l.name),
                csv_escape(&l.profile_url),
                csv_escape(&l.entity_type),
                csv_escape(&l.market),
                csv_escape(&l.vertical),
                csv_escape(&l.phone_mobile),
                csv_escape(&l.other_contacts),
                csv_escape(&l.email),
                csv_escape(&l.websites),
                csv_escape(&l.signals),
                csv_escape(&l.source_text),
            ]
            .join(","),
        );
        csv.push('\n');
    }
    let _ = std::fs::write(format!("{out_dir}/leads_heybay.csv"), csv);
    if !lead_uids.is_empty() {
        let _ = std::fs::write(format!("{out_dir}/leads_heybay_uids.txt"), lead_uids.join("\n") + "\n");
    }
    let _ = std::fs::write(
        format!("{out_dir}/leads_heybay.json"),
        serde_json::to_string_pretty(hb).unwrap_or_else(|_| "[]".into()),
    );

    hb.iter()
        .map(|l| {
            let mut matched = vec![l.tier_label.clone(), l.market.clone(), l.vertical.clone()];
            matched.extend(l.signals.split(" · ").filter(|s| !s.is_empty()).map(|s| s.to_string()));
            let contacts: Vec<String> = l.phone_mobile.split(' ').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
            let zalo_url = contacts.first().map(|p| format!("https://zalo.me/{p}")).unwrap_or_default();
            LeadRec {
                author: l.name.clone(),
                author_link: l.profile_url.clone(),
                link: String::new(),
                contacts,
                zalo_url,
                matched,
                text: l.source_text.clone(),
                tier: l.tier_label.clone(),
                category: l.vertical.clone(),
                emails: l.email.split(' ').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(),
                websites: l.websites.split(' ').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(),
                ..Default::default()
            }
        })
        .collect()
}

fn build_heybay_candidates(posts: &[PostRec], members: &[MemberLink], max_post_age_days: i64) -> Vec<heybay::HbLead> {
    let mut inputs: Vec<(String, String, String, String, String)> = Vec::new();
    let mut by_url: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let age_cap: u32 = if max_post_age_days > 0 { max_post_age_days as u32 } else { 180 };
    // 1. Ưu tiên TÁC GIẢ BÀI VIẾT MỚI (đang hoạt động thật trong vòng age_cap ngày & thường để sẵn SĐT Zalo trong bài!)
    for p in posts {
        if p.author_link.is_empty() {
            continue;
        }
        if let Some(age_d) = post_age_days(p) {
            if age_d > age_cap {
                continue;
            }
        }
        let key = canonical_profile_url(&p.author_link);
        if key.is_empty() {
            continue;
        }
        if let Some(&i) = by_url.get(&key) {
            if !p.text.is_empty() {
                let cur = &mut inputs[i].2;
                if !cur.is_empty() {
                    cur.push_str(" | ");
                }
                cur.push_str(&p.text);
            }
            if inputs[i].4.is_empty() && !p.link.is_empty() {
                inputs[i].4 = p.link.clone();
            }
        } else {
            by_url.insert(key.clone(), inputs.len());
            inputs.push((p.author.clone(), username_from_url(&p.author_link), p.text.clone(), key, p.link.clone()));
        }
    }
    // 2. Bổ sung thành viên nhóm có link Profile FB thật
    for m in members {
        let key = canonical_profile_url(&m.url);
        if key.is_empty() {
            continue;
        }
        if let Some(&i) = by_url.get(&key) {
            if !m.sub.is_empty() {
                let cur = &mut inputs[i].2;
                if !cur.is_empty() {
                    cur.push_str(" | ");
                }
                cur.push_str(&m.sub);
            }
        } else {
            by_url.insert(key.clone(), inputs.len());
            inputs.push((m.name.clone(), username_from_url(&m.url), m.sub.clone(), key, String::new()));
        }
    }
    inputs
        .iter()
        .filter_map(|(name, un, text, url, post_url)| {
            let mut l = heybay::evaluate(name, un, text, url)?;
            if !post_url.is_empty() {
                l.source_post_url = post_url.clone();
            }
            Some(l)
        })
        .collect()
}

const JS_ENRICH_HEYBAY_ABOUT: &str = r#"async function _enrichHeybay() {
  const profUrl = __PROF_URL__;
  const IGNORED = new Set(['thêm bạn bè','add friend','theo dõi','đang theo dõi','follow','following','nhắn tin','message','xem thêm','see more','chỉnh sửa','edit','tất cả','all','giới thiệu','about','bài viết','posts','ảnh','photos','video','videos','thích','like','chia sẻ','share','bình luận','comment','gửi tin nhắn','send message','gọi ngay','call now','tìm hiểu thêm','learn more','đăng ký','sign up','liên hệ với chúng tôi','contact us']);
  const unwrap = (raw) => {
    try {
      const u = new URL(raw.replace(/&amp;/g, '&'));
      if (/^l(m)?\.facebook\.com$/i.test(u.hostname) && u.pathname.includes('l.php')) {
        const inner = u.searchParams.get('u');
        if (inner) return decodeURIComponent(inner);
      }
    } catch {}
    return raw;
  };
  const extractUsername = (urlStr) => {
    try {
      const u = new URL(urlStr);
      const parts = u.pathname.split('/').filter(Boolean);
      if (parts.length >= 1 && parts[0] !== 'profile.php' && parts[0] !== 'groups' && parts[0] !== 'pages') {
        return parts[0];
      }
    } catch {}
    return '';
  };
  const uidMatch = profUrl.match(/[?&]id=(\d{6,20})/);
  const targetUid = uidMatch ? uidMatch[1] : '';
  const collected = { username: extractUsername(profUrl), lines: new Set(), websites: new Set() };
  const viewerEmails = new Set();
  const SKIP_KEYS = new Set(['viewer', 'CurrentUserInitialData', 'account_switcher', 'AccountSwitcher', 'NavigationAccountSwitcher', 'current_user', 'login_data', 'actor', 'AccountInfo', 'CurrentUser', 'logged_in_user']);
  const collectViewerEmails = (obj, depth = 0) => {
    if (!obj || typeof obj !== 'object' || depth > 12) return;
    if (Array.isArray(obj)) { for (const it of obj) collectViewerEmails(it, depth + 1); return; }
    for (const [k, v] of Object.entries(obj)) {
      if (typeof v === 'string' && v.includes('@') && /^[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,15}$/i.test(v.trim())) {
        viewerEmails.add(v.trim().toLowerCase());
      } else if (v && typeof v === 'object') {
        collectViewerEmails(v, depth + 1);
      }
    }
  };
  const decodeEsc = (s) => String(s || '').replace(/\\u([0-9a-fA-F]{4})/g, (_, h) => String.fromCharCode(parseInt(h, 16))).replace(/\\\//g, '/');

  const walk = (obj, depth = 0) => {
    if (!obj || typeof obj !== 'object' || depth > 28) return;
    if (Array.isArray(obj)) { for (const it of obj) walk(it, depth + 1); return; }
    if (obj.bio_text && typeof obj.bio_text.text === 'string') collected.lines.add(obj.bio_text.text.trim());
    if (typeof obj.category_name === 'string' && obj.category_name.trim()) collected.lines.add(obj.category_name.trim());
    if (typeof obj.formatted_phone_number === 'string' && obj.formatted_phone_number.trim()) collected.lines.add('tel:' + obj.formatted_phone_number.trim());
    if (typeof obj.phone_number === 'string' && obj.phone_number.trim()) collected.lines.add('tel:' + obj.phone_number.trim());
    if (typeof obj.email === 'string' && obj.email.includes('@')) {
      const em = obj.email.trim();
      if (!viewerEmails.has(em.toLowerCase())) collected.lines.add(em);
    }
    if (typeof obj.website === 'string' && obj.website.startsWith('http')) { const wu = unwrap(obj.website); if (!wu.includes('facebook.com')) collected.websites.add(wu); }
    if (obj.renderer && obj.renderer.context_item && obj.renderer.context_item.title && typeof obj.renderer.context_item.title.text === 'string') {
      collected.lines.add(obj.renderer.context_item.title.text.trim());
    }
    const tn = String(obj.__typename || '');
    if ((tn.includes('ProfileField') || tn.includes('TimelineContext') || tn.includes('ProfileTileItem') || obj.field_type || obj.profile_field_type || obj.timeline_context_list_item_type) && obj.title && typeof obj.title.text === 'string') {
      const t = obj.title.text.trim();
      const s = (obj.subtitle && obj.subtitle.text) || (obj.text_content && obj.text_content.text) || '';
      if (t && !IGNORED.has(t.toLowerCase()) && !viewerEmails.has(t.toLowerCase())) collected.lines.add(s && s.trim() !== t ? (t + ' (' + s.trim() + ')') : t);
    }
    if (obj.text_content && typeof obj.text_content.text === 'string') {
      const tc = obj.text_content.text.trim();
      if (tc && tc.length <= 260 && !IGNORED.has(tc.toLowerCase()) && !viewerEmails.has(tc.toLowerCase())) collected.lines.add(tc);
    }
    if (typeof obj.external_url === 'string' && obj.external_url.startsWith('http')) {
      const u = unwrap(obj.external_url);
      if (!u.includes('facebook.com')) collected.websites.add(u);
    }
    if ((tn === 'User' || tn === 'Page') && typeof obj.url === 'string' && obj.url.startsWith('https://www.facebook.com/') && (!targetUid || obj.id === targetUid)) {
      const un = extractUsername(obj.url);
      if (un && !collected.username) collected.username = un;
    }
    for (const k of Object.keys(obj)) {
      if (SKIP_KEYS.has(k)) { collectViewerEmails(obj[k], 0); continue; }
      const v = obj[k];
      if (v && typeof v === 'object') walk(v, depth + 1);
    }
  };

  const parseHtml = (html) => {
    if (!html) return;
    const unwrapped = html.replace(/https?:\/\/l(?:m)?\.facebook\.com\/l\.php\?[^"'<>\s]+/gi, (m) => unwrap(m));
    for (const m of (unwrapped.match(/mailto:([a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})/gi) || [])) collected.lines.add(m.replace(/^mailto:/i, ''));
    for (const t of (unwrapped.match(/tel:(\+?[\d\s()._-]{8,18})/gi) || [])) collected.lines.add(t);
    for (const z of (unwrapped.match(/https?:\/\/(?:www\.)?(?:zalo\.me|wa\.me)\/[+0-9a-zA-Z._-]+/gi) || [])) collected.lines.add(z);
    const rx = /<script[^>]*type="application\/json"[^>]*>([\s\S]*?)<\/script>/gi;
    let m;
    while ((m = rx.exec(html)) !== null) {
      const jt = m[1];
      if (jt.includes('timeline_context') || jt.includes('bio_text') || jt.includes('ProfileField') || jt.includes('all_collections') || jt.includes('external_url') || jt.includes('category_name') || jt.includes('text_content') || jt.includes('contact_info') || jt.includes('formatted_phone_number') || jt.includes('ProfileTileItem') || jt.includes('profile_tile') || jt.includes('about_app_sections') || jt.includes('phone_number')) {
        try { walk(JSON.parse(jt), 0); } catch {}
      }
    }
  };

  const fetchHtml = async (url) => {
    const ctl = new AbortController();
    const tid = setTimeout(() => ctl.abort(), 5500);
    try {
      const r = await fetch(url, { method: 'GET', credentials: 'include', headers: { accept: 'text/html,application/xhtml+xml;q=0.9,*/*;q=0.8' }, signal: ctl.signal });
      if (!r.ok) return { url: r.url || url, html: '' };
      return { url: r.url || url, html: await r.text() };
    } catch { return { url, html: '' }; }
    finally { clearTimeout(tid); }
  };

  const about1 = profUrl.includes('profile.php') ? (profUrl + '&sk=about') : (profUrl.replace(/\/$/, '') + '/about');
  const r1 = await fetchHtml(about1);
  const un1 = extractUsername(r1.url);
  if (un1 && !collected.username) collected.username = un1;
  parseHtml(r1.html);

  if (collected.username && !r1.url.includes('about')) {
    const r2 = await fetchHtml('https://www.facebook.com/' + collected.username + '/about');
    parseHtml(r2.html);
  }

  const pause = (ms) => new Promise(r => setTimeout(r, ms));
  const hasPhone = () => /(?:0|\+?84)[\s._-]*[35789](?:[\s._-]?\d){8}/.test([...collected.lines].join(' | '));
  const subUrl = (sk) => collected.username
    ? ('https://www.facebook.com/' + collected.username + '/' + sk)
    : (profUrl.includes('profile.php') ? (profUrl + '&sk=' + sk) : (profUrl.replace(/\/$/, '') + '/' + sk));

  // Tầng 2: Thông tin liên hệ & cơ bản (SĐT / Email / Website) — nghỉ nhẹ 1.1s giữa các trang để không bị FB đá phiên
  if (!hasPhone()) {
    await pause(1100);
    const r3 = await fetchHtml(subUrl('about_contact_and_basic_info'));
    if (r3.html && /\/login\/|checkpoint/i.test(r3.url || '')) {
      return JSON.stringify({ aborted: true, username: collected.username, about: '', websites: [] });
    }
    parseHtml(r3.html);
  }
  // Tầng 3: Công việc & Học vấn (lấy Chức danh B2B + Tên Công Ty)
  if (!hasPhone()) {
    await pause(1200);
    const r4 = await fetchHtml(subUrl('about_work_and_education'));
    if (r4.html && /\/login\/|checkpoint/i.test(r4.url || '')) {
      return JSON.stringify({ aborted: true, username: collected.username, about: '', websites: [] });
    }
    parseHtml(r4.html);
  }
  // Tầng 4: Nếu vẫn chưa thấy SĐT di động -> quét thẳng trang chủ/bài ghim đầu tường (lấy Hotline & Zalo + kiểm tra mốc bài đăng mới nhất)
  let latestPostTs = 0;
  const extractMaxTs = (html) => {
    if (!html) return;
    const rxTs = /"(?:creation_time|publish_time)"\s*:\s*(\d{10})/g;
    let tm;
    const nowSec = Math.floor(Date.now() / 1000) + 86400;
    while ((tm = rxTs.exec(html)) !== null) {
      const v = parseInt(tm[1], 10);
      if (v > 1500000000 && v <= nowSec && v > latestPostTs) latestPostTs = v;
    }
  };
  extractMaxTs(r1.html);
  if (!hasPhone()) {
    await pause(1300);
    const homeUrl = collected.username ? ('https://www.facebook.com/' + collected.username) : profUrl;
    const r5 = await fetchHtml(homeUrl);
    if (r5.html && /\/login\/|checkpoint/i.test(r5.url || '')) {
      return JSON.stringify({ aborted: true, username: collected.username, about: '', websites: [], latest_post_ts: 0 });
    }
    if (r5.html) {
      parseHtml(r5.html);
      extractMaxTs(r5.html);
      const rawTxt = decodeEsc(r5.html.replace(/\\u0025/g, '%'));
      const phoneSnips = rawTxt.match(/.{0,36}(?:hotline|zalo|liên hệ|call|sđt|điện thoại|tel)[^\n"<>]{0,20}(?:0|\+?84)[\s._-]*[35789](?:[\s._-]?\d){8}.{0,16}/gi) || [];
      for (const sn of phoneSnips.slice(0, 6)) {
        const cleanSn = sn.replace(/\\n|\\t|"/g, ' ').replace(/\s+/g, ' ').trim();
        if (cleanSn.length >= 10 && cleanSn.length <= 160 && !cleanSn.includes('comet_sectio') && !cleanSn.includes('referenced_s')) collected.lines.add(cleanSn);
      }
    }
  }

  const finalLines = [...collected.lines].filter(s => s && !viewerEmails.has(s.trim().toLowerCase()));
  return JSON.stringify({
    username: collected.username,
    about: finalLines.slice(0, 55).join(' | ').slice(0, 3600),
    websites: [...collected.websites].slice(0, 10),
    latest_post_ts: latestPostTs
  });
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

fn genlogin_auto_clear_cache(profile_dir: &str, enabled: bool) {
    if enabled && !profile_dir.is_empty() {
        let _ = genlogin_guard_call("cache_clear", serde_json::json!({ "profile_dir": profile_dir }));
    }
}

async fn enrich_heybay_leads(page: &chromiumoxide::Page, candidates: Vec<heybay::HbLead>, deadline: Duration, started: Instant) -> Vec<heybay::HbLead> {
    let mut ordered = candidates;
    // Ưu tiên làm giàu Trang Page / Công ty trước, sau đó cá nhân ngành
    ordered.sort_by(|a, b| {
        let ap = a.entity_type.contains("Page");
        let bp = b.entity_type.contains("Page");
        bp.cmp(&ap).then_with(|| a.tier.cmp(&b.tier))
    });

    let mut out: Vec<heybay::HbLead> = Vec::with_capacity(ordered.len());
    let mut enriched_cnt = 0usize;
    let mut got_mobile = 0usize;
    let mut dropped_after_about = 0usize;
    let mut dropped_inactive = 0usize;
    let mut aborted_safety = false;
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // CHỐNG ĐÁ PHIÊN / CHECKPOINT: chỉ cào sâu /about tối đa 15 hồ sơ B2B HOT nhất (an toàn sâu dưới ngưỡng 27 hồ sơ đã kiểm chứng trên acc15).
    // Toàn bộ các hồ sơ còn lại VẪN ĐƯỢC GIỮ NGUYÊN (đủ Link Profile FB 1 chạm) mà không spam fetch /about!
    let max_enrich = 15usize;

    for (idx, lead) in ordered.into_iter().enumerate() {
        let can_fetch = !aborted_safety
            && idx < max_enrich
            && started.elapsed() + Duration::from_secs(12) < deadline
            && !lead.profile_url.is_empty()
            && !lead.profile_url.contains("/groups/");
        if !can_fetch {
            out.push(lead);
            continue;
        }
        let call = JS_ENRICH_HEYBAY_ABOUT.replace(
            "__PROF_URL__",
            &serde_json::to_string(&lead.profile_url).unwrap_or_else(|_| "\"\"".into()),
        );
        let mut kept_lead = Some(lead.clone());
        if let Ok(res) = page.evaluate(call).await {
            if let Some(raw_json) = res.value().and_then(|v| v.as_str()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw_json) {
                    if v.get("aborted").and_then(|x| x.as_bool()).unwrap_or(false) {
                        aborted_safety = true;
                        println!("[enrich HeyBay] 🛡️ Phát hiện chuyển hướng login/checkpoint ở hồ sơ #{} → dừng cào /about ngay để bảo vệ cookie!", idx + 1);
                    }
                    let latest_ts = v.get("latest_post_ts").and_then(|x| x.as_u64()).unwrap_or(0);
                    // Loại FB/Page đã ngưng hoạt động quá 180 ngày (6 tháng) theo phản hồi của Sale!
                    if latest_ts > 0 && now_unix > latest_ts && (now_unix - latest_ts) > 180 * 86400 {
                        dropped_inactive += 1;
                        kept_lead = None;
                    } else {
                        let un = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
                        let about = v.get("about").and_then(|x| x.as_str()).unwrap_or("").trim();
                        let webs: Vec<String> = v
                            .get("websites")
                            .and_then(|x| x.as_array())
                            .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                            .unwrap_or_default();
                        if !about.is_empty() || !webs.is_empty() {
                            enriched_cnt += 1;
                            let mut merged_text = lead.source_text.clone();
                            if !about.is_empty() {
                                if !merged_text.is_empty() {
                                    merged_text.push_str(" | ");
                                }
                                merged_text.push_str(about);
                            }
                            if !webs.is_empty() {
                                merged_text.push_str(" | ");
                                merged_text.push_str(&webs.join(" "));
                            }
                            let final_un = if !un.is_empty() { un.to_string() } else { username_from_url(&lead.profile_url) };
                            match heybay::evaluate(&lead.name, &final_un, &merged_text, &lead.profile_url) {
                                Some(mut new_l) => {
                                    if new_l.source_post_url.is_empty() && !lead.source_post_url.is_empty() {
                                        new_l.source_post_url = lead.source_post_url.clone();
                                    }
                                    // Giữ đủ source_text (1600 ký tự) để không cắt mất SĐT/Email xác minh ở cuối
                                    if new_l.source_text.chars().count() > 1600 {
                                        new_l.source_text = new_l.source_text.chars().take(1600).collect();
                                    }
                                    if !new_l.phone_mobile.is_empty() && lead.phone_mobile.is_empty() {
                                        got_mobile += 1;
                                    }
                                    kept_lead = Some(new_l);
                                }
                                None => {
                                    // /about lộ ra là phòng vé / phần mềm / sai tệp → loại bỏ luôn!
                                    dropped_after_about += 1;
                                    kept_lead = None;
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(l) = kept_lead {
            out.push(l);
        }
        // Giãn cách tự nhiên 3.2 - 5.2s giữa các hồ sơ để không bị FB đá phiên (logout cookie c_user/xs)
        let pace_ms = 3200 + ((idx as u64 * 419) % 2000);
        tokio::time::sleep(Duration::from_millis(pace_ms)).await;
    }
    println!(
        "[enrich HeyBay] Đã cào sâu /about cho {enriched_cnt} hồ sơ → thu thêm {got_mobile} SĐT di động · loại {dropped_after_about} sai tệp · loại {dropped_inactive} FB ngưng hoạt động (>180 ngày)."
    );
    out
}

/// Preload Hook tiêm qua CDP trước khi mở trang:
/// Bắt trực tiếp đối tượng `Story` từ luồng GraphQL `/api/graphql` + SSR `<script type="application/json">`
/// (lấy trọn vẹn nội dung bài viết đầy đủ không bị cắt `Xem thêm`, `creation_time` chính xác tới từng giây,
/// tác giả, link bài viết gốc và bình luận bổ sung SĐT của chính tác giả) + loại 100% bình luận trả lời dạo!
const JS_PRELOAD_HOOK: &str = r#"(() => {
  if (window.__FB_G_HOOKED__) return;
  window.__FB_G_HOOKED__ = true;
  window.__FB_STORIES__ = new Map();
  window.__FB_MEMBERS__ = new Map();
  window.__FB_GQL_OPS__ = new Map();

  function cleanPostLink(rawUrl, gSlug, postId) {
    if (rawUrl && typeof rawUrl === 'string') {
      try {
        const u = new URL(rawUrl, 'https://www.facebook.com');
        if (u.searchParams.has('comment_id')) u.searchParams.delete('comment_id');
        for (const k of Array.from(u.searchParams.keys())) {
          if (k.startsWith('__cft__') || ['__tn__','ref','fs','notif_id','notif_t','rdid','share_url'].includes(k)) u.searchParams.delete(k);
        }
        const q = u.searchParams.toString();
        return 'https://www.facebook.com' + u.pathname.replace(/\/+$/, '') + (q ? '?' + q : '');
      } catch {}
    }
    if (gSlug && postId) return 'https://www.facebook.com/groups/' + gSlug + '/posts/' + postId;
    return '';
  }

  const SKIP = new Set(['comments','display_comments','relevant_comments','top_level_comments','comment_list_renderer','feedback_context','ufi_renderer','profile_picture','extensions','tracking']);

  function findMsg(n, d) {
    if (!n || typeof n !== 'object' || d > 12) return '';
    if (n.message && typeof n.message.text === 'string' && n.message.text.trim().length >= 8) return n.message.text.trim();
    if (n.story_message && typeof n.story_message.text === 'string' && n.story_message.text.trim().length >= 8) return n.story_message.text.trim();
    if (Array.isArray(n)) { for (const x of n) { const t = findMsg(x, d + 1); if (t) return t; } return ''; }
    for (const k of ['content','story','comet_sections','message_container','message','attached_story','title_with_entities']) {
      if (n[k] && typeof n[k] === 'object') { const t = findMsg(n[k], d + 1); if (t) return t; }
    }
    for (const k of Object.keys(n)) {
      if (SKIP.has(k)) continue;
      if (n[k] && typeof n[k] === 'object') { const t = findMsg(n[k], d + 1); if (t) return t; }
    }
    return '';
  }

  function findTime(o, d) {
    if (!o || typeof o !== 'object' || d > 12) return 0;
    if (typeof o.creation_time === 'number' && o.creation_time > 1500000000 && o.creation_time < 2200000000) return o.creation_time;
    if (Array.isArray(o)) { for (const x of o) { const t = findTime(x, d + 1); if (t) return t; } return 0; }
    for (const k of ['metadata','context_layout','timestamp','story','comet_sections','creation_story','header']) {
      if (o[k] && typeof o[k] === 'object') { const t = findTime(o[k], d + 1); if (t) return t; }
    }
    for (const k of Object.keys(o)) {
      if (SKIP.has(k)) continue;
      if (o[k] && typeof o[k] === 'object') { const t = findTime(o[k], d + 1); if (t) return t; }
    }
    return 0;
  }

  function findActor(o, d) {
    if (!o || typeof o !== 'object' || d > 11) return null;
    if (Array.isArray(o.actors) && o.actors.length > 0 && o.actors[0] && o.actors[0].name) {
      const a = o.actors[0];
      const uid = /^\d{6,20}$/.test(String(a.id || '')) ? String(a.id) : '';
      let u = String(a.url || a.profile_url || '').trim();
      if (!u && uid) u = 'https://www.facebook.com/profile.php?id=' + uid;
      return { uid, name: String(a.name || '').trim(), url: u };
    }
    if (Array.isArray(o)) { for (const x of o) { const a = findActor(x, d + 1); if (a) return a; } return null; }
    for (const k of ['story','content','context_layout','comet_sections','actor_photo','title']) {
      if (o[k] && typeof o[k] === 'object') { const a = findActor(o[k], d + 1); if (a) return a; }
    }
    return null;
  }

  function findLink(o, d) {
    if (!o || typeof o !== 'object' || d > 12) return '';
    for (const k of ['wwwURL','permalink_url','url']) {
      if (typeof o[k] === 'string' && /(\/posts\/|\/permalink\/|multi_permalinks=|story_fbid=)/i.test(o[k]) && !o[k].includes('comment_id=')) return o[k];
    }
    if (Array.isArray(o)) { for (const x of o) { const u = findLink(x, d + 1); if (u) return u; } return ''; }
    for (const k of ['metadata','context_layout','story','comet_sections','feedback','timestamp','header','title']) {
      if (o[k] && typeof o[k] === 'object') { const u = findLink(o[k], d + 1); if (u) return u; }
    }
    return '';
  }

  function findPostId(o, d) {
    if (!o || typeof o !== 'object' || d > 8) return '';
    for (const k of ['post_id', 'legacy_story_id', 'story_fbid']) {
      const v = String(o[k] || '').trim();
      if (/^\d{6,22}$/.test(v)) return v;
    }
    if (Array.isArray(o)) { for (const x of o) { const id = findPostId(x, d + 1); if (id) return id; } return ''; }
    for (const k of ['story','comet_sections','context_layout','metadata','feedback']) {
      if (o[k] && typeof o[k] === 'object') { const id = findPostId(o[k], d + 1); if (id) return id; }
    }
    return '';
  }

  function findPublicComments(o, out, seenCmt, d) {
    if (!o || typeof o !== 'object' || d > 14 || out.length >= 8) return;
    if (Array.isArray(o)) { for (const x of o) findPublicComments(x, out, seenCmt, d + 1); return; }
    if (o.__typename === 'Comment' || (o.body && typeof o.body.text === 'string' && o.author)) {
      const txt = String(o.body?.text || '').trim();
      if (txt.length >= 12) {
        const cid = String(o.legacy_fbid || o.id || '').trim();
        const cname = String(o.author?.name || '').trim();
        const cuid = /^\d{6,20}$/.test(String(o.author?.id || '')) ? String(o.author.id) : '';
        let clink = String(o.author?.url || o.author?.profile_url || '').split('?')[0];
        if (!clink && cuid) clink = 'https://www.facebook.com/profile.php?id=' + cuid;
        const fp = (cid || cname + '::' + txt.slice(0, 60)).toLowerCase();
        if (!seenCmt.has(fp)) {
          seenCmt.add(fp);
          out.push({ comment_id: cid, author: cname, author_link: clink, text: txt.slice(0, 800) });
        }
      }
    }
    for (const k of Object.keys(o)) {
      if (k === 'profile_picture' || k === 'extensions' || k === 'tracking') continue;
      if (o[k] && typeof o[k] === 'object') findPublicComments(o[k], out, seenCmt, d + 1);
    }
  }

  function findAuthorSelfComments(o, uid, name, out, d) {
    if (!o || typeof o !== 'object' || d > 14 || out.length >= 4) return;
    if (Array.isArray(o)) { for (const x of o) findAuthorSelfComments(x, uid, name, out, d + 1); return; }
    if (o.__typename === 'Comment' || (o.body && typeof o.body.text === 'string' && o.author)) {
      const cu = String(o.author?.id || '');
      const cn = String(o.author?.name || '').trim();
      const same = (uid && cu === uid) || (name && cn && cn.toLowerCase() === name.toLowerCase() && !/ẩn danh|anonymous/i.test(cn));
      if (same && o.body?.text && !out.includes(o.body.text)) out.push(o.body.text);
    }
    for (const k of Object.keys(o)) {
      if (k === 'profile_picture' || k === 'extensions' || k === 'tracking') continue;
      if (o[k] && typeof o[k] === 'object') findAuthorSelfComments(o[k], uid, name, out, d + 1);
    }
  }

  function relHintFromUnix(ct) {
    if (!ct || ct < 1500000000) return '';
    const diff = Math.max(60, Math.floor(Date.now() / 1000) - ct);
    if (diff < 3600) return Math.max(1, Math.round(diff / 60)) + ' phút';
    if (diff < 86400) return Math.max(1, Math.round(diff / 3600)) + ' giờ';
    return Math.floor(diff / 86400) + ' ngày';
  }

  function walk(o, d) {
    if (!o || typeof o !== 'object' || d > 28) return;
    if (Array.isArray(o)) { for (const x of o) walk(x, d + 1); return; }
    const isStory = o.__typename === 'Story' || (o.comet_sections && (o.comet_sections.content || o.comet_sections.context_layout));
    if (isStory && (o.post_id || o.wwwURL || o.comet_sections)) {
      const pid = String(o.post_id || '').trim() || findPostId(o, 0);
      const body = findMsg(o.comet_sections ? (o.comet_sections.content || o) : o, 0);
      const ct = findTime(o, 0);
      const act = findActor(o, 0);
      const rawUrl = findLink(o, 0);
      if (body && body.length >= 16) {
        const gm = location.pathname.match(/\/groups\/([^/?#]+)/i);
        const gSlug = gm ? gm[1] : '';
        const link = cleanPostLink(rawUrl, gSlug, pid);
        const author = (act && act.name) || 'Người tham gia ẩn danh';
        const selfCmts = [];
        const pubCmts = [];
        const fbRoot = o.comet_sections?.feedback || o.feedback || null;
        if (act && (act.uid || act.name)) findAuthorSelfComments(fbRoot, act.uid, act.name, selfCmts, 0);
        if (fbRoot) findPublicComments(fbRoot, pubCmts, new Set(), 0);
        const fullBody = selfCmts.length ? (body + '\n' + selfCmts.join('\n')) : body;
        const hint = relHintFromUnix(ct);
        const formattedText = hint ? (author + ' · ' + hint + '\n' + fullBody) : fullBody;
        const key = pid || link || (author + '::' + body.slice(0, 70));
        const prev = window.__FB_STORIES__.get(key);
        const mergedPub = (prev && Array.isArray(prev.public_comments) && prev.public_comments.length >= pubCmts.length)
          ? prev.public_comments : pubCmts;
        window.__FB_STORIES__.set(key, {
          author: author,
          author_link: (act && act.url) || (prev && prev.author_link) || '',
          link: link || (prev && prev.link) || '',
          text: (!prev || formattedText.length >= prev.text.length) ? formattedText : prev.text,
          time_hint: hint || (prev && prev.time_hint) || '',
          public_comments: mergedPub
        });
      }
    }
    for (const k of Object.keys(o)) {
      if (SKIP.has(k)) continue;
      if (o[k] && typeof o[k] === 'object') walk(o[k], d + 1);
    }
  }

  const MEMBER_EDGE_KEYS = new Set(['new_members', 'new_forum_members', 'group_member_profiles', 'members', 'people', 'recent_members', 'group_admins', 'members_with_things_in_common']);

  function extractMemberSub(node, edge) {
    const bits = [];
    const add = (v) => {
      const s = typeof v === 'string' ? v.trim() : (v && typeof v.text === 'string' ? v.text.trim() : '');
      if (s && s.length >= 2 && s.length <= 180 && !bits.includes(s)) bits.push(s);
    };
    add(node.bio_text);
    add(node.subtitle_text);
    add(node.work_info);
    add(node.work_subtitle);
    if (Array.isArray(node.profile_status_text)) node.profile_status_text.forEach(add);
    else add(node.profile_status_text);
    if (edge && edge.join_status_text) add(edge.join_status_text);
    if (node.group_membership && node.group_membership.join_status_text) add(node.group_membership.join_status_text);
    return bits.join(' · ').slice(0, 240);
  }

  function recordMemberNode(node, edge) {
    if (!node || typeof node !== 'object') return false;
    const uid = /^\d{6,20}$/.test(String(node.id || '')) ? String(node.id) : '';
    const name = typeof node.name === 'string' ? node.name.trim() : '';
    const tn = String(node.__typename || '');
    const looksUser = tn === 'User' || tn === 'GroupUser' || tn === 'GroupMember' || !!(node.bio_text || node.profile_url || (edge && edge.join_status_text));
    if (!looksUser || (!uid && !name)) return false;
    let url = String(node.url || node.profile_url || '').trim();
    if (uid) url = 'https://www.facebook.com/profile.php?id=' + uid;
    else if (url && url.startsWith('/')) url = 'https://www.facebook.com' + url;
    if (!url) return false;
    const sub = extractMemberSub(node, edge);
    const key = uid ? ('uid:' + uid) : url;
    const prev = window.__FB_MEMBERS__.get(key);
    window.__FB_MEMBERS__.set(key, {
      uid: uid || (prev && prev.uid) || '',
      url: uid ? url : ((prev && prev.url) || url),
      name: name || (prev && prev.name) || '',
      sub: (prev && prev.sub && prev.sub.length > sub.length) ? prev.sub : sub,
    });
    return true;
  }

  function walkMembers(o, d, friendlyName, inMemberCtx) {
    if (!o || typeof o !== 'object' || d > 24) return;
    if (Array.isArray(o)) { for (const x of o) walkMembers(x, d + 1, friendlyName, inMemberCtx); return; }
    if (Array.isArray(o.edges)) {
      let hitCount = 0;
      for (const edge of o.edges) {
        if (edge && edge.node && recordMemberNode(edge.node, edge)) hitCount++;
      }
      if ((hitCount > 0 || inMemberCtx) && o.page_info && typeof o.page_info === 'object' && friendlyName) {
        const op = window.__FB_GQL_OPS__.get(friendlyName);
        if (op && (o.page_info.end_cursor || o.page_info.has_next_page !== undefined)) {
          op.lastCursor = o.page_info.end_cursor || op.lastCursor || null;
          op.hasNextPage = !!o.page_info.has_next_page;
          op.memberHits = (op.memberHits || 0) + hitCount;
        }
      }
    }
    for (const k of Object.keys(o)) {
      if (k === 'profile_picture' || k === 'extensions' || k === 'tracking' || k === 'feedback') continue;
      if (o[k] && typeof o[k] === 'object') {
        walkMembers(o[k], d + 1, friendlyName, inMemberCtx || MEMBER_EDGE_KEYS.has(k));
      }
    }
  }

  function rememberGqlBody(body) {
    if (!body) return '';
    let text = '';
    if (typeof body === 'string') text = body;
    else if (body instanceof URLSearchParams) text = body.toString();
    else if (typeof FormData !== 'undefined' && body instanceof FormData) {
      const p = new URLSearchParams();
      for (const [k, v] of body.entries()) if (typeof v === 'string') p.append(k, v);
      text = p.toString();
    } else return '';
    if (!text.includes('doc_id') && !text.includes('fb_api_req_friendly_name')) return '';
    try {
      const params = new URLSearchParams(text);
      const friendlyName = params.get('fb_api_req_friendly_name') || '';
      const docId = params.get('doc_id') || '';
      if (!friendlyName || !/^\d{10,32}$/.test(docId)) return friendlyName;
      let variables = null;
      const rv = params.get('variables');
      if (rv) { try { variables = JSON.parse(rv); } catch {} }
      const prev = window.__FB_GQL_OPS__.get(friendlyName);
      window.__FB_GQL_OPS__.set(friendlyName, {
        friendlyName,
        docId,
        variables: variables || (prev && prev.variables) || null,
        at: Date.now(),
        lastCursor: (prev && prev.lastCursor) || null,
        hasNextPage: prev ? prev.hasNextPage : true,
        memberHits: (prev && prev.memberHits) || 0,
      });
      return friendlyName;
    } catch { return ''; }
  }

  function fbPageTokens() {
    const out = { dtsg: null, lsd: null, userId: null, jazoest: null };
    try {
      if (typeof window.require === 'function') {
        const d = window.require('DTSGInitialData');
        if (d && (d.token || d.initialToken)) out.dtsg = d.token || d.initialToken;
        const l = window.require('LSD');
        if (l && l.token) out.lsd = l.token;
        const u = window.require('CurrentUserInitialData');
        if (u && u.USER_ID) out.userId = u.USER_ID;
      }
    } catch {}
    if (!out.dtsg) { const el = document.querySelector('input[name="fb_dtsg"]'); if (el && el.value) out.dtsg = el.value; }
    if (!out.lsd) { const el = document.querySelector('input[name="lsd"]'); if (el && el.value) out.lsd = el.value; }
    if (!out.dtsg || !out.lsd) {
      for (const s of document.querySelectorAll('script:not([src])')) {
        const t = s.textContent || '';
        if (!out.dtsg) { const m = t.match(/"DTSGInitialData",\[\],\{"token":"([^"]+)"/) || t.match(/"DTSGInitData",\[\],\{"token":"([^"]+)"/); if (m) out.dtsg = m[1]; }
        if (!out.lsd) { const m = t.match(/"LSD",\[\],\{"token":"([^"]+)"/); if (m) out.lsd = m[1]; }
        if (out.dtsg && out.lsd) break;
      }
    }
    if (!out.userId) { const m = document.cookie.match(/(?:^|;\s*)c_user=(\d+)/); if (m) out.userId = m[1]; }
    if (out.dtsg) {
      let sum = 0;
      for (let i = 0; i < out.dtsg.length; i++) sum += out.dtsg.charCodeAt(i);
      out.jazoest = '2' + sum;
    }
    return out;
  }

  function ingest(raw, friendlyName) {
    if (!raw || typeof raw !== 'string' || raw.length < 140) return;
    const cleaned = raw.replace(/^for\s*\(;;\);\s*/, '');
    for (const line of cleaned.split('\n')) {
      const t = line.trim();
      if (!t || (t[0] !== '{' && t[0] !== '[')) continue;
      const hasStory = t.includes('Story') || t.includes('creation_time') || t.includes('comet_sections');
      const hasMember = t.includes('new_members') || t.includes('new_forum_members') || t.includes('group_member_profiles') || t.includes('join_status_text') || t.includes('"User"') || t.includes('GroupMember');
      if (!hasStory && !hasMember) continue;
      try {
        const obj = JSON.parse(t);
        if (hasStory) walk(obj, 0);
        if (hasMember) walkMembers(obj, 0, friendlyName || '', false);
      } catch {}
    }
  }

  const origFetch = window.fetch;
  window.fetch = async function (...args) {
    let fnName = '';
    try {
      const u = typeof args[0] === 'string' ? args[0] : (args[0] && args[0].url) || '';
      if ((u.includes('/api/graphql') || u.includes('/graphql')) && args[1] && args[1].body) {
        fnName = rememberGqlBody(args[1].body);
      }
    } catch {}
    const res = await origFetch.apply(this, args);
    try {
      const u = typeof args[0] === 'string' ? args[0] : (args[0] && args[0].url) || '';
      if (u.includes('/api/graphql') || u.includes('/graphql')) res.clone().text().then((t) => ingest(t, fnName)).catch(() => {});
    } catch {}
    return res;
  };

  const origOpen = XMLHttpRequest.prototype.open;
  const origSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (m, u, ...rest) {
    this.__fbUrl = String(u || '');
    return origOpen.call(this, m, u, ...rest);
  };
  XMLHttpRequest.prototype.send = function (...args) {
    let fnName = '';
    if (this.__fbUrl && (this.__fbUrl.includes('/api/graphql') || this.__fbUrl.includes('/graphql'))) {
      try { fnName = rememberGqlBody(args[0]); } catch {}
      this.addEventListener('load', function () {
        try { if (typeof this.responseText === 'string') ingest(this.responseText, fnName); } catch {}
      });
    }
    return origSend.apply(this, args);
  };

  window.__FB_SCAN_SSR_AND_EXPAND__ = function () {
    for (const sc of document.querySelectorAll('script[type="application/json"]:not([data-fb-parsed])')) {
      sc.setAttribute('data-fb-parsed', '1');
      const txt = sc.textContent || '';
      if (txt.includes('comet_sections') || txt.includes('creation_time') || txt.includes('Story') || txt.includes('new_members') || txt.includes('group_member_profiles')) ingest(txt, '');
    }
    for (const btn of document.querySelectorAll('div[role="button"]')) {
      const t = (btn.innerText || '').trim().toLowerCase();
      if (t === 'xem thêm' || t === 'see more') { try { btn.click(); } catch {} }
    }
  };

  window.__FB_SCAN_SSR_MEMBERS__ = function () {
    for (const sc of document.querySelectorAll('script[type="application/json"]:not([data-fb-mparsed])')) {
      sc.setAttribute('data-fb-mparsed', '1');
      const txt = sc.textContent || '';
      if (txt.includes('new_members') || txt.includes('new_forum_members') || txt.includes('group_member_profiles') || txt.includes('join_status_text')) {
        ingest(txt, '');
      }
    }
  };

  // Gọi chủ động phân trang GraphQL thành viên bằng doc_id + cursor đã học (tốc độ cao gấp ~5-10x DOM)
  window.__FB_CALL_MEMBER_GQL_NEXT__ = async function (maxPages) {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const ops = [...window.__FB_GQL_OPS__.values()];
    const PATS = [
      /GroupsCometMembersPageNewMembersSection.*Query$/i,
      /GroupsCometMembersPageNewForumMembersSection.*Query$/i,
      /GroupsCometMembersPage.*PaginationQuery$/i,
      /GroupsCometMembersPage.*RefetchQuery$/i,
      /GroupsCometMembers.*Query$/i,
    ];
    let picked = null;
    for (const re of PATS) {
      const hits = ops.filter((o) => o && o.docId && o.variables && re.test(o.friendlyName));
      if (hits.length) {
        hits.sort((a, b) => ((b.lastCursor ? 1 : 0) - (a.lastCursor ? 1 : 0)) || ((b.memberHits || 0) - (a.memberHits || 0)) || (b.at - a.at));
        picked = hits[0];
        break;
      }
    }
    if (!picked) return { ok: false, skipped: 'no-op', hasNext: false, pages: 0, added: 0 };
    if (!picked.lastCursor || picked.hasNextPage === false) {
      return { ok: false, skipped: 'no-cursor', op: picked.friendlyName, hasNext: false, pages: 0, added: 0 };
    }
    const tokens = fbPageTokens();
    if (!tokens.dtsg) return { ok: false, skipped: 'no-dtsg', op: picked.friendlyName, hasNext: false, pages: 0, added: 0 };

    const beforeSize = window.__FB_MEMBERS__.size;
    let pages = 0;
    let lastErr = '';
    const limitPages = Math.max(1, Math.min(8, Number(maxPages) || 3));

    for (let i = 0; i < limitPages; i++) {
      if (!picked.lastCursor || picked.hasNextPage === false) break;
      const curBefore = picked.lastCursor;
      let vars;
      try { vars = JSON.parse(JSON.stringify(picked.variables)); } catch { break; }
      const patch = (node) => {
        if (!node || typeof node !== 'object') return;
        for (const k of Object.keys(node)) {
          const v = node[k];
          if (v && typeof v === 'object') patch(v);
          else if (/^(cursor|after)$/i.test(k) && (typeof v === 'string' || v === null)) node[k] = curBefore;
          else if (/^(count|first)$/i.test(k) && typeof v === 'number') node[k] = Math.max(v, 25);
        }
      };
      patch(vars);
      const body = new URLSearchParams();
      body.set('av', tokens.userId || '0');
      body.set('__user', tokens.userId || '0');
      body.set('__a', '1');
      body.set('__req', '1');
      body.set('dpr', '1');
      body.set('__ccg', 'EXCELLENT');
      if (tokens.lsd) body.set('lsd', tokens.lsd);
      body.set('fb_dtsg', tokens.dtsg);
      if (tokens.jazoest) body.set('jazoest', tokens.jazoest);
      body.set('doc_id', String(picked.docId));
      body.set('variables', JSON.stringify(vars));
      body.set('server_timestamps', 'true');
      body.set('fb_api_caller_class', 'RelayModern');
      body.set('fb_api_req_friendly_name', picked.friendlyName);

      try {
        const res = await origFetch.call(window, '/api/graphql/', {
          method: 'POST',
          credentials: 'include',
          headers: {
            'content-type': 'application/x-www-form-urlencoded',
            'x-fb-friendly-name': picked.friendlyName,
            'x-asbd-id': '129477',
          },
          body: body.toString(),
        });
        if (!res.ok) { lastErr = 'HTTP ' + res.status; break; }
        const txt = await res.text();
        if (txt.includes('"errors"') && !txt.includes('"edges"')) { lastErr = 'gql-error'; break; }
        picked.hasNextPage = false;
        ingest(txt, picked.friendlyName);
        pages++;
        if (picked.lastCursor === curBefore) { picked.hasNextPage = false; break; }
      } catch (e) {
        lastErr = String(e && e.message || e);
        break;
      }
      if (i + 1 < limitPages && picked.hasNextPage) {
        await sleep(550 + Math.floor(Math.random() * 500));
      }
    }
    return {
      ok: pages > 0 && !lastErr,
      op: picked.friendlyName,
      pages,
      added: Math.max(0, window.__FB_MEMBERS__.size - beforeSize),
      hasNext: !!picked.hasNextPage && !!picked.lastCursor,
      error: lastErr || '',
    };
  };
})();"#;

const JS_COLLECT_POSTS: &str = r#"() => {
  if (window.__FB_SCAN_SSR_AND_EXPAND__) window.__FB_SCAN_SSR_AND_EXPAND__();
  const out = [];
  const seenLinks = new Set();
  const seenBodyFp = new Set();
  const bodyFpOf = (raw) => {
    const lines = String(raw || '').split('\n').map(s => s.trim()).filter(Boolean);
    const bodyOnly = (lines.length >= 2 && /·/.test(lines[0])) ? lines.slice(1).join(' ') : lines.join(' ');
    return bodyOnly
      .replace(/\b(?:xem thêm|see more)\b/gi, ' ')
      .replace(/[^\p{L}\p{N}]+/gu, ' ')
      .trim()
      .slice(0, 60)
      .toLowerCase();
  };
  const isCommentArt = (el) => {
    const art = el && el.closest ? el.closest('div[role="article"]') : null;
    if (!art) return false;
    const al = (art.getAttribute('aria-label') || '').trim();
    return /^(Bình luận|Comment|Phản hồi|Reply|Trả lời)/i.test(al);
  };
  const curGroupSlug = (location.pathname.match(/\/groups\/([^/?#]+)/i) || [])[1] || '';

  // 1. Nguồn chính: GraphQL + SSR Relay Story (chính xác 100%, không bao giờ dính bình luận)
  if (window.__FB_STORIES__) {
    for (const item of window.__FB_STORIES__.values()) {
      if (item.link) seenLinks.add(item.link);
      const fp = bodyFpOf(item.text);
      if (fp.length >= 16) seenBodyFp.add(fp);
      out.push(item);
    }
  }

  // 2. Nguồn dự phòng DOM: thẻ bài viết trong div[role="feed"] (chỉ lọc bỏ bình luận, giữ lại link permalink trên bài gốc)
  const feed = document.querySelector('div[role="feed"]');
  if (feed) {
    for (const card of feed.children) {
      const msgEl = card.querySelector('[data-ad-rendering-role="story_message"], [data-ad-preview="message"], [data-ad-comet-preview="message"]');
      if (!msgEl || isCommentArt(msgEl)) continue;
      const body = (msgEl.innerText || '').trim();
      if (body.length < 20) continue;
      const fp = bodyFpOf(body);
      if (fp.length >= 16 && seenBodyFp.has(fp)) continue;

      let link = '', fallbackLink = '', timeHint = '', author = '', authorLink = '';
      for (const a of card.querySelectorAll('a[href]')) {
        const h = a.getAttribute('href') || '';
        if (!h) continue;
        if (/\/posts\/|\/permalink\/|story_fbid=|multi_permalinks=/i.test(h)) {
          let candLink = '';
          try {
            const u = new URL(h, 'https://www.facebook.com');
            const mPath = u.pathname.match(/\/groups\/([^/]+)\/(?:posts|permalink)\/(\d+)/i);
            const mMp = u.searchParams.get('multi_permalinks') || u.searchParams.get('story_fbid') || '';
            if (mPath) {
              candLink = 'https://www.facebook.com/groups/' + mPath[1] + '/posts/' + mPath[2];
            } else if (/^\d{6,}$/.test(mMp) && curGroupSlug) {
              candLink = 'https://www.facebook.com/groups/' + curGroupSlug + '/posts/' + mMp;
            } else {
              candLink = 'https://www.facebook.com' + u.pathname.replace(/\/+$/, '');
            }
          } catch { candLink = a.href.split('?')[0]; }
          if (h.includes('comment_id=') || h.includes('reply_comment_id=') || isCommentArt(a)) {
            if (!fallbackLink && candLink) fallbackLink = candLink;
            continue;
          }
          link = candLink;
          const lbl = (a.getAttribute('aria-label') || a.innerText || '').trim();
          if (lbl && !timeHint) timeHint = lbl;
          break;
        }
      }
      if (!link && fallbackLink) link = fallbackLink;
      // Khi GraphQL/SSR đang bắt được story có permalink thật -> không xả bản DOM thiếu link gây trùng & đốt quota max_posts
      if (!link && window.__FB_STORIES__ && window.__FB_STORIES__.size > 0) continue;
      if (link && seenLinks.has(link)) continue;
      const hEl = card.querySelector('h2, h3, h4, strong');
      if (hEl && !isCommentArt(hEl)) {
        author = (hEl.innerText || '').split('\n')[0].trim();
        const aa = hEl.querySelector('a[href]') || hEl.closest('a[href]');
        if (aa && aa.href) authorLink = aa.href.split('?')[0];
      }
      if (!author) author = 'Người tham gia ẩn danh';
      const pubCmts = [];
      for (const ca of card.querySelectorAll('div[role="article"]')) {
        const al = (ca.getAttribute('aria-label') || '').trim();
        if (!/^(Bình luận|Comment|Phản hồi|Reply|Trả lời)/i.test(al)) continue;
        const ctxt = Array.from(ca.querySelectorAll('div[dir="auto"]')).map(x => (x.innerText || '').trim()).filter(Boolean).join(' ').trim();
        if (ctxt.length < 12) continue;
        const cl = ca.querySelector('a[href*="comment_id="]');
        let cid = '';
        if (cl) {
          try { cid = new URL(cl.href).searchParams.get('comment_id') || ''; } catch {}
        }
        const caLink = ca.querySelector('a[href*="/user/"], a[href*="profile.php"], a[role="link"]');
        pubCmts.push({
          comment_id: cid,
          author: (caLink && caLink.innerText ? caLink.innerText.split('\n')[0].trim() : ''),
          author_link: (caLink && caLink.href ? caLink.href.split('?')[0] : ''),
          text: ctxt.slice(0, 800)
        });
        if (pubCmts.length >= 6) break;
      }
      const formatted = timeHint ? (author + ' · ' + timeHint + '\n' + body) : body;
      if (link) seenLinks.add(link);
      if (fp.length >= 16) seenBodyFp.add(fp);
      out.push({ author, author_link: authorLink, link, text: formatted, time_hint: timeHint, public_comments: pubCmts });
    }
  }
  return out;
}"#;

const JS_COLLECT_MEMBERS: &str = r#"() => {
  if (window.__FB_SCAN_SSR_MEMBERS__) window.__FB_SCAN_SSR_MEMBERS__();
  const SYS = new Set(['groups','watch','marketplace','gaming','events','help','settings','home.php','photo.php','photo','media','story.php','permalink.php','hashtag','browse','ajax','api','video.php','watch.php','notes','posts','comment','ufi','share','sharer.php','l.php','reel','reels','stories','notifications','messages','friends','bookmarks','pages','profile.php','login.php','reg','sharer','dialog','plugins','policies','privacy','terms','about','fundraisers','weather','offers','jobs','saved','memories','feeds','videos','live','search','people','public','business','creators','meta','facebook','login','checkpoint','recover','index.php','professional_dashboard','adsmanager','ad_center','climate','blooddonations','crisisresponse','meta_verified','privacy_center','support','latest']);
  const NOISE_LINE = /^(?:·|•|-|…|\.\.\.)$|bạn chung|mutual friend|đã tham gia|tham gia vào|joined|thành viên mới|new to group|đã thêm bởi|added by|quản trị viên|người kiểm duyệt|admin|moderator|thêm bạn bè|add friend|hủy lời mời|cancel request|theo dõi|đang theo dõi|follow|nhắn tin|message|mời làm|người đóng góp|top contributor|người có tiếng nói|xem tất cả|see all|tìm kiếm thành viên|find a member/i;
  const out = new Map();
  // 1. Nguồn chính: GraphQL + SSR Members đã bắt trong window.__FB_MEMBERS__ (sạch UID số + bio/work)
  if (window.__FB_MEMBERS__) {
    for (const [k, m] of window.__FB_MEMBERS__.entries()) {
      if (m && (m.uid || m.url)) out.set(k, { uid: m.uid || '', url: m.url || '', name: m.name || '', sub: m.sub || '' });
    }
  }
  const norm = (href) => {
    if (!href) return null;
    let u; try { u = new URL(href, location.href); } catch { return null; }
    if (!/(^|\.)facebook\.com$/.test(u.hostname)) return null;
    const parts = u.pathname.split('/').filter(Boolean);
    if (parts.length >= 4 && parts[0] === 'groups' && parts[2] === 'user') {
      const uid = parts[3];
      if (/^\d{6,20}$/.test(uid)) {
        return { uid, url: 'https://www.facebook.com/profile.php?id=' + uid };
      }
      return { uid: '', url: 'https://www.facebook.com/groups/' + parts[1] + '/user/' + uid + '/' };
    }
    const qid = u.searchParams.get('id') || '';
    if (u.pathname === '/profile.php' && /^\d{6,20}$/.test(qid))
      return { uid: qid, url: 'https://www.facebook.com/profile.php?id=' + qid };
    if (parts.length === 1 && !SYS.has(parts[0].toLowerCase()) && !/\.(php|html?)$/i.test(parts[0])) {
      if (/^\d{6,20}$/.test(parts[0]))
        return { uid: parts[0], url: 'https://www.facebook.com/profile.php?id=' + parts[0] };
      return { uid: '', url: 'https://www.facebook.com/' + parts[0] };
    }
    return null;
  };
  const root = document.querySelector('[role="main"]') || document;
  for (const a of root.querySelectorAll('a[href]')) {
    const info = norm(a.getAttribute('href'));
    if (!info) continue;
    const { uid, url } = info;
    let name = (a.innerText || a.textContent || '').trim().replace(/\s+/g, ' ');
    if (name.length > 80 || NOISE_LINE.test(name)) name = '';
    if (!name) {
      let node = a;
      for (let i = 0; i < 4 && node; i++) {
        node = node.parentElement; if (!node || node === root) break;
        const first = (node.innerText || '').split('\n').map(s => s.trim()).filter(s => s && !NOISE_LINE.test(s))[0] || '';
        if (first.length >= 2 && first.length <= 70) { name = first; break; }
      }
    }
    // Ưu tiên giữ 100% thành viên có UID số ngay cả khi DOM chưa render kịp tên
    if (!uid && (!name || name.length < 2)) continue;
    let sub = '';
    const card = a.closest('[role="listitem"]');
    if (card && card !== root) {
      const lines = (card.innerText || '').split('\n').map(s => s.trim()).filter(Boolean);
      const rest = lines.filter(l => l !== name && !NOISE_LINE.test(l) && l.length <= 140);
      if (rest.length) sub = [...new Set(rest)].join(' · ').slice(0, 240);
    }
    if (!sub) {
      let sn = a;
      for (let i = 0; i < 8 && sn; i++) {
        sn = sn.parentElement; if (!sn || sn === root) break;
        const lines = (sn.innerText || '').split('\n').map(s => s.trim()).filter(Boolean);
        if (lines.length >= 2 && lines.length <= 14) {
          const rest = lines.filter(l => l !== name && !NOISE_LINE.test(l) && l.length <= 140);
          if (rest.length) { sub = [...new Set(rest)].join(' · ').slice(0, 240); break; }
        }
      }
    }
    const key = uid ? ('uid:' + uid) : url;
    const old = out.get(key);
    if (!old) out.set(key, { uid, url, name, sub });
    else out.set(key, { uid: old.uid || uid, url: old.uid ? old.url : url, name: old.name || name, sub: old.sub.length >= sub.length ? old.sub : sub });
  }
  return [...out.values()].sort((a, b) => (a.uid ? 0 : 1) - (b.uid ? 0 : 1));
}"#;

const JS_TRIGGER_MEMBER_SEARCH: &str = r#"() => {
  const kw = __KW__;
  const inp =
    document.querySelector('input[placeholder*="thành viên" i]') ||
    document.querySelector('input[placeholder*="member" i]') ||
    document.querySelector('input[aria-label*="thành viên" i]') ||
    document.querySelector('input[aria-label*="member" i]') ||
    document.querySelector('[role="main"] input[type="search"]') ||
    document.querySelector('[role="main"] input[type="text"]');
  if (!inp) return false;
  const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
  if (!setter) return false;
  try {
    inp.focus();
    if (inp._valueTracker) inp._valueTracker.setValue(kw === '' ? '__force_clear__' : '__force_change__');
    setter.call(inp, kw);
    inp.dispatchEvent(new InputEvent('input', { bubbles: true, data: kw, inputType: kw ? 'insertText' : 'deleteContentBackward' }));
    inp.dispatchEvent(new Event('change', { bubbles: true }));
    inp.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true }));
    inp.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true }));
    return true;
  } catch { return false; }
}"#;

fn append_jsonl<T: Serialize>(path: &str, rows: &[T]) {
    if rows.is_empty() { return; }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        for r in rows {
            if let Ok(line) = serde_json::to_string(r) {
                let _ = writeln!(f, "{line}");
            }
        }
    }
}

fn load_jsonl<T: for<'de> Deserialize<'de>>(path: &str) -> Vec<T> {
    let mut out = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(path) {
        for line in raw.lines() {
            if let Ok(v) = serde_json::from_str::<T>(line) { out.push(v); }
        }
    }
    out
}

fn write_csvs(out_dir: &str, posts: &[PostRec], members: &[MemberLink], leads: &[LeadRec]) {
    let mut csv = String::from("\u{feff}author,author_link,link,text\n");
    for p in posts {
        csv.push_str(&[csv_escape(&p.author), csv_escape(&p.author_link), csv_escape(&p.link), csv_escape(&p.text)].join(","));
        csv.push('\n');
    }
    let _ = std::fs::write(format!("{out_dir}/posts.csv"), csv);
    let mut sorted_members: Vec<(String, &MemberLink)> = members
        .iter()
        .map(|m| {
            let u = if !m.uid.is_empty() { m.uid.clone() } else { extract_numeric_uid(&m.url) };
            (u, m)
        })
        .collect();
    sorted_members.sort_by(|a, b| a.0.is_empty().cmp(&b.0.is_empty()));
    let mut csv = String::from("\u{feff}uid,name,profile_url,subtitle\n");
    let mut uid_lines: Vec<String> = Vec::new();
    let mut seen_uids: HashSet<String> = HashSet::new();
    for (uid, m) in sorted_members {
        if !uid.is_empty() && seen_uids.insert(uid.clone()) {
            uid_lines.push(uid.clone());
        }
        csv.push_str(&[csv_escape(&uid), csv_escape(&m.name), csv_escape(&m.url), csv_escape(&m.sub)].join(","));
        csv.push('\n');
    }
    let _ = std::fs::write(format!("{out_dir}/members.csv"), csv);
    if !uid_lines.is_empty() {
        let _ = std::fs::write(format!("{out_dir}/uids.txt"), uid_lines.join("\n") + "\n");
    }
    let mut csv = String::from("\u{feff}tier,category,age,author,contacts,zalo_url,emails,link,author_link,matched,text,opening_script\n");
    for l in leads {
        csv.push_str(
            &[
                csv_escape(&l.tier),
                csv_escape(&l.category),
                csv_escape(&l.age_label),
                csv_escape(&l.author),
                csv_escape(&l.contacts.join(" ")),
                csv_escape(&l.zalo_url),
                csv_escape(&l.emails.join(" ")),
                csv_escape(&l.link),
                csv_escape(&l.author_link),
                csv_escape(&l.matched.join(" | ")),
                csv_escape(&l.text),
                csv_escape(&l.opening_script),
            ]
            .join(","),
        );
        csv.push('\n');
    }
    let _ = std::fs::write(format!("{out_dir}/leads_filtered.csv"), csv);
    let _ = std::fs::write(format!("{out_dir}/leads_filtered.json"), serde_json::to_string_pretty(leads).unwrap_or_else(|_| "[]".into()));
}

#[tokio::main]
async fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(_) => { eprintln!("{}", usage()); std::process::exit(2); }
    };
    if let Err(e) = run(&args).await {
        eprintln!("LỖI: {e}");
        std::process::exit(1);
    }
}

/// Chữ ký feed: "<số story GraphQL + thẻ feed>:<chiều cao trang>" — đổi khi Facebook nạp thêm nội dung.
async fn feed_signature(page: &chromiumoxide::Page) -> String {
    page.evaluate("() => ((window.__FB_STORIES__ ? window.__FB_STORIES__.size : 0) + document.querySelectorAll('div[role=\"feed\"] > div, div[role=\"article\"]').length) + ':' + (document.body ? document.body.scrollHeight : 0)")
        .await
        .ok()
        .and_then(|r| r.value().cloned())
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_default()
}

/// Chờ trang có nội dung (≥ min_articles bài và chiều cao > 0), tối đa max_ms.
/// Thay sleep cố định 5–6 giây: trang nhanh thì đi tiếp ngay, chậm thì chờ đủ.
async fn wait_feed_ready(page: &chromiumoxide::Page, min_articles: i64, max_ms: u64) {
    let steps = (max_ms / 250).max(1);
    for _ in 0..steps {
        let sig = feed_signature(page).await;
        let mut it = sig.split(':');
        let cnt: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let h: i64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        if cnt >= min_articles && h > 0 {
            tokio::time::sleep(Duration::from_millis(350)).await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Sau khi cuộn: chờ chữ ký feed thay đổi (tối đa max_ms) thay cho sleep cố định.
async fn wait_feed_growth(page: &chromiumoxide::Page, before: &str, max_ms: u64) {
    let steps = (max_ms / 200).max(1);
    for _ in 0..steps {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if feed_signature(page).await != before {
            tokio::time::sleep(Duration::from_millis(150)).await;
            return;
        }
    }
}

async fn page_flag(page: &chromiumoxide::Page, js: &str) -> bool {
    page.evaluate(js).await.ok().and_then(|r| r.value().and_then(|v| v.as_bool())).unwrap_or(false)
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

/// Proxy HTTP có dạng scheme://user:pass@host:port → Chromium không dùng được
/// trực tiếp (ERR_NO_SUPPORTED_PROXIES) nên bật relay TCP ở 127.0.0.1 chèn
/// Proxy-Authorization vào CONNECT/HTTP rồi mới tới proxy thật. Trả về
/// "127.0.0.1:<port>" cho --proxy-server. Proxy không có thông tin đăng nhập
/// (hoặc SOCKS) → None, dùng thẳng như cũ.
/// Relay TCP nội bộ hỗ trợ CẢ HTTP Basic Auth LẪN SOCKS5 có user:pass (RFC 1928/1929 + ATYP=0x03 remote DNS),
/// nên Chromium không bao giờ bị lỗi `ERR_NO_SUPPORTED_PROXIES`.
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

// ---------- THAM GIA NHÓM (--join) ----------
// Nguyên tắc an toàn: nhóm có câu hỏi xét duyệt / ô nhập liệu thì KHÔNG tự
// bịa câu trả lời — ghi lại nguyên văn câu hỏi vào summary để người duyệt
// quyết. Hộp thoại chỉ có nội quy + nút gửi thì bấm gửi là hoàn tất.
const JS_JOIN_PROBE: &str = r#"() => {
  const btns = [...document.querySelectorAll('div[role="button"], button, a[role="button"]')];
  const find = (re) => btns.some(b => re.test((b.innerText || '').trim()));
  const member = find(/^(Đã tham gia|Joined)/i);
  const pending = find(/Đang chờ|Pending|Đã gửi yêu cầu|Cancel request|Hủy yêu cầu/i);
  const joinBtn = find(/^(Tham gia nhóm|Join group|Tham gia|Join)$/i);
  return JSON.stringify({member, pending, joinBtn});
}"#;

const JS_JOIN_CLICK: &str = r#"() => {
  const btns = [...document.querySelectorAll('div[role="button"], button, a[role="button"]')];
  const b = btns.find(x => /^(Tham gia nhóm|Join group|Tham gia|Join)$/i.test((x.innerText || '').trim()));
  if (b) { b.click(); return true; }
  return false;
}"#;

const JS_DIALOG_PROBE: &str = r#"() => {
  const dlg = document.querySelector('div[role="dialog"]');
  if (!dlg) return JSON.stringify({dialog: false});
  const inputs = dlg.querySelectorAll('textarea, input[type="text"]').length;
  const labels = [...dlg.querySelectorAll('label, h1, h2, h3')].map(e => (e.innerText || '').trim()).filter(t => t.length > 2 && t.length < 300);
  const text = (dlg.innerText || '').slice(0, 2000);
  return JSON.stringify({dialog: true, inputs, labels: labels.slice(0, 14), text});
}"#;

const JS_DIALOG_SUBMIT: &str = r#"() => {
  const dlg = document.querySelector('div[role="dialog"]');
  if (!dlg) return false;
  const btns = [...dlg.querySelectorAll('div[role="button"], button')];
  const b = btns.find(x => /^(Gửi|Đồng ý|Gửi yêu cầu|Submit|Send|Agree|Xác nhận)/i.test((x.innerText || '').trim()));
  if (b) { b.click(); return true; }
  return false;
}"#;

async fn eval_json_str(page: &chromiumoxide::Page, js: &str) -> serde_json::Value {
    let raw: Option<String> = page.evaluate(js).await.ok()
        .and_then(|r| r.value().and_then(|v| v.as_str().map(|s| s.to_string())));
    raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null)
}

// Trả về (trạng thái, danh sách câu hỏi nếu có).
// Trạng thái: already_member | pending_approval | joined | needs_answers |
// no_join_button | checkpoint | load_error | unknown_after_click
async fn join_group(page: &chromiumoxide::Page, base: &str) -> (String, Vec<String>) {
    if page.goto(base).await.is_err() { return ("load_error".into(), vec![]); }
    wait_feed_ready(page, 0, 9000).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    if page_flag(page, "() => location.href.includes('checkpoint') || !!document.querySelector(\"input[name='email']\")").await {
        return ("checkpoint".into(), vec![]);
    }
    let p = eval_json_str(page, JS_JOIN_PROBE).await;
    if p["member"].as_bool().unwrap_or(false) { return ("already_member".into(), vec![]); }
    if p["pending"].as_bool().unwrap_or(false) { return ("pending_approval".into(), vec![]); }
    if !p["joinBtn"].as_bool().unwrap_or(false) { return ("no_join_button".into(), vec![]); }
    page_flag(page, JS_JOIN_CLICK).await;
    tokio::time::sleep(Duration::from_millis(3000)).await;
    let d = eval_json_str(page, JS_DIALOG_PROBE).await;
    if d["dialog"].as_bool().unwrap_or(false) {
        let n_inputs = d["inputs"].as_i64().unwrap_or(0);
        if n_inputs > 0 {
            let mut labels: Vec<String> = d["labels"].as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            if let Some(t) = d["text"].as_str() {
                if !t.is_empty() { labels.push(format!("[toàn văn hộp thoại] {t}")); }
            }
            return ("needs_answers".into(), labels);
        }
        page_flag(page, JS_DIALOG_SUBMIT).await;
        tokio::time::sleep(Duration::from_millis(3000)).await;
    }
    let p2 = eval_json_str(page, JS_JOIN_PROBE).await;
    if p2["member"].as_bool().unwrap_or(false) { return ("joined".into(), vec![]); }
    if p2["pending"].as_bool().unwrap_or(false) { return ("pending_approval".into(), vec![]); }
    ("unknown_after_click".into(), vec![])
}

async fn run(args: &Args) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&args.out_dir)?;
    // ---------- CHẾ ĐỘ CHỈ LỌC (lệnh user 26/11: "cào hết bài trong khoảng
    // thời gian đó, SAU ĐÓ tới bước lọc lead chất lượng") ----------
    // Tách hẳn hai pha: pha cào chỉ thu bài (posts.jsonl), pha lọc chạy độc
    // lập trên các file đã thu — lọc lại bao nhiêu lần cũng được, không phải
    // cào lại. Dùng: --filter-file <posts.jsonl> [--filter-file <file2>...]
    // --filter heysoft --out <thư mục kết quả>. Không mở trình duyệt.
    if !args.filter_files.is_empty() {
        let cfg = match &args.filter {
            Some(c) => c,
            None => { println!("[lỗi] chế độ chỉ lọc cần --filter (heysoft hoặc file JSON)"); return Ok(()); }
        };
        let data_dir = if !args.state_path.is_empty() {
            std::path::Path::new(&args.state_path).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()
        } else if !args.profile.is_empty() {
            std::path::Path::new(&args.profile).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            format!("{}/fb-crawler/data", std::env::var("HOME").unwrap_or_default())
        };
        let blocklist_path = if !args.blocklist_path.is_empty() { args.blocklist_path.clone() } else { format!("{data_dir}/seller_blocklist.json") };
        let signals_path = format!("{data_dir}/crawl_signals.json");
        let signals: FilterSignals = std::fs::read_to_string(&signals_path).ok()
            .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let seller_blocklist: HashSet<String> = load_blocklist(&blocklist_path);
        let mut posts: Vec<PostRec> = Vec::new();
        let mut keys: HashSet<String> = HashSet::new();
        for f in &args.filter_files {
            let loaded = load_jsonl::<PostRec>(f);
            let mut added = 0usize;
            for p in loaded {
                if keys.insert(post_key(&p)) { posts.push(p); added += 1; }
            }
            println!("[lọc-only] {f}: +{added} bài (sau khử trùng)");
        }
        let phone_re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        // cur_group để trống: file gộp nhiều nhóm nên mọi nhóm trong tín hiệu
        // liên nhóm đều tính là "nhóm khác" (chặt hơn lọc tại chỗ một chút).
        let (leads, st) = apply_filter_x(&posts, cfg, &phone_re, &seller_blocklist, &signals, "");
        println!("[lọc] {}/{} bài đạt điều kiện lọc → leads_filtered.csv/json (loại: cũ {} · không mốc {} · blocklist {} · giọng seller {} · trích dẫn {} · tác giả đa nhóm {} · đăng chéo {})",
            leads.len(), posts.len(), st.stale, st.no_age, st.blocked_uid, st.seller_gate, st.quote_reply, st.author_multi, st.dup_crosspost);
        write_csvs(&args.out_dir, &posts, &[], &leads);
        let summary = serde_json::json!({
            "mode": "filter-only",
            "posts": posts.len(),
            "leads_filtered": leads.len(),
            "filter_stats": {
                "stale": st.stale, "no_age": st.no_age, "blocked_uid": st.blocked_uid,
                "seller_gate": st.seller_gate, "quote_reply": st.quote_reply,
                "author_multi": st.author_multi, "dup_crosspost": st.dup_crosspost,
            },
            "out_dir": args.out_dir,
        });
        let _ = std::fs::write(format!("{}/summary.json", args.out_dir), serde_json::to_string_pretty(&summary).unwrap_or_default());
        return Ok(());
    }
    let posts_path = format!("{}/posts.jsonl", args.out_dir);
    let members_path = format!("{}/members.jsonl", args.out_dir);

    let mut posts: Vec<PostRec> = if args.resume { load_jsonl(&posts_path) } else { Vec::new() };
    let mut members: Vec<MemberLink> = if args.resume { load_jsonl(&members_path) } else { Vec::new() };
    if !args.resume {
        let _ = std::fs::remove_file(&posts_path);
        let _ = std::fs::remove_file(&members_path);
    }
    let mut post_keys: HashSet<String> = posts.iter().map(|p| post_key(p)).collect();
    for m in members.iter_mut() {
        if m.uid.is_empty() {
            m.uid = extract_numeric_uid(&m.url);
        }
    }
    let mut member_keys: HashSet<String> = members.iter().map(member_dedup_key).collect();
    if args.resume && (!posts.is_empty() || !members.is_empty()) {
        println!("[resume] nối tiếp: {} bài + {} thành viên đã có sẵn", posts.len(), members.len());
    }

    // Watermark "chỉ bài mới" (lệnh user 26/11): file state nằm cạnh thư mục các profile
    // (cha của --profile) để dùng chung cho mọi acc/tool; --state ghi đè khi cần.
    let data_parent = std::path::Path::new(&args.profile).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let state_path = if !args.state_path.is_empty() { args.state_path.clone() } else { format!("{data_parent}/crawl_seen_posts.json") };
    let blocklist_path = if !args.blocklist_path.is_empty() { args.blocklist_path.clone() } else { format!("{data_parent}/seller_blocklist.json") };
    let mut seen_state: std::collections::HashMap<String, Vec<String>> = std::fs::read_to_string(&state_path).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let group_seen_key = group_base(&args.group);
    let mut group_seen: HashSet<String> = if args.fresh {
        HashSet::new()
    } else {
        seen_state.get(&group_seen_key).cloned().unwrap_or_default().into_iter().collect()
    };
    let mut skipped_seen = 0usize;
    let signals_path = format!("{data_parent}/crawl_signals.json");
    let signals: FilterSignals = std::fs::read_to_string(&signals_path).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let seller_blocklist: HashSet<String> = load_blocklist(&blocklist_path);
    if !seller_blocklist.is_empty() {
        println!("[loc] blocklist seller: {} UID ({})", seller_blocklist.len(), blocklist_path);
    }
    if args.fresh {
        println!("[fresh] Chế độ quét mới 100%: lấy toàn bộ bài mới trong cửa sổ ngày của nhóm.");
    } else if !group_seen.is_empty() {
        println!("[watermark] nhóm này đã thấy {} bài ở các lần cào trước — chỉ xử lý bài mới", group_seen.len());
    }

    // Genlogin-grade deterministic Antidetect Fingerprint theo từng profile (khớp 100% với warm-engage!)
    let prof_seed = std::path::Path::new(&args.profile)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&args.profile);
    let mut fp_hash: u64 = 0xcbf29ce484222325;
    for b in prof_seed.as_bytes() {
        fp_hash ^= *b as u64;
        fp_hash = fp_hash.wrapping_mul(0x100000001b3);
    }
    let fp_screens: &[(u32, u32)] = &[(1920, 1080), (1536, 864), (1366, 768), (1600, 900), (1440, 900), (1500, 950)];
    let fp_cpus: &[u32] = &[4, 6, 8, 8, 12];
    let fp_mems: &[u32] = &[4, 8, 8, 16];
    let fp_gpus: &[(&str, &str)] = &[
        ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) UHD Graphics 630 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce GTX 1650 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon(TM) Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) Iris(R) Xe Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3050 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
        ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
    ];
    let (fp_w, fp_h) = fp_screens[(fp_hash as usize) % fp_screens.len()];
    let fp_hc = fp_cpus[((fp_hash >> 8) as usize) % fp_cpus.len()];
    let fp_dm = fp_mems[((fp_hash >> 16) as usize) % fp_mems.len()];
    let (fp_vendor, fp_renderer) = fp_gpus[((fp_hash >> 24) as usize) % fp_gpus.len()];
    let fp_noise = (((fp_hash >> 32) % 3) as i32) + 1;
    let fp_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36";
    let gl_bundle = genlogin_guard_call(
        "launch_bundle",
        serde_json::json!({ "profile_dir": &args.profile, "proxy": &args.proxy }),
    );
    if let Some(ref b) = gl_bundle {
        if b.get("ok").and_then(|v| v.as_bool()) == Some(false) {
            let reason = b.get("error").and_then(|v| v.as_str()).unwrap_or("Proxy chết (pre-flight)");
            return Err(format!("Chặn mở Chrome để bảo vệ IP: {reason}").into());
        }
    }
    let fp_w = gl_bundle.as_ref().and_then(|b| b.get("width")).and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(fp_w);
    let fp_h = gl_bundle.as_ref().and_then(|b| b.get("height")).and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(fp_h);
    let fp_ua_s = gl_bundle.as_ref().and_then(|b| b.get("ua")).and_then(|v| v.as_str()).unwrap_or(fp_ua).to_string();
    let fp_tz = gl_bundle.as_ref().and_then(|b| b.get("tz")).and_then(|v| v.as_str()).unwrap_or("Asia/Ho_Chi_Minh").to_string();
    let gl_geo_lat = gl_bundle.as_ref().and_then(|b| b.get("geo_lat")).and_then(|v| v.as_f64());
    let gl_geo_lon = gl_bundle.as_ref().and_then(|b| b.get("geo_lon")).and_then(|v| v.as_f64());
    let gl_auto_clear = gl_bundle.as_ref().and_then(|b| b.get("auto_clear_cache_on_close")).and_then(|v| v.as_bool()).unwrap_or(true);
    let gl_summary = gl_bundle.as_ref().and_then(|b| b.get("summary")).and_then(|v| v.as_str()).map(|s| s.to_string())
        .unwrap_or_else(|| format!("{fp_w}x{fp_h} · {fp_hc} CPU · {fp_dm}GB RAM · {fp_vendor} · tz={fp_tz}"));
    println!("[antidetect] {gl_summary}");

    let mut chrome_args: Vec<String> = vec![
        "--no-sandbox".into(), "--disable-gpu".into(), "--disable-dev-shm-usage".into(), "--no-first-run".into(),
        format!("--window-size={fp_w},{fp_h}"), "--profile-directory=Default".into(),
        "--mute-audio".into(), "--disable-extensions".into(),
        "--disable-blink-features=AutomationControlled".into(),
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".into(),
        "--enforce-webrtc-ip-permission-check".into(),
        "--lang=vi-VN".into(),
        format!("--user-agent={fp_ua_s}"),
    ];
    if !args.proxy.is_empty() {
        let effective = match start_proxy_relay(&args.proxy).await {
            Some(local) => {
                println!("[proxy] Proxy có xác thực — đã bật relay nội bộ {local}");
                local
            }
            None => {
                println!("[proxy] Đang chạy qua proxy (đã ẩn thông tin đăng nhập)");
                args.proxy.clone()
            }
        };
        chrome_args.push(format!("--proxy-server={effective}"));
    }
    let config = BrowserConfig::builder()
        .chrome_executable("/usr/local/bin/chromium")
        .user_data_dir(&args.profile)
        .args(chrome_args)
        .build()
        .map_err(|e| format!("cấu hình Chrome lỗi: {e}"))?;
    let (mut browser, mut handler) = Browser::launch(config).await
        .map_err(|e| format!("mở Chrome bằng profile {} thất bại (đang bị tiến trình khác giữ?): {e}", args.profile))?;
    let handle = tokio::spawn(async move { while let Some(_) = handler.next().await {} });

    let page = browser.new_page("about:blank").await?;
    // Áp Emulation + Antidetect lớp 2 chuẩn GenLogin 4.5.6 TRƯỚC khi chạm facebook.com!
    if let Some(ua_val) = gl_bundle.as_ref().and_then(|b| b.get("ua_params")).cloned() {
        if let Ok(ua_p) = serde_json::from_value::<chromiumoxide::cdp::browser_protocol::emulation::SetUserAgentOverrideParams>(ua_val) {
            let _ = page.execute(ua_p).await;
        }
    } else {
        let mut ua_p = chromiumoxide::cdp::browser_protocol::emulation::SetUserAgentOverrideParams::new(fp_ua_s.clone());
        ua_p.accept_language = Some("vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7".into());
        ua_p.platform = Some("Win32".into());
        let _ = page.execute(ua_p).await;
    }
    let _ = page.execute(chromiumoxide::cdp::browser_protocol::emulation::SetTimezoneOverrideParams::new(fp_tz.clone())).await;
    let _ = page.execute(chromiumoxide::cdp::browser_protocol::emulation::SetLocaleOverrideParams::builder().locale("vi-VN").build()).await;
    if let (Some(lat), Some(lon)) = (gl_geo_lat, gl_geo_lon) {
        if let Ok(gp) = serde_json::from_value::<chromiumoxide::cdp::browser_protocol::emulation::SetGeolocationOverrideParams>(
            serde_json::json!({"latitude": lat, "longitude": lon, "accuracy": 45.0})
        ) {
            let _ = page.execute(gp).await;
        }
    }
    let js_fp = gl_bundle.as_ref().and_then(|b| b.get("antidetect_js")).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| {
        let fp_payload = serde_json::json!({
            "w": fp_w, "h": fp_h, "hc": fp_hc, "dm": fp_dm,
            "vendor": fp_vendor, "renderer": fp_renderer, "noise": fp_noise,
            "tz": fp_tz, "lang": "vi-VN"
        });
        format!(r#"(() => {{
  const P = {fp_payload};
  try {{ Object.defineProperty(navigator, 'webdriver', {{ get: () => undefined }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'platform', {{ get: () => 'Win32' }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'hardwareConcurrency', {{ get: () => P.hc }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'deviceMemory', {{ get: () => P.dm }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'language', {{ get: () => P.lang }}); }} catch {{}}
  try {{ Object.defineProperty(navigator, 'languages', {{ get: () => [P.lang, 'vi', 'en-US', 'en'] }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'width', {{ get: () => P.w }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'height', {{ get: () => P.h }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'availWidth', {{ get: () => P.w }}); }} catch {{}}
  try {{ Object.defineProperty(window.screen, 'availHeight', {{ get: () => P.h - 40 }}); }} catch {{}}
  try {{ const ro = Intl.DateTimeFormat.prototype.resolvedOptions; Intl.DateTimeFormat.prototype.resolvedOptions = function() {{ const o = ro.call(this); o.timeZone = P.tz; return o; }}; }} catch {{}}
  const patchW = (proto) => {{ if (!proto) return; const orig = proto.getParameter; proto.getParameter = function(p) {{ if (p === 37445) return P.vendor; if (p === 37446) return P.renderer; return orig.call(this, p); }}; }};
  try {{ patchW(WebGLRenderingContext.prototype); patchW(WebGL2RenderingContext.prototype); }} catch {{}}
}})();"#)
    });
    let _ = page.execute(
        chromiumoxide::cdp::browser_protocol::page::AddScriptToEvaluateOnNewDocumentParams::new(js_fp),
    ).await;
    // Tiêm bộ bắt GraphQL + SSR Story TRƯỚC khi mở trang Facebook
    let _ = page.execute(
        chromiumoxide::cdp::browser_protocol::page::AddScriptToEvaluateOnNewDocumentParams::new(
            JS_PRELOAD_HOOK.to_string(),
        ),
    ).await;
    page.goto("https://www.facebook.com/").await?;
    for _ in 0..32 {
        if page_flag(&page, "() => !!document.querySelector(\"input[name='email'], #email\") || document.querySelectorAll('div[role=\"article\"], div[role=\"feed\"]').length > 0").await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    // Lướt nhẹ Newsfeed 2 nhịp kiểu người thật trước khi vào nhóm
    for i in 0..2u64 {
        let dy = 340 + ((fp_hash.wrapping_add(i * 197)) % 320);
        let _ = page.evaluate(format!("() => window.scrollBy({{top: {dy}, behavior: 'smooth'}})")).await;
        tokio::time::sleep(Duration::from_millis(2200 + ((fp_hash + i * 311) % 1800))).await;
    }
    if page_flag(&page, "() => !!document.querySelector(\"input[name='email'], #email\")").await {
        return Err("profile chưa đăng nhập Facebook (thấy form login)".into());
    }
    println!("[ok] Đã đăng nhập.");
    let base = group_base(&args.group);
    if args.join {
        let join_url = if base.starts_with("http") { base.clone() } else { format!("https://www.facebook.com/groups/{base}") };
        let (status, questions) = join_group(&page, &join_url).await;
        std::fs::create_dir_all(&args.out_dir).ok();
        let summary = serde_json::json!({
            "group": join_url,
            "join_status": status,
            "questions": questions,
        });
        let _ = std::fs::write(format!("{}/summary.json", args.out_dir), serde_json::to_string_pretty(&summary).unwrap_or_default());
        println!("[join] {} -> {}", join_url, status);
        browser.close().await.ok();
        handle.abort();
        return Ok(());
    }
    let phone_re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
    let started = Instant::now();
    let deadline = Duration::from_secs(args.max_minutes * 60);

    // Tự suy cửa sổ dừng cuộn từ fresh_days của bộ lọc (ví dụ heysoft fresh_days=3 → dừng khi bài quá 4 ngày)
    let age_stop: Option<u32> = if args.max_age_days >= 0 {
        Some(args.max_age_days as u32)
    } else if let Some(fd) = args.filter.as_ref().and_then(|f| f.fresh_days) {
        Some(fd + 1)
    } else {
        None
    };
    if let Some(sd) = age_stop {
        println!("[cửa sổ] Tự ép bài mới nhất (CHRONOLOGICAL) & dừng cuộn khi 6 bài cuối quá {sd} ngày tuổi.");
    }

    let mut group_name = String::new();

    // ---------- CÀO BÀI VIẾT ----------
    if (args.mode == "posts" || args.mode == "all") && posts.len() < args.max_posts {
        let feed_url = if base.contains("sorting_setting=") {
            base.clone()
        } else if base.contains('?') {
            format!("{base}&sorting_setting=CHRONOLOGICAL")
        } else {
            format!("{base}/?sorting_setting=CHRONOLOGICAL")
        };
        page.goto(&feed_url).await?;
        wait_feed_ready(&page, 2, 9500).await;
        // Nếu đầu vào là link /share/g/... vừa redirect về /groups/<id>/ chưa có CHRONOLOGICAL → ép lại!
        if let Ok(Some(cur_u)) = page.url().await {
            if cur_u.contains("/groups/") && !cur_u.contains("CHRONOLOGICAL") {
                let gclean = cur_u.split(['?', '#']).next().unwrap_or(&cur_u).trim_end_matches('/');
                let _ = page.goto(format!("{gclean}/?sorting_setting=CHRONOLOGICAL")).await;
                wait_feed_ready(&page, 2, 8500).await;
            }
        }
        if let Ok(v) = page.evaluate("() => { const h1 = document.querySelector('h1'); const t = h1 ? (h1.innerText||'').split('\\n')[0].trim() : ''; if (t && t.toLowerCase() !== 'facebook') return t; return (document.title||'').replace(/^\\(\\d+\\)\\s*/, '').replace(/\\s*[|\\-]\\s*Facebook\\s*$/i, '').trim(); }").await {
            if let Ok(nm) = v.into_value::<String>() {
                let c = nm.trim().to_string();
                if !c.is_empty() && !c.eq_ignore_ascii_case("facebook") {
                    group_name = c;
                }
            }
        }
        let mut idle = 0u32;
        let mut prev_raw_total = 0usize;
        let mut round = 0u64;
        let phase_start = Instant::now();
        let phase_begin = posts.len();
        loop {
            round += 1;
            if page_flag(&page, "() => location.href.includes('checkpoint') || !!document.querySelector(\"input[name='email']\")").await {
                println!("[DỪNG AN TOÀN] Facebook bật checkpoint/login — dừng để bảo vệ tài khoản ở {} bài.", posts.len());
                break;
            }
            let batch: Vec<PostRec> = page.evaluate(JS_COLLECT_POSTS).await.ok()
                .and_then(|r| r.value().cloned())
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let raw_total = batch.len();
            let mut fresh: Vec<PostRec> = Vec::new();
            let mut batch_old_tail = 0usize;
            let mut batch_known_tail = 0usize;
            for p in batch.iter().rev().take(8) {
                if let Some(sd) = age_stop {
                    if let Some(a) = post_age_days(p) {
                        batch_known_tail += 1;
                        if a > sd {
                            batch_old_tail += 1;
                        }
                    }
                }
            }
            for mut p in batch {
                if group_seen.contains(&seen_key(&p)) { skipped_seen += 1; continue; }
                let key = post_key(&p);
                if post_keys.insert(key) {
                    p.scraped_at = now_unix();
                    fresh.push(p);
                    if posts.len() + fresh.len() >= args.max_posts { break; }
                }
            }
            let added = fresh.len();
            posts.extend(fresh.iter().cloned());
            append_jsonl(&posts_path, &fresh);
            let mins = phase_start.elapsed().as_secs_f64() / 60.0;
            let rate = if mins > 0.05 { (posts.len() - phase_begin) as f64 / mins } else { 0.0 };
            println!("[bài] vòng {}: +{} mới (trên trang {}) → tổng {}/{} · tốc độ ~{:.0} bài/phút", round, added, raw_total, posts.len(), args.max_posts, rate);
            if posts.len() >= args.max_posts { println!("[ok] Đạt trần {} bài.", args.max_posts); break; }
            if let Some(sd) = age_stop {
                if raw_total >= 6 && round >= 2 && (batch_old_tail >= 6 || (batch_known_tail >= 5 && batch_old_tail >= 5)) {
                    println!("[ok] Đã cuộn qua cửa sổ {sd} ngày ({batch_old_tail}/{batch_known_tail} bài cuối đã cũ) — dừng ở {} bài mới.", posts.len());
                    break;
                }
            }
            idle = if raw_total <= prev_raw_total && added == 0 { idle + 1 } else { 0 };
            if raw_total > prev_raw_total { prev_raw_total = raw_total; }
            if idle >= 8 { println!("[ok] Feed cạn ({idle} vòng không nạp thêm bài) ở {} bài.", posts.len()); break; }
            if started.elapsed() > deadline { println!("[ok] Hết ngân sách {} phút.", args.max_minutes); break; }
            if idle >= 3 {
                page.evaluate("() => { window.scrollBy(0, -500); }").await.ok();
                tokio::time::sleep(Duration::from_millis(600)).await;
            }
            let sig_before = feed_signature(&page).await;
            page.evaluate("() => window.scrollTo(0, document.body ? document.body.scrollHeight : 999999)").await.ok();
            wait_feed_growth(&page, &sig_before, args.scroll_delay_ms + 1600).await;
        }
    }

    // ---------- CÀO THÀNH VIÊN ----------
    if (args.mode == "members" || args.mode == "all") && members.len() < args.max_members {
        page.goto(&format!("{base}/members")).await?;
        wait_feed_ready(&page, 0, 8000).await;
        if group_name.is_empty() {
            if let Ok(v) = page.evaluate("() => { const h1 = document.querySelector('h1'); const t = h1 ? (h1.innerText||'').split('\\n')[0].trim() : ''; if (t && t.toLowerCase() !== 'facebook') return t; return (document.title||'').replace(/^\\(\\d+\\)\\s*/, '').replace(/\\s*[|\\-]\\s*Facebook\\s*$/i, '').trim(); }").await {
                if let Ok(nm) = v.into_value::<String>() {
                    let c = nm.trim().to_string();
                    if !c.is_empty() && !c.eq_ignore_ascii_case("facebook") {
                        group_name = c;
                    }
                }
            }
        }
        // Phase A (HeyBay): Tìm kiếm trực tiếp theo từ khóa B2B ngay trong ô "Tìm thành viên"
        if args.filter_kind == "heybay" && members.len() < args.max_members {
            let mut search_ok = true;
            for kw in HEYBAY_MEMBER_KEYWORDS {
                if members.len() >= args.max_members || started.elapsed() + Duration::from_secs(40) > deadline {
                    break;
                }
                if page_flag(&page, "() => location.href.includes('checkpoint') || !!document.querySelector(\"input[name='email']\")").await {
                    println!("[DỪNG AN TOÀN] Facebook bật checkpoint/login — dừng tìm từ khóa ở {} thành viên.", members.len());
                    search_ok = false;
                    break;
                }
                let _ = page.evaluate("() => window.scrollTo(0, 0)").await;
                let trig = JS_TRIGGER_MEMBER_SEARCH.replace(
                    "__KW__",
                    &serde_json::to_string(kw).unwrap_or_else(|_| "\"\"".into()),
                );
                let ok = page.evaluate(trig).await.ok().and_then(|v| v.into_value::<bool>().ok()).unwrap_or(false);
                if !ok {
                    println!("[tìm TV] Không thấy ô tìm kiếm thành viên — chuyển sang cuộn tuần tự.");
                    search_ok = false;
                    break;
                }
                let kw_pause = 2200 + ((members.len() as u64 * 173) % 950);
                tokio::time::sleep(Duration::from_millis(kw_pause)).await;
                let kw_before = members.len();
                let mut kw_idle = 0u32;
                for _sub_r in 0..8 {
                    let batch: Vec<MemberLink> = page.evaluate(JS_COLLECT_MEMBERS).await.ok()
                        .and_then(|r| r.value().cloned())
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default();
                    let mut fresh: Vec<MemberLink> = Vec::new();
                    for mut m in batch {
                        if m.uid.is_empty() { m.uid = extract_numeric_uid(&m.url); }
                        let key = member_dedup_key(&m);
                        if member_keys.insert(key.clone()) {
                            fresh.push(m);
                            if members.len() + fresh.len() >= args.max_members { break; }
                        } else if let Some(old) = members.iter_mut().find(|x| member_dedup_key(x) == key) {
                            if old.uid.is_empty() && !m.uid.is_empty() { old.uid = m.uid.clone(); }
                            if old.name.is_empty() && !m.name.is_empty() { old.name = m.name.clone(); }
                            if old.sub.len() < m.sub.len() { old.sub = m.sub.clone(); }
                        }
                    }
                    let added = fresh.len();
                    members.extend(fresh.iter().cloned());
                    append_jsonl(&members_path, &fresh);
                    if members.len() >= args.max_members { break; }
                    if added == 0 {
                        kw_idle += 1;
                        if kw_idle >= 2 { break; }
                    } else {
                        kw_idle = 0;
                    }
                    let sig_before = feed_signature(&page).await;
                    page.evaluate("() => window.scrollBy(0, 1600)").await.ok();
                    wait_feed_growth(&page, &sig_before, 1500).await;
                }
                println!("[tìm TV \"{}\"] +{} → tổng {}/{}", kw, members.len() - kw_before, members.len(), args.max_members);
            }
            if search_ok && members.len() < args.max_members {
                let clear_js = JS_TRIGGER_MEMBER_SEARCH.replace("__KW__", "\"\"");
                let _ = page.evaluate(clear_js).await;
                tokio::time::sleep(Duration::from_millis(1200)).await;
            }
        }

        let mut idle = 0u32;
        let mut round = 0u64;
        let phase_start = Instant::now();
        let phase_begin = members.len();
        let deep_enrich = std::env::var("HEYBAY_DEEP_ENRICH").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
        let reserve = if args.filter_kind == "heybay" && deep_enrich {
            Duration::from_secs(if args.max_minutes >= 35 { 240 } else { 120 })
        } else {
            Duration::from_secs(0)
        };

        // Phase B (Tăng tốc GraphQL nội bộ): cuộn chạm đáy 2 nhịp ngắn để Facebook bắn query thành viên đầu tiên
        // (học doc_id + cursor), sau đó gọi phân trang GraphQL trực tiếp — nhanh gấp ~5-10x DOM thuần!
        for _w in 0..2 {
            if members.len() >= args.max_members || started.elapsed() + reserve > deadline { break; }
            page.evaluate("() => window.scrollTo(0, document.body ? document.body.scrollHeight : 999999)").await.ok();
            tokio::time::sleep(Duration::from_millis(2100)).await;
        }
        let mut gql_idle = 0u32;
        let mut gql_errs = 0u32;
        let mut gql_round = 0u64;
        loop {
            if members.len() >= args.max_members || started.elapsed() + reserve > deadline { break; }
            if page_flag(&page, "() => location.href.includes('checkpoint') || !!document.querySelector(\"input[name='email']\")").await {
                println!("[DỪNG AN TOÀN] Facebook bật checkpoint/login — dừng GraphQL ở {} thành viên.", members.len());
                break;
            }
            let gql_val = page
                .evaluate("async function _gqlMemNext() { const r = window.__FB_CALL_MEMBER_GQL_NEXT__ ? await window.__FB_CALL_MEMBER_GQL_NEXT__(3) : { ok: false, skipped: 'missing' }; return JSON.stringify(r); }")
                .await
                .ok()
                .and_then(|r| r.value().and_then(|v| v.as_str()).and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()))
                .unwrap_or_else(|| serde_json::json!({"ok": false, "skipped": "eval-err"}));
            let gql_ok = gql_val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            let gql_has_next = gql_val.get("hasNext").and_then(|v| v.as_bool()).unwrap_or(false);
            let gql_pages = gql_val.get("pages").and_then(|v| v.as_u64()).unwrap_or(0);
            let gql_op = gql_val.get("op").and_then(|v| v.as_str()).unwrap_or("");
            if !gql_ok && gql_pages == 0 {
                let skip = gql_val.get("skipped").and_then(|v| v.as_str()).unwrap_or("");
                if gql_round == 0 {
                    println!("[thành viên · GraphQL] Chưa học được cursor ({skip}) → dùng cuộn DOM dự phòng.");
                } else {
                    println!("[thành viên · GraphQL] Dừng pha GraphQL ({skip}) → kiểm tra nốt bằng cuộn DOM.");
                }
                break;
            }
            gql_round += 1;
            let batch: Vec<MemberLink> = page.evaluate(JS_COLLECT_MEMBERS).await.ok()
                .and_then(|r| r.value().cloned())
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let mut fresh: Vec<MemberLink> = Vec::new();
            for mut m in batch {
                if m.uid.is_empty() { m.uid = extract_numeric_uid(&m.url); }
                let key = member_dedup_key(&m);
                if member_keys.insert(key.clone()) {
                    fresh.push(m);
                    if members.len() + fresh.len() >= args.max_members { break; }
                } else if let Some(old) = members.iter_mut().find(|x| member_dedup_key(x) == key) {
                    if old.uid.is_empty() && !m.uid.is_empty() { old.uid = m.uid.clone(); }
                    if old.name.is_empty() && !m.name.is_empty() { old.name = m.name.clone(); }
                    if old.sub.len() < m.sub.len() { old.sub = m.sub.clone(); }
                }
            }
            let added = fresh.len();
            members.extend(fresh.iter().cloned());
            append_jsonl(&members_path, &fresh);
            let mins = phase_start.elapsed().as_secs_f64() / 60.0;
            let rate = if mins > 0.05 { (members.len() - phase_begin) as f64 / mins } else { 0.0 };
            let uid_cnt = members.iter().filter(|m| !m.uid.is_empty()).count();
            println!(
                "[thành viên · GraphQL {}] nhịp {} (+{} trang): +{} → tổng {}/{} (UID số: {}) · tốc độ ~{:.0} người/phút",
                gql_op, gql_round, gql_pages, added, members.len(), args.max_members, uid_cnt, rate
            );
            if members.len() >= args.max_members { println!("[ok] Đạt trần {} thành viên (GraphQL).", args.max_members); break; }
            if !gql_has_next { println!("[thành viên · GraphQL] Hết cursor phân trang → đối chiếu DOM."); break; }
            gql_idle = if added == 0 { gql_idle + 1 } else { 0 };
            gql_errs = if !gql_ok { gql_errs + 1 } else { 0 };
            if gql_idle >= 3 || gql_errs >= 2 { break; }
            tokio::time::sleep(Duration::from_millis(650 + ((gql_round * 197) % 450))).await;
        }

        // Phase C (Dự phòng DOM): chỉ tiếp tục nếu chưa chạm trần max_members
        while members.len() < args.max_members {
            round += 1;
            if page_flag(&page, "() => location.href.includes('checkpoint') || !!document.querySelector(\"input[name='email']\")").await {
                println!("[DỪNG AN TOÀN] Facebook bật checkpoint/login — dừng ở {} thành viên.", members.len());
                break;
            }
            let batch: Vec<MemberLink> = page.evaluate(JS_COLLECT_MEMBERS).await.ok()
                .and_then(|r| r.value().cloned())
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let mut fresh: Vec<MemberLink> = Vec::new();
            for mut m in batch {
                if m.uid.is_empty() { m.uid = extract_numeric_uid(&m.url); }
                let key = member_dedup_key(&m);
                if member_keys.insert(key.clone()) {
                    fresh.push(m);
                    if members.len() + fresh.len() >= args.max_members { break; }
                } else if let Some(old) = members.iter_mut().find(|x| member_dedup_key(x) == key) {
                    if old.uid.is_empty() && !m.uid.is_empty() { old.uid = m.uid.clone(); }
                    if old.name.is_empty() && !m.name.is_empty() { old.name = m.name.clone(); }
                    if old.sub.is_empty() && !m.sub.is_empty() { old.sub = m.sub.clone(); }
                }
            }
            let added = fresh.len();
            members.extend(fresh.iter().cloned());
            append_jsonl(&members_path, &fresh);
            let mins = phase_start.elapsed().as_secs_f64() / 60.0;
            let rate = if mins > 0.05 { (members.len() - phase_begin) as f64 / mins } else { 0.0 };
            let uid_cnt = members.iter().filter(|m| !m.uid.is_empty()).count();
            println!("[thành viên] vòng {}: +{} → tổng {}/{} (UID số: {}) · tốc độ ~{:.0} người/phút", round, added, members.len(), args.max_members, uid_cnt, rate);
            if members.len() >= args.max_members { println!("[ok] Đạt trần {} thành viên.", args.max_members); break; }
            idle = if added == 0 { idle + 1 } else { 0 };
            if idle >= 10 { println!("[ok] Danh sách cạn ở {} thành viên.", members.len()); break; }
            if started.elapsed() + reserve > deadline { println!("[ok] Hết ngân sách thời gian ({} phút).", args.max_minutes); break; }
            let sig_before = feed_signature(&page).await;
            let human_scroll_pause = 950 + ((round * 271) % 750);
            if idle >= 3 {
                page.evaluate("() => window.scrollTo(0, document.body.scrollHeight)").await.ok();
                wait_feed_growth(&page, &sig_before, args.scroll_delay_ms + 2600).await;
            } else {
                page.evaluate("() => window.scrollBy(0, 1800)").await.ok();
                wait_feed_growth(&page, &sig_before, args.scroll_delay_ms + 1800).await;
            }
            tokio::time::sleep(Duration::from_millis(human_scroll_pause)).await;
        }
    }

    // ---------- LỌC DATA ----------
    let mut fstats = FilterStats::default();
    let mut leads = if args.filter_kind == "heybay" {
        let deep_enrich = std::env::var("HEYBAY_DEEP_ENRICH").map(|v| v != "0" && !v.eq_ignore_ascii_case("false")).unwrap_or(true);
        let mut prelim = build_heybay_candidates(&posts, &members, args.max_age_days);
        let mut enriched = if deep_enrich {
            println!("[lọc HeyBay sơ bộ] {} ứng viên đạt tín hiệu B2B → bắt đầu cào sâu /about lấy SĐT/Email/Web…", prelim.len());
            enrich_heybay_leads(&page, prelim, deadline, started).await
        } else {
            println!("[lọc HeyBay UID-First] {} ứng viên B2B → gom thẳng ra danh sách chờ crawl sâu (tắt mở /about để bảo vệ nick!)", prelim.len());
            prelim.shrink_to_fit();
            prelim
        };
        let l = write_heybay_outputs(&mut enriched, &args.out_dir);
        let with_mob = enriched.iter().filter(|x| !x.phone_mobile.is_empty()).count();
        println!("[lọc HeyBay] {} ứng viên/lead ({} có sẵn SĐT) → leads_heybay.csv/json + leads_heybay_uids.txt", l.len(), with_mob);
        l
    } else {
        match &args.filter {
            Some(cfg) => {
                let (l, st) = apply_filter_x(&posts, cfg, &phone_re, &seller_blocklist, &signals, &group_seen_key);
                fstats = st;
                println!("[lọc] {}/{} bài đạt điều kiện lọc → leads_filtered.csv/json (loại: cũ {} · không mốc {} · blocklist {} · giọng seller {} · trích dẫn {} · tác giả đa nhóm {} · đăng chéo {})",
                    l.len(), posts.len(), st.stale, st.no_age, st.blocked_uid, st.seller_gate, st.quote_reply, st.author_multi, st.dup_crosspost);
                l
            }
            None => {
                if (args.mode == "posts" || args.mode == "all") && args.max_age_days >= 0 {
                    let lim = args.max_age_days as u32;
                    let before = posts.len();
                    posts.retain(|p| post_age_days(p).map_or(false, |a| a <= lim));
                    println!("[cửa sổ] Giữ {}/{} bài viết trong vòng {} ngày.", posts.len(), before, lim);
                }
                Vec::new()
            }
        }
    };

    // ---------- CÀO SÂU /about LẤY SĐT & EMAIL CHO LEAD CHƯA CÓ SĐT ----------
    if args.filter_kind != "heybay" && !leads.is_empty() {
        let mut enriched_cnt = 0usize;
        for lead in leads.iter_mut().take(20) {
            if !lead.contacts.is_empty() || lead.author_link.is_empty() || strip_vn(&lead.author).contains("an danh") {
                continue;
            }
            let prof_clean = canonical_profile_url(&lead.author_link);
            if prof_clean.is_empty() || prof_clean.contains("/groups/") {
                continue;
            }
            let about_u1 = if prof_clean.contains("profile.php") {
                format!("{prof_clean}&sk=about_contact_and_basic_info")
            } else {
                format!("{prof_clean}/about_contact_and_basic_info")
            };
            let js = format!(
                r#"async function _enrichSoft() {{
                    try {{
                        const r = await fetch({}, {{ credentials: 'include' }});
                        if (!r.ok) return '';
                        return (await r.text()).slice(0, 180000);
                    }} catch {{ return ''; }}
                }}"#,
                serde_json::to_string(&about_u1).unwrap_or_else(|_| "\"\"".into())
            );
            if let Ok(res) = page.evaluate(js).await {
                if let Some(html) = res.value().and_then(|v| v.as_str()) {
                    let c = heybay::extract_contacts(&html.replace("\\/", "/"));
                    if !c.mobiles.is_empty() || !c.emails.is_empty() {
                        for m in c.mobiles {
                            if !lead.contacts.contains(&m) {
                                lead.contacts.push(m);
                            }
                        }
                        for e in c.emails {
                            if !lead.emails.contains(&e) {
                                lead.emails.push(e);
                            }
                        }
                        let hint_copy = lead.age_label.clone();
                        enrich_lead_metadata(lead, &hint_copy);
                        enriched_cnt += 1;
                    }
                }
            }
        }
        if enriched_cnt > 0 {
            println!("[enrich] Đã cào sâu /about thu hồi thêm SĐT/Email cho {enriched_cnt} khách mua!");
        }
    }
    write_csvs(&args.out_dir, &posts, &members, &leads);
    let mut summary = serde_json::json!({
        "group": base,
        "group_name": group_name,
        "posts": posts.len(),
        "members": members.len(),
        "leads_filtered": leads.len(),
        "elapsed_secs": started.elapsed().as_secs(),
        "out_dir": args.out_dir,
    });
    // HeyBay: ghi thêm breakdown hạng A/B/C vào summary để nhìn tóm tắt là thấy, khỏi mở file lead
    if args.filter_kind == "heybay" {
        if let Ok(txt) = std::fs::read_to_string(format!("{}/leads_heybay.json", args.out_dir)) {
            if let Ok(rows) = serde_json::from_str::<Vec<serde_json::Value>>(&txt) {
                let (mut a, mut b, mut c) = (0usize, 0usize, 0usize);
                for r in &rows {
                    match r["tier"].as_str() {
                        Some("A") => a += 1,
                        Some("B") => b += 1,
                        Some("C") => c += 1,
                        _ => {}
                    }
                }
                summary["tiers"] = serde_json::json!({ "A": a, "B": b, "C": c });
            }
        }
    }
    // Cập nhật tín hiệu liên nhóm (vân tay nội dung + tác giả theo nhóm) cho các
    // lần cào sau — cùng kỷ luật khoá file như watermark vì nhiều acc chạy song song.
    if args.mode == "posts" || args.mode == "all" {
        let mut sig = signals.clone();
        for p in &posts {
            let fp = text_fingerprint(&strip_vn(&p.text));
            let e = sig.text_groups.entry(fp).or_default();
            if !e.contains(&group_seen_key) && e.len() < 20 { e.push(group_seen_key.clone()); }
            let akey = author_block_key(&p.author_link);
            if !akey.is_empty() {
                let e = sig.author_groups.entry(akey).or_default();
                if !e.contains(&group_seen_key) && e.len() < 20 { e.push(group_seen_key.clone()); }
            }
        }
        // Chống phình vô hạn: bản đồ vân tay quá lớn thì bỏ các mục chỉ có 1 nhóm
        if sig.text_groups.len() > 50000 {
            sig.text_groups.retain(|_, v| v.len() > 1);
        }
        let lock_path = format!("{signals_path}.lock");
        let mut got_lock = false;
        for _ in 0..50 {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock_path) {
                Ok(_) => { got_lock = true; break; }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        if got_lock {
            let mut disk: FilterSignals = std::fs::read_to_string(&signals_path).ok()
                .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            for (k, vv) in sig.text_groups.iter() {
                let e = disk.text_groups.entry(k.clone()).or_default();
                for g in vv { if !e.contains(g) && e.len() < 20 { e.push(g.clone()); } }
            }
            for (k, vv) in sig.author_groups.iter() {
                let e = disk.author_groups.entry(k.clone()).or_default();
                for g in vv { if !e.contains(g) && e.len() < 20 { e.push(g.clone()); } }
            }
            let tmp = format!("{signals_path}.tmp{}", std::process::id());
            if std::fs::write(&tmp, serde_json::to_string(&disk).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(&tmp, &signals_path);
            }
            let _ = std::fs::remove_file(&lock_path);
        }
    }
    // Lưu watermark: mọi bài đã cào lần này thành "đã thấy" cho lần sau (trần 4000 bài/nhóm)
    if args.mode == "posts" || args.mode == "all" {
        for p in &posts { group_seen.insert(seen_key(p)); }
        let mut v: Vec<String> = group_seen.into_iter().collect();
        if v.len() > 4000 { v.sort(); v.drain(..v.len() - 4000); }
        let seen_total = v.len();
        // Nhiều acc cào song song dùng chung một file state: khoá file + gộp lại bản mới nhất
        // trên đĩa trước khi ghi, để không tiến trình nào ghi đè mất phần của tiến trình kia.
        let lock_path = format!("{state_path}.lock");
        let mut got_lock = false;
        for _ in 0..50 {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock_path) {
                Ok(_) => { got_lock = true; break; }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        let tmp = format!("{state_path}.tmp{}", std::process::id());
        if got_lock {
            let mut disk: std::collections::HashMap<String, Vec<String>> = std::fs::read_to_string(&state_path).ok()
                .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            for (k, vv) in seen_state.iter() {
                disk.entry(k.clone()).or_insert_with(|| vv.clone());
            }
            disk.insert(group_seen_key.clone(), v);
            if std::fs::write(&tmp, serde_json::to_string(&disk).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(&tmp, &state_path);
            }
            let _ = std::fs::remove_file(&lock_path);
        } else {
            seen_state.insert(group_seen_key.clone(), v);
            if std::fs::write(&tmp, serde_json::to_string(&seen_state).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(&tmp, &state_path);
            }
        }
        summary["posts_skipped_seen"] = serde_json::json!(skipped_seen);
        summary["seen_total_group"] = serde_json::json!(seen_total);
        println!("[watermark] bỏ qua {} bài đã thấy · state nhóm nay có {} bài", skipped_seen, seen_total);
    }
    summary["filter_stats"] = serde_json::json!({
        "stale": fstats.stale, "no_age": fstats.no_age, "blocked_uid": fstats.blocked_uid, "comment_skip": fstats.comment_skip,
        "seller_gate": fstats.seller_gate, "quote_reply": fstats.quote_reply,
        "author_multi": fstats.author_multi, "dup_crosspost": fstats.dup_crosspost,
    });
    let _ = std::fs::write(format!("{}/summary.json", args.out_dir), serde_json::to_string_pretty(&summary).unwrap_or_default());
    println!("[XONG] {} bài · {} thành viên · {} lead sau lọc · {} giây → {}",
        posts.len(), members.len(), leads.len(), started.elapsed().as_secs(), args.out_dir);
    browser.close().await.ok();
    handle.abort();
    tokio::time::sleep(Duration::from_millis(600)).await;
    genlogin_auto_clear_cache(&args.profile, gl_auto_clear);
    Ok(())
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn post(author: &str, text: &str) -> PostRec {
        PostRec { author: author.into(), author_link: String::new(), link: String::new(), text: text.into(), scraped_at: String::new(), time_hint: String::new(), public_comments: Vec::new() }
    }

    #[test]
    fn collect_posts_js_keeps_post_permalinks_and_dedups_dom_by_body() {
        assert!(JS_COLLECT_POSTS.contains("seenBodyFp"));
        assert!(JS_COLLECT_POSTS.contains("isCommentArt"));
        assert!(!JS_COLLECT_POSTS.contains("if (a.closest('div[role=\"article\"]')) continue;"));
        let sample = r#"{"author":"A","link":"https://www.facebook.com/groups/g/posts/123456","text":"Hello","public_comments":[{"comment_id":"999","author":"B","text":"Hỏi vé đi Đức"}]}"#;
        let rec: PostRec = serde_json::from_str(sample).unwrap();
        assert_eq!(rec.public_comments.len(), 1);
        assert_eq!(rec.public_comments[0].comment_id, "999");
    }

    fn run(posts: Vec<PostRec>) -> Vec<LeadRec> {
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        apply_filter(&posts, &heysoft_filter(), &re, &HashSet::new()).0
    }

    // ĐỊNH NGHĨA MỚI (user chốt 26/11): chỉ lấy bài của khách MUỐN làm web/app.
    // Madiad là khách thật (kết luận soi tay 25/11) nhưng BÀI này là bài chia
    // sẻ kinh nghiệm chọn bên làm — không hề nói muốn làm — nên không tính lead.
    #[test]
    fn madiad_advice_post_not_a_lead() {
        let leads = run(vec![post("Madiad", "Madiad · 5 giờ · Theo dõi Làm web bán hàng thì trước khi chọn bên làm, bạn chốt trước 3 thứ: bán những dòng pin nào, khách thanh toán và nhận hàng kiểu gì cho gọn")]);
        assert!(leads.is_empty(), "bai chia se kinh nghiem khong phai y dinh mua");
    }

    // 3 khách thật đã kiểm chứng bằng tay (corpus 2.999 bài, 25/11): phải qua.
    #[test]
    fn real_buyers_pass() {
        let leads = run(vec![
            post("Bùi Anh Tuan", "Bùi Anh Tuan · 5 giờ Mình muốn làm trang wed bán hàng Trả lời Chia sẻ"),
            post("Vui Là Chính", "Vui Là Chính · 3 giờ Tôi muốn 1 website đơn giản Trả lời Chia sẻ"),
            post("Petr Čech", "Petr Čech · 1 giờ Công ty mình cần thiết kế 1 website + mobile app mua bán bds. Gồm cả quản lí vận hành bds, thống kê doanh thu, góp vốn. etc.… Xem thêm Trả lời Chia sẻ"),
        ]);
        assert_eq!(leads.len(), 3, "3 khach that phai qua het, con: {}", leads.len());
    }

    // Bài giới thiệu admin nhóm (khớp "website ban hang" trần) — từ 26/11
    // không còn cụm sản phẩm trần nên phải rớt.
    #[test]
    fn admin_intro_rejected() {
        let leads = run(vec![post("Thanh Thuan", "Thanh Thuan · 2 giờ · Tác giả Quản trị viên Làm quen với đội ngũ quản trị viên của bạn: Admin group, Thanh Thuan, Hiệu Hoàng - Thiết kế website bán hàng Trả lời Chia sẻ")]);
        assert!(leads.is_empty());
    }

    // Freelancer trả lời dưới bài khách (trích lại câu hỏi của khách) — chết ở
    // cổng "Chào bạn" + "đang" không còn là từ ý định.
    #[test]
    fn freelancer_reply_rejected() {
        let leads = run(vec![
            post("HMSoft.VN - Code Theo Yêu Cầu", "HMSoft.VN - Code Theo Yêu Cầu · 4 giờ · Theo dõi Vị trí này khớp với hướng mình đang theo: fullstack web (Angular + PHP/Laravel), API và cơ sở dữ liệu quan hệ, kèm bảo trì hệ thống cho khách hàng lâu dài"),
            post("HMSoft.VN - Code Theo Yêu Cầu", "HMSoft.VN - Code Theo Yêu Cầu · 3 giờ · Theo dõi Chào bạn, mình hiểu bạn đang cần một dev dựng web cho mảng MMO. Hướng mình đề xuất: tách rõ giao diện người dùng và phần xử lý phía sau cho gọn"),
        ]);
        assert!(leads.is_empty());
    }

    // Seller bán key MMO: "cần ... keygpm. app" — "app" là hậu tố tên miền.
    #[test]
    fn mmo_domain_seller_rejected() {
        let leads = run(vec![post("Ngô Chí Dương", "Ngô Chí Dương · 1 giờ Làm gì thì làm MMO cũng cần phải có key GPM LOGIN mới phát triển mạnh được nhé . Ae cần vào keygpm. app nhé-- có 25k/ key Trả lời Chia sẻ")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn seller_ngoc_huy_rejected() {
        let leads = run(vec![post("Ngọc Huy", "Ngọc Huy · 1 tuần Dạ! A/c cần thiết kế Website, Desktop Apps hay WorkFlow Automation thì Ib hoặc zl: 0876557737 e nhé ạ. Ko cọc - Bàn giao hoàn thiện mới thanh toán")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn seller_pham_thang_rejected() {
        let leads = run(vec![post("Phạm Thắng", "Phạm Thắng · 1 tuần dạ bên em chuyên sp website bán hàng theo yêu cầu, trưng bày sản phẩm, giỏ hàng, tích hợp thanh toán, quản lý đơn và thống kê doanh thu")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn seller_maiii_ha_rejected() {
        let leads = run(vec![post("Maiii Hạ", "Maiii Hạ · 43 tuần Website chỉ hiệu quả khi được xây dựng đúng lộ trình, không phải cứ đẹp là bán được. Bên mình thiết kế website cho mọi ngành nghề, giá tốt")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn seller_devix_rejected() {
        let leads = run(vec![post("Devix - Giải Pháp Số Tối Ưu Chi Phí", "Devix · 2 tuần Bạn cần làm web/app thì ghé bên mình nhé! Làm theo yêu cầu, giá linh hoạt, có demo trong ngày để bạn duyệt trước. Zalo: 0947577892")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn seller_la_group_rejected() {
        let leads = run(vec![post("Tu Uyen Le", "Tu Uyen Le · 32 tuần Anh/chị đang cần làm website thì tham khảo LA Group bên em nhé. Thiết kế đẹp, tối ưu SEO, phù hợp nhiều ngành nghề, hỗ trợ lâu dài")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn buyer_with_number_inserted_passes() {
        // Khách thật 25/11 bị v2 loại oan: "cần thiết kế 1 website" — số chen giữa làm khớp cụm trượt
        let leads = run(vec![post("Petr Čech", "Petr Čech · 3 giờ Công ty mình cần thiết kế 1 website + mobile app mua bán bds. Gồm cả quản lí vận hành bds, thống kê doanh thu, góp vốn. etc.… Xem thêm")]);
        assert_eq!(leads.len(), 1, "khách công ty cần website+app phải qua, got {}", leads.len());
    }

    #[test]
    fn buyer_with_typo_wed_passes() {
        // Khách thật 25/11 bị v2 loại oan: "muốn làm trang wed" — sai chính tả + từ chen giữa
        let leads = run(vec![post("Bùi Anh Tuan", "Bùi Anh Tuan · Hôm qua Mình muốn làm trang wed bán hàng Trả lời Chia sẻ")]);
        assert_eq!(leads.len(), 1, "khách muốn làm trang web bán hàng phải qua, got {}", leads.len());
    }

    #[test]
    fn seller_disguised_as_buyer_still_rejected() {
        // Seller viết bằng giọng khách ("đang cần thiết kế web/app bên em sẽ tư vấn miễn phí...")
        // — proximity include bắt được nhưng exclude "mien phi" + giọng seller phải chặn lại
        let leads = run(vec![post("Tuan Anh Ha", "Tuan Anh Ha · 2 tuần Dạ mình chào bạn! Nếu bạn đang cần thiết kế web/app bên mình sẽ tư vấn miễn phí, báo giá phù hợp với ngân sách, có demo nhanh trong ngày để bạn duyệt trước nhé")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn stale_buyer_rejected_by_freshness() {
        // Lola spa là khách thật nhưng bài đã 9 tuần — ngoài cửa sổ hôm qua→nay của user là loại
        let leads = run(vec![post("Lola spa", "Lola spa · 9 tuần · Theo dõi mình muốn hỏi giá tạo app ạ? Trả lời Chia sẻ")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn fresh_seller_nguyen_tuan_rejected() {
        // Seller lọt lưới 25/11 khuya: "Mình chuyên làm website bán hàng..." (bài mới 2 ngày)
        let leads = run(vec![post("Nguyễn Tuấn", "Nguyễn Tuấn · 5 giờ Mình chuyên làm website bán hàng, quản lý tồn kho, tích hợp luồng thanh toán tự động, tối ưu SEO cho shop online")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn fresh_seller_ho_anh_duong_rejected() {
        let leads = run(vec![post("Hồ Ánh Dương", "Hồ Ánh Dương · 5 giờ Cần web tốc độ load nhanh, chuẩn SEO google thì nhắn mình tư vấn trước khi quyết định nhé mọi người ơi")]);
        assert!(leads.is_empty());
    }

    #[test]
    fn blocklist_uid_rejected() {
        // Mộc Hoa: nội dung marketing đăng lặp ở nhiều nhóm — chỉ blocklist UID mới chặn chắc
        let mut p = post("Mộc Hoa", "Mộc Hoa · 2 giờ · Theo dõi Bạn muốn sở hữu website riêng nhưng lo ngại việc quản trị và viết nội dung quá phức tạp? Xem thêm");
        p.author_link = "https://www.facebook.com/groups/293243112049270/user/100088172410585/".into();
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let bl: HashSet<String> = ["100088172410585".to_string()].into_iter().collect();
        let (leads, stats) = apply_filter(&[p], &heysoft_filter(), &re, &bl);
        assert!(leads.is_empty());
        assert_eq!(stats.blocked_uid, 1);
    }

    #[test]
    fn quote_reply_rejected() {
        // Thân bài mở đầu bằng dấu trích = đang trả lời/trích bài người khác, không phải bài của khách
        let p = post("Người Lạ", "Người Lạ · 3 giờ \u{201c}Em cần làm website bán hàng cho shop quần áo mới mở, anh chị nào làm được thì tư vấn em với ạ");
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let (leads, stats) = apply_filter(&[p], &heysoft_filter(), &re, &HashSet::new());
        assert!(leads.is_empty());
        assert_eq!(stats.quote_reply, 1);
    }

    #[test]
    fn age_parser_cases() {
        assert_eq!(parse_age_days("x \u{b7} 5 ngay abc"), Some(5));
        assert_eq!(parse_age_days("x \u{b7} 1 tuan \u{b7} theo doi abc"), Some(7));
        assert_eq!(parse_age_days("x \u{b7} vua xong abc"), Some(0));
        assert_eq!(parse_age_days("x \u{b7} hom qua abc"), Some(1));
        assert_eq!(parse_age_days("x \u{b7} 3 thang abc"), Some(90));
        assert_eq!(parse_age_days("x khong co moc thoi gian nao ca"), None);
    }

    #[test]
    fn fresh_3_days_window_and_anon_dedup() {
        let cfg = heysoft_filter();
        assert_eq!(cfg.fresh_days, Some(3));
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let posts = vec![
            post("Minh Anh", "Minh Anh · 5 giờ Em cần thiết kế website bán hàng cho shop thời trang mới mở, mọi người tư vấn giúp ạ"),
            post("3D Home", "3D Home · 1 ngày Mình cần làm website giới thiệu công ty logistics mới thành lập, ai làm được nhắn mình nhé"),
            post("Lan Hương", "Lan Hương · 2 ngày Em đang cần thuê làm website đặt lịch cho spa của gia đình, cần gọn đẹp ạ"),
            post("Hải Nam", "Hải Nam · 3 ngày Em cần thiết kế website bán hàng cho cửa hàng nội thất mới mở, mọi người tư vấn giúp ạ"),
            post("Tuấn Kiệt", "Tuấn Kiệt · 1 tuần Mình cần tìm người làm website giới thiệu dự án xây dựng gấp ạ"),
            post("NoAge User", "NoAge User Em cần làm website bán mỹ phẩm gấp, mọi người chỉ giúp với ạ"),
            // Cùng nội dung nhưng FB render 2 tên ẩn danh khác nhau -> chỉ được giữ 1!
            post("Ahdgajvaje_bahdb", "Ahdgajvaje_bahdb · 1 ngày mình cần thiết kế web giới thiệu cho công ty du lịch nhỏ, cơ bản thôi ai làm được nhắn mình"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 1 ngày mình cần thiết kế web giới thiệu cho công ty du lịch nhỏ, cơ bản thôi ai làm được nhắn mình"),
        ];
        let (leads, stats) = apply_filter(&posts, &cfg, &re, &HashSet::new());
        let names: Vec<&str> = leads.iter().map(|l| l.author.as_str()).collect();
        assert_eq!(leads.len(), 5, "phải giữ đúng 5 lead tươi <= 3 ngày (0d, 1d, 2d, 3d, và 1 bản bài ẩn danh), got {:?} (stale={} no_age={})", names, stats.stale, stats.no_age);
        assert_eq!(stats.stale, 1, "phải loại đúng 1 bài quá 3 ngày (1w)");
        assert_eq!(stats.no_age, 1, "phải loại bài không có mốc ngày");
    }

    #[test]
    fn compact_age_tokens_parsed() {
        assert_eq!(parse_age_days("x · 2d abc"), Some(2));
        assert_eq!(parse_age_days("x · 3d abc"), Some(3));
        assert_eq!(parse_age_days("x · 5h abc"), Some(0));
        assert_eq!(parse_age_days("x · 48h abc"), Some(2));
        assert_eq!(parse_age_days("x · 72 gio abc"), Some(3));
        assert_eq!(parse_age_days("x · 1w abc"), Some(7));
        assert_eq!(parse_age_days("x · 2ngay abc"), Some(2));
    }

    #[test]
    fn age_parser_english() {
        assert_eq!(parse_age_days("x \u{b7} 5 h abc"), Some(0));
        assert_eq!(parse_age_days("x \u{b7} 2 d abc"), Some(2));
        assert_eq!(parse_age_days("x \u{b7} 3 hrs abc"), Some(0));
        assert_eq!(parse_age_days("x just now abc"), Some(0));
        assert_eq!(parse_age_days("x yesterday abc"), Some(1));
        assert_eq!(parse_age_days("x \u{b7} 2 w abc"), Some(14));
    }

    #[test]
    fn abs_age_parser_cases() {
        let today = days_from_civil(2026, 11, 26);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(parse_abs_age_days("25 thang 11 luc 20:15", today), Some(1));
        assert_eq!(parse_abs_age_days("26 thang 11 luc 08:00", today), Some(0));
        assert_eq!(parse_abs_age_days("10 thang 11 luc 15:24", today), Some(16));
        assert_eq!(parse_abs_age_days("10 thang 11 2025 luc 15:24", today), Some(381));
        assert_eq!(parse_abs_age_days("november 25 at 8:00 pm", today), Some(1));
        assert_eq!(parse_abs_age_days("25 november at 8:00 pm", today), Some(1));
        assert_eq!(parse_abs_age_days("khong co ngay nao ca", today), None);
        // Ngày "tương lai" gần (30/11 khi hôm nay 26/11) → hiểu là năm ngoái
        let rolled = parse_abs_age_days("30 thang 11 luc 09:00", today).unwrap();
        assert!(rolled > 300, "ngày tương lai phải lùi về năm ngoái, got {rolled}");
    }

    #[test]
    fn dup_crosspost_gate() {
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        // Bài rao đội lốt khách (chỉ 1 dấu giọng "theo yêu cầu", qua được cổng
        // giọng mềm và cổng loại trừ) nhưng nội dung y hệt đã đăng ở nhóm khác
        // → cổng đăng chéo loại
        let p = post("Người Lạ", "Người Lạ · 2 giờ Em cần làm website bán hàng cho shop quần áo, anh chị làm theo yêu cầu riêng của từng shop được không ạ, shop em mới mở nên cần gấp lắm ạ");
        let fp = text_fingerprint(&strip_vn(&p.text));
        let mut sig = FilterSignals::default();
        sig.text_groups.insert(fp, vec!["nhom-khac".to_string()]);
        let (leads, stats) = apply_filter_x(&[p.clone()], &heysoft_filter(), &re, &HashSet::new(), &sig, "nhom-nay");
        assert!(leads.is_empty(), "bài đăng chéo + giọng seller phải bị loại");
        assert_eq!(stats.dup_crosspost, 1);
        // Cùng nội dung đăng chéo nhưng giọng khách sạch → vẫn qua
        let p2 = post("Người Lạ", "Người Lạ · 2 giờ Em cần làm website bán hàng cho shop quần áo mới mở, anh chị nào có kinh nghiệm làm web cho shop thời trang thì cho em xin tư vấn với ạ");
        let fp2 = text_fingerprint(&strip_vn(&p2.text));
        let mut sig2 = FilterSignals::default();
        sig2.text_groups.insert(fp2, vec!["nhom-khac".to_string()]);
        let (leads2, _) = apply_filter_x(&[p2], &heysoft_filter(), &re, &HashSet::new(), &sig2, "nhom-nay");
        assert_eq!(leads2.len(), 1, "khách thật đăng chéo giọng sạch phải qua");
    }

    #[test]
    fn author_multi_group_gate() {
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let mut p = post("Người Lạ", "Người Lạ · 2 giờ Em cần làm website bán hàng cho shop quần áo mới mở, anh chị nào có kinh nghiệm làm web cho shop thời trang thì cho em xin tư vấn với ạ");
        p.author_link = "https://www.facebook.com/profile.php?id=100099999999999".into();
        let mut sig = FilterSignals::default();
        sig.author_groups.insert("100099999999999".to_string(), vec!["g1".into(), "g2".into(), "g3".into()]);
        let (leads, stats) = apply_filter_x(&[p.clone()], &heysoft_filter(), &re, &HashSet::new(), &sig, "nhom-nay");
        assert!(leads.is_empty(), "tác giả đăng ở 3 nhóm khác phải bị loại");
        assert_eq!(stats.author_multi, 1);
        // Chỉ 2 nhóm khác → chưa đủ ngưỡng, vẫn qua
        let mut sig2 = FilterSignals::default();
        sig2.author_groups.insert("100099999999999".to_string(), vec!["g1".into(), "g2".into()]);
        let (leads2, _) = apply_filter_x(&[p], &heysoft_filter(), &re, &HashSet::new(), &sig2, "nhom-nay");
        assert_eq!(leads2.len(), 1);
    }

    #[test]
    fn seen_key_uses_post_id() {
        let mut p = post("A", "A · 1 ngày Em cần làm website bán hàng cho shop quần áo mới mở đây ạ");
        p.link = "https://www.facebook.com/groups/123/posts/456/?__cft__[0]=XYZ".into();
        assert_eq!(seen_key(&p), "pid:456");
    }

    // Hồi quy ngoại tuyến trên dữ liệu thật job-1795619170 (2.999 bài): chỉ chạy khi
    // CRAWLER_TEST_POSTS trỏ tới file posts.jsonl gộp của job đó.
    #[test]
    fn offline_regression_job_1795619170() {
        let path = match std::env::var("CRAWLER_TEST_POSTS") { Ok(p) => p, Err(_) => return };
        let raw = std::fs::read_to_string(&path).expect("đọc file posts test");
        let posts: Vec<PostRec> = raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        assert!(posts.len() > 2000, "file test phải có ~2.999 bài, got {}", posts.len());
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let bl: HashSet<String> = [
            "100088172410585", "100082000194959", "100018272714684", "100035346605898",
            "100026118367951", "100006587642347", "61558107696028", "100013101751722",
            "100034301977936", "61583057543531", "61573140930958", "100045707290283",
            "61594659005268", "61577895539221", "100069528395694", "100032924831704",
            "61583148316036", "61552672630393", "61589065034709",
        ].iter().map(|s| s.to_string()).collect();
        let (leads, stats) = apply_filter(&posts, &heysoft_filter(), &re, &bl);
        let has = |pid: &str| leads.iter().any(|l| l.link.contains(pid));
        // Cửa sổ mới "hôm qua→nay" (lệnh user 26/11): MỌI lead lọt ra phải có tuổi bài <= 1 ngày
        for l in &leads {
            let age = parse_age_days(&strip_vn(&l.text));
            assert!(age.map_or(false, |a| a <= 1), "lead ngoài cửa sổ lọt lưới: {} (tuổi {:?})", l.link, age);
        }
        assert!(stats.stale > 2000, "phần lớn bài của job này phải bị loại vì cũ, stale={}", stats.stale);
        // Cả 32 lead của bộ lọc v3 (29 seller/nguội + 3 khách 5 ngày-1 tuần) đều bị loại ở cửa sổ mới
        for pid in [
            "30298545729733887", "28812329818445682", "28195402010144427",
            "1913537630019802", "1861862448183765", "1903807290992836", "1896945475012351",
            "1897074788332753", "1893486828691549", "28589081000770566", "28599751036370229",
            "27308482605482565", "30342064285382031", "28220517104203437", "30329631596625300",
            "28640834335595232", "1451338699805443", "1588473539425291", "1697828011253877",
            "1572157573820922", "1791375295232481", "1764989544537723", "1736065610763450",
            "29307535045597779", "2342798216462244", "2296998937713283", "2068873980525781",
            "26044087548607206", "24600229372993038", "24973112555704716", "28118682894483006",
            "2290411061705404",
        ] {
            assert!(!has(pid), "seller/stale lọt lưới: {pid}");
        }
        println!("offline job-1795619170: {} bài -> {} lead | stale={} no_age={} blocked_uid={} seller_gate={} quote={}",
            posts.len(), leads.len(), stats.stale, stats.no_age, stats.blocked_uid, stats.seller_gate, stats.quote_reply);
    }

    // Khách thật bị giết oan bởi exclude cứng "lien he minh" (phát hiện khi
    // kiểm toán 26/11 theo lệnh user): bài gốc của Jonny Ha là BÌNH LUẬN nên
    // theo luật "chỉ lọc bài viết" thì ngoài phạm vi — nhưng cùng nội dung đó
    // đăng thành BÀI VIẾT thì phải qua, vì khách thật nói đúng câu này.
    #[test]
    fn jonny_ha_buyer_post_passes() {
        let leads = run(vec![post("Jonny Ha", "Jonny Ha · 1 giờ Cần app quản lý công trình Xây Dựng, ai đã từng làm rồi thì liên hệ mình nhé 0983691684 zalo Trả lời Chia sẻ")]);
        assert_eq!(leads.len(), 1, "khach that noi 'lien he minh' khong duoc chet oan");
    }

    // Khách thật thứ hai chết oan cùng họ: "ib mình với" (Văn Hùng Nguyễn).
    #[test]
    fn van_hung_buyer_post_passes() {
        let leads = run(vec![post("Văn Hùng Nguyễn", "Văn Hùng Nguyễn · 2 giờ Đang cần thuê làm web app ib mình với ko inbox đc b Trả lời Chia sẻ")]);
        assert_eq!(leads.len(), 1);
    }

    // Seller MISA lọt sau khi gỡ "ib " khỏi dấu mềm: "em bên ..." + "demo" = 2 dấu.
    #[test]
    fn nga_ta_misa_seller_rejected() {
        let leads = run(vec![post("Nga Tạ", "Nga Tạ · 5 giờ Dạ em bên phần mềm bán hàng của MISA ạ, ib e 0971520073 em demo theo nhu cầu ạ, hiện với nhu cầu của mình phần mềm em đã đáp ứng rồi ạ Trả lời Chia sẻ")]);
        assert!(leads.is_empty());
    }

    // Seller dùng đúng câu "ib mình" nhưng kèm "tư vấn" (2 dấu mềm) → vẫn loại.
    #[test]
    fn seller_ib_minh_plus_tuvan_rejected() {
        let leads = run(vec![post("Sơn Trần", "Sơn Trần · 1 giờ b nào cần làm web thì ib mình tư vấn nha Trả lời Chia sẻ")]);
        assert!(leads.is_empty());
    }

    // group_base: slug chữ trần phải thành URL đầy đủ (lỗi treo "Request
    // timed out" khi cào bằng slug, phát hiện 26/11 lúc cào sâu nhóm buyer).
    #[test]
    fn group_base_wraps_slugs() {
        assert_eq!(group_base("chushopmebe"), "https://www.facebook.com/groups/chushopmebe");
        assert_eq!(group_base("320796589446484"), "https://www.facebook.com/groups/320796589446484");
        assert_eq!(group_base("https://www.facebook.com/groups/chushopmebe"), "https://www.facebook.com/groups/chushopmebe");
        assert_eq!(group_base("https://www.facebook.com/groups/123/members"), "https://www.facebook.com/groups/123");
        assert_eq!(group_base("hoichuquancaphe/"), "https://www.facebook.com/groups/hoichuquancaphe");
    }

    // 4 mẫu rác còn sót khi chạy hồi quy corpus 11.207 bài với bản v8 đầu:
    // thanh lý phần mềm cũ, freelancer trả lời "Chào bạn" (bản gốc dùng NBSP +
    // xuống dòng làm phân cách), cho thuê phần mềm, bài châm biếm AI.
    #[test]
    fn corpus_junk_2611_rejected() {
        let mut cfg = heysoft_filter();
        cfg.fresh_days = Some(30);
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let posts = vec![
            post("BraveGrape37", "BraveGrape37 · 1 tuần Em cần thanh lý lại phần mềm AFADA quản lý bán hàng, phù hợp cho các shop bán onl - off luôn ạ, bán quán ăn hay thời trang đều được ạ"),
            post("HMSoft.VN - Code Theo Yêu Cầu", "HMSoft.VN - Code Theo Yêu Cầu\n\u{a0}\n·\n3 ngày\n\u{a0}\n·\nTheo dõi\nChào bạn, mình hiểu bạn đang cần một dev dựng web cho mảng MMO. Hướng mình đề xuất: tách rõ giao diện người dùng và phần xử lý phía sau"),
            post("Nguyễn Thùy Dương", "Nguyễn Thùy Dương · 1 tuần · Theo dõi Cho thuê phần mềm theo tháng, năm,... thì có vat Trả lời Chia sẻ"),
            post("Người tham gia ẩn danh 598", "Người tham gia ẩn danh 598 · 5 ngày Web cùi này vibe nửa tiếng xong toàn tập, giờ ai thuê làm web nữa, doanh nghiệp dùng AI tự làm đc rồi Trả lời Chia sẻ"),
        ];
        let (leads, _) = apply_filter(&posts, &cfg, &re, &HashSet::new());
        assert!(leads.is_empty(), "con sot {} lead rac", leads.len());
    }

    // Mẫu quảng cáo Laykerma lọt lưới sáng 26/11: viết đúng văn khách mua
    // ("Ai đang cần làm website bán hàng... để lại bình luận hoặc inbox nhé"),
    // giọng seller mềm chỉ có đúng 1 dấu "inbox" nên cổng ≥2 dấu không bắt.
    #[test]
    fn laykerma_ad_rejected() {
        let cfg = heysoft_filter();
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let bl: HashSet<String> = HashSet::new();
        let mk = |link: &str| -> Vec<PostRec> {
            let j = format!(r#"{{"author":"Laykerma - Website Solution","author_link":"","link":"{}","text":"Laykerma - Website Solution · 1 giờ · Tác giả Ai đang cần làm website bán hàng, web giới thiệu doanh nghiệp hoặc app quản lý riêng thì để lại bình luận hoặc inbox nhé!… Xem thêm Trả lời Chia sẻ","scraped_at":"","time_hint":""}}"#, link);
            vec![serde_json::from_str(&j).unwrap()]
        };
        // Chết ở cổng tác giả ("website solution") + ngữ mẫu CTA seller
        // ("để lại bình luận", "inbox nhé", "ai đang cần") — kể cả khi link
        // mang comment_id như bản gốc (link kiểu này cũng xuất hiện ở bài thật).
        let (leads1, _) = apply_filter(&mk("https://www.facebook.com/groups/293243112049270/posts/1926254062081492/?comment_id=1926254388748126"), &cfg, &re, &bl);
        assert!(leads1.is_empty(), "quảng cáo Laykerma (link comment) phải bị loại");
        let (leads2, _) = apply_filter(&mk("https://www.facebook.com/groups/293243112049270/posts/1926254062081492/"), &cfg, &re, &bl);
        assert!(leads2.is_empty(), "quảng cáo Laykerma dạng bài đăng vẫn phải bị loại");
    }

    // Xuất lead từ corpus đã cào bằng bộ lọc hiện tại (soi lại dữ liệu cũ mà
    // không cần cào lại): CRAWLER_TEST_POSTS=<file posts.jsonl gộp>
    // CRAWLER_EXPORT=1 cargo test --release export_leads -- --nocapture
    // Ghi /tmp/leads_1d.json (cửa sổ preset hiện hành — 3 ngày từ 26/11) + /tmp/leads_7d.json (≤7 ngày).
    #[test]
    fn export_leads() {
        if std::env::var("CRAWLER_EXPORT").is_err() { return; }
        let path = std::env::var("CRAWLER_TEST_POSTS").expect("thiếu CRAWLER_TEST_POSTS");
        let raw = std::fs::read_to_string(&path).expect("đọc corpus");
        let posts: Vec<PostRec> = raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let re = Regex::new(r"(\+84|0)(3|5|7|8|9)\d{8}").unwrap();
        let bl: HashSet<String> = [
            "100088172410585", "100082000194959", "100018272714684", "100035346605898",
            "100026118367951", "100006587642347", "61558107696028", "100013101751722",
            "100034301977936", "61583057543531", "61573140930958", "100045707290283",
            "61594659005268", "61577895539221", "100069528395694", "100032924831704",
            "61583148316036", "61552672630393", "61589065034709",
        ].iter().map(|s| s.to_string()).collect();
        let mut cfg = heysoft_filter();
        let (leads1, st1) = apply_filter(&posts, &cfg, &re, &bl);
        cfg.fresh_days = Some(7);
        let (leads7, st7) = apply_filter(&posts, &cfg, &re, &bl);
        std::fs::write("/tmp/leads_1d.json", serde_json::to_string_pretty(&leads1).unwrap()).unwrap();
        std::fs::write("/tmp/leads_7d.json", serde_json::to_string_pretty(&leads7).unwrap()).unwrap();
        println!("EXPORT corpus={} | cua so preset (3 ngay): {} lead (stale={} no_age={}) | cua so 7 ngay: {} lead (stale={} no_age={})",
            posts.len(), leads1.len(), st1.stale, st1.no_age, leads7.len(), st7.stale, st7.no_age);
    }

    #[test]
    fn duplicate_post_deduped() {
        let p1 = post("Anh Tuấn Shop", "Anh Tuấn Shop · 5 giờ Em cần làm website bán hàng cho shop quần áo, ai có kinh nghiệm làm web bán hàng cho shop thời trang thì tư vấn em với ạ");
        let p2 = post("Anh Tuấn Shop", "Anh Tuấn Shop\n·\n5 giờ\nEm cần làm website bán hàng cho shop quần áo, ai có kinh nghiệm làm web bán hàng cho shop thời trang thì tư vấn em với ạ");
        let leads = run(vec![p1, p2]);
        assert_eq!(leads.len(), 1, "cung mot bai bi bat 2 lan chi duoc tinh 1 lead, got {}", leads.len());
    }

    #[test]
    fn v3_real_sellers_and_junk_2711_rejected() {
        let posts = vec![
            post("Code Cùng Lợi", "Code Cùng Lợi · 2 giờ Website đang đổi giao diện nhưng cần giữ nguyên cấu trúc SEO? Mình nhận chỉnh sửa web, kiểm tra chuyển hướng URL, sitemap, metadata. Zalo: 0961234567"),
            post("PassionateAlligator6107", "PassionateAlligator6107 · 2 giờ 🚀 Tăng Thứ Hạng Website Với Backlink SEO Chất Lượng! Bạn muốn cải thiện SEO cho website của mình? Tôi cung cấp Dịch vụ SEO Off-Page chuyên nghiệp. Telegram: @Fadii"),
            post("NexaLink SEO", "NexaLink SEO · 1 ngày Bạn đang tìm kiếm Guest Post Backlinks chất lượng cao để cải thiện thứ hạng SEO cho website của mình? Chúng tôi cung cấp dịch vụ Guest Post và Backlink"),
            post("Làm Excel Appsheet GoogleSheets", "Làm Excel Appsheet GoogleSheets · 1 ngày Soạn hợp đồng trong Word — ngoài làm webapp, mình nhận soạn, trình bày mẫu hợp đồng cho cửa hàng. Bạn cần thì nhắn Zalo 0364939111"),
            post("Phần Mềm Quản Lý Đội Nhóm Fiine.vn", "Phần Mềm Quản Lý Đội Nhóm Fiine.vn · 1 ngày Làm chủ Agency là LÀM LUÔN CHỦ NHẬT? Trừ khi sếp dùng Fiine - Phần mềm quản lý công việc để tự động hóa 70% công việc"),
            post("Lê Đặng Hải Nam", "Lê Đặng Hải Nam · 20 giờ Khi bạn có website mới, nhưng chẳng biết build backlink thế nào, kiếm backlink ở đâu thì có lẽ đây là một công cụ bạn nên thử"),
            post("Thanh Thuan", "Thanh Thuan · 2 ngày Cần thiết kế website, làm marketing để tăng doanh số thì liên hệ admin group nhé"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 22 giờ Có bác nào đang tìm chỗ làm website thì tham khảo thử 2T Việt Nam nha. Em vừa làm xong web ở đây, cảm nhận làm việc rất dễ chịu"),
            post("Phạm.Anh Tuấn", "Phạm.Anh Tuấn · 2 giờ ae cần tool đăng bài và cmt tự động thì ib mình nhé"),
            post("MiniPage - Trang Giới Thiệu Cửa Hàng", "MiniPage - Trang Giới Thiệu Cửa Hàng · 1 ngày CÓ FACEBOOK VÀ ZALO RỒI CẦN WEBSITE LÀM GÌ?"),
            post("Đẹp Trai Dấu Tên", "Đẹp Trai Dấu Tên · 57 phút Do dùng nhiều app lịch âm nhưng ko ưng ý cái nào nên em nhờ con Claude code cho 1 app APK lịch"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 1 ngày mình cần tool auto kích bàn + thấy xu cổng hitclub lh @caubedangiu96"),
            post("abcxzyndn", "abcxzyndn · 20 giờ e đang cần tool atu cày game delta force"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 14 giờ E tìm ng làm web cho bài cuối kì của trường ạ (web kiểu mua bán r ord)"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 1 ngày Em là nữ, chưa biết gì về lập trình, em muốn học để tạo mấy cái website đơn giản. Em nên bắt đầu học từ đâu"),
            post("Vinh Dương", "Vinh Dương · 22 giờ Cần thuê web có traffic cao để đặt banner quảng cáo"),
            post("Vinh Dương", "Vinh Dương · 22 giờ Mình đang cần website có GA tốt để đặt quảng cáo"),
            post("Rocha Ree", "Rocha Ree · 2 ngày Cần người dạy SEO B2B quốc tế"),
            post("Hương Heysoft", "Hương Heysoft · 2 ngày THỊ TRƯỜNG PHẦN MỀM AI DỰ KIẾN VƯỢT 200 TỶ USD - DOANH NGHIỆP ĐÃ SẴN SÀNG?"),
            post("Vũ Mộc Linh", "Vũ Mộc Linh · 20 giờ Cho em xin báo giá thiết kế từ ảnh này thành file in và chiếu led Led chính 9x4m"),
            post("Ngọc Trân", "Ngọc Trân · 2 ngày 🎉 HELLO WEEKEND – ƯU ĐÃI CUỐI THÁNG 11 CÙNG SAPO FNB 🎉 Em gửi anh/chị chương trình ưu đãi đặc biệt tuần cuối tháng 11 Combo Pro 2 năm"),
            post("Do Van Quoc", "Do Van Quoc · 1 ngày Tìm team làm nền tảng trading UI/UX Mình đang có kế hoạch phát triển một nền tảng Web/App Trading nên muốn tìm team hoặc freelancer có kinh nghiệm để hợp tác lâu dài"),
            post("Hue Minh", "Hue Minh · 8 giờ **[TÌM FREELANCER THIẾT KẾ SHOPIFY STORE]** Chào cả nhà, mình đang tìm một bạn Designer có kinh nghiệm thiết kế UI/UX gửi kèm Link Portfolio"),
            post("Quyết Lê", "Quyết Lê · 2 ngày [STVS MODULAR] TÌM CHUYÊN GIA ODOO ERP – FREELANCE / PART-TIME Bên mình là STVS Modular cần tìm chuyên gia"),
            post("Nguyễn Mạnh Cường", "Nguyễn Mạnh Cường · 24 phút Cần 10 bạn hỗ trợ test app androi giúp mình với. Cảm ơn nhiều!"),
            post("XiangQi", "XiangQi · 1 giờ Mình mới hoàn thiện con web game Royal Chess 3D chạy thẳng trên trình duyệt"),
            post("Nguyễn Huyền", "Nguyễn Huyền · 23 giờ Bác nào đang làm sản xuất mà muốn ứng dụng ERP tích hợp AI thì em xin lịch hẹn demo ngay phần mềm Factory AI L/h zalo: 0982807236"),
        ];
        let leads = run(posts);
        assert!(leads.is_empty(), "v3 phai loai 100% seller/junk 27/11, con sot {}: {:?}", leads.len(), leads.iter().map(|l| &l.author).collect::<Vec<_>>());
    }

    #[test]
    fn v3_rescued_gold_b2b_buyers_2711_pass() {
        let posts = vec![
            post("Lê Sỹ Công", "Lê Sỹ Công · 1 ngày TÌM CHUYÊN GIA ODOO ENTERPRISE & AI AUTOMATION – TRIỂN KHAI HỆ THỐNG CHO DOANH NGHIỆP. Bên mình là doanh nghiệp nông sản tại Đà Lạt đang tìm chuyên gia Odoo, kết nối Zalo OA, mong nhận báo giá và demo thực tế."),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 19 giờ 📢 **TÌM ĐƠN VỊ THIẾT KẾ & PHÁT TRIỂN WEBSITE GIỚI THIỆU CÔNG TY** Mình cần tìm đơn vị thiết kế website giới thiệu công ty giao diện hiện đại, chuyên nghiệp, giải pháp chuẩn SEO, xin báo giá."),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 20 giờ Em cần tạo 1 web dịch vụ tạo tổng đài ai call tự động dùng để telesale. Anh chị nào làm được demo và báo giá gửi em."),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 1 ngày **TÌM ĐỐI TÁC PHÁT TRIỂN ỨNG DỤNG AI** Chúng tôi đang tìm kiếm công ty phần mềm có kinh nghiệm phát triển ứng dụng Android/iOS, kết nối phần cứng AI. Để lại Zalo liên hệ."),
            post("Nguyễn Văn Thái", "Nguyễn Văn Thái · 2 ngày Mọi người cho em xin báo giá web giới thiệu. Em chỉ cần giao diện đẹp, dễ dùng, không cần quá nhiều tính năng phức tạp ạ."),
            post("ChipperTiger6884", "ChipperTiger6884 · 1 ngày Mình đang cần tìm đơn vị thiết kế website bán hàng uy tín, bàn giao đầy đủ mã nguồn, báo giá qua Zalo cho bên mình nhé."),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 14 giờ Cần tìm đơn vị thiết kế Web doanh nghiệp tích hợp Bảo hành điện tử QR Code + Zalo ZNS, cho mình xem demo và báo giá trọn gói để nhận tư vấn"),
        ];
        let leads = run(posts);
        assert_eq!(leads.len(), 7, "v3 phai cuu du 7 khach B2B vang, chi qua {}/7: {:?}", leads.len(), leads.iter().map(|l| &l.author).collect::<Vec<_>>());
    }

    #[test]
    fn v32_live_audit_rescued_buyers_pass() {
        let posts = vec![
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 3 giờ tìm 1 bạn/ team ở HCM viết code web theo giao diện được bên mình thiết kế bởi AI, web về nhà hàng/ khách sạn/ tiệc cưới. Bạn nào làm dc liên hệ qua zalo"),
            post("Anh Nguyen", "Anh Nguyen · 2 giờ Em cần làm website thư viện số. A/c nào làm đc ib e ạ"),
            post("Dieu Nguyen", "Dieu Nguyen · 9 giờ Mình muốn làm website ngôn ngữ hàn và việt chức năng chính là đăng khoá học thì giá bao nhiêu"),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 17 giờ Mình cần viết app giống APP NCT ai làm được Ib e Báo e với nhé"),
            post("ChipperTiger6884", "ChipperTiger6884 · 1 ngày Mình đang cần tìm cá nhân hoặc đơn vị thiết kế website bán hàng, mong mọi người tư vấn và báo giá. Có mã giảm giá và quản lý chương trình khuyến mãi. Bàn giao mã nguồn."),
            post("Người tham gia ẩn danh", "Người tham gia ẩn danh · 2 giờ Ở hcm mình có người quen cần mua 1 user Enterprise để triển khai Odoo Kế toán cho SME nhỏ, cần tư vấn"),
        ];
        let leads = run(posts);
        assert_eq!(leads.len(), 6, "v3.2 phai cuu du 6 khach that tu live audit, chi qua {}/6: {:?}", leads.len(), leads.iter().map(|l| &l.author).collect::<Vec<_>>());
    }

    #[test]
    fn member_uid_priority_and_exports() {
        assert_eq!(extract_numeric_uid("https://www.facebook.com/profile.php?id=100064390134213"), "100064390134213");
        assert_eq!(extract_numeric_uid("https://www.facebook.com/groups/123456/user/61593373667395/"), "61593373667395");
        assert_eq!(extract_numeric_uid("https://www.facebook.com/61557847102561"), "61557847102561");
        assert_eq!(extract_numeric_uid("https://www.facebook.com/vanity.name"), "");
        let tmp = format!("/tmp/fb-uid-test-{}", now_unix());
        let _ = std::fs::create_dir_all(&tmp);
        let members = vec![
            MemberLink { uid: String::new(), url: "https://www.facebook.com/vanity.name".into(), name: "Vanity".into(), sub: String::new() },
            MemberLink { uid: "100064390134213".into(), url: "https://www.facebook.com/profile.php?id=100064390134213".into(), name: "Numeric".into(), sub: "Du học".into() },
        ];
        write_csvs(&tmp, &[], &members, &[]);
        let csv = std::fs::read_to_string(format!("{tmp}/members.csv")).unwrap();
        let uids = std::fs::read_to_string(format!("{tmp}/uids.txt")).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0].trim_start_matches('\u{feff}'), "uid,name,profile_url,subtitle");
        assert!(lines[1].starts_with("100064390134213,"), "UID phai xep len dau: {}", lines[1]);
        assert_eq!(uids.trim(), "100064390134213");
    }
}
