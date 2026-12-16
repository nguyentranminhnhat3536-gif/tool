//! Các lệnh "plugin" của seo-tool:
//! - `vitals`     — bọc Google Lighthouse (cài riêng: npm i -g lighthouse) → điểm hiệu năng/SEO + chỉ số tải trang thật.
//! - `deep-audit` — bọc SEOmator seo-audit (cài riêng: npm i -g @seomator/seo-audit, MIT, 398 luật/20 nhóm) → audit sâu.
//! - `linkcheck`  — tự viết: cào site, kiểm tra MỌI link (nội bộ + ra ngoài) còn sống hay đã gãy.
//! - `redirects`  — tự viết: dò chuỗi chuyển hướng của 1 URL (số hop, vòng lặp, hạ cấp https→http).
//! - `cluster`    — tự viết: gom cụm từ khóa từ file keywords.csv của lệnh suggest theo độ giống token.
//!
//! Hai lệnh bọc plugin ngoài: nếu chưa cài binary, lệnh báo rõ cách cài vào summary.json + thoát 1.

use regex::Regex;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::Instant,
};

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

fn out_dir(args: &[String]) -> String {
    arg_val(args, "--out").unwrap_or_else(|| "seo-out".into())
}

/// Tìm binary theo PATH + các vị trí cài npm global thường gặp.
fn find_bin(name: &str) -> Option<String> {
    let mut dirs: Vec<String> = std::env::var("PATH").unwrap_or_default().split(':').map(|s| s.to_string()).collect();
    dirs.push("/usr/local/bin".into());
    dirs.push("/usr/bin".into());
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(format!("{home}/.npm-global/bin"));
    }
    for d in dirs {
        let p = format!("{d}/{name}");
        if std::path::Path::new(&p).exists() {
            return Some(p);
        }
    }
    None
}

fn write_summary(out: &str, v: serde_json::Value) {
    let _ = std::fs::write(format!("{out}/summary.json"), v.to_string());
}

// ================= VITALS — Google Lighthouse =================
pub async fn vitals(args: &[String]) {
    let url = arg_val(args, "--url").expect("thiếu --url");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let Some(bin) = find_bin("lighthouse") else {
        let msg = "Chưa cài Lighthouse. Cài bằng: sudo npm i -g lighthouse (miễn phí, của Google, Apache-2.0)";
        println!("[vitals] {msg}");
        write_summary(&out, serde_json::json!({"error": msg}));
        std::process::exit(1);
    };
    let json_path = format!("{out}/lighthouse.json");
    let mut cmd = tokio::process::Command::new(&bin);
    cmd.arg(&url)
        .arg("--output=json")
        .arg(format!("--output-path={json_path}"))
        .arg("--only-categories=performance,seo,accessibility,best-practices")
        .arg("--quiet");
    let mut flags = "--headless=new --no-sandbox --disable-gpu".to_string();
    if let Some(chrome) = find_bin("chromium").or_else(|| find_bin("chromium-browser")).or_else(|| find_bin("google-chrome")) {
        cmd.arg(format!("--chrome-path={chrome}"));
    }
    if std::env::var("CHROME_FLAGS").is_ok() {
        flags = std::env::var("CHROME_FLAGS").unwrap();
    }
    cmd.arg(format!("--chrome-flags={flags}"));
    cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    println!("[vitals] Đang chạy Lighthouse cho {url} (30–90 giây)…");
    let run = tokio::time::timeout(std::time::Duration::from_secs(280), cmd.status()).await;
    match run {
        Ok(Ok(st)) if st.success() || std::path::Path::new(&json_path).exists() => {}
        _ => {
            let msg = "Lighthouse chạy không xong (timeout 280s hoặc lỗi) — xem lại URL/mạng";
            println!("[vitals] {msg}");
            write_summary(&out, serde_json::json!({"error": msg}));
            std::process::exit(1);
        }
    }
    let raw = std::fs::read_to_string(&json_path).unwrap_or_default();
    let d: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
    let score = |k: &str| -> i64 {
        (d["categories"][k]["score"].as_f64().unwrap_or(0.0) * 100.0).round() as i64
    };
    let (perf, seo, acc, bp) = (score("performance"), score("seo"), score("accessibility"), score("best-practices"));
    let metric = |k: &str| -> (f64, String) {
        let a = &d["audits"][k];
        (a["numericValue"].as_f64().unwrap_or(0.0), a["displayValue"].as_str().unwrap_or("").to_string())
    };
    let (lcp, lcp_d) = metric("largest-contentful-paint");
    let (cls, cls_d) = metric("cumulative-layout-shift");
    let (tbt, tbt_d) = metric("total-blocking-time");
    let (si, si_d) = metric("speed-index");
    let (tti, tti_d) = metric("interactive");
    let mut csv = String::from("metric,value,display\n");
    for (n, v, disp) in [
        ("performance_score", perf as f64, format!("{perf}/100")),
        ("seo_score", seo as f64, format!("{seo}/100")),
        ("accessibility_score", acc as f64, format!("{acc}/100")),
        ("best_practices_score", bp as f64, format!("{bp}/100")),
        ("lcp_ms", lcp, lcp_d.clone()),
        ("cls", cls, cls_d.clone()),
        ("tbt_ms", tbt, tbt_d),
        ("speed_index_ms", si, si_d),
        ("interactive_ms", tti, tti_d),
    ] {
        csv.push_str(&format!("{},{},{}\n", n, v, esc(&disp)));
    }
    let _ = std::fs::write(format!("{out}/vitals.csv"), csv);
    write_summary(&out, serde_json::json!({
        "url": url, "performance": perf, "seo": seo, "accessibility": acc, "best_practices": bp,
        "lcp_s": (lcp / 1000.0 * 10.0).round() / 10.0, "cls": (cls * 100.0).round() / 100.0, "tbt_ms": tbt.round(),
        "engine": "Google Lighthouse"
    }));
    println!("[XONG] Lighthouse {url}: hiệu năng {perf} · SEO {seo} · LCP {} · CLS {} → {out}", lcp_d, cls_d);
}

// ================= DEEP-AUDIT — SEOmator (398 luật) =================
pub async fn deep_audit(args: &[String]) {
    let url = arg_val(args, "--url").expect("thiếu --url");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let Some(bin) = find_bin("seomator") else {
        let msg = "Chưa cài SEOmator. Cài bằng: sudo npm i -g @seomator/seo-audit (miễn phí, MIT)";
        println!("[deep] {msg}");
        write_summary(&out, serde_json::json!({"error": msg}));
        std::process::exit(1);
    };
    let json_path = format!("{out}/deep-audit.json");
    println!("[deep] Đang chạy SEOmator (398 luật) cho {url}…");
    let run = tokio::time::timeout(
        std::time::Duration::from_secs(280),
        tokio::process::Command::new(&bin)
            .arg("audit")
            .arg(&url)
            .arg("--format")
            .arg("json")
            .arg("--output")
            .arg(&json_path)
            .current_dir(&out)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status(),
    )
    .await;
    let ok_file = std::path::Path::new(&json_path).exists();
    if !matches!(run, Ok(Ok(_))) && !ok_file {
        let msg = "SEOmator chạy không xong (timeout 280s hoặc lỗi)";
        println!("[deep] {msg}");
        write_summary(&out, serde_json::json!({"error": msg}));
        std::process::exit(1);
    }
    // Đọc điểm + số vấn đề theo nhiều khả năng cấu trúc JSON của SEOmator
    let raw = std::fs::read_to_string(&json_path).unwrap_or_default();
    let d: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
    let score = d["score"]
        .as_i64()
        .or_else(|| d["overallScore"].as_i64())
        .or_else(|| d["overall_score"].as_i64())
        .or_else(|| d["summary"]["score"].as_i64())
        .or_else(|| d["result"]["score"].as_i64());
    // SEOmator: categoryResults[] (20 nhóm) có failCount/warnCount — cộng dồn ra tổng vấn đề
    let issues = d["categoryResults"].as_array().map(|cats| {
        cats.iter()
            .map(|c| c["failCount"].as_u64().unwrap_or(0) + c["warnCount"].as_u64().unwrap_or(0))
            .sum::<u64>() as usize
    });
    let mut sum = serde_json::json!({"url": url, "engine": "SEOmator (398 luật)"});
    if let Some(s) = score {
        sum["score"] = serde_json::json!(s);
    }
    if let Some(i) = issues {
        sum["issues"] = serde_json::json!(i);
    }
    write_summary(&out, sum);
    println!("[XONG] SEOmator {url}: điểm {} · {} vấn đề → {out}", score.map(|s| s.to_string()).unwrap_or_else(|| "?".into()), issues.map(|i| i.to_string()).unwrap_or_else(|| "?".into()));
}

// ================= LINKCHECK — kiểm tra link gãy =================
fn host_of(u: &str) -> String {
    u.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_lowercase()
}

fn resolve_url(base: &str, href: &str) -> Option<String> {
    if href.starts_with("http://") || href.starts_with("https://") {
        return Some(href.to_string());
    }
    if href.starts_with("//") {
        let scheme = base.split("://").next().unwrap_or("https");
        return Some(format!("{scheme}:{href}"));
    }
    if href.starts_with('/') {
        let scheme = base.split("://").next().unwrap_or("https");
        return Some(format!("{scheme}://{}{href}", host_of(base)));
    }
    None
}

pub async fn linkcheck(args: &[String]) {
    let start = arg_val(args, "--url").expect("thiếu --url");
    let max_pages: usize = arg_val(args, "--max-pages").and_then(|v| v.parse().ok()).unwrap_or(30).min(300);
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let cl = crate::client();
    let href_re = Regex::new(r#"(?i)href\s*=\s*"([^"]+)""#).unwrap();
    let skip_ext = [".jpg", ".jpeg", ".png", ".gif", ".webp", ".svg", ".pdf", ".zip", ".rar", ".mp4", ".mp3", ".css", ".js", ".ico"];
    let start_host = host_of(&start);
    // --- cào trang cùng host, thu thập cặp (đích <- nguồn) ---
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut seen_pages: HashSet<String> = HashSet::new();
    queue.push_back(start.clone());
    seen_pages.insert(start.clone());
    let mut targets: HashMap<String, HashSet<String>> = HashMap::new();
    let mut pages = 0usize;
    while let Some(u) = queue.pop_front() {
        if pages >= max_pages {
            break;
        }
        let html = match cl.get(&u).send().await {
            Ok(r) => r.text().await.unwrap_or_default(),
            Err(_) => String::new(),
        };
        pages += 1;
        for c in href_re.captures_iter(&html) {
            let href = c.get(1).map(|m| m.as_str()).unwrap_or("");
            if href.starts_with('#') || href.starts_with("mailto:") || href.starts_with("tel:") || href.starts_with("javascript:") || href.starts_with("data:") {
                continue;
            }
            if let Some(abs) = resolve_url(&u, href) {
                let clean = abs.split('#').next().unwrap_or(&abs).to_string();
                targets.entry(clean.clone()).or_default().insert(u.clone());
                if host_of(&clean) == start_host && !skip_ext.iter().any(|e| clean.to_lowercase().split('?').next().unwrap_or("").ends_with(e)) && seen_pages.insert(clean.clone()) {
                    queue.push_back(clean);
                }
            }
        }
        if pages % 10 == 0 {
            println!("[linkcheck] đã cào {pages} trang · {} link đích", targets.len());
        }
    }
    // --- kiểm tra từng đích, song song theo đợt ---
    let check_cl = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("check client");
    let mut all_targets: Vec<String> = targets.keys().cloned().collect();
    all_targets.sort();
    all_targets.truncate(800);
    println!("[linkcheck] Kiểm tra {} link đích…", all_targets.len());
    let mut results: Vec<(String, u16)> = Vec::new();
    for chunk in all_targets.chunks(12) {
        let mut set = tokio::task::JoinSet::new();
        for t in chunk {
            let c = check_cl.clone();
            let t = t.clone();
            set.spawn(async move {
                let head = c.head(&t).send().await;
                let status = match head {
                    Ok(r) => {
                        let s = r.status().as_u16();
                        if [403, 405, 501].contains(&s) {
                            match c.get(&t).send().await {
                                Ok(r2) => r2.status().as_u16(),
                                Err(_) => s,
                            }
                        } else {
                            s
                        }
                    }
                    Err(_) => match c.get(&t).send().await {
                        Ok(r2) => r2.status().as_u16(),
                        Err(_) => 0,
                    },
                };
                (t, status)
            });
        }
        while let Some(r) = set.join_next().await {
            if let Ok(x) = r {
                results.push(x);
            }
        }
    }
    let mut links_csv = String::from("target,status,kind,sources,first_source\n");
    let mut broken_csv = String::from("target,status,sources,first_source\n");
    let (mut n_broken, mut n_redir, mut n_ok) = (0usize, 0usize, 0usize);
    for (t, s) in &results {
        let kind = if host_of(t) == start_host { "internal" } else { "external" };
        let srcs = targets.get(t).cloned().unwrap_or_default();
        let first = srcs.iter().next().cloned().unwrap_or_default();
        links_csv.push_str(&format!("{},{},{},{},{}\n", esc(t), s, kind, srcs.len(), esc(&first)));
        if *s >= 400 || *s == 0 {
            n_broken += 1;
            broken_csv.push_str(&format!("{},{},{},{}\n", esc(t), s, srcs.len(), esc(&first)));
        } else if (300..400).contains(s) {
            n_redir += 1;
        } else {
            n_ok += 1;
        }
    }
    let _ = std::fs::write(format!("{out}/links.csv"), links_csv);
    let _ = std::fs::write(format!("{out}/broken.csv"), broken_csv);
    write_summary(&out, serde_json::json!({
        "start_url": start, "pages_crawled": pages, "targets": results.len(),
        "ok": n_ok, "redirects": n_redir, "broken": n_broken
    }));
    println!("[XONG] Linkcheck: {pages} trang · {} đích · {n_ok} sống · {n_redir} chuyển hướng · {n_broken} GÃY → {out}", results.len());
}

// ================= REDIRECTS — dò chuỗi chuyển hướng =================
pub async fn redirects(args: &[String]) {
    let start = arg_val(args, "--url").expect("thiếu --url");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let cl = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("redirect client");
    let mut csv = String::from("hop,url,status,location,ms\n");
    let mut issues: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut cur = start.clone();
    let mut final_status = 0u16;
    let mut hops = 0usize;
    for hop in 0..10 {
        if !seen.insert(cur.clone()) {
            issues.push("Vòng lặp chuyển hướng".into());
            break;
        }
        let t0 = Instant::now();
        let resp = cl.get(&cur).send().await;
        let ms = t0.elapsed().as_millis();
        match resp {
            Ok(r) => {
                let s = r.status().as_u16();
                final_status = s;
                hops = hop + 1;
                let loc = r.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                csv.push_str(&format!("{},{},{},{},{}\n", hop + 1, esc(&cur), s, esc(&loc), ms));
                println!("[redirects] hop {}: {} → {}", hop + 1, s, cur);
                if (300..400).contains(&s) && !loc.is_empty() {
                    let next = resolve_url(&cur, &loc).unwrap_or(loc.clone());
                    if cur.starts_with("https://") && next.starts_with("http://") {
                        issues.push("Hạ cấp https → http giữa chuỗi".into());
                    }
                    cur = next;
                    continue;
                }
                break;
            }
            Err(e) => {
                csv.push_str(&format!("{},{},0,{},{}\n", hop + 1, esc(&cur), esc(&e.to_string()), ms));
                issues.push(format!("Lỗi mạng ở hop {}: {e}", hop + 1));
                break;
            }
        }
    }
    if hops > 3 {
        issues.push(format!("Chuỗi dài {hops} hop (nên ≤ 3)"));
    }
    if final_status != 200 && final_status != 0 {
        issues.push(format!("Trạng thái cuối {final_status} (không phải 200)"));
    }
    let _ = std::fs::write(format!("{out}/redirects.csv"), csv);
    write_summary(&out, serde_json::json!({
        "start_url": start, "hops": hops, "final_status": final_status, "final_url": cur, "issues": issues
    }));
    println!("[XONG] Redirects: {hops} hop · cuối {final_status} · {} vấn đề → {out}", issues.len());
}

// ================= CLUSTER — gom cụm từ khóa =================
fn strip_diacritics(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            _ => c,
        })
        .collect()
}

fn first_csv_field(line: &str) -> String {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    out.push('"');
                } else {
                    break;
                }
            } else {
                out.push(c);
            }
        }
        out
    } else {
        line.split(',').next().unwrap_or("").trim().to_string()
    }
}

pub fn cluster(args: &[String]) {
    let csv_path = arg_val(args, "--csv").expect("thiếu --csv");
    let out = out_dir(args);
    std::fs::create_dir_all(&out).unwrap();
    let raw = std::fs::read_to_string(&csv_path).unwrap_or_else(|_| panic!("không đọc được {csv_path}"));
    let stop: HashSet<&str> = [
        "va", "cua", "cho", "cac", "nhung", "la", "tai", "o", "voi", "de", "duoc", "khong", "co", "bi", "ve", "theo", "nhu", "khi", "nay", "do", "nen", "nao", "hay", "hoac", "trong", "sau", "truoc",
    ]
    .into_iter()
    .collect();
    let mut kws: Vec<String> = Vec::new();
    for (i, line) in raw.lines().enumerate() {
        if i == 0 && line.to_lowercase().starts_with("keyword") {
            continue;
        }
        let kw = first_csv_field(line);
        if !kw.is_empty() {
            kws.push(kw);
        }
    }
    let tokenize = |kw: &str| -> HashSet<String> {
        strip_diacritics(&kw.to_lowercase())
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty() && !stop.contains(t))
            .map(|t| t.to_string())
            .collect()
    };
    // từ khóa dài (nhiều token) làm hạt nhân trước
    let mut items: Vec<(String, HashSet<String>)> = kws.iter().map(|k| (k.clone(), tokenize(k))).collect();
    items.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    struct Cl {
        core_kw: String,
        core_tokens: HashSet<String>,
        members: Vec<String>,
    }
    let mut clusters: Vec<Cl> = Vec::new();
    for (kw, toks) in items {
        if toks.is_empty() {
            continue;
        }
        let mut best: Option<(usize, f64)> = None;
        for (i, c) in clusters.iter().enumerate() {
            let inter = toks.intersection(&c.core_tokens).count() as f64;
            let union = toks.union(&c.core_tokens).count() as f64;
            let j = if union > 0.0 { inter / union } else { 0.0 };
            if j >= 0.45 && best.map(|(_, bj)| j > bj).unwrap_or(true) {
                best = Some((i, j));
            }
        }
        match best {
            Some((i, _)) => clusters[i].members.push(kw),
            None => clusters.push(Cl { core_kw: kw.clone(), core_tokens: toks, members: vec![kw] }),
        }
    }
    clusters.sort_by(|a, b| b.members.len().cmp(&a.members.len()));
    let mut csv = String::from("cluster_id,core_keyword,cluster_size,keyword\n");
    let mut jl = String::new();
    for (i, c) in clusters.iter().enumerate() {
        for m in &c.members {
            csv.push_str(&format!("{},{},{},{}\n", i + 1, esc(&c.core_kw), c.members.len(), esc(m)));
        }
        jl.push_str(&serde_json::to_string(&serde_json::json!({"cluster": i + 1, "core": c.core_kw, "size": c.members.len(), "members": c.members})).unwrap_or_default());
        jl.push('\n');
    }
    let singletons = clusters.iter().filter(|c| c.members.len() == 1).count();
    let _ = std::fs::write(format!("{out}/clusters.csv"), csv);
    let _ = std::fs::write(format!("{out}/clusters.jsonl"), jl);
    write_summary(&out, serde_json::json!({
        "keywords": kws.len(), "clusters": clusters.len(), "singletons": singletons,
        "largest": clusters.first().map(|c| c.members.len()).unwrap_or(0)
    }));
    println!("[XONG] Cluster: {} từ khóa → {} cụm ({} cụm đơn lẻ) → {out}", kws.len(), clusters.len(), singletons);
}
