// GEO Schema Generator — port từ modules/geo_schema_generator.py (SEO Command Center v4.5)
// Đã sửa: escape HTML cho Direct Answer, Organization dùng tên thương hiệu thật,
// bổ sung BreadcrumbList (bản gốc ghi docstring mà không sinh).
use regex::Regex;

pub fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn direct_answer_html(summary: &str, takeaways: &[String]) -> String {
    let mut lis = String::new();
    for t in takeaways {
        lis.push_str(&format!("  <li><strong>{}</strong></li>\n", esc_html(t)));
    }
    format!(
        "<div class=\"geo-direct-answer\" style=\"background:#f8fafc;border-left:4px solid #2563eb;padding:16px;margin-bottom:24px;border-radius:4px\">\n<p><strong>📌 Tóm tắt câu trả lời nhanh:</strong></p>\n<p>{}</p>\n<ul>\n{}</ul>\n</div>",
        esc_html(summary), lis
    )
}

pub fn article_jsonld(url: &str, title: &str, desc: &str, author: &str, brand: &str, site_url: &str, faqs: &[(String, String)]) -> serde_json::Value {
    let mut graph = vec![serde_json::json!({
        "@type": "Article",
        "@id": format!("{url}#article"),
        "isPartOf": {"@type": "WebPage", "@id": url, "url": url, "name": title},
        "headline": title,
        "description": desc,
        "mainEntityOfPage": url,
        "author": {"@type": "Person", "name": if author.is_empty() { "Chuyên Gia SEO" } else { author }},
        "publisher": {"@type": "Organization", "name": brand, "url": site_url}
    })];
    if !faqs.is_empty() {
        let entities: Vec<serde_json::Value> = faqs.iter().map(|(q, a)| serde_json::json!({
            "@type": "Question", "name": q,
            "acceptedAnswer": {"@type": "Answer", "text": a}
        })).collect();
        graph.push(serde_json::json!({
            "@type": "FAQPage", "@id": format!("{url}#faq"), "mainEntity": entities
        }));
    }
    serde_json::json!({"@context": "https://schema.org", "@graph": graph})
}

pub fn breadcrumb_jsonld(items: &[(String, String)]) -> serde_json::Value {
    let elements: Vec<serde_json::Value> = items.iter().enumerate().map(|(i, (name, url))| serde_json::json!({
        "@type": "ListItem", "position": i + 1, "name": name, "item": url
    })).collect();
    serde_json::json!({"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": elements})
}

pub const AI_BOTS: &[(&str, &str, &str)] = &[
    ("GPTBot", "OpenAI", "Training & ChatGPT Search"),
    ("OAI-SearchBot", "OpenAI", "Search indexing/citation"),
    ("ClaudeBot", "Anthropic", "Training"),
    ("Claude-SearchBot", "Anthropic", "Search citation"),
    ("PerplexityBot", "Perplexity", "Search citation"),
    ("Google-Extended", "Google", "Gemini training control"),
];

pub fn check_ai_bots(robots: &str) -> Vec<(String, String, String, bool)> {
    // Trả: (bot, vendor, role, blocked)
    let low = robots.to_lowercase();
    AI_BOTS.iter().map(|(bot, vendor, role)| {
        let needle = format!("user-agent: {}", bot.to_lowercase());
        let blocked = match low.find(&needle) {
            Some(pos) => {
                let rest = &low[pos + needle.len()..];
                let end = rest.find("user-agent:").unwrap_or(rest.len());
                let block = &rest[..end];
                block.contains("disallow: /") && !block.contains("allow: /")
            }
            None => false,
        };
        (bot.to_string(), vendor.to_string(), role.to_string(), blocked)
    }).collect()
}

fn get(args: &[String], k: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone())
}

pub async fn run(args: &[String]) {
    let sub = args.get(2).cloned().unwrap_or_default();
    let cl = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(25)).build().expect("client");
    match sub.as_str() {
        "article" => {
            let url = get(args, "--url").unwrap_or_default();
            let title = get(args, "--title").unwrap_or_default();
            let desc = get(args, "--desc").unwrap_or_default();
            let author = get(args, "--author").unwrap_or_default();
            let brand = get(args, "--brand").unwrap_or_default();
            let site = get(args, "--site").unwrap_or_else(|| url.clone());
            let faqs: Vec<(String, String)> = get(args, "--faq").unwrap_or_default()
                .split(';').filter(|s| s.contains('|'))
                .map(|s| { let mut p = s.splitn(2, '|'); (p.next().unwrap().trim().to_string(), p.next().unwrap().trim().to_string()) })
                .collect();
            let v = article_jsonld(&url, &title, &desc, &author, &brand, &site, &faqs);
            println!("<script type=\"application/ld+json\">\n{}\n</script>", serde_json::to_string_pretty(&v).unwrap());
        }
        "direct-answer" => {
            let summary = get(args, "--summary").unwrap_or_default();
            let takeaways: Vec<String> = get(args, "--takeaways").unwrap_or_default()
                .split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            println!("{}", direct_answer_html(&summary, &takeaways));
        }
        "robots" => {
            let site = get(args, "--site").expect("thiếu --site");
            let robots_url = format!("{}/robots.txt", site.trim_end_matches('/'));
            let body = cl.get(&robots_url).send().await.map(|r| r).ok();
            let text = match body { Some(r) => r.text().await.unwrap_or_default(), None => String::new() };
            let res = check_ai_bots(&text);
            let blocked = res.iter().filter(|r| r.3).count();
            for (bot, vendor, role, b) in &res {
                println!("{:<18} {:<12} {:<28} {}", bot, vendor, role, if *b { "BLOCKED" } else { "ALLOWED" });
            }
            println!("[robots] {}/{} bot AI bị chặn · GEO-friendly: {}", blocked, res.len(), blocked == 0);
        }
        "llms" => {
            let sitemap = get(args, "--sitemap").expect("thiếu --sitemap");
            let brand = get(args, "--brand").unwrap_or_default();
            let out_dir = get(args, "--out").unwrap_or_else(|| "seo-out".into());
            std::fs::create_dir_all(&out_dir).unwrap();
            let body = cl.get(&sitemap).send().await.ok().map(|r| r);
            let sm = match body { Some(r) => r.text().await.unwrap_or_default(), None => String::new() };
            let loc_re = Regex::new(r"(?is)<loc>\s*([^<]+?)\s*</loc>").unwrap();
            let title_re = Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap();
            let domain = sitemap.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_string();
            let mut txt = format!("# {}\n> Website của {}.\n\n## Các bài viết & tài nguyên cốt lõi:\n\n", domain, if brand.is_empty() { &domain } else { &brand });
            let mut n = 0;
            for c in loc_re.captures_iter(&sm) {
                if n >= 50 { break; }
                let u = c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
                if u.ends_with(".xml") { continue; }
                let page = cl.get(&u).send().await;
                let title = match page {
                    Ok(r) => {
                        let h = r.text().await.unwrap_or_default();
                        title_re.captures(&h).and_then(|cc| cc.get(1)).map(|m| m.as_str().trim().to_string()).unwrap_or_else(|| u.clone())
                    }
                    Err(_) => u.clone(),
                };
                txt.push_str(&format!("- [{}]({})\n", title.replace('|', "-"), u));
                n += 1;
            }
            std::fs::write(format!("{out_dir}/llms.txt"), &txt).unwrap();
            println!("[llms] Đã sinh llms.txt với {n} mục → {out_dir}/llms.txt");
        }
        _ => {
            println!("Cách dùng:\n  seo-tool schema article --url U --title T --desc D --author A --brand B --site S [--faq \"Q|A;Q|A\"]\n  seo-tool schema direct-answer --summary S --takeaways \"a;b;c\"\n  seo-tool schema robots --site https://example.com\n  seo-tool schema llms --sitemap https://.../sitemap.xml --brand \"Tên\" [--out dir]");
        }
    }
}
