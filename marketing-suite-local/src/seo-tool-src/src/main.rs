use regex::Regex;
use serde::Serialize;
use std::{collections::HashSet, io::Write, time::Instant};

mod content_audit;
mod indexnow;
mod interlink;
mod keyword_lab;
mod plugins;
mod schema_gen;
mod striking;
mod trust;

pub fn esc_pub(s: &str) -> String {
    esc(s)
}

pub(crate) fn intent_of_pub(s: &str) -> &'static str {
    intent_of(s)
}

fn arg_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}
fn esc(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
pub(crate) fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .expect("client")
}

// ================= SUGGEST =================
pub(crate) async fn suggest_one(cl: &reqwest::Client, q: &str) -> Vec<String> {
    let url = format!(
        "https://suggestqueries.google.com/complete/search?client=chrome&hl=vi&gl=vn&q={}",
        urlencoding(q)
    );
    match cl.get(&url).send().await {
        Ok(r) => match r.json::<serde_json::Value>().await {
            Ok(v) => v
                .get(1)
                .and_then(|a| a.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    }
}

pub(crate) fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn intent_of(kw: &str) -> &'static str {
    let l = kw.to_lowercase();
    if ["là gì", "tại sao", "cách", "khi nào", "có nên", "bao lâu", "như thế nào"].iter().any(|p| l.contains(p)) {
        "cau-hoi"
    } else if ["giá", "mua", "bán", "ở đâu", "gần đây", "uy tín", "tốt nhất", "dịch vụ", "thi công", "lắp đặt"].iter().any(|p| l.contains(p)) {
        "thuong-mai"
    } else {
        "thong-tin"
    }
}

async fn run_suggest(seed: &str, out_dir: &str, max_req: usize) {
    std::fs::create_dir_all(out_dir).unwrap();
    let cl = client();
    let mut queries: Vec<String> = vec![seed.to_string()];
    for c in 'a'..='z' {
        queries.push(format!("{seed} {c}"));
    }
    for c in '0'..='9' {
        queries.push(format!("{seed} {c}"));
    }
    for p in ["cách", "tại sao", "có nên", "giá", "là gì", "nên", "khi nào"] {
        queries.push(format!("{p} {seed}"));
    }
    for m in ["giá", "tốt nhất", "tại nhà", "cho người mới", "an toàn", "tiết kiệm điện", "bị lỗi", "không chạy", "cách sửa", "cách lắp"] {
        queries.push(format!("{seed} {m}"));
    }
    queries.truncate(max_req.max(10));
    println!("[seo] Mở rộng từ khóa '{seed}' với {} lượt gọi Suggest...", queries.len());
    let mut all: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (i, q) in queries.iter().enumerate() {
        let sugs = suggest_one(&cl, q).await;
        for s in sugs {
            let key = s.to_lowercase();
            if seen.insert(key) {
                all.push((s.clone(), intent_of(&s).to_string()));
            }
        }
        if (i + 1) % 10 == 0 {
            println!("[seo] {}/{} lượt gọi · {} từ khóa", i + 1, queries.len(), all.len());
        }
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
    }
    let mut csv = String::from("keyword,intent\n");
    let mut jl = String::new();
    for (kw, intent) in &all {
        csv.push_str(&format!("{},{}\n", esc(kw), intent));
        jl.push_str(&serde_json::to_string(&serde_json::json!({"keyword": kw, "intent": intent})).unwrap());
        jl.push('\n');
    }
    std::fs::write(format!("{out_dir}/keywords.csv"), csv).unwrap();
    std::fs::write(format!("{out_dir}/keywords.jsonl"), jl).unwrap();
    std::fs::write(
        format!("{out_dir}/summary.json"),
        serde_json::json!({"seed": seed, "keywords": all.len(), "queries": queries.len()}).to_string(),
    )
    .unwrap();
    println!("[XONG] {} từ khóa mở rộng từ '{seed}' → {out_dir}/keywords.csv", all.len());
}

// ================= AUDIT =================
#[derive(Serialize)]
struct Issue {
    severity: String,
    code: String,
    message: String,
}

#[derive(Serialize)]
struct AuditRec {
    url: String,
    final_url: String,
    status: u16,
    ms: u128,
    size_kb: usize,
    title: String,
    title_len: usize,
    meta_desc_len: usize,
    h1_count: usize,
    canonical: String,
    word_count: usize,
    images: usize,
    images_no_alt: usize,
    internal_links: usize,
    score: i32,
    issues: Vec<Issue>,
}

async fn audit_url(cl: &reqwest::Client, url: &str) -> AuditRec {
    let t0 = Instant::now();
    let (status, final_url, html) = match cl.get(url).send().await {
        Ok(r) => {
            let s = r.status().as_u16();
            let f = r.url().to_string();
            (s, f, r.text().await.unwrap_or_default())
        }
        Err(_) => (0, url.to_string(), String::new()),
    };
    let ms = t0.elapsed().as_millis();
    let size_kb = html.len() / 1024;
    let get1 = |re: &Regex| re.captures(&html).and_then(|c| c.get(1)).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
    let title = get1(&Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap());
    let meta_desc = {
        let re1 = Regex::new(r#"(?is)<meta[^>]+name\s*=\s*"description"[^>]+content\s*=\s*"([^"]*)""#).unwrap();
        let re2 = Regex::new(r#"(?is)<meta[^>]+content\s*=\s*"([^"]*)"[^>]+name\s*=\s*"description""#).unwrap();
        get1(&re1).if_empty_then(get1(&re2))
    };
    let h1_count = Regex::new(r"(?is)<h1[\s>]").unwrap().find_iter(&html).count();
    let canonical = {
        let re1 = Regex::new(r#"(?is)<link[^>]+rel\s*=\s*"canonical"[^>]+href\s*=\s*"([^"]*)""#).unwrap();
        let re2 = Regex::new(r#"(?is)<link[^>]+href\s*=\s*"([^"]*)"[^>]+rel\s*=\s*"canonical""#).unwrap();
        get1(&re1).if_empty_then(get1(&re2))
    };
    let robots = get1(&Regex::new(r#"(?is)<meta[^>]+name\s*=\s*"robots"[^>]+content\s*=\s*"([^"]*)""#).unwrap()).to_lowercase();
    let tag_re = Regex::new(r"(?is)<script[^>]*>.*?</script>|<style[^>]*>.*?</style>|<noscript[^>]*>.*?</noscript>|<[^>]+>").unwrap();
    let text = tag_re.replace_all(&html, " ");
    let word_count = text.split_whitespace().count();
    let img_re = Regex::new(r"(?is)<img[^>]*>").unwrap();
    let alt_re = Regex::new(r#"(?is)alt\s*=\s*"[^"]+""#).unwrap();
    let mut images = 0usize;
    let mut images_no_alt = 0usize;
    for m in img_re.find_iter(&html) {
        images += 1;
        if !alt_re.is_match(m.as_str()) {
            images_no_alt += 1;
        }
    }
    let host = url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_string();
    let href_re = Regex::new(r#"(?i)href\s*=\s*"([^"]+)""#).unwrap();
    let mut internal = HashSet::new();
    for c in href_re.captures_iter(&html) {
        let h = c.get(1).map(|m| m.as_str()).unwrap_or("");
        if h.contains(&host) || h.starts_with('/') {
            internal.insert(h.to_string());
        }
    }
    let has_og = html.to_lowercase().contains("og:title");
    let has_schema = html.contains("application/ld+json");

    let mut issues: Vec<Issue> = Vec::new();
    let mut score: i32 = 100;
    let mut add = |sev: &str, code: &str, msg: String, pen: i32| {
        issues.push(Issue { severity: sev.into(), code: code.into(), message: msg });
        score -= pen;
    };
    if status != 200 {
        add("critical", "HTTP_STATUS", format!("HTTP {status} (không phải 200)"), 40);
    }
    if final_url.trim_end_matches('/') != url.trim_end_matches('/') {
        add("high", "REDIRECT", format!("Bị chuyển hướng tới {final_url}"), 8);
    }
    if title.is_empty() {
        add("critical", "TITLE_MISSING", "Thiếu thẻ title".into(), 25);
    } else if title.len() < 30 || title.len() > 65 {
        add("medium", "TITLE_LENGTH", format!("Title dài {} ký tự (nên 30–65)", title.len()), 6);
    }
    if meta_desc.is_empty() {
        add("high", "META_DESC_MISSING", "Thiếu meta description".into(), 12);
    } else if meta_desc.len() < 110 || meta_desc.len() > 165 {
        add("low", "META_DESC_LENGTH", format!("Meta description dài {} ký tự (nên 110–165)", meta_desc.len()), 3);
    }
    if h1_count != 1 {
        add("high", "H1_COUNT", format!("Có {h1_count} thẻ H1 (chuẩn đúng 1)"), 10);
    }
    if canonical.is_empty() {
        add("high", "CANONICAL_MISSING", "Thiếu canonical".into(), 10);
    } else if canonical.trim_end_matches('/') != final_url.trim_end_matches('/') {
        add("critical", "CANONICAL_MISMATCH", format!("Canonical trỏ sang trang khác: {canonical}"), 25);
    }
    if robots.contains("noindex") {
        add("critical", "NOINDEX", "Trang bị noindex".into(), 30);
    }
    if word_count < 300 {
        add("medium", "THIN_CONTENT", format!("Nội dung mỏng: ~{word_count} từ"), 8);
    }
    if images_no_alt > 0 {
        add("medium", "IMG_ALT", format!("{images_no_alt}/{images} ảnh thiếu alt"), 5);
    }
    if !has_og {
        add("low", "OG_MISSING", "Thiếu Open Graph (og:title...)".into(), 3);
    }
    if !has_schema {
        add("low", "SCHEMA_MISSING", "Thiếu schema JSON-LD".into(), 3);
    }
    if ms > 4000 {
        add("medium", "SLOW", format!("Tải chậm: {ms}ms"), 6);
    }
    AuditRec {
        url: url.to_string(),
        final_url,
        status,
        ms,
        size_kb,
        title_len: title.chars().count(),
        title,
        meta_desc_len: meta_desc.chars().count(),
        h1_count,
        canonical,
        word_count,
        images,
        images_no_alt,
        internal_links: internal.len(),
        score: score.max(0),
        issues,
    }
}

trait IfEmpty { fn if_empty_then(self, v: String) -> String; }
impl IfEmpty for String {
    fn if_empty_then(self, v: String) -> String {
        if self.is_empty() { v } else { self }
    }
}

async fn run_audit(urls: Vec<String>, out_dir: &str) {
    std::fs::create_dir_all(out_dir).unwrap();
    let cl = client();
    let mut recs = Vec::new();
    let n = urls.len();
    for (i, u) in urls.iter().enumerate() {
        let rec = audit_url(&cl, u).await;
        println!("[audit] {}/{} {} · điểm {} · {} lỗi", i + 1, n, u, rec.score, rec.issues.len());
        recs.push(rec);
    }
    let mut jf = std::fs::File::create(format!("{out_dir}/audit.jsonl")).unwrap();
    let mut csv = String::from("url,status,score,issues,critical_codes\n");
    for r in &recs {
        writeln!(jf, "{}", serde_json::to_string(r).unwrap()).unwrap();
        let codes: Vec<String> = r.issues.iter().filter(|i| i.severity == "critical").map(|i| i.code.clone()).collect();
        csv.push_str(&format!("{},{},{},{},{}\n", esc(&r.url), r.status, r.score, r.issues.len(), esc(&codes.join(" "))));
    }
    std::fs::write(format!("{out_dir}/audit.csv"), csv).unwrap();
    let avg = if recs.is_empty() { 0 } else { recs.iter().map(|r| r.score).sum::<i32>() / recs.len() as i32 };
    let total_issues: usize = recs.iter().map(|r| r.issues.len()).sum();
    let critical: usize = recs.iter().flat_map(|r| r.issues.iter()).filter(|i| i.severity == "critical").count();
    std::fs::write(format!("{out_dir}/summary.json"), serde_json::json!({"urls": recs.len(), "avg_score": avg, "issues": total_issues, "critical": critical}).to_string()).unwrap();
    println!("[XONG] Audit {} URL · điểm trung bình {avg} → {out_dir}", recs.len());
}

async fn urls_from_sitemap(cl: &reqwest::Client, sm_url: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![sm_url.to_string()];
    let loc_re = Regex::new(r"(?is)<loc>\s*([^<]+?)\s*</loc>").unwrap();
    while let Some(u) = stack.pop() {
        if out.len() >= max {
            break;
        }
        let body = match cl.get(&u).send().await {
            Ok(r) => r.text().await.unwrap_or_default(),
            Err(_) => continue,
        };
        let is_index = body.contains("<sitemapindex");
        for c in loc_re.captures_iter(&body) {
            let loc = c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
            if is_index {
                stack.push(loc);
            } else {
                out.push(loc);
                if out.len() >= max {
                    break;
                }
            }
        }
    }
    out
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).cloned().unwrap_or_default();
    let out = arg_val(&args, "--out").unwrap_or_else(|| "seo-out".into());
    match mode.as_str() {
        "suggest" => {
            let seed = arg_val(&args, "--seed").expect("thiếu --seed");
            let max_req: usize = arg_val(&args, "--max-req").and_then(|v| v.parse().ok()).unwrap_or(55);
            run_suggest(&seed, &out, max_req).await;
        }
        "audit" => {
            let url = arg_val(&args, "--url").expect("thiếu --url");
            run_audit(vec![url], &out).await;
        }
        "audit-site" => {
            let sm = arg_val(&args, "--sitemap").expect("thiếu --sitemap");
            let max: usize = arg_val(&args, "--max-urls").and_then(|v| v.parse().ok()).unwrap_or(100);
            let cl = client();
            let urls = urls_from_sitemap(&cl, &sm, max).await;
            println!("[seo] Sitemap cho {} URL", urls.len());
            run_audit(urls, &out).await;
        }
        "vitals" => plugins::vitals(&args).await,
        "deep-audit" => plugins::deep_audit(&args).await,
        "linkcheck" => plugins::linkcheck(&args).await,
        "redirects" => plugins::redirects(&args).await,
        "cluster" => plugins::cluster(&args),
        "content-audit" => content_audit::run(&args),
        "schema" => schema_gen::run(&args).await,
        "striking" => striking::run(&args),
        "interlink" => interlink::run(&args),
        "indexnow" => indexnow::run(&args).await,
        "trust" => trust::run(&args).await,
        "questions" => keyword_lab::questions(&args).await,
        "trends" => keyword_lab::trends(&args).await,
        "suggest-multi" => keyword_lab::suggest_multi(&args).await,
        "kd" => keyword_lab::kd(&args).await,
        "rank" => keyword_lab::rank(&args).await,
        _ => {
            println!("Cách dùng:\n  seo-tool suggest --seed \"tu khoa\" [--max-req 55] [--out dir]\n  seo-tool audit --url https://... [--out dir]\n  seo-tool audit-site --sitemap https://.../sitemap.xml [--max-urls 100] [--out dir]\n  seo-tool content-audit --file bai.html | --url https://... [--keyword \"...\"] [--out dir]\n  seo-tool striking --csv gsc-export.csv [--out dir]\n  seo-tool interlink --csv articles.csv [--threshold 0.25] [--out dir]\n  seo-tool trust --site https://example.com [--max-pages 50] [--out dir]\n  seo-tool indexnow --host example.com --key KEY --urls \"u1,u2\" [--dry-run] [--out dir]\n  seo-tool schema article|direct-answer|robots|llms ...\n  seo-tool vitals --url https://... [--out dir]   (plugin: Google Lighthouse)\n  seo-tool deep-audit --url https://... [--out dir]   (plugin: SEOmator 398 luật)\n  seo-tool linkcheck --url https://... [--max-pages 30] [--out dir]\n  seo-tool redirects --url https://... [--out dir]\n  seo-tool cluster --csv keywords.csv [--out dir]\n  seo-tool questions --seed \"tu khoa\" [--out dir]   (câu hỏi kiểu AnswerThePublic)\n  seo-tool trends --seed \"kw1,kw2\" [--geo VN] [--proxy URL] [--out dir]   (Google Trends 12 tháng + truy vấn đang lên; IP datacenter hay bị 429, nên đi proxy residential)\n  seo-tool suggest-multi --seed \"tu khoa\" [--max-req 40] [--out dir]   (mở rộng từ khóa từ Google + YouTube + Bing)\n  seo-tool kd --keyword \"tu khoa\" [--engine google|bing] [--proxy URL] [--out dir]   (điểm độ khó 0-100 từ SERP thật)\n  seo-tool rank --domain example.vn --keywords \"kw1,kw2\" [--out dir]   (thứ hạng domain trong top 30 SERP Bing)");
        }
    }
}
