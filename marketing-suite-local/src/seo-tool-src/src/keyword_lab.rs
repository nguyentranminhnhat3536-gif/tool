// keyword_lab — 2 lệnh nghiên cứu từ khóa kiểu các công cụ trong bài SEONGON:
//   questions — gom câu hỏi người dùng thật sự gõ trên Google quanh 1 từ khóa
//               hạt nhân (phong cách AnswerThePublic), bằng Google Suggest với
//               hệ tiền tố/hậu tố câu hỏi tiếng Việt, phân nhóm sẵn làm dàn ý.
//   trends    — dữ liệu Google Trends qua API không chính thức: đường xu
//               hướng 12 tháng + truy vấn liên quan đang lên (rising), để
//               chấm mùa vụ/tiềm năng cho từ khóa trước khi đầu tư nội dung.
use std::collections::HashSet;

fn arg_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn out_dir(args: &[String]) -> String {
    arg_val(args, "--out").unwrap_or_else(|| "seo-out".into())
}

// ============================ QUESTIONS ============================

pub async fn questions(args: &[String]) {
    let seed = arg_val(args, "--seed").expect("thiếu --seed");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let cl = crate::client();

    // (tên nhóm, mẫu truy vấn) — {} thay bằng seed
    let patterns: Vec<(&str, String)> = [
        ("cau-hoi", "{} là gì"),
        ("cau-hoi", "{} như thế nào"),
        ("cau-hoi", "tại sao {}"),
        ("cau-hoi", "vì sao {}"),
        ("cau-hoi", "khi nào {}"),
        ("cau-hoi", "có nên {}"),
        ("cau-hoi", "{} có tốt không"),
        ("cau-hoi", "{} có an toàn không"),
        ("cau-hoi", "{} dùng để làm gì"),
        ("cau-hoi", "{} loại nào tốt"),
        ("huong-dan", "cách {}"),
        ("huong-dan", "hướng dẫn {}"),
        ("huong-dan", "kinh nghiệm {}"),
        ("huong-dan", "lưu ý khi {}"),
        ("huong-dan", "{} cho người mới"),
        ("gia-ca-mua", "giá {}"),
        ("gia-ca-mua", "{} giá bao nhiêu"),
        ("gia-ca-mua", "{} bao nhiêu tiền"),
        ("gia-ca-mua", "báo giá {}"),
        ("gia-ca-mua", "mua {} ở đâu"),
        ("gia-ca-mua", "{} ở đâu uy tín"),
        ("so-sanh", "{} vs"),
        ("so-sanh", "so sánh {}"),
        ("so-sanh", "{} hay {}"),
        ("so-sanh", "{} và"),
    ]
    .iter()
    .map(|(g, p)| (*g, p.replace("{}", &seed)))
    .collect();

    println!("[seo] Gom câu hỏi quanh '{seed}' với {} mẫu truy vấn Suggest...", patterns.len());
    let mut seen: HashSet<String> = HashSet::new();
    let mut rows: Vec<(String, String)> = Vec::new(); // (nhóm, câu hỏi)
    for (group, q) in &patterns {
        for s in crate::suggest_one(&cl, q).await {
            let key = s.to_lowercase();
            // chỉ giữ gợi ý thật sự chứa seed (tránh lạc đề) và chưa trùng
            if key.contains(&seed.to_lowercase()) && seen.insert(key) {
                rows.push((group.to_string(), s));
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    rows.sort();

    let mut csv = String::from("group,question\n");
    let mut md = format!("# Câu hỏi quanh từ khóa: {seed}\n");
    let mut cur = "";
    for (g, q) in &rows {
        csv.push_str(&format!("{},{}\n", g, crate::esc_pub(q)));
        if *g != cur {
            cur = g;
            md.push_str(&format!("\n## {g}\n"));
        }
        md.push_str(&format!("- {q}\n"));
    }
    std::fs::write(format!("{out}/questions.csv"), csv).unwrap();
    std::fs::write(format!("{out}/questions.md"), md).unwrap();
    std::fs::write(
        format!("{out}/summary.json"),
        serde_json::json!({"seed": seed, "questions": rows.len()}).to_string(),
    )
    .unwrap();
    println!("[XONG] {} câu hỏi quanh '{seed}' → {out}/questions.md (+ .csv)", rows.len());
}

// ============================ SUGGEST ĐA NGUỒN ============================

async fn suggest_src(cl: &reqwest::Client, q: &str, ds: Option<&str>) -> Vec<String> {
    let mut url = format!(
        "https://suggestqueries.google.com/complete/search?client=chrome&hl=vi&gl=vn&q={}",
        crate::urlencoding(q)
    );
    if let Some(d) = ds {
        url.push_str(&format!("&ds={d}"));
    }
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

async fn suggest_bing(cl: &reqwest::Client, q: &str) -> Vec<String> {
    let url = format!("https://api.bing.com/osjson.aspx?query={}", crate::urlencoding(q));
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

// Mở rộng từ khóa đồng thời từ Google + YouTube + Bing (kiểu Keywordtool.io /
// Keyword Tool Dominator): cùng một bộ truy vấn phái sinh cho cả 3 nguồn,
// mỗi từ khóa ghi rõ nguồn nào gợi ra nó.
pub async fn suggest_multi(args: &[String]) {
    let seed = arg_val(args, "--seed").expect("thiếu --seed");
    let max_req: usize = arg_val(args, "--max-req").and_then(|v| v.parse().ok()).unwrap_or(40);
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let cl = crate::client();

    let mut queries: Vec<String> = vec![seed.clone()];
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

    println!("[seo] Mở rộng đa nguồn '{seed}': {} truy vấn × 3 nguồn (Google/YouTube/Bing)...", queries.len());
    // key thường -> (từ khóa gốc, intent, tập nguồn)
    let mut map: std::collections::HashMap<String, (String, String, Vec<&'static str>)> = std::collections::HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for (i, q) in queries.iter().enumerate() {
        for (name, sugs) in [
            ("google", suggest_src(&cl, q, None).await),
            ("youtube", suggest_src(&cl, q, Some("yt")).await),
            ("bing", suggest_bing(&cl, q).await),
        ] {
            for s in sugs {
                let key = s.to_lowercase();
                match map.get_mut(&key) {
                    Some(e) => {
                        if !e.2.contains(&name) {
                            e.2.push(name);
                        }
                    }
                    None => {
                        map.insert(key.clone(), (s.clone(), crate::intent_of_pub(&s).to_string(), vec![name]));
                        order.push(key);
                    }
                }
            }
        }
        if (i + 1) % 10 == 0 {
            println!("[seo] {}/{} truy vấn · {} từ khóa", i + 1, queries.len(), map.len());
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    let mut per_src = std::collections::HashMap::new();
    let mut csv = String::from("keyword,intent,sources\n");
    let mut jl = String::new();
    for key in &order {
        let (kw, intent, srcs) = &map[key];
        for s in srcs {
            *per_src.entry(*s).or_insert(0usize) += 1;
        }
        let src_join = srcs.join("+");
        csv.push_str(&format!("{},{},{}\n", crate::esc_pub(kw), intent, src_join));
        jl.push_str(&serde_json::to_string(&serde_json::json!({"keyword": kw, "intent": intent, "sources": srcs})).unwrap());
        jl.push('\n');
    }
    std::fs::write(format!("{out}/keywords.csv"), csv).unwrap();
    std::fs::write(format!("{out}/keywords.jsonl"), jl).unwrap();
    std::fs::write(
        format!("{out}/summary.json"),
        serde_json::json!({"seed": seed, "keywords": map.len(), "queries": queries.len(), "per_source": per_src}).to_string(),
    )
    .unwrap();
    println!("[XONG] {} từ khóa đa nguồn từ '{seed}' → {out}/keywords.csv", map.len());
}

// ============================ ĐIỂM ĐỘ KHÓ (KD) ============================

const BIG_DOMAINS: &[&str] = &[
    "wikipedia.org", "youtube.com", "facebook.com", "shopee.vn", "shopee.com", "lazada.vn",
    "tiki.vn", "dienmayxanh.com", "thegioididong.com", "bachhoaxanh.com", "sendo.vn",
    "vatgia.com", "amazon.com", "tinhte.vn", "vnexpress.net", "dantri.com.vn", "tuoitre.vn",
];

struct SerpHit {
    url: String,
    title: String,
}

fn domain_of(url: &str) -> String {
    let s = url.split("://").nth(1).unwrap_or(url);
    s.split('/').next().unwrap_or("").trim_start_matches("www.").to_lowercase()
}

fn is_homepage(url: &str) -> bool {
    let s = url.split("://").nth(1).unwrap_or(url);
    match s.find('/') {
        None => true,
        Some(i) => s[i..].trim_matches('/').is_empty(),
    }
}

fn strip_tags(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let re = regex::Regex::new(r"<[^>]+>").unwrap();
    let t = re.replace_all(s, " ").to_string();
    // Giải mã entity số kiểu &#224; (Bing trả title dạng này) + entity tên cơ bản.
    let num_re = regex::Regex::new(r"&#(\d+);").unwrap();
    let t = num_re
        .replace_all(&t, |c: &regex::Captures| {
            c[1].parse::<u32>().ok().and_then(char::from_u32).map(|ch| ch.to_string()).unwrap_or_default()
        })
        .to_string();
    // Bing encode dấu tiếng Việt dạng tổ hợp (ê + ́) — chuẩn hoá NFC để so
    // khớp được với từ khóa dạng dựng sẵn.
    t.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").nfc().collect()
}

fn bing_unwrap(href: &str) -> String {
    use base64::Engine;
    let href = href.replace("&amp;", "&");
    if let Some(pos) = href.find("u=a1") {
        let rest = &href[pos + 4..];
        let b64: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        if let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(&b64) {
            if let Ok(u) = String::from_utf8(bytes) {
                if u.starts_with("http") {
                    return u;
                }
            }
        }
    }
    href
}

fn decode_entities(s: &str) -> String {
    let num_re = regex::Regex::new(r"&#(\d+);").unwrap();
    num_re
        .replace_all(s, |c: &regex::Captures| {
            c[1].parse::<u32>().ok().and_then(char::from_u32).map(|ch| ch.to_string()).unwrap_or_default()
        })
        .to_string()
}

fn parse_count(text: &str) -> Option<u64> {
    // Bing mã hoá "kết quả" thành entity số (k&#234;́t quả) — phải decode
    // trên chuỗi thô (không qua regex xoá tag, vì &#234; chứa ký tự ;)
    // trước khi tìm "số + kết quả/results".
    use unicode_normalization::UnicodeNormalization;
    let decoded: String = decode_entities(text).nfc().collect();
    let re = regex::Regex::new(r"([\d][\d.,\s]*)\s*(?:kết quả|results)").unwrap();
    let cap = re.captures(&decoded)?;
    let num: String = cap[1].chars().filter(|c| c.is_ascii_digit()).collect();
    num.parse().ok()
}

async fn serp_google(cl: &reqwest::Client, q: &str) -> Result<(Vec<SerpHit>, Option<u64>), String> {
    let url = format!("https://www.google.com/search?hl=vi&gl=vn&num=20&q={}", crate::urlencoding(q));
    let r = cl.get(&url).send().await.map_err(|e| e.to_string())?;
    let html = r.text().await.map_err(|e| e.to_string())?;
    if html.contains("recaptcha") || html.contains("unusual traffic") || html.contains("/sorry/") {
        return Err("Google chặn (captcha)".into());
    }
    let re = regex::Regex::new(r#"<a href="(https?://[^"]+)"[^>]*>\s*<h3[^>]*>(.*?)</h3>"#).unwrap();
    let mut hits = Vec::new();
    for c in re.captures_iter(&html) {
        let u = c[1].to_string();
        let d = domain_of(&u);
        if d.contains("google.") || d.is_empty() {
            continue;
        }
        hits.push(SerpHit { url: u, title: strip_tags(&c[2]).trim().to_string() });
        if hits.len() >= 10 {
            break;
        }
    }
    Ok((hits, parse_count(&html)))
}

async fn serp_bing(cl: &reqwest::Client, q: &str) -> Result<(Vec<SerpHit>, Option<u64>), String> {
    let url = format!("https://www.bing.com/search?q={}&setlang=vi&cc=vn", crate::urlencoding(q));
    let r = cl.get(&url).send().await.map_err(|e| e.to_string())?;
    let html = r.text().await.map_err(|e| e.to_string())?;
    let re = regex::Regex::new(r#"<h2[^>]*>\s*<a[^>]+href="([^"]+)"[^>]*>(.*?)</a>"#).unwrap();
    let mut hits = Vec::new();
    for c in re.captures_iter(&html) {
        let u = bing_unwrap(&c[1]);
        let d = domain_of(&u);
        if d.contains("bing.") || d.contains("microsoft.") || d.is_empty() {
            continue;
        }
        hits.push(SerpHit { url: u, title: strip_tags(&c[2]).trim().to_string() });
        if hits.len() >= 10 {
            break;
        }
    }
    Ok((hits, parse_count(&html)))
}

// Điểm độ khó 0–100 (heuristic minh bạch từ SERP thật — kiểu Moz/Ahrefs rút
// gọn): đếm trang cạnh tranh có từ khóa trong tiêu đề (allintitle), tỉ lệ
// top 10 tối ưu đúng từ khóa trong title, tỉ lệ trang chủ, số domain lớn.
pub async fn kd(args: &[String]) {
    let kw = arg_val(args, "--keyword").expect("thiếu --keyword");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let mut cb = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(30));
    if let Some(px) = arg_val(args, "--proxy") {
        if let Ok(p) = reqwest::Proxy::all(&px) {
            cb = cb.proxy(p);
        }
    }
    let cl = cb.build().expect("client");

    let engine_pref = arg_val(args, "--engine").unwrap_or_else(|| "google".into());
    let mut engine = engine_pref.clone();
    let (hits, total) = match serp_google(&cl, &kw).await {
        Ok((h, t)) if !h.is_empty() => (h, t),
        ge => {
            if engine_pref == "google" {
                println!("[kd] Google không lấy được SERP ({}) — chuyển Bing", ge.err().unwrap_or_default());
                engine = "bing".into();
            }
            match serp_bing(&cl, &kw).await {
                Ok((h, t)) if !h.is_empty() => (h, t),
                be => {
                    eprintln!("[kd] LỖI: không lấy được SERP từ cả 2 nguồn: {:?}", be.err());
                    std::fs::write(format!("{out}/summary.json"), serde_json::json!({"keyword": kw, "error": "serp_failed"}).to_string()).unwrap();
                    std::process::exit(1);
                }
            }
        }
    };
    let (_, intitle_total) = if engine == "google" {
        serp_google(&cl, &format!("allintitle:\"{kw}\"")).await.unwrap_or_default()
    } else {
        serp_bing(&cl, &format!("intitle:\"{kw}\"")).await.unwrap_or_default()
    };

    use unicode_normalization::UnicodeNormalization;
    let kwl: String = kw.to_lowercase().nfc().collect();
    let n = hits.len() as f64;
    let title_exact = hits.iter().filter(|h| h.title.to_lowercase().contains(&kwl)).count() as f64;
    let homepages = hits.iter().filter(|h| is_homepage(&h.url)).count() as f64;
    let big = hits.iter().filter(|h| BIG_DOMAINS.iter().any(|d| domain_of(&h.url).ends_with(d))).count() as f64;

    let intitle_n = intitle_total.unwrap_or(0) as f64;
    let intitle_score = if intitle_n <= 0.0 { 10.0 } else { (intitle_n.log10() - 1.0).clamp(0.0, 5.0) / 5.0 * 35.0 };
    let score = (intitle_score
        + (title_exact / n) * 25.0
        + (homepages / n) * 20.0
        + big.min(5.0) * 3.0
        + 5.0)
        .clamp(0.0, 100.0)
        .round();
    let level = if score < 30.0 { "dễ" } else if score < 55.0 { "trung bình" } else if score < 75.0 { "khó" } else { "rất khó" };

    let mut csv = String::from("keyword,engine,score,level,allintitle,total_results,title_exact_top10,homepages_top10,big_domains_top10\n");
    csv.push_str(&format!(
        "{},{},{},{},{},{},{},{},{}\n",
        crate::esc_pub(&kw), engine, score as i64, level,
        intitle_total.map(|v| v.to_string()).unwrap_or_default(),
        total.map(|v| v.to_string()).unwrap_or_default(),
        title_exact as i64, homepages as i64, big as i64
    ));
    std::fs::write(format!("{out}/kd.csv"), csv).unwrap();
    std::fs::write(
        format!("{out}/summary.json"),
        serde_json::json!({
            "keyword": kw, "engine": engine, "score": score, "level": level,
            "allintitle": intitle_total, "total_results": total,
            "title_exact_top10": title_exact, "homepages_top10": homepages, "big_domains_top10": big,
            "top10": hits.iter().map(|h| serde_json::json!({"domain": domain_of(&h.url), "title": h.title})).collect::<Vec<_>>()
        })
        .to_string(),
    )
    .unwrap();
    println!("[kd] '{kw}' — điểm độ khó {score}/100 ({level}) · nguồn {engine} · allintitle {} · top10: {} title chứa từ khóa, {} trang chủ, {} domain lớn",
        intitle_total.map(|v| v.to_string()).unwrap_or_else(|| "?".into()), title_exact as i64, homepages as i64, big as i64);
    println!("[XONG] → {out}/kd.csv + summary.json");
}

// ============================ THEO DÕI THỨ HẠNG (RANK) ============================

async fn serp_bing_pages(cl: &reqwest::Client, q: &str, pages: usize) -> Vec<SerpHit> {
    let mut all = Vec::new();
    for p in 0..pages {
        let first = p * 10 + 1;
        let url = format!(
            "https://www.bing.com/search?q={}&setlang=vi&cc=vn&first={first}",
            crate::urlencoding(q)
        );
        let html = match cl.get(&url).send().await {
            Ok(r) => r.text().await.unwrap_or_default(),
            Err(_) => break,
        };
        let re = regex::Regex::new(r#"<h2[^>]*>\s*<a[^>]+href="([^"]+)"[^>]*>(.*?)</a>"#).unwrap();
        let mut page_hits = 0;
        for c in re.captures_iter(&html) {
            let u = bing_unwrap(&c[1]);
            let d = domain_of(&u);
            if d.contains("bing.") || d.contains("microsoft.") || d.is_empty() {
                continue;
            }
            all.push(SerpHit { url: u, title: strip_tags(&c[2]).trim().to_string() });
            page_hits += 1;
        }
        if page_hits == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    }
    all
}

// Kiểm tra vị trí của 1 domain trên SERP cho danh sách từ khóa (tối đa 30 kết
// quả đầu, qua Bing — Google chặn IP datacenter). Chạy tay hoặc theo lịch
// trong Suite; mỗi lượt ra 1 rank.csv để đối chiếu biến động giữa các ngày.
pub async fn rank(args: &[String]) {
    let domain_raw = arg_val(args, "--domain").expect("thiếu --domain");
    let domain = domain_raw.trim().trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or("").trim_start_matches("www.").to_lowercase();
    let kws_raw = match arg_val(args, "--keywords") {
        Some(k) => k,
        None => {
            let f = arg_val(args, "--keywords-file").expect("thiếu --keywords hoặc --keywords-file");
            std::fs::read_to_string(&f).unwrap_or_default()
        }
    };
    let keywords: Vec<String> = kws_raw
        .split(|c| c == ',' || c == '\n' || c == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if keywords.is_empty() {
        eprintln!("[rank] Danh sách từ khóa rỗng");
        std::process::exit(2);
    }
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let cl = crate::client();
    let now = std::process::Command::new("date")
        .arg("+%Y-%m-%d %H:%M")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    println!("[rank] Kiểm tra {} từ khóa cho domain {domain} (top 30, Bing)...", keywords.len());
    let mut csv = String::from("keyword,position,url_found,checked_at\n");
    let mut rows = Vec::new();
    let mut found_n = 0;
    for kw in &keywords {
        let hits = serp_bing_pages(&cl, kw, 3).await;
        let pos = hits.iter().position(|h| domain_of(&h.url) == domain || domain_of(&h.url).ends_with(&format!(".{domain}")));
        let (pos_s, url_s) = match pos {
            Some(i) => {
                found_n += 1;
                ((i + 1).to_string(), hits[i].url.clone())
            }
            None => ("".to_string(), "".to_string()),
        };
        println!("[rank] '{kw}' → {}", if pos_s.is_empty() { "ngoài top 30".to_string() } else { format!("#{pos_s}") });
        csv.push_str(&format!("{},{},{},{}\n", crate::esc_pub(kw), pos_s, crate::esc_pub(&url_s), now));
        rows.push(serde_json::json!({"keyword": kw, "position": pos.map(|i| i + 1), "url": url_s}));
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    std::fs::write(format!("{out}/rank.csv"), csv).unwrap();
    std::fs::write(
        format!("{out}/summary.json"),
        serde_json::json!({"domain": domain, "engine": "bing", "depth": 30, "checked_at": now, "keywords": keywords.len(), "found_in_top30": found_n, "results": rows}).to_string(),
    )
    .unwrap();
    println!("[XONG] {found_n}/{} từ khóa của {domain} nằm trong top 30 → {out}/rank.csv", keywords.len());
}

// ============================ TRENDS ============================

fn strip_prefix(s: &str) -> &str {
    // API Trends trả tiền tố chống JSON-hijack: )]}'
    let t = s.trim_start();
    t.strip_prefix(")]}'").map(|x| x.trim_start_matches(['\n', '\r'])).unwrap_or(t)
}

async fn trends_get(cl: &reqwest::Client, url: &str) -> Result<serde_json::Value, String> {
    let r = cl.get(url).send().await.map_err(|e| format!("lỗi mạng: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("Google Trends trả HTTP {}", r.status()));
    }
    let text = r.text().await.map_err(|e| format!("lỗi đọc: {e}"))?;
    serde_json::from_str(strip_prefix(&text)).map_err(|e| format!("lỗi parse JSON: {e}"))
}

pub async fn trends(args: &[String]) {
    let seed_arg = arg_val(args, "--seed").expect("thiếu --seed (nhiều từ khóa cách nhau bằng dấu phẩy)");
    let geo = arg_val(args, "--geo").unwrap_or_else(|| "VN".into());
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let keywords: Vec<String> = seed_arg.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if keywords.is_empty() || keywords.len() > 5 {
        eprintln!("[trends] Cần 1–5 từ khóa (API Trends giới hạn so sánh 5)");
        std::process::exit(2);
    }
    // IP datacenter thường bị Trends chặn 429 ngay — hỗ trợ --proxy (URL
    // http://user:pass@host:port) để đi qua proxy residential khi cần.
    let mut cb = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(30))
        .cookie_store(true);
    if let Some(px) = arg_val(args, "--proxy") {
        match reqwest::Proxy::all(&px) {
            Ok(p) => cb = cb.proxy(p),
            Err(e) => {
                eprintln!("[trends] Proxy không hợp lệ: {e}");
                std::process::exit(2);
            }
        }
    }
    let cl = cb.build().expect("client");

    let items: Vec<serde_json::Value> = keywords
        .iter()
        .map(|k| serde_json::json!({"keyword": k, "geo": geo, "time": "today 12-m"}))
        .collect();
    let explore_req = serde_json::json!({"comparisonItem": items, "category": 0, "property": ""});
    let explore_url = format!(
        "https://trends.google.com/trends/api/explore?hl=vi&tz=-420&req={}",
        crate::urlencoding(&explore_req.to_string())
    );
    println!("[seo] Lấy xu hướng 12 tháng cho {:?} (geo {geo})...", keywords);
    let explore = match trends_get(&cl, &explore_url).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[trends] LỖI explore: {e} — Google có thể đang chặn tạm thời, thử lại sau");
            std::fs::write(
                format!("{out}/summary.json"),
                serde_json::json!({"error": e, "keywords": keywords}).to_string(),
            )
            .unwrap();
            std::process::exit(1);
        }
    };
    let widgets = explore["default"]["widgets"].as_array().cloned().unwrap_or_default();
    let timeline_w = widgets.iter().find(|w| w["id"].as_str() == Some("TIMESERIES"));
    let related_ws: Vec<&serde_json::Value> = widgets.iter().filter(|w| w["id"].as_str() == Some("RELATED_QUERIES")).collect();

    // --- đường xu hướng ---
    let mut dates: Vec<String> = Vec::new();
    let mut series: Vec<Vec<f64>> = vec![Vec::new(); keywords.len()];
    if let Some(w) = timeline_w {
        let url = format!(
            "https://trends.google.com/trends/api/widgetdata/multiline?hl=vi&tz=-420&req={}&token={}",
            crate::urlencoding(&w["request"].to_string()),
            w["token"].as_str().unwrap_or("")
        );
        if let Ok(v) = trends_get(&cl, &url).await {
            if let Some(td) = v["default"]["timelineData"].as_array() {
                for p in td {
                    dates.push(p["formattedTime"].as_str().unwrap_or("").to_string());
                    if let Some(vals) = p["value"].as_array() {
                        for (i, val) in vals.iter().enumerate() {
                            if i < series.len() {
                                series[i].push(val.as_f64().unwrap_or(0.0));
                            }
                        }
                    }
                }
            }
        }
    }

    // --- truy vấn liên quan (top + đang lên) ---
    let mut related_rows: Vec<(String, String, String, String)> = Vec::new(); // (từ khóa, loại, truy vấn, giá trị)
    for (i, w) in related_ws.iter().enumerate() {
        let kw = keywords.get(i).cloned().unwrap_or_default();
        let url = format!(
            "https://trends.google.com/trends/api/widgetdata/relatedsearches?hl=vi&tz=-420&req={}&token={}",
            crate::urlencoding(&w["request"].to_string()),
            w["token"].as_str().unwrap_or("")
        );
        if let Ok(v) = trends_get(&cl, &url).await {
            if let Some(lists) = v["default"]["rankedList"].as_array() {
                for (li, list) in lists.iter().enumerate() {
                    let kind = if li == 0 { "top" } else { "rising" };
                    if let Some(kws) = list["rankedKeyword"].as_array() {
                        for rk in kws {
                            related_rows.push((
                                kw.clone(),
                                kind.into(),
                                rk["query"].as_str().unwrap_or("").to_string(),
                                rk["formattedValue"].as_str().unwrap_or("").to_string(),
                            ));
                        }
                    }
                }
            }
        }
    }

    // --- ghi file + tóm tắt ---
    let mut csv = String::from("date");
    for k in &keywords {
        csv.push_str(&format!(",{}", crate::esc_pub(k)));
    }
    csv.push('\n');
    for (di, d) in dates.iter().enumerate() {
        csv.push_str(d);
        for s in &series {
            csv.push_str(&format!(",{}", s.get(di).map(|v| *v as i64).unwrap_or(0)));
        }
        csv.push('\n');
    }
    std::fs::write(format!("{out}/trends.csv"), csv).unwrap();

    let mut rcsv = String::from("keyword,type,query,value\n");
    for (k, t, q, v) in &related_rows {
        rcsv.push_str(&format!("{},{},{},{}\n", crate::esc_pub(k), t, crate::esc_pub(q), crate::esc_pub(v)));
    }
    std::fs::write(format!("{out}/related.csv"), rcsv).unwrap();

    let mut summary = Vec::new();
    for (i, k) in keywords.iter().enumerate() {
        let s = &series[i];
        if s.is_empty() {
            summary.push(serde_json::json!({"keyword": k, "points": 0}));
            continue;
        }
        let avg = s.iter().sum::<f64>() / s.len() as f64;
        let n3 = 13.min(s.len()); // ~3 tháng nếu dữ liệu theo tuần
        let head: f64 = s[..n3].iter().sum::<f64>() / n3 as f64;
        let tail: f64 = s[s.len() - n3..].iter().sum::<f64>() / n3 as f64;
        let change = if head > 0.0 { (tail - head) / head * 100.0 } else { 0.0 };
        let (peak_i, _) = s.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap();
        summary.push(serde_json::json!({
            "keyword": k, "points": s.len(), "avg_interest": (avg * 10.0).round() / 10.0,
            "trend_change_pct": (change * 10.0).round() / 10.0,
            "peak_date": dates.get(peak_i).cloned().unwrap_or_default()
        }));
        println!("[seo] {k}: điểm TB {avg:.0}/100 · 3 tháng gần vs 3 tháng đầu {change:+.0}% · đỉnh {}", dates.get(peak_i).cloned().unwrap_or_default());
    }
    std::fs::write(
        format!("{out}/summary.json"),
        serde_json::json!({"keywords": keywords, "geo": geo, "summary": summary, "related_rows": related_rows.len()}).to_string(),
    )
    .unwrap();
    println!("[XONG] Trends → {out}/trends.csv + related.csv ({} truy vấn liên quan)", related_rows.len());
}
