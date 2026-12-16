// heybay.rs — preset lọc lead B2B cho HeyBay v2.0 (du học · XKLĐ · định cư/visa · lữ hành đoàn bay).
// Nâng cấp đồng bộ đầy đủ với FB B2B Lead Hunter v11.2 + phản hồi kiểm thử thực chiến:
// - Loại sạch rác v11.2: phòng vé/đại lý cấp 1, phần mềm du học/XKLĐ, công ty CNTT, hàng xách tay,
//   mua bán/thuê nhóm, dòng "bạn chung: ..." của Facebook DOM.
// - Bóc SĐT chuẩn v11.2: rút thẳng từ zalo.me/, wa.me/, tel:, +84/(+84)/09x có dấu cách/chấm/gạch,
//   chặn MST/MSDN/GPKD/CCCD/STK ngân hàng (trước & sau) và chặn cắt nhầm từ FB UID 15 số / URL.
// - Tách sạch company_name (cắt đuôi nút FB · Thêm bạn bè / · Theo dõi, hỗ trợ "tư vấn viên tại ...").
// - Chấm hạng: A = Châu Âu có SĐT di động; B = Thị trường khác có SĐT di động hoặc Châu Âu có Email/Web/Page uy tín; C = Xác minh thêm.
use crate::strip_vn;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HbLead {
    pub name: String,
    pub profile_url: String,
    pub company_name: String,
    pub tier: String, // A | B | C
    pub tier_label: String,
    pub market: String,
    pub vertical: String,
    pub entity_type: String,
    pub phone_mobile: String,   // chỉ di động cá nhân, nối bằng " "
    pub other_contacts: String, // máy bàn / hotline
    pub email: String,
    pub websites: String,
    pub signals: String,
    pub source_text: String,
    pub source_post_url: String,
}

const KEEP: &[&str] = &[
    "visa", "hộ chiếu", "passport", "du học", "duhoc", "xuất khẩu lao động", "xklđ", "xkld", "lđxk",
    "định cư", "di trú", "immigration", "lữ hành", "tour operator", "tour", "travel", "mice",
    "tổ chức đoàn bay", "đoàn bay", "châu âu", "schengen", "lao động châu âu", "lao động đức",
    "việc làm châu âu", "việc làm nước ngoài", "thực tập sinh", "nhân lực quốc tế", "cung ứng nhân lực",
    "du học nghề", "study abroad", "phần lan", "bắc au", "bắc âu", "eps topik", "ausbildung",
    "cần mua vé", "cần tìm vé", "cần đặt vé", "hỏi vé máy bay", "tìm vé máy bay",
];

// Tầng 1: Loại cứng ở MỌI ngữ cảnh (đối thủ phòng vé rõ ràng, vận chuyển/gửi hàng, IT/web, ngoài ngành tuyệt đối)
const HARD_REJECT: &[&str] = &[
    // Đối thủ phòng vé / đại lý vé máy bay rõ ràng
    "đại lý vé", "đại lý cấp 1", "dai ly cap 1", "đại lý cấp i", "f1 vé", "f1 ve", "phòng vé", "phongve",
    "tổng đại lý", "bán vé máy bay", "ban ve may bay", "xuất vé máy bay", "cung cấp vé máy bay",
    "vé máy bay giá rẻ", "ve may bay gia re", "vé máy bay giá đặc thù", "ve may bay gia dac thu",
    "săn vé giá rẻ", "san ve gia re", "xả vé", "tư vấn đặt vé", "nhận đặt vé",
    "ticketing", "flight ticket", "air ticket", "ticket booking", "booker", "heybay", "combo giá rẻ", "vé giá rẻ",
    // Vận tải / gửi hàng / chuyển phát / xe đưa đón
    "hotel booking", "car rental", "airport transfer", "cho thuê xe", "kiêm lái xe", "dạy lái xe",
    "taxi", "ta xi", "gửi hàng", "ship hàng", "chuyển phát nhanh", "vận chuyển hàng", "cước air", "cước sea",
    "bao thuế", "gửi quà tặng", "order hàng", "mua hộ", "chuyển tiền", "vận tải", "kho bãi", "logistics",
    // Làm đẹp / giáo dục nội địa thuần / IT / web / quảng cáo / bất động sản thuần
    "blog cá nhân", "blogger", "tour guide", "hướng dẫn viên",
    "làm tóc", "hair", "salon", "spa", "nail", "thẩm mỹ",
    "đánh giá năng lực", "hsa education", "university of", "ban văn hóa", "khoa quản lý",
    "xuất nhập khẩu", "thương mại thuần", "bán sim", "sim du lịch", "sim quốc tế", "esim",
    "wifi", "viễn thông", "sự kiện thuần", "trekking", "tây bắc", "kcn", "khu công nghiệp",
    "vệ sinh", "nhà cửa", "bảo vệ", "tạp vụ", "nông nghiệp", "hợp tác xã",
    "tái định cư", "hội đồng bồi thường", "lao động tạm thời", "ăn uống", "pcba", "solar",
    "menu bìa da", "quán cafe", "thiết kế website", "thiết kế web", "chuẩn seo", "chạy ads", "quảng cáo facebook",
    "border run", "visa run", "mộc bài", "bavet", "poipet", "for foreigners",
    "vietnam visa for foreigners", "work permit vietnam", "landtour cambodia",
    "landtour campuchia", "landtour lào", "landtour laos", "tour campuchia đường bộ",
    "tour lào đường bộ", "công ty dược", "dược phẩm", "thực phẩm chức năng", "mỹ phẩm",
    "kho sỉ thực phẩm", "siêu thị thực phẩm", "hàng xách tay đức", "hàng nội địa đức",
    "thực phẩm châu âu", "phần mềm quản lý", "phần mềm du học", "phần mềm xklđ", "phần mềm xkld",
    "tự động đăng bài", "công ty công nghệ thông tin", "thuê - mua nhóm", "thuê mua nhóm",
    "mua bán nhóm", "mua bán group", "dịch vụ facebook",
];

// Tầng 2: Loại khi xuất hiện ở TÊN/USERNAME hồ sơ (hoặc trong nội dung khi KHÔNG có tín hiệu dịch vụ B2B quốc tế)
// Giúp KHÔNG giết nhầm Cty Tour quốc tế ghi tên hãng bay ("Qatar Airways"), Du học ghi "học sinh đậu COE",
// hay Ausbildung "nhà hàng khách sạn" trong bài viết, nhưng vẫn chặn sạch phòng vé/homestay/học sinh giả danh!
const IDENTITY_TICKET_REJECT: &[&str] = &[
    "vé máy bay", "ve may bay", "vemaybay", "vebay", "vé bay", "đặt vé", "dat ve", "datve",
    "bán vé", "ban ve", "banve", "săn vé", "san ve", "sanve", "book vé", "book ve", "booking vé",
    "hàng không", "hang khong", "airline", "airlines", "airways",
];

const SOFT_OFF_SECTOR_REJECT: &[&str] = &[
    "khách sạn", "resort", "homestay", "boutique", "lưu trú", "nghỉ dưỡng", "sinh thái", "nhà nghỉ",
    "sinh viên", "học sinh", "review", "chia sẻ kinh nghiệm", "luyện thi", "nhà hàng", "tài chính",
    "dịch thuật công chứng", "chi phí dịch thuật", "vận chuyển", "express",
];

const SERVICE_INTENT: &[&str] = &[
    "visa", "ho chieu", "passport", "du hoc", "duhoc", "xuat khau lao dong", "xkld", "ldxk",
    "lao dong nuoc ngoai", "viec lam nuoc ngoai", "viec lam chau au", "viec lam duc",
    "viec lam tai duc", "thuc tap sinh", "tokutei", "dinh cu", "di tru", "immigration",
    "lu hanh", "tour quoc te", "du lich quoc te", "tour chau au", "tour nuoc ngoai",
    "tour trung quoc", "tour nhat", "tour han", "tour dai loan", "tour uc", "tour my",
    "tour ai cap", "tour thai lan", "tour singapore", "tour dubai", "outbound",
    "tour operator", "travel agency", "mice", "doan bay", "schengen", "cung ung nhan luc",
    "nhan luc quoc te", "study abroad", "labor export", "eps topik", "ausbildung",
];

const DOMESTIC_TOUR: &[&str] = &[
    "quy nhon", "phu quoc", "da lat", "nha trang", "sapa", "sa pa", "ha giang", "ha long",
    "tay bac", "mien trung", "cat ba", "co to", "con dao", "ninh binh", "tour trong nuoc",
    "du lich trong nuoc",
];

const GEO_ONLY: &[&str] = &["chau au", "phan lan", "bac au", "tuyen sinh"];

const EUROPE_ANY: &[&str] = &[
    "chau au", "xkldchauau", "chlb duc", "du hoc duc", "du hoc nghe duc", "nghe duc", "lao dong duc",
    "xkld duc", "tai duc", "di duc", "viec lam duc", "dinh cu duc", "visa duc", "visa 18a",
    "visa 18b", "18a duc", "18b duc", "xkld 18b", "xkld 18a", "han - duc", "duc - han", "nhat - duc",
    "duc - nhat", "duc - dai", "cac nuoc eu", "xkld eu", "germany", "schengen", "ba lan", "poland",
    "hungary", "rumani", "romania", "hy lap", "bulgaria", "litva", "tiep", "sec", "czech", "france",
    "ha lan", "netherlands", "bo dao nha", "portugal", "tay ban nha", "spain", "italy", "italia",
    "austria", "thuy si", "thuy dien", "dan mach", "na uy", "nauy", "phan lan", "finland",
    "bac au", "anh quoc", "ireland", "viet au",
];

const OTHER_MARKETS: &[(&str, &str)] = &[
    ("han quoc", "Hàn Quốc"),
    ("nhat ban", "Nhật Bản"),
    ("dai loan", "Đài Loan"),
    ("singapore", "Singapore"),
    ("australia", "Úc"),
    ("canada", "Canada"),
    ("new zealand", "New Zealand"),
    ("trung quoc", "Trung Quốc"),
];

fn contains_word(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = hay[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || !hay[..abs]
                .chars()
                .last()
                .map(|c| c.is_alphanumeric())
                .unwrap_or(false);
        let after_idx = abs + needle.len();
        let after_ok = after_idx >= hay.len()
            || !hay[after_idx..]
                .chars()
                .next()
                .map(|c| c.is_alphanumeric())
                .unwrap_or(false);
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
        if start >= hay.len() {
            break;
        }
    }
    false
}

fn has_any(hay: &str, list: &[&str]) -> bool {
    list.iter().any(|k| {
        let ks = strip_vn(k);
        if ks.chars().count() <= 4 {
            contains_word(hay, &ks)
        } else {
            hay.contains(&ks)
        }
    })
}

/// Gỡ nhiễu DOM Facebook ("1 bạn chung: ...", nút "Thêm bạn bè", "Theo dõi", "Tham gia vào ...")
/// để tránh bắt nhầm tên bạn chung của acc crawler thành tín hiệu ngành!
pub fn sanitize_member_text(raw: &str) -> String {
    let seg_re = Regex::new(r"[·|•\r\n]+").unwrap();
    let noise_re = Regex::new(
        r"(?i)^\s*(?:\d+\s+bạn chung\b.*|bạn chung\b.*|\d+\s+mutual friends?\b.*|mutual friends?\b.*|thêm bạn bè|add friend|hủy lời mời|cancel request|theo dõi|đang theo dõi|follow|following|nhắn tin|message|tham gia vào\b.*|đã tham gia\b.*|joined\b.*|mời làm\b.*|người đóng góp\b.*|top contributor\b.*|người có tiếng nói\b.*)\s*$",
    )
    .unwrap();
    let kept: Vec<String> = seg_re
        .split(raw)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !noise_re.is_match(s))
        .map(|s| s.to_string())
        .collect();
    kept.join(" | ")
}

fn europe_label(norm: &str) -> String {
    // gỡ các cụm "…pháp" và "giáo dục / thể dục / tên người có chữ đức" không phải nước Pháp/Đức
    let mut cleaned = norm.to_string();
    for compound in [
        "giai phap", "hop phap", "tu phap", "phuong phap", "bien phap", "luat phap",
        "phap ly", "phap luat", "phap nhan", "phap che",
        "giao duc", "the duc", "dao duc", "y duc", "tam duc", "phuc duc", "cong duc",
        "minh duc", "anh duc", "van duc", "quang duc", "hoang duc", "dinh duc", "trong duc",
        "hong duc", "gia duc", "huu duc", "thanh duc", "tien duc", "ngoc duc", "thai duc",
        "nguyen duc", "tran duc", "le duc", "pham duc", "vu duc", "bui duc", "do duc",
        "mr duc", "ton duc thang", "thu duc", "hoai duc",
    ] {
        cleaned = cleaned.replace(compound, " ");
    }
    let duc_country_ctx = contains_word(&cleaned, "duc")
        && has_any(&cleaned, &["du hoc", "xkld", "xuat khau lao dong", "visa", "dinh cu", "18b", "18a", "han quoc", "nhat ban", "dai loan", "uc"]);
    let is_eu = has_any(&cleaned, EUROPE_ANY) || contains_word(&cleaned, "phap") || duc_country_ctx;
    if !is_eu {
        return String::new();
    }
    let mut tags: Vec<&str> = Vec::new();
    if duc_country_ctx || has_any(
        &cleaned,
        &[
            "chlb duc", "du hoc duc", "du hoc nghe duc", "nghe duc", "lao dong duc", "xkld duc",
            "tai duc", "di duc", "viec lam duc", "dinh cu duc", "visa duc", "visa 18a", "visa 18b",
            "18a duc", "18b duc", "xkld 18b", "xkld 18a", "han - duc", "duc - han", "nhat - duc",
            "duc - nhat", "duc - dai", "germany",
        ],
    ) {
        tags.push("Đức");
    }
    if cleaned.contains("schengen") {
        tags.push("Schengen");
    }
    if has_any(&cleaned, &["phan lan", "finland"]) {
        tags.push("Phần Lan");
    }
    if has_any(&cleaned, &["dan mach", "na uy", "nauy", "thuy dien", "bac au"]) {
        tags.push("Bắc Âu");
    }
    if has_any(
        &cleaned,
        &["ba lan", "poland", "hungary", "rumani", "romania", "hy lap", "bulgaria", "litva", "tiep", "sec", "czech"],
    ) {
        tags.push("Đông Âu");
    }
    if has_any(
        &cleaned,
        &["france", "ha lan", "netherlands", "bo dao nha", "portugal", "tay ban nha", "spain", "italy", "italia", "austria", "thuy si", "anh quoc", "ireland"],
    ) || contains_word(&cleaned, "phap")
    {
        tags.push("Tây Âu");
    }
    if tags.is_empty() {
        "⭐ Châu Âu".to_string()
    } else {
        format!("⭐ Châu Âu ({})", tags[..tags.len().min(3)].join(" · "))
    }
}

fn verticals(norm: &str) -> String {
    let mut v = Vec::new();
    if has_any(norm, &["du hoc", "duhoc", "study abroad", "education", "hoc bong", "du hoc nghe", "eps topik"]) {
        v.push("Du học");
    }
    if has_any(
        norm,
        &[
            "xuat khau lao dong", "xkld", "ldxk", "lao dong chau au", "lao dong duc",
            "thuc tap sinh", "tokutei", "nhan luc", "cung ung", "viec lam chau au",
            "viec lam nuoc ngoai", "viec lam tai duc", "labor export",
        ],
    ) {
        v.push("XKLĐ / Nhân lực");
    }
    if has_any(norm, &["dinh cu", "di tru", "immigration", "eb3", "the xanh"]) {
        v.push("Định cư / Di trú");
    }
    if has_any(norm, &["visa", "ho chieu", "passport", "schengen"]) {
        v.push("Visa / Hộ chiếu");
    }
    if has_any(norm, &["lu hanh", "tour", "travel", "mice", "doan bay"]) {
        v.push("Lữ hành / Tour");
    }
    if v.is_empty() {
        "B2B Xuất cảnh".to_string()
    } else {
        v.join(" · ")
    }
}

fn is_company(name: &str, username: &str, norm: &str) -> bool {
    let n = strip_vn(name);
    let name_hit = [
        "cong ty", "tap doan", "group", "center", "trung tam", "hoc vien", "vien dao tao",
        "education", "travel", "tour", "tourist", "visa", "immigration", "nhan luc", "ngoai ngu",
        "jsc", "tnhh", "fanpage", "study lab", "talenthub", "vnskill", "newzealife",
    ]
    .iter()
    .any(|k| contains_word(&n, k) || n.contains(k));
    let prefix_hit = [
        "du hoc ", "xuat khau lao dong ", "tu van du hoc", "tu van viec lam", "viec lam ", "dich vu ",
    ]
    .iter()
    .any(|p| n.starts_with(p));
    let user_hit = ["fanpage", "official", "company", "group", "edu", "travel", "visa", "xkld", "duhoc"]
        .iter()
        .any(|k| username.to_lowercase().contains(k));
    let cat_hit = has_any(
        norm,
        &[
            "agency tu van", "dich vu ho chieu", "tu van vien giao duc", "nha tuyen dung",
            "hang du lich", "dich vu du lich", "luat su ve nhap cu", "cong ty du lich",
            "viec lam & nghe nghiep", "san pham/dich vu", "truong hoc", "trang web giao duc",
            "giao duc", "dich vu phap ly", "dich vu dia phuong", "cong ty truyen thong",
            "truong ngoai ngu",
        ],
    );
    name_hit || prefix_hit || user_hit || cat_hit
}

fn looks_like_post_title(value: &str) -> bool {
    const POST_PHRASES: &[&str] = &[
        "se duoc", "vay nhung", "nhung ai", "moi nguoi", "cac ban", "anh chi",
        "cho em hoi", "cho minh hoi", "can tim", "can tu van", "luong toi thieu",
        "tang luong", "ai biet", "xin hoi", "review", "kinh nghiem", "hom nay",
    ];
    if value.chars().count() > 58
        || value.split_whitespace().count() > 9
        || value.contains(['?', '!', '%', '"', '“', '”', '@'])
    {
        return true;
    }
    let normalized = strip_vn(value);
    if POST_PHRASES.iter().any(|phrase| contains_word(&normalized, phrase)) {
        return true;
    }
    if !value.contains(". ") {
        return false;
    }
    let abbreviations = Regex::new(r"(?i)\b(?:co\.,\s*ltd\.?|jsc\.|t\.n\.h\.h\.?|mr\.|ms\.)")
        .unwrap();
    abbreviations.replace_all(value, "").contains(". ")
}

fn clean_company(raw: &str, fallback: &str) -> String {
    let split_re = Regex::new(
        r"(?i)(?:\b(?:tự hào|được cấp phép|là đơn vị|chuyên|mang tới|cung cấp|hỗ trợ|đt|sđt|hotline|zalo|tel|call|lh|mst|mã số thuế|địa chỉ|tầng\s*\d|thêm bạn bè|theo dõi|nhắn tin|add friend|follow)\b|[📞☎️📍👉🔥⚡✅🎯🤙|•·\r\n])",
    )
    .unwrap();
    let mut c = split_re.split(raw).next().unwrap_or("").trim().to_string();
    // Gỡ emoji cờ/biểu tượng khỏi tên công ty
    c = c.chars().filter(|ch| (*ch as u32) < 0x1F000).collect::<String>().trim().to_string();
    let phone_tail = Regex::new(r"(?:0|\+?84)[235789][\d\s._-]{8,11}$").unwrap();
    c = phone_tail.replace(&c, "").trim().to_string();
    c = c.trim_matches(|ch| " \\-–—:,.;/".contains(ch)).to_string();
    let addr_re = Regex::new(r"(?i)^(?:\d+[a-z]?[\s/]|số\s+\d|đường\s|đ\.|phố\s|phường\s|p\.|quận\s|q\.|khu\s+đô\s+thị|tòa\s+nhà|lô\s+\d)").unwrap();
    let generic = [
        "hà nội", "tp.hcm", "tp hcm", "hồ chí minh", "đà nẵng", "hải phòng", "cần thơ",
        "bình dương", "đồng nai", "nghệ an", "thanh hóa", "bắc ninh", "huế", "quảng ninh",
        "nha trang", "hà tĩnh", "hải dương", "nam định", "thái bình", "tây nguyên", "miền bắc",
        "miền nam", "miền trung", "việt nam", "châu âu", "quốc tế", "úc", "xklđ", "xkld", "du học",
        "lữ hành", "luật", "md/ceo", "ceo", "founder", "chuyên viên tuyển sinh",
        "người sáng tạo nội dung số", "tư vấn viên giáo dục", "giáo dục",
    ];
    let c_low = c.to_lowercase();
    if c.chars().count() < 3
        || looks_like_post_title(&c)
        || generic.contains(&c_low.as_str())
        || addr_re.is_match(&c)
        || c_low.contains("p.") && c_low.contains("đ.")
    {
        return fallback.to_string();
    }
    c
}

fn company_from_email(email: &str) -> Option<String> {
    let (_, domain) = email.rsplit_once('@')?;
    let mut labels = domain.rsplit('.');
    let suffix = labels.next()?;
    let mut brand = labels.next()?;
    if suffix.len() == 2 && matches!(brand, "co" | "com" | "net" | "org" | "ac" | "edu" | "gov") {
        brand = labels.next()?;
    }
    if matches!(
        brand,
        "gmail" | "googlemail" | "yahoo" | "ymail" | "outlook" | "hotmail" | "live"
            | "msn" | "icloud" | "aol" | "gmx" | "mail" | "protonmail" | "proton"
    ) {
        return None;
    }
    let candidate = clean_company(&brand.replace('-', " "), "");
    (!candidate.is_empty()).then_some(candidate)
}

fn extract_company(name: &str, text: &str, username: &str, emails: &[String]) -> String {
    let legal = Regex::new(
        r#"(?i)(\bcông ty\s+(?:tnhh|cp|cổ phần)\b[^|()·\r\n.!?,;:%"“”]{3,55})(?:[|()·\r\n.!?,;:%"“”]|$)"#,
    )
    .unwrap();
    if let Some(cap) = legal.captures(text) {
        let c = clean_company(&cap[1], "");
        if !c.is_empty() {
            return c;
        }
    }
    let work = Regex::new(
        r#"(?i)\b(?:làm việc|works?|tuyển sinh|tuyển dụng|tư vấn viên|tư vấn|cố vấn|nhân viên|chuyên viên|điều phối|sales|kinh doanh|giáo viên|giảng viên|quản lý|trưởng phòng|giám đốc|phó giám đốc|director|manager|management|ceo|founder|chủ tịch|hđqt)\b[^|()·\r\n.!?,;:%"“”]{0,45}\b(?:tại|at)\s+([^|()·\r\n.!?,;:%"“”]{3,55})(?:[|()·\r\n.!?,;:%"“”]|$)"#,
    )
    .unwrap();
    if let Some(cap) = work.captures(text) {
        let c = clean_company(cap.get(1).map(|g| g.as_str()).unwrap_or(""), "");
        if !c.is_empty() {
            return c;
        }
    }
    let phone_tail = Regex::new(r"(?:0|\+?84)[235789][\d\s._-]{8,11}$").unwrap();
    let fb = phone_tail.replace(name.trim(), "").trim().to_string();
    let cleaned = clean_company(name, "");
    if !cleaned.is_empty() {
        return cleaned;
    }
    if fb.is_empty() || !looks_like_post_title(&fb) {
        return if fb.is_empty() { name.to_string() } else { fb };
    }
    if let Some(brand) = emails.iter().find_map(|email| company_from_email(email)) {
        return brand;
    }
    if !matches!(username, "profile.php" | "facebook")
        && username.chars().any(char::is_alphabetic)
        && username.chars().all(|ch| ch.is_alphanumeric() || ['.', '_', '-'].contains(&ch))
    {
        let candidate = clean_company(&username.replace(['.', '_', '-'], " "), "");
        if !candidate.is_empty() {
            return candidate;
        }
    }
    let short_name = fb
        .split(['?', '!', '%', '"', '“', '”'])
        .next()
        .unwrap_or("")
        .split(". ")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .take(9)
        .collect::<Vec<_>>()
        .join(" ");
    clean_company(&short_name.chars().take(58).collect::<String>(), "")
}

pub struct Contacts {
    pub mobiles: Vec<String>,
    pub others: Vec<String>, // máy bàn + hotline
    pub emails: Vec<String>,
    pub websites: Vec<String>,
}

fn normalize_vn_phone(raw: &str) -> Option<(String, bool)> {
    // Trả về Some((số_chuẩn, is_mobile))
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    // Hotline 1800/1900 (8-10 số)
    if (digits.starts_with("1800") || digits.starts_with("1900")) && (8..=10).contains(&digits.len()) {
        return Some((digits, false));
    }
    // Chuẩn hoá 84 -> 0
    let norm = if let Some(rest) = digits.strip_prefix("840") {
        format!("0{rest}")
    } else if let Some(rest) = digits.strip_prefix("84") {
        format!("0{rest}")
    } else {
        digits
    };
    // Di động VN chuẩn Bộ TT&TT: 10 số, LOẠI THẲNG đầu số ảo 0910, 0920, 095x, 0990-0992!
    if norm.len() == 10 {
        let p3 = &norm[..3];
        let p4 = &norm[..4];
        let valid_prefix = matches!(
            p3,
            "032" | "033" | "034" | "035" | "036" | "037" | "038" | "039"
                | "052" | "055" | "056" | "058" | "059"
                | "070" | "076" | "077" | "078" | "079"
                | "081" | "082" | "083" | "084" | "085" | "086" | "087" | "088" | "089"
                | "090" | "093" | "094" | "096" | "097" | "098"
        ) || (p3 == "091" && p4 != "0910")
            || (p3 == "092" && p4 != "0920")
            || (p3 == "099" && matches!(p4, "0993" | "0994" | "0995" | "0996" | "0997" | "0998" | "0999"));
        if valid_prefix {
            return Some((norm, true));
        }
    }
    // Máy bàn VN: 10-11 số bắt đầu 02
    if (10..=11).contains(&norm.len()) && norm.starts_with("02") {
        return Some((norm, false));
    }
    None
}

fn push_phone(cand: &str, mobiles: &mut Vec<String>, others: &mut Vec<String>) {
    if let Some((n, is_mob)) = normalize_vn_phone(cand) {
        if is_mob {
            if !mobiles.contains(&n) {
                mobiles.push(n);
            }
        } else if !mobiles.iter().any(|m| m.starts_with(&n)) && !others.contains(&n) {
            others.push(n);
        }
    }
}

pub fn extract_contacts(text: &str) -> Contacts {
    let mut mobiles = Vec::new();
    let mut others = Vec::new();

    // 1. Rút trực tiếp từ zalo.me/, wa.me/, whatsapp.com/send?phone=, tel: TRƯỚC khi bỏ URL
    let zalo_re = Regex::new(r"(?i)(?:zalo\.me|wa\.me)/(?:\+?84|0)?([35789]\d{8}|2\d{8,9})(?:$|[^0-9])").unwrap();
    for cap in zalo_re.captures_iter(text) {
        if let Some(g) = cap.get(1) {
            push_phone(&format!("0{}", g.as_str()), &mut mobiles, &mut others);
        }
    }
    let wa_q = Regex::new(r"(?i)whatsapp\.com/send\?[^\s<>]*phone=(?:\+?84|0)([35789]\d{8})(?:$|[^0-9])").unwrap();
    for cap in wa_q.captures_iter(text) {
        if let Some(g) = cap.get(1) {
            push_phone(&format!("0{}", g.as_str()), &mut mobiles, &mut others);
        }
    }
    let tel_re = Regex::new(r"(?i)tel:\s*(\(?\+?84\)?[\s._/-]*(?:\(0\))?[\d\s._/-]{8,14}|0[\d\s._/-]{8,14}|1[89]00[\d\s._/-]{4,8})").unwrap();
    for cap in tel_re.captures_iter(text) {
        if let Some(g) = cap.get(1) {
            push_phone(g.as_str(), &mut mobiles, &mut others);
        }
    }

    // 2. Loại MST / MSDN / GPKD / CCCD / STK ngân hàng (trước & sau) / ngày tháng / URL chứa FB UID 15 số
    let mst_re = Regex::new(
        r"(?i)(?:mst|msdn|mã số thuế|ma so thue|mã số doanh nghiệp|tax\s*code|tax\s*id|gpkd|đkkd|cccd|cmnd|stk|số\s*tk|so\s*tk|số\s*tài\s*khoản|tai\s*khoan|vietcombank|vcb|techcombank|tcb|mbbank|mb\s*bank|bidv|vpbank|vpb|acb|agribank|vietinbank|ctg|sacombank|tpbank|vib|shb|hdbank|msb|ocb|seabank|eximbank|lpbank)\s*[:.#\-/]?\s*\d[\d\s.-]{6,19}",
    )
    .unwrap();
    let cleaned = mst_re.replace_all(text, " ").to_string();
    let bank_after_re = Regex::new(
        r"(?i)\d[\d\s.-]{7,19}\s*(?:[/\-–—(,]|\s+(?:ngân\s+hàng\s+)?)(?:vietcombank|vcb|techcombank|tcb|mbbank|bidv|vpbank|acb|agribank|vietinbank|sacombank|tpbank)\b",
    )
    .unwrap();
    let cleaned = bank_after_re.replace_all(&cleaned, " ").to_string();
    let date_re = Regex::new(r"\b(?:0?[1-9]|[12]\d|3[01])[/.-](?:0?[1-9]|1[0-2])[/.-](?:19|20)\d{2}\b|\b(?:19|20)\d{2}[/.-](?:0?[1-9]|1[0-2])[/.-](?:0?[1-9]|[12]\d|3[01])\b").unwrap();
    let cleaned = date_re.replace_all(&cleaned, " ").to_string();
    let year_rng = Regex::new(r"\b1[89]00\s*[-–—]\s*(?:19|20)\d{2}\b").unwrap();
    let cleaned = year_rng.replace_all(&cleaned, " ").to_string();
    // Gỡ URL khỏi vùng tìm số thuần (tránh FB profile.php?id=100089... hoặc 6159... bị cắt thành SĐT)
    let url_strip = Regex::new(r"(?i)https?://[^\s|,;)\u{22}'<>]+").unwrap();
    let no_urls = url_strip.replace_all(&cleaned, " ").to_string();

    // 3. Bắt ứng viên SĐT có ranh giới chữ số sạch (không cắt từ chuỗi 11-16 chữ số liền nhau!)
    let cand_re = Regex::new(
        r"(?:\(\+?84\)|\+?84)(?:[\s._-]*(?:\(0\)|0))?[\s._/-]*[235789](?:[\s._/-]?\d){8,9}|\(0[235789]\d?\)(?:[\s._/-]?\d){7,9}|0[35789](?:[\s._/-]?\d){8}|02\d(?:[\s._/-]?\d){7,9}|1[89]00(?:[\s._/-]?\d){4,6}",
    )
    .unwrap();
    for m in cand_re.find_iter(&no_urls) {
        let s = m.start();
        let e = m.end();
        let prev_char = no_urls[..s].chars().last();
        let next_char = no_urls[e..].chars().next();
        if prev_char.map(|c| c.is_ascii_digit()).unwrap_or(false)
            || next_char.map(|c| c.is_ascii_digit()).unwrap_or(false)
        {
            continue;
        }
        // Chặn cắt chuỗi kiểu "123.0981234567" hoặc "0981.234.567.8"
        if s >= 2 {
            let prev2: Vec<char> = no_urls[..s].chars().rev().take(2).collect();
            if prev2.len() == 2 && matches!(prev2[0], '.' | '_' | '-') && prev2[1].is_ascii_digit() {
                continue;
            }
        }
        if let Some(nc) = next_char {
            if matches!(nc, '.' | '_') {
                if let Some(after_dot) = no_urls[e + nc.len_utf8()..].chars().next() {
                    if after_dot.is_ascii_digit() {
                        continue;
                    }
                }
            }
        }
        push_phone(m.as_str(), &mut mobiles, &mut others);
    }

    // 4. Email (loại email rác Via ngoại kiểu friedrichsenwiley3010@hotmail.com)
    let email_re = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
    let email_bad = Regex::new(r"(?i)(facebook\.com|fb\.com|example\.com|sentry\.io|wixpress\.com|noreply|no-reply)").unwrap();
    let clone_hotmail = Regex::new(r"(?i)^[a-z]{11,}\d{2,5}@hotmail\.com$").unwrap();
    let mut emails = Vec::new();
    for cap in email_re.find_iter(&cleaned) {
        let e = cap.as_str().to_lowercase();
        if !email_bad.is_match(&e) && !clone_hotmail.is_match(&e) && !emails.contains(&e) {
            emails.push(e);
        }
    }

    // 5. Website
    let web_re = Regex::new(r"(?i)\b(?:https?://|www\.)[^\s|,;)\u{22}'<>]+").unwrap();
    let web_bad = Regex::new(
        r"(?i)(facebook\.com|fb\.com|fbcdn\.net|fbsbx\.com|instagram\.com|messenger\.com|youtu\.be|youtube\.com|tiktok\.com|zalo\.me|wa\.me|whatsapp\.com|w3\.org|schema\.org|google\.com|googleapis\.com|gstatic\.com|apple\.com|reactjs\.org|github\.com/facebook|meta\.com|threads\.net)",
    )
    .unwrap();
    let mut websites = Vec::new();
    for cap in web_re.find_iter(text) {
        let u = cap.as_str().trim_end_matches(['.', ',', ';', ')', ']', '}']).to_string();
        if !web_bad.is_match(&u) && !websites.contains(&u) {
            websites.push(u);
        }
    }

    Contacts { mobiles, others, emails, websites }
}

fn is_trash(name: &str) -> bool {
    let n = name.trim();
    if n.is_empty() {
        return true;
    }
    let low = n.to_lowercase();
    if [
        "người dùng facebook", "facebook user", "người tham gia ẩn danh",
        "anonymous participant", "anonymous member",
        "tp. hcm", "tp.hcm", "hanoi, vietnam", "kyoto, japan", "tokyo, nhật bản",
        "làm tự do", "busan 釜山, south korea",
    ]
    .contains(&low.as_str())
    {
        return true;
    }
    let spam = Regex::new(r"^[A-Z][a-z]+[A-Z][a-z]+\d{3,5}$").unwrap();
    if spam.is_match(n) {
        return true;
    }
    ["elevenlabs", "webshare.io", "github projects"].contains(&low.as_str())
}

fn is_valid_fb_profile_url(u: &str) -> bool {
    let t = u.trim();
    if t.is_empty() {
        return false;
    }
    let low = t.to_lowercase();
    if !low.contains("facebook.com/") {
        return false;
    }
    if low.contains("/groups/") && !low.contains("/user/") {
        return false;
    }
    true
}

/// Đánh giá 1 hồ sơ (thành viên hoặc tác giả bài). Trả None nếu bị loại/không đạt chuẩn.
pub fn evaluate(name: &str, username: &str, text: &str, profile_url: &str) -> Option<HbLead> {
    if is_trash(name) || !is_valid_fb_profile_url(profile_url) {
        return None;
    }
    let clean_text = sanitize_member_text(text);
    let combined_raw = [name, username, clean_text.as_str()]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" | ");
    let norm = strip_vn(&combined_raw);
    let id_norm = strip_vn(&format!("{name} {username}"));
    let has_service = has_any(&norm, SERVICE_INTENT);
    let is_flight_buyer = Regex::new(
        r"\b(?:can|muon|hoi|tim|xin)\s+(?:(?:mua|tim|dat|chuyen|tham khao|hoi|xin|bao)?\s*(?:gia\s+)?)(?:ve|chuyen)\s+(?:may\s+)?bay\b"
    ).unwrap().is_match(&norm);

    // 1. LOẠI CỨNG ở mọi ngữ cảnh (phòng vé đối thủ, gửi hàng/logistics, IT/web, ngoài ngành tuyệt đối)
    if has_any(&norm, HARD_REJECT) {
        return None;
    }
    // 1a. Đối thủ vé máy bay / hàng không theo danh tính hoặc rao bán vé (không giết tour quốc tế ghi tên hãng bay hay khách hỏi mua vé!)
    if has_any(&id_norm, IDENTITY_TICKET_REJECT) {
        return None;
    }
    if has_any(&norm, IDENTITY_TICKET_REJECT) && !has_service && !is_flight_buyer {
        return None;
    }
    // 1a2. Lưu trú / học sinh / luyện thi / nhà hàng / dịch thuật thuần:
    //      Loại thẳng nếu nằm ở tên Page (trừ khi tên mang chữ du học / visa / xklđ / ausbildung),
    //      hoặc trong bài viết không có tín hiệu dịch vụ B2B quốc tế (SERVICE_INTENT).
    let id_has_core_b2b = has_any(&id_norm, &["du hoc", "duhoc", "visa", "xkld", "xuat khau lao dong", "ausbildung", "dinh cu", "di tru", "lu hanh"]);
    if has_any(&id_norm, SOFT_OFF_SECTOR_REJECT) && !id_has_core_b2b {
        return None;
    }
    if has_any(&norm, SOFT_OFF_SECTOR_REJECT) && !has_service {
        return None;
    }
    // 1b. BĐS thuần (không kèm tín hiệu xuất cảnh)
    if has_any(&norm, &["bat dong san", "bds", "nha dat", "chung cu"])
        && !has_any(&norm, &["dinh cu", "di tru", "visa", "du hoc", "xkld", "xuat khau lao dong", "immigration"])
    {
        return None;
    }
    // 1c. Tour nội địa thuần
    if has_any(&norm, DOMESTIC_TOUR) && !has_any(&norm, SERVICE_INTENT) && europe_label(&norm).is_empty() {
        return None;
    }
    // 1d. Tuyển sinh nội địa thuần
    if has_any(&norm, &["tuyen sinh dhqg", "tuyen sinh dai hoc", "tuyen sinh thpt", "tuyen sinh lop"])
        && !has_any(&norm, &["du hoc", "xkld", "nuoc ngoai", "quoc te", "chau au"])
    {
        return None;
    }

    // 2. Tín hiệu GIỮ
    let mut signals: Vec<String> = Vec::new();
    for k in KEEP {
        let ks = strip_vn(k);
        let hit = if ks.chars().count() <= 4 {
            contains_word(&norm, &ks)
        } else {
            norm.contains(&ks)
        };
        if hit {
            signals.push(k.to_string());
        }
    }
    if signals.is_empty() {
        return None;
    }
    // 2b. ZERO-NOISE: chỉ có tín hiệu địa lý yếu → cần tín hiệu dịch vụ thật
    let sig_norm: Vec<String> = signals.iter().map(|s| strip_vn(s)).collect();
    if sig_norm.iter().all(|s| GEO_ONLY.contains(&s.as_str())) && !has_any(&norm, SERVICE_INTENT) {
        return None;
    }
    // 2c. Nick nước ngoài không liên quan VN
    let has_vn_marks = combined_raw
        .chars()
        .any(|c| ('\u{00c0}'..='\u{1ef9}').contains(&c) || c == 'đ' || c == 'Đ');
    if !has_vn_marks
        && !has_any(&norm, &["viet", "vn", "+84", "hanoi", "saigon", "hcm", "danang", "duhoc", "xkld"])
        && combined_raw.chars().count() > 35
    {
        return None;
    }

    // 3. Thị trường + ngành + loại hình + công ty + liên hệ
    let mut market = europe_label(&norm);
    let is_europe = !market.is_empty();
    if market.is_empty() {
        let mut others_m: Vec<String> = Vec::new();
        for (needle, label) in OTHER_MARKETS {
            if contains_word(&norm, needle) || norm.contains(needle) {
                others_m.push((*label).to_string());
            }
        }
        if contains_word(&norm, "uc") {
            others_m.push("Úc".to_string());
        }
        if contains_word(&norm, "my") {
            others_m.push("Mỹ".to_string());
        }
        others_m.dedup();
        market = if others_m.is_empty() {
            "Quốc tế".to_string()
        } else {
            others_m.join(" · ")
        };
    }
    let vertical = verticals(&norm);
    let company = is_company(name, username, &norm);
    let entity_type = if company {
        "Trang Page / Công ty"
    } else {
        "Facebook Cá nhân"
    }
    .to_string();
    let contacts = extract_contacts(&combined_raw);
    let company_name = extract_company(name, &clean_text, username, &contacts.emails);
    // Loại đối thủ phòng vé ẩn danh qua email kiểu pvngocmai68@gmail.com / phongve...
    let pv_email_re = Regex::new(r"(?i)^(?:pv[a-z]{3,}|phongve|dailyve|vemaybay|banve|sanve|bookve|ticketing|airticket)").unwrap();
    if contacts.emails.iter().any(|e| e.split('@').next().map(|l| pv_email_re.is_match(l)).unwrap_or(false)) {
        return None;
    }
    let has_mobile = !contacts.mobiles.is_empty();
    let has_direct = has_mobile || !contacts.emails.is_empty() || !contacts.websites.is_empty();
    let followers = {
        let fre = Regex::new(r"([\d.,]+)\s*(?:người theo dõi|followers)").unwrap();
        fre.captures(&combined_raw)
            .and_then(|c| c.get(1).map(|g| g.as_str().replace(['.', ','], "").parse::<u64>().unwrap_or(0)))
            .unwrap_or(0)
    };
    let rich = combined_raw.trim().chars().count() >= 35;

    // 4. Chấm hạng — rule HeyBay: chỉ DI ĐỘNG cá nhân mới tính "có SĐT gọi ngay"
    let (tier, tier_label) = if is_europe && has_mobile {
        ("A", "🔥 Hạng A (Châu Âu - Có SĐT gọi ngay)")
    } else if has_mobile {
        ("B", "⭐ Hạng B (Có SĐT di động gọi ngay)")
    } else if is_europe && (has_direct || (company && followers >= 100 && rich)) {
        ("B", "⭐ Hạng B (Châu Âu - Đủ thông tin / Uy tín)")
    } else {
        ("C", "⚪ Hạng C (Chưa có SĐT - Xác minh thêm)")
    };

    Some(HbLead {
        name: name.to_string(),
        profile_url: profile_url.to_string(),
        company_name,
        tier: tier.to_string(),
        tier_label: tier_label.to_string(),
        market,
        vertical,
        entity_type,
        phone_mobile: contacts.mobiles.join(" "),
        other_contacts: contacts.others.join(" "),
        email: contacts.emails.join(" "),
        websites: contacts.websites.join(" "),
        signals: signals.join(" · "),
        source_text: clean_text,
        source_post_url: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_a_europe_mobile() {
        let l = evaluate(
            "Du Học Đức Thanh Giang",
            "duhocducthanhgiang",
            "Công ty TNHH Thanh Giang chuyên du học nghề Đức, visa Đức, LH 0912345678",
            "https://www.facebook.com/duhocducthanhgiang",
        )
        .expect("phải đạt chuẩn");
        assert_eq!(l.tier, "A");
        assert!(l.market.contains("Đức"), "market: {}", l.market);
        assert_eq!(l.phone_mobile, "0912345678");
        assert!(l.company_name.contains("Thanh Giang"), "company: {}", l.company_name);
    }

    #[test]
    fn tier_b_korea_mobile_and_vn_market_label() {
        let l = evaluate(
            "Du học Hàn Quốc - Nhất Phong Education",
            "nhatphongedu",
            "Tư vấn viên giáo dục | Hotline 0987.654.321 | https://nhatphong.edu.vn",
            "https://www.facebook.com/nhatphongedu",
        )
        .expect("phải đạt chuẩn");
        assert_eq!(l.tier, "B");
        assert_eq!(l.market, "Hàn Quốc");
        assert_eq!(l.phone_mobile, "0987654321");
        assert!(l.websites.contains("nhatphong.edu.vn"));
    }

    #[test]
    fn reject_mutual_friend_xkld_leak() {
        // Minh Nhật & Tuyết Phạm từ đợt test live 3 nhóm — chỉ dính "1 bạn chung: Xklđ Long"
        assert!(evaluate(
            "Minh Nhật",
            "",
            "1 bạn chung: Xklđ Long · Thêm bạn bè",
            "https://www.facebook.com/profile.php?id=100055547596452",
        )
        .is_none());
        assert!(evaluate(
            "Tuyết Phạm",
            "",
            "1 bạn chung: Xklđ Long · Hà Nội · Thêm bạn bè",
            "https://www.facebook.com/profile.php?id=100072933746705",
        )
        .is_none());
    }

    #[test]
    fn reject_software_it_vendor() {
        assert!(evaluate(
            "Phần mềm Du học & XKLĐ",
            "",
            "Công ty công nghệ thông tin · 1 người theo dõi · Theo dõi",
            "https://www.facebook.com/profile.php?id=61593250298520",
        )
        .is_none());
    }

    #[test]
    fn clean_company_and_consultant_at() {
        let l1 = evaluate(
            "Hồng Phạm",
            "",
            "Tuyển sinh tại Du học Hàn cùng Vietlink · Thêm bạn bè",
            "https://www.facebook.com/profile.php?id=61591578375163",
        )
        .expect("phải đạt");
        assert_eq!(l1.company_name, "Du học Hàn cùng Vietlink");

        let l2 = evaluate(
            "Bùi Ngọc Vy",
            "",
            "tư vấn viên tại Du học Hàn Quốc Vilaco Group · Thêm bạn bè",
            "https://www.facebook.com/profile.php?id=100075094147520",
        )
        .expect("phải đạt");
        assert_eq!(l2.company_name, "Du học Hàn Quốc Vilaco Group");
    }

    #[test]
    fn extract_company_rejects_post_prose() {
        let headline = "NHÀ Ở ÚC SẼ ĐƯỢC TĂNG LƯƠNG TỐI THIỂU LÊN ĐẾN 15%";
        let text = format!(
            "{headline}. Vậy những ai đang làm việc tại Úc cần tư vấn định cư liên hệ 0898470290 cskh@edunetwork.com.au"
        );
        let emails = extract_contacts(&text).emails;
        assert_eq!(extract_company("Van Duong Tran", &text, "", &emails), "Van Duong Tran");
        assert_eq!(extract_company(headline, &text, "", &emails), "edunetwork");
        let personal = vec!["contact@gmail.com".to_string(), "contact@yahoo.co.uk".to_string()];
        assert_eq!(
            extract_company(headline, &text, "edunetwork.australia", &personal),
            "edunetwork australia"
        );
    }

    #[test]
    fn extract_company_preserves_valid_names() {
        assert_eq!(
            extract_company("Van Duong Tran", "Công ty TNHH Du Học Đức Thanh Giang | LH 0912345678", "", &[]),
            "Công ty TNHH Du Học Đức Thanh Giang"
        );
        assert_eq!(clean_company("ABC Co., Ltd. Vietnam", ""), "ABC Co., Ltd. Vietnam");
        assert_eq!(clean_company("Vietlink. Cần tìm người du học", "Fallback"), "Fallback");
        assert_eq!(
            extract_company(
                "Van Duong Tran",
                "Làm việc tại một tên quá dài chứa văn xuôi liên tục với nhiều từ trước khi kết thúc.",
                "",
                &[],
            ),
            "Van Duong Tran"
        );
    }

    #[test]
    fn extract_zalo_wa_tel_and_block_uid_mst_stk() {
        let c = extract_contacts(
            "https://www.facebook.com/profile.php?id=100095750702835 | MST: 0312345678 | VCB 0351000999888 | https://zalo.me/0912345678 | https://wa.me/84987654321 | tel:+84 909 111 222",
        );
        assert!(c.mobiles.contains(&"0912345678".to_string()));
        assert!(c.mobiles.contains(&"0987654321".to_string()));
        assert!(c.mobiles.contains(&"0909111222".to_string()));
        assert!(!c.mobiles.contains(&"0312345678".to_string()));
        assert!(!c.mobiles.contains(&"0351000999".to_string()));
        assert!(!c.mobiles.contains(&"0957507028".to_string()));
    }

    #[test]
    fn reject_ticket_seller() {
        assert!(evaluate(
            "Phòng Vé Máy Bay Giá Rẻ",
            "phongve",
            "Bán vé máy bay giá rẻ toàn quốc 0909123123",
            "https://www.facebook.com/phongve",
        )
        .is_none());
    }

    #[test]
    fn reject_domestic_tour() {
        assert!(evaluate(
            "Tour Quy Nhơn Travel",
            "tourquynhon",
            "Tour Quy Nhơn 3N2Đ giá tốt, đoàn khởi hành hàng tuần",
            "https://www.facebook.com/tourquynhon",
        )
        .is_none());
    }

    #[test]
    fn reject_real_estate() {
        assert!(evaluate(
            "BĐS Land",
            "bdsland",
            "Chung cư cao cấp trung tâm, sổ hồng lâu dài, giá tốt",
            "https://www.facebook.com/bdsland",
        )
        .is_none());
    }

    #[test]
    fn geo_only_not_qualified() {
        assert!(evaluate(
            "Nguyễn Văn A",
            "nguyenvana",
            "Châu Âu đẹp quá, ước được đi một lần",
            "https://www.facebook.com/nguyenvana",
        )
        .is_none());
    }

    #[test]
    fn landline_not_tier_a() {
        let l = evaluate(
            "Visa Âu Châu Center",
            "visauchau",
            "Dịch vụ visa Schengen, tư vấn định cư châu âu, hotline 1900 1234, máy bàn 028 3822 1234",
            "https://www.facebook.com/visauchau",
        )
        .expect("đạt chuẩn nhưng không phải A");
        assert_ne!(l.tier, "A");
        assert!(
            l.other_contacts.contains("19001234") || l.other_contacts.contains("02838221234"),
            "others: {}",
            l.other_contacts
        );
        assert!(l.phone_mobile.is_empty());
    }

    #[test]
    fn mst_not_a_phone() {
        let c = extract_contacts("Công ty TNHH ABC, MST: 0312345678, liên hệ 0987654321");
        assert!(c.mobiles.contains(&"0987654321".to_string()), "mobiles: {:?}", c.mobiles);
        assert!(!c.mobiles.contains(&"0312345678".to_string()));
    }

    #[test]
    fn germany_18b_and_multi_country_tier_a() {
        let l1 = evaluate(
            "Du học - XKLĐ 18B Đức cùng MD Việt Nam",
            "",
            "Tư vấn viên giáo dục | LH 0944346413",
            "https://www.facebook.com/profile.php?id=61593832529072",
        )
        .expect("phải đạt");
        assert_eq!(l1.tier, "A", "tier: {}, market: {}", l1.tier, l1.market);
        assert!(l1.market.contains("Đức"), "market: {}", l1.market);

        let l2 = evaluate(
            "Du Học - XKLĐ Hàn - Đức - Nhật - Đài Loan",
            "",
            "Làm việc tại Úc 🇸🇭 Hàn Quốc 🇰🇷 Đức 🇩🇪NB🇯🇵 🤙 | LH 0947112016",
            "https://www.facebook.com/profile.php?id=61558996373713",
        )
        .expect("phải đạt");
        assert_eq!(l2.tier, "A", "market: {}", l2.market);
        assert!(l2.market.contains("Đức"));
    }

    #[test]
    fn person_name_duc_not_false_germany() {
        let l = evaluate(
            "Du Học - Xuất Khẩu Lao Động",
            "",
            "Liên hệ 0949510705 | ledinhduc345@gmail.com | Anh Minh Đức tư vấn",
            "https://www.facebook.com/profile.php?id=100070090161048",
        )
        .expect("phải đạt");
        assert_eq!(l.tier, "B", "tên người Minh Đức không được chấm Châu Âu: {}", l.market);
    }

    #[test]
    fn reject_city_and_address_as_company_name() {
        let l1 = evaluate(
            "AKB Tuyển Sinh Du Học Hàn Quốc Tại Đà Nẵng",
            "",
            "Tuyển sinh tại Đà Nẵng | 0984095509",
            "https://www.facebook.com/profile.php?id=61591840917986",
        )
        .expect("phải đạt");
        assert_ne!(l1.company_name, "Đà Nẵng");
        assert!(l1.company_name.contains("AKB"));

        let l2 = evaluate(
            "Du học Hàn Quốc- Đài Loan cùng SUN",
            "",
            "Làm việc tại 111 đ.Thanh Bình, P.Lê Thanh Nghị | 0864204016",
            "https://www.facebook.com/profile.php?id=61590593395725",
        )
        .expect("phải đạt");
        assert!(!l2.company_name.starts_with("111"));
        assert!(l2.company_name.contains("SUN"));
    }

    #[test]
    fn reject_sales_feedback_issues_2026_12() {
        // 1. Hair salon / off-industry matching "education"
        assert!(evaluate(
            "Jimmy Hair Education",
            "jimmyhair",
            "Đào tạo làm tóc chuyên nghiệp tại Phần Lan · Châu Âu",
            "https://www.facebook.com/jimmyhair",
        ).is_none());
        // 2. Sim du lịch / HSA luyện thi / vệ sinh nhà cửa
        assert!(evaluate("Sim du lịch HTMS", "", "Bán sim quốc tế du lịch 0912345679", "https://www.facebook.com/htms").is_none());
        assert!(evaluate("Luyện thi Đánh giá năng lực - HSA Education", "", "Luyện thi đại học", "https://www.facebook.com/hsaedu").is_none());
        // 3. F1 ticket agency disguised by email pvngocmai68@gmail.com
        assert!(evaluate("Vitamin Go Travel", "", "Tour quốc tế · Email: pvngocmai68@gmail.com · 0932020226", "https://www.facebook.com/vitamingo").is_none());
        // 4. Missing profile URL (FB lead must have profile URL!)
        assert!(evaluate("Du Học Đức ABC", "", "Du học nghề Đức 0987654322", "").is_none());
        // 5. Non-existent 0910 phone prefix & clone Via hotmail stripped
        let l = evaluate(
            "Du Học Đức Test",
            "duhocductest",
            "Tư vấn du học Đức | SĐT ảo 0910523969 | SĐT thật 0987654322 | friedrichsenwiley3010@hotmail.com",
            "https://www.facebook.com/duhocductest",
        ).expect("phải đạt với SĐT thật");
        assert_eq!(l.phone_mobile, "0987654322");
        assert!(l.email.is_empty(), "email clone hotmail phải bị loại: {}", l.email);
    }

    #[test]
    fn two_tier_filter_zero_false_negatives_and_zero_false_positives() {
        // KHÔNG LỌC THIẾU: Tour quốc tế nhắc hãng bay, Du học nhắc học sinh/COE, Ausbildung nhà hàng, Visa có booking vé
        assert!(evaluate(
            "Phương Linh",
            "phuonglinhtour",
            "TOUR AI CẬP 10N9Đ TRỌN GÓI VISA BAY 5 SAO QATAR AIRWAYS LH 0912345678",
            "https://www.facebook.com/phuonglinhtour",
        ).is_some());
        assert!(evaluate(
            "Bích Ngọc",
            "futuresuccessau",
            "VISA 500 GRANTED! Thêm một COE về tay học sinh Future Success du học Úc LH 0988112233",
            "https://www.facebook.com/futuresuccessau",
        ).is_some());
        assert!(evaluate(
            "Hieu Doan",
            "hieudoande",
            "1 Slot Ausbildung als Koch nhà hàng Việt gần Düsseldorf du học nghề Đức 0988776655",
            "https://www.facebook.com/hieudoande",
        ).is_some());
        assert!(evaluate(
            "Du Học VITA VINA",
            "vitavinaedu",
            "TUYỂN GIÁO VIÊN TIẾNG ĐỨC - Luyện thi B1 du học nghề Đức 0983819777",
            "https://www.facebook.com/vitavinaedu",
        ).is_some());

        // KHÔNG LỌC DƯ THỪA: phòng vé, gửi hàng EU, thiết kế website, homestay nội địa, dịch thuật thuần
        assert!(evaluate(
            "Nhiên Việt Travel",
            "nhienviet",
            "VÉ MÁY BAY GIÁ ĐẶC THÙ – Tư vấn đặt vé quốc tế 0989787387",
            "https://www.facebook.com/nhienviet",
        ).is_none());
        assert!(evaluate(
            "Thuy Nga Bui Thi",
            "thuynga",
            "GỬI HÀNG ĐI EU PHẦN LAN bao thuế cước air 0912345679",
            "https://www.facebook.com/thuynga",
        ).is_none());
        assert!(evaluate(
            "Thiết kế website",
            "thietkeweb147",
            "THIẾT KẾ WEBSITE CHUẨN SEO cho công ty cung ứng nhân lực 0357998266",
            "https://www.facebook.com/thietkeweb147",
        ).is_none());
        assert!(evaluate(
            "Hằng Đặng Homestay",
            "hangdanghome",
            "Stu S2 Sapphire Hạ Long nghỉ dưỡng view biển 0988112233",
            "https://www.facebook.com/hangdanghome",
        ).is_none());
    }
}
