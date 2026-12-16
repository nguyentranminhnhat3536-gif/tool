// Trust Audit — port từ modules/trust_audit.py (SEO Command Center v4.5)
// Chấm điểm trust/E-E-A-T theo trọng số ở cấp trang + kiểm tra tín hiệu tổ chức ở cấp site.
// Cải tiến so với bản gốc: phân loại blog còn dựa vào Article schema (không chỉ /blog/ trong URL).
use regex::Regex;
use std::collections::{HashMap, HashSet};

pub struct PageTrust {
    pub url: String,
    pub page_type: String,
    pub status: u16,
    pub score: i32,
    pub issues: Vec<String>,
}

fn norm_url(u: &str) -> String {
    let mut s = u.trim().to_string();
    if let Some((scheme, rest)) = s.split_once("://") {
        let (host, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let host = host.to_lowercase().trim_start_matches("www.").to_string();
        let path = if path.len() > 1 { path.trim_end_matches('/') } else { path };
        s = format!("{}://{}{}", scheme.to_lowercase(), host, path);
        if let Some((base, _frag)) = s.split_once('#') { s = base.to_string(); }
    }
    s
}

fn extract_jsonld(html: &str) -> (Vec<serde_json::Value>, bool) {
    let re = Regex::new(r#"(?is)<script[^>]+type\s*=\s*"application/ld\+json"[^>]*>(.*?)</script>"#).unwrap();
    let mut nodes = Vec::new();
    let mut invalid = false;
    fn flatten(v: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
        match v {
            serde_json::Value::Object(m) => {
                if m.contains_key("@type") { out.push(v.clone()); }
                for val in m.values() { flatten(val, out); }
            }
            serde_json::Value::Array(a) => { for x in a { flatten(x, out); } }
            _ => {}
        }
    }
    for c in re.captures_iter(html) {
        let body = c.get(1).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
        match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(v) => flatten(&v, &mut nodes),
            Err(_) => invalid = true,
        }
    }
    (nodes, invalid)
}

fn node_types(nodes: &[serde_json::Value]) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    for n in nodes {
        match n.get("@type") {
            Some(serde_json::Value::String(s)) => out.push((s.clone(), n.clone())),
            Some(serde_json::Value::Array(a)) => {
                for t in a { if let Some(s) = t.as_str() { out.push((s.to_string(), n.clone())); } }
            }
            _ => {}
        }
    }
    out
}

fn visible_text(html: &str) -> String {
    let kill = Regex::new(r"(?is)<(script|style|noscript|nav|header|footer|svg)[^>]*>.*?</(script|style|noscript|nav|header|footer|svg)>").unwrap();
    let no_blocks = kill.replace_all(html, " ");
    let tag = Regex::new(r"(?is)<[^>]+>").unwrap();
    tag.replace_all(&no_blocks, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub const ISSUE_INFO: &[(&str, &str, &str, &str)] = &[
    ("http_error", "Trang không trả HTTP 200", "Kiểm tra server/URL", "Cao"),
    ("canonical_missing", "Thiếu canonical", "Thêm thẻ canonical tự trỏ đúng URL", "Cao"),
    ("canonical_mismatch", "Canonical trỏ sang trang khác", "Sửa canonical trỏ về chính trang", "Cao"),
    ("noindex", "Trang bị noindex", "Gỡ noindex nếu trang cần index", "Cao"),
    ("title_length", "Title ngoài khoảng 30–65 ký tự", "Viết lại title 30–65 ký tự", "TB"),
    ("description_length", "Meta description ngoài khoảng 70–160 ký tự", "Viết lại mô tả 70–160 ký tự", "TB"),
    ("h1_count", "Số thẻ H1 khác 1", "Để đúng một H1 mỗi trang", "TB"),
    ("thin_content", "Nội dung mỏng so với loại trang", "Bổ sung nội dung (blog ≥300 từ, trang/sản phẩm ≥120 từ)", "TB"),
    ("js_empty", "Trang gần như không có nội dung (<50 từ)", "Kiểm tra render JS/SSR", "Cao"),
    ("jsonld_invalid", "JSON-LD lỗi cú pháp", "Sửa JSON-LD cho hợp lệ", "TB"),
    ("img_alt_missing", "Ảnh thiếu alt", "Thêm alt mô tả cho mọi ảnh", "Thấp"),
    ("blog_no_author", "Bài viết thiếu author trong schema", "Thêm author vào Article schema", "TB"),
    ("blog_no_date_published", "Thiếu datePublished", "Thêm datePublished vào Article schema", "Thấp"),
    ("blog_no_date_modified", "Thiếu dateModified", "Thêm dateModified vào Article schema", "Thấp"),
    ("product_no_schema", "Trang sản phẩm thiếu Product schema", "Thêm Product schema", "TB"),
    ("product_no_brand", "Product schema thiếu brand", "Thêm brand vào Product schema", "Thấp"),
    ("product_no_offer", "Product schema thiếu offers", "Thêm offers (giá/tình trạng)", "TB"),
    ("product_no_image", "Product schema thiếu image", "Thêm image vào Product schema", "Thấp"),
    ("dup_title", "Trùng title với trang khác", "Viết title riêng cho từng trang", "TB"),
    ("dup_description", "Trùng meta description với trang khác", "Viết mô tả riêng cho từng trang", "TB"),
];

fn get1(html: &str, re: &Regex) -> String {
    re.captures(html).and_then(|c| c.get(1)).map(|m| m.as_str().trim().to_string()).unwrap_or_default()
}

async fn audit_page(cl: &reqwest::Client, url: &str) -> (PageTrust, String, String) {
    let (status, _final, html, _headers) = match cl.get(url).send().await {
        Ok(r) => {
            let s = r.status().as_u16();
            let f = r.url().to_string();
            let h = r.headers().clone();
            (s, f, r.text().await.unwrap_or_default(), h)
        }
        Err(_) => (0, url.to_string(), String::new(), reqwest::header::HeaderMap::new()),
    };
    let mut issues: Vec<String> = Vec::new();
    if status != 200 {
        return (PageTrust { url: url.into(), page_type: "page".into(), status, score: 0, issues: vec!["http_error".into()] }, String::new(), String::new());
    }
    let path = url.split("://").nth(1).unwrap_or("").splitn(2, '/').nth(1).unwrap_or("").to_lowercase();
    let (nodes, ld_invalid) = extract_jsonld(&html);
    let types = node_types(&nodes);
    let has_article = types.iter().any(|(t, _)| ["Article", "BlogPosting", "NewsArticle"].contains(&t.as_str()));
    let page_type = if path.contains("/blog/") || has_article { "blog" }
        else if path.contains("/product/") || path.contains("/products/") || path.contains("/san-pham/") { "product" }
        else { "page" }.to_string();

    let title = get1(&html, &Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap());
    let meta_desc = {
        let r1 = Regex::new(r#"(?is)<meta[^>]+name\s*=\s*"description"[^>]+content\s*=\s*"([^"]*)""#).unwrap();
        let r2 = Regex::new(r#"(?is)<meta[^>]+content\s*=\s*"([^"]*)"[^>]+name\s*=\s*"description""#).unwrap();
        let a = get1(&html, &r1);
        if a.is_empty() { get1(&html, &r2) } else { a }
    };
    let canonical = {
        let r1 = Regex::new(r#"(?is)<link[^>]+rel\s*=\s*"canonical"[^>]+href\s*=\s*"([^"]*)""#).unwrap();
        let r2 = Regex::new(r#"(?is)<link[^>]+href\s*=\s*"([^"]*)"[^>]+rel\s*=\s*"canonical""#).unwrap();
        let a = get1(&html, &r1);
        if a.is_empty() { get1(&html, &r2) } else { a }
    };
    let robots = get1(&html, &Regex::new(r#"(?is)<meta[^>]+name\s*=\s*"robots"[^>]+content\s*=\s*"([^"]*)""#).unwrap()).to_lowercase();
    let h1_count = Regex::new(r"(?is)<h1[\s>]").unwrap().find_iter(&html).count();
    let text = visible_text(&html);
    let words = text.split_whitespace().count();
    let img_re = Regex::new(r"(?is)<img[^>]*>").unwrap();
    let alt_re = Regex::new(r#"(?is)alt\s*=\s*"[^"]+""#).unwrap();
    let mut img_no_alt = 0usize;
    for m in img_re.find_iter(&html) { if !alt_re.is_match(m.as_str()) { img_no_alt += 1; } }

    let (mut earned, mut total) = (0i32, 0i32);
    let mut check = |cond: bool, w: i32, code: &str| {
        total += w;
        if cond { earned += w; } else { issues.push(code.to_string()); }
    };
    // resolve canonical tương đối
    let canon_abs = if canonical.starts_with('/') {
        let base = url.split('/').take(3).collect::<Vec<_>>().join("/");
        format!("{base}{canonical}")
    } else { canonical.clone() };
    check(!canonical.is_empty() && norm_url(&canon_abs) == norm_url(url), 10,
        if canonical.is_empty() { "canonical_missing" } else { "canonical_mismatch" });
    check(!robots.contains("noindex"), 10, "noindex");
    let tl = title.chars().count();
    check((30..=65).contains(&tl), 10, "title_length");
    let dl = meta_desc.chars().count();
    check((70..=160).contains(&dl), 10, "description_length");
    check(h1_count == 1, 10, "h1_count");
    let min_words = if page_type == "blog" { 300 } else { 120 };
    let js_empty = words < 50;
    check(words >= min_words, 15, "thin_content");
    check(!ld_invalid, 5, "jsonld_invalid");
    check(img_no_alt == 0, 5, "img_alt_missing");

    if page_type == "blog" {
        let art = types.iter().find(|(t, _)| ["Article", "BlogPosting", "NewsArticle"].contains(&t.as_str())).map(|(_, n)| n.clone());
        let has = |k: &str| art.as_ref().map(|n| n.get(k).is_some()).unwrap_or(false);
        check(has("author"), 10, "blog_no_author");
        check(has("datePublished"), 5, "blog_no_date_published");
        check(has("dateModified"), 5, "blog_no_date_modified");
    }
    if page_type == "product" {
        let prod = types.iter().find(|(t, _)| t == "Product").map(|(_, n)| n.clone());
        check(prod.is_some(), 10, "product_no_schema");
        let has = |k: &str| prod.as_ref().map(|n| n.get(k).is_some()).unwrap_or(false);
        check(has("brand"), 5, "product_no_brand");
        check(has("offers"), 5, "product_no_offer");
        check(has("image"), 5, "product_no_image");
    }
    if js_empty { issues.push("js_empty".into()); }
    let score = if total > 0 { (100.0 * earned as f64 / total as f64).round() as i32 } else { 0 };
    (PageTrust { url: url.into(), page_type, status, score: score as i32, issues }, title, meta_desc)
}

pub async fn run(args: &[String]) {
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let site = get("--site").expect("thiếu --site (ví dụ https://powertips.vn)");
    let max_pages: usize = get("--max-pages").and_then(|v| v.parse().ok()).unwrap_or(50);
    let out_dir = get("--out").unwrap_or_else(|| "seo-out".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let cl = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(20)).build().expect("client");
    let base = site.trim_end_matches('/').to_string();

    // Sitemap
    let loc_re = Regex::new(r"(?is)<loc>\s*([^<]+?)\s*</loc>").unwrap();
    let mut urls: Vec<String> = Vec::new();
    let mut stack = vec![format!("{base}/sitemap.xml")];
    while let Some(u) = stack.pop() {
        if urls.len() >= max_pages { break; }
        let body = match cl.get(&u).send().await { Ok(r) => r.text().await.unwrap_or_default(), Err(_) => continue };
        let is_index = body.contains("<sitemapindex");
        for c in loc_re.captures_iter(&body) {
            let loc = c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
            if is_index { stack.push(loc); } else { urls.push(loc); if urls.len() >= max_pages { break; } }
        }
    }
    println!("[trust] Sitemap cho {} URL · chấm tối đa {}", urls.len(), max_pages);

    let mut pages: Vec<PageTrust> = Vec::new();
    let mut titles: HashMap<String, Vec<String>> = HashMap::new();
    let mut descs: HashMap<String, Vec<String>> = HashMap::new();
    for u in &urls {
        let (mut p, title, desc) = audit_page(&cl, u).await;
        if !title.is_empty() { titles.entry(title).or_default().push(u.clone()); }
        if !desc.is_empty() { descs.entry(desc).or_default().push(u.clone()); }
        pages.push(p);
        let _ = &mut pages;
    }
    // duplicate (gắn issue sau khi chấm, như bản gốc)
    let dup_t: HashSet<String> = titles.values().filter(|v| v.len() >= 2).flatten().cloned().collect();
    let dup_d: HashSet<String> = descs.values().filter(|v| v.len() >= 2).flatten().cloned().collect();
    for p in pages.iter_mut() {
        if dup_t.contains(&p.url) { p.issues.push("dup_title".into()); }
        if dup_d.contains(&p.url) { p.issues.push("dup_description".into()); }
    }

    // ===== Site checks =====
    let home_html = cl.get(&base).send().await.ok();
    let (home_text_html, home_headers) = match home_html {
        Some(r) => { let h = r.headers().clone(); (r.text().await.unwrap_or_default(), h) }
        None => (String::new(), reqwest::header::HeaderMap::new()),
    };
    let all_urls_low: Vec<String> = urls.iter().map(|u| u.to_lowercase()).collect();
    let href_re = Regex::new(r#"(?i)href\s*=\s*"([^"]+)""#).unwrap();
    let mut haystack: Vec<String> = all_urls_low.clone();
    for c in href_re.captures_iter(&home_html_text(&home_text_html)) {
        haystack.push(c.get(1).map(|m| m.as_str().to_lowercase()).unwrap_or_default());
    }
    let policy: Vec<(&str, Regex)> = vec![
        ("Giới thiệu", Regex::new(r"/(about|gioi-thieu)").unwrap()),
        ("Liên hệ", Regex::new(r"/(contact|lien-he)").unwrap()),
        ("Chính sách bảo mật", Regex::new(r"(bao-mat|privacy)").unwrap()),
        ("Đổi trả/bảo hành", Regex::new(r"(doi-tra|return|bao-hanh|warranty)").unwrap()),
        ("Thanh toán", Regex::new(r"(thanh-toan|payment)").unwrap()),
        ("Giao hàng", Regex::new(r"(giao-hang|van-chuyen|shipping)").unwrap()),
    ];
    let mut site_checks: Vec<(String, bool, String)> = Vec::new();
    for (name, re) in &policy {
        let found = haystack.iter().any(|u| re.is_match(u));
        site_checks.push((format!("Trang {name}"), found, if found { "Có".into() } else { "Thiếu — cần tạo trang".into() }));
    }
    let (home_nodes, _) = extract_jsonld(&home_text_html);
    let home_types = node_types(&home_nodes);
    let org = home_types.iter().find(|(t, _)| t == "Organization" || t == "LocalBusiness").map(|(_, n)| n.clone());
    let org_has = |k: &str| org.as_ref().map(|n| n.get(k).is_some()).unwrap_or(false);
    site_checks.push(("Organization schema".into(), org.is_some(), if org.is_some() { "Có".into() } else { "Thiếu Organization/LocalBusiness".into() }));
    for (k, label) in [("logo", "logo"), ("address", "address"), ("contactPoint", "contactPoint"), ("sameAs", "sameAs")] {
        site_checks.push((format!("Organization có {label}"), org_has(k), if org_has(k) { "Có".into() } else { "Thiếu".into() }));
    }
    let home_visible = visible_text(&home_text_html);
    let mst_re = Regex::new(r"(?i)(mst|mã số thuế|ma so thue|mã số doanh nghiệp|đkkd|tax code)\D{0,20}(\d{10}(-\d{3})?)").unwrap();
    let has_mst = mst_re.is_match(&home_visible);
    site_checks.push(("Mã số thuế công khai".into(), has_mst, if has_mst { "Có".into() } else { "Không thấy trên trang chủ (bản gốc còn soi /about + /contact)".into() }));
    let email_re = Regex::new(r"(?i)[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}").unwrap();
    let emails: Vec<String> = email_re.find_iter(&home_visible).map(|m| m.as_str().to_lowercase()).collect();
    let free_domains = ["gmail.com", "yahoo.com", "hotmail.com", "outlook.com"];
    let corp_ok = !emails.is_empty() && emails.iter().all(|e| !free_domains.iter().any(|d| e.ends_with(d)));
    site_checks.push(("Email doanh nghiệp".into(), corp_ok,
        if emails.is_empty() { "Không thấy email trên trang chủ".into() }
        else if corp_ok { format!("Có: {}", emails[0]) }
        else { "Đang dùng email miễn phí".into() }));
    let hsts = home_headers.contains_key("strict-transport-security");
    site_checks.push(("Header HSTS".into(), hsts, if hsts { "Có".into() } else { "Thiếu".into() }));
    let xcto = home_headers.contains_key("x-content-type-options");
    site_checks.push(("Header X-Content-Type-Options".into(), xcto, if xcto { "Có".into() } else { "Thiếu".into() }));

    // ===== Fixes aggregation =====
    let mut fix_count: HashMap<String, (usize, String)> = HashMap::new();
    for p in &pages {
        for code in &p.issues {
            let e = fix_count.entry(code.clone()).or_insert((0, p.url.clone()));
            e.0 += 1;
        }
    }
    let info = |code: &str| ISSUE_INFO.iter().find(|(c, _, _, _)| *c == code);
    let pri_rank = |p: &str| match p { "Cao" => 0, "TB" => 1, _ => 2 };
    let mut fixes: Vec<(String, usize, String, String, String)> = fix_count.iter()
        .map(|(code, (n, ex))| {
            let (_, desc, fix, pri) = info(code).copied().unwrap_or(("", "—", "—", "TB"));
            (code.clone(), *n, ex.clone(), format!("{desc} → {fix}"), pri.to_string())
        }).collect();
    fixes.sort_by(|a, b| pri_rank(&a.4).cmp(&pri_rank(&b.4)).then(b.1.cmp(&a.1)));

    let avg = if pages.is_empty() { 0 } else { pages.iter().map(|p| p.score).sum::<i32>() / pages.len() as i32 };
    let report = serde_json::json!({
        "site": base, "pages_audited": pages.len(), "avg_trust_score": avg,
        "site_checks": site_checks.iter().map(|(n, ok, note)| serde_json::json!({"check": n, "pass": ok, "note": note})).collect::<Vec<_>>(),
        "pages": pages.iter().map(|p| serde_json::json!({"url": p.url, "type": p.page_type, "status": p.status, "score": p.score, "issues": p.issues})).collect::<Vec<_>>(),
        "fixes": fixes.iter().map(|(c, n, ex, d, pri)| serde_json::json!({"code": c, "pages_affected": n, "example": ex, "detail": d, "priority": pri})).collect::<Vec<_>>()
    });
    std::fs::write(format!("{out_dir}/trust.json"), serde_json::to_string_pretty(&report).unwrap()).unwrap();
    let mut csv = String::from("url,type,status,trust_score,issues\n");
    for p in &pages {
        csv.push_str(&format!("{},{},{},{},{}\n", crate::esc_pub(&p.url), p.page_type, p.status, p.score, crate::esc_pub(&p.issues.join(" "))));
    }
    std::fs::write(format!("{out_dir}/trust.csv"), csv).unwrap();

    println!("[trust] Điểm trust trung bình {avg}/100 · {} trang", pages.len());
    println!("Kiểm tra cấp site:");
    for (n, ok, note) in &site_checks {
        println!("  {} {} — {}", if *ok { "✓" } else { "✗" }, n, note);
    }
    println!("Việc cần sửa (ưu tiên cao trước):");
    for (code, n, _, detail, pri) in fixes.iter().take(12) {
        println!("  [{pri}] {code} · {n} trang · {detail}");
    }
    println!("[XONG] → {out_dir}/trust.json + trust.csv");
}

fn home_html_text(s: &str) -> String { s.to_string() }
