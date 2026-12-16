// Content Quality Auditor — port từ modules/content_quality_auditor.py (SEO Command Center v4.5)
// Đã sửa 3 điểm yếu của bản gốc: (1) direct-answer không còn chỉ dựa vào từ "là",
// (2) đơn vị kỹ thuật khớp theo ranh giới token, (3) citability hiển thị thang 100.
use regex::Regex;

pub const FILLER_VI: &[&str] = &[
    "trong thời đại công nghệ 4.0", "trong thời đại số", "trong kỷ nguyên số",
    "trong bối cảnh hiện nay", "trong cuộc sống hiện đại", "như chúng ta đã biết",
    "không cần phải nói", "không thể phủ nhận rằng", "bài viết này sẽ giúp bạn khám phá",
    "hãy cùng chúng tôi tìm hiểu", "hãy cùng chúng tôi khám phá", "đừng bỏ lỡ",
    "không còn nghi ngờ gì nữa", "ở thời điểm hiện tại", "trên thực tế", "rõ ràng là",
    "nói tóm lại", "sau tất cả", "nói một cách đơn giản", "điều quan trọng cần lưu ý là",
    "đóng vai trò vô cùng quan trọng", "đóng vai trò then chốt", "giải pháp hoàn hảo",
    "một giải pháp hoàn hảo", "lựa chọn số 1", "tốt nhất hiện nay", "hàng đầu việt nam",
];

pub const FILLER_EN: &[&str] = &[
    "in today's fast-paced world", "in today's digital age", "in today's competitive landscape",
    "in this article, we will explore", "in this article we'll explore", "it's important to note that",
    "needless to say", "at the end of the day", "when it comes to", "the bottom line is",
    "without further ado", "delve into", "delve deeper into", "ever-evolving landscape",
    "rich tapestry", "a testament to", "a cornerstone of", "let's dive in",
];

const UNITS: &[&str] = &[
    "kw", "kwp", "kwh", "hz", "tcvn", "iso", "iec", "vnd", "vnđ", "triệu", "tỷ", "%",
    "m2", "năm", "tháng", "bảo hành", "hiệu suất", "mm", "cm", "kg", "kv", "kva", "mw", "mwp",
];

const DEFINITION_PATTERNS: &[&str] = &[
    "được định nghĩa là", "được gọi là", "là quá trình", "là thiết bị", "là hiện tượng",
    "là phương pháp", "là kỹ thuật", "là hệ thống", "là loại", "là hình thức",
    "bao gồm các", "bao gồm những", "gồm các bước", "gồm những", "là gì?",
];

pub struct ContentAudit {
    pub overall_score: i32,
    pub grade: String,
    pub word_count: usize,
    pub information_density: f64,
    pub data_points: usize,
    pub filler_hits: Vec<(String, usize)>,
    pub citability_raw: i32,
    pub citability_100: i32,
    pub has_table: bool,
    pub has_list: bool,
    pub has_direct_answer: bool,
    pub has_question_h2: bool,
    pub long_paragraphs: usize,
    pub recommendations: Vec<String>,
}

pub fn strip_html(raw: &str) -> String {
    let re = Regex::new(r"(?is)<script[^>]*>.*?</script>|<style[^>]*>.*?</style>|<[^>]+>").unwrap();
    let t = re.replace_all(raw, " ");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn audit_content(raw: &str, _title: &str, _keyword: &str) -> ContentAudit {
    let text = strip_html(raw);
    let lower = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let word_count = words.len();
    if word_count == 0 {
        return ContentAudit {
            overall_score: 0, grade: "F".into(), word_count: 0, information_density: 0.0,
            data_points: 0, filler_hits: vec![], citability_raw: 0, citability_100: 0,
            has_table: false, has_list: false, has_direct_answer: false, has_question_h2: false,
            long_paragraphs: 0, recommendations: vec!["Nội dung trống".into()],
        };
    }

    // --- Filler ---
    let mut filler_hits: Vec<(String, usize)> = Vec::new();
    for f in FILLER_VI.iter().chain(FILLER_EN.iter()) {
        let n = lower.matches(f).count();
        if n > 0 {
            filler_hits.push((f.to_string(), n));
        }
    }
    let filler_penalty = ((filler_hits.len() as i32) * 8).min(35);

    // --- Information density ---
    let num_re = Regex::new(r"\b\d+(?:[\.,]\d+)?\b").unwrap();
    let mut data_points = num_re.find_iter(&text).count();
    let tokens: Vec<String> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '%' || c == 'đ'))
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    for t in &tokens {
        if UNITS.contains(&t.as_str()) {
            data_points += 1;
        }
    }
    let density = data_points as f64 / word_count as f64;
    let density_score = ((density / 0.05 * 25.0) as i32).min(25);

    // --- Citability ---
    let first150: String = words.iter().take(150).cloned().collect::<Vec<_>>().join(" ").to_lowercase();
    let has_direct_answer = DEFINITION_PATTERNS.iter().any(|p| first150.contains(p));
    let raw_lower = raw.to_lowercase();
    let has_table = raw_lower.contains("<table") || raw.contains("|---");
    let has_list = raw_lower.contains("<ul") || raw_lower.contains("<ol")
        || text.lines().any(|l| l.trim_start().starts_with("- ") || l.trim_start().starts_with("* "));
    let h2_re = Regex::new(r"(?is)<h2[^>]*>(.*?)</h2>").unwrap();
    let q_re = Regex::new(r"(?i)là gì|như thế nào|bao nhiêu|ở đâu|tại sao|có nên|\?").unwrap();
    let has_question_h2 = h2_re.captures_iter(raw).any(|c| q_re.is_match(c.get(1).map(|m| m.as_str()).unwrap_or("")));
    let mut citability = 0i32;
    if has_direct_answer { citability += 15; }
    if has_table { citability += 10; }
    if has_list { citability += 5; }
    if has_question_h2 { citability += 10; }
    let citability_100 = citability * 100 / 40;

    // --- Đoạn dài ---
    let plain_paras: Vec<&str> = raw.split("\n\n").collect();
    let mut long_paragraphs = 0usize;
    for p in plain_paras {
        let pt = strip_html(p);
        if pt.chars().count() > 20 && pt.split_whitespace().count() > 90 {
            long_paragraphs += 1;
        }
    }
    let structure_penalty = ((long_paragraphs as i32) * 5).min(15);

    // --- Tổng ---
    let base = if word_count < 100 { 50 } else if word_count < 300 { 60 } else { 70 };
    let overall = (base + density_score + citability - filler_penalty - structure_penalty).clamp(10, 100);
    let grade = if overall >= 85 { "A" } else if overall >= 70 { "B" } else if overall >= 55 { "C" } else { "D" }.to_string();

    let mut recs: Vec<String> = Vec::new();
    if !filler_hits.is_empty() {
        let top: Vec<String> = filler_hits.iter().take(3).map(|(f, _)| f.clone()).collect();
        recs.push(format!("Loại bỏ cụm sáo rỗng: {}", top.join("; ")));
    }
    if density < 0.03 {
        recs.push("Bổ sung thông số/giá/số liệu cụ thể (mật độ thông tin đang dưới 3%)".into());
    }
    if !has_table {
        recs.push("Thêm ít nhất một bảng so sánh/thông số".into());
    }
    if !has_question_h2 {
        recs.push("Đổi ít nhất một H2 thành dạng câu hỏi (là gì/bao nhiêu/có nên...)".into());
    }
    if long_paragraphs > 0 {
        recs.push(format!("Tách {} đoạn văn dài trên 90 từ", long_paragraphs));
    }
    if !has_direct_answer {
        recs.push("Thêm block trả lời trực tiếp 45–60 từ trong 150 từ đầu bài".into());
    }
    if recs.is_empty() {
        recs.push("Nội dung đạt chuẩn chất lượng".into());
    }

    ContentAudit {
        overall_score: overall,
        grade,
        word_count,
        information_density: (density * 1000.0).round() / 1000.0,
        data_points,
        filler_hits,
        citability_raw: citability,
        citability_100,
        has_table,
        has_list,
        has_direct_answer,
        has_question_h2,
        long_paragraphs,
        recommendations: recs,
    }
}

pub fn run(args: &[String]) {
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let raw = if let Some(f) = get("--file") {
        std::fs::read_to_string(&f).unwrap_or_else(|_| panic!("không đọc được file {f}"))
    } else if let Some(u) = get("--url") {
        // URL được xử lý ở main bằng client blocking đơn giản qua curl
        let out = std::process::Command::new("curl").args(["-sL", "--max-time", "25", "-A", "Mozilla/5.0", &u]).output().expect("curl");
        String::from_utf8_lossy(&out.stdout).to_string()
    } else {
        eprintln!("Dùng: seo-tool content-audit --file bai.html | --url https://... [--keyword \"tu khoa\"]");
        std::process::exit(2);
    };
    let title = get("--title").unwrap_or_default();
    let kw = get("--keyword").unwrap_or_default();
    let a = audit_content(&raw, &title, &kw);
    let out_dir = get("--out").unwrap_or_else(|| "seo-out".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let report = serde_json::json!({
        "overall_score": a.overall_score, "grade": a.grade, "word_count": a.word_count,
        "information_density": a.information_density, "data_points": a.data_points,
        "filler_hits": a.filler_hits.iter().map(|(f, n)| serde_json::json!({"phrase": f, "count": n})).collect::<Vec<_>>(),
        "citability_raw40": a.citability_raw, "citability_100": a.citability_100,
        "has_table": a.has_table, "has_list": a.has_list, "has_direct_answer": a.has_direct_answer,
        "has_question_h2": a.has_question_h2, "long_paragraphs": a.long_paragraphs,
        "recommendations": a.recommendations
    });
    std::fs::write(format!("{out_dir}/content-audit.json"), serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("[content-audit] Điểm {} (hạng {}) · {} từ · mật độ thông tin {} · citability {}/100", a.overall_score, a.grade, a.word_count, a.information_density, a.citability_100);
    for r in &a.recommendations {
        println!("  - {r}");
    }
    println!("[XONG] → {out_dir}/content-audit.json");
}
