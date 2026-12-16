// Semantic Interlinking — port từ modules/semantic_interlinking.py (SEO Command Center v4.5)
// TF-IDF 1–3 gram, sublinear TF, cosine. Đã bổ sung so với bản gốc:
// chuẩn hoá URL khi so khớp, bỏ qua cặp đã có link sẵn, giới hạn số link ra cho mỗi bài nguồn.
use std::collections::{HashMap, HashSet};

struct Article {
    url: String,
    title: String,
    content: String,
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == 'đ'))
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

fn ngrams(tokens: &[String], n: usize) -> Vec<String> {
    if tokens.len() < n { return Vec::new(); }
    (0..=tokens.len() - n).map(|i| tokens[i..i + n].join(" ")).collect()
}

fn tfidf_vectors(docs: &[Vec<String>]) -> Vec<HashMap<usize, f64>> {
    // docs: danh sách term của từng tài liệu (đã gồm 1-3 gram)
    let n = docs.len();
    let mut vocab: HashMap<String, usize> = HashMap::new();
    let mut df: Vec<usize> = Vec::new();
    let mut doc_terms: Vec<Vec<usize>> = Vec::new();
    for d in docs {
        let mut ids = Vec::new();
        let mut seen = HashSet::new();
        for t in d {
            let id = *vocab.entry(t.clone()).or_insert_with(|| { df.push(0); df.len() - 1 });
            ids.push(id);
            if seen.insert(id) { df[id] += 1; }
        }
        doc_terms.push(ids);
    }
    let mut out = Vec::new();
    for ids in &doc_terms {
        let mut tf: HashMap<usize, f64> = HashMap::new();
        for id in ids { *tf.entry(*id).or_insert(0.0) += 1.0; }
        let mut v: HashMap<usize, f64> = HashMap::new();
        for (id, count) in tf {
            let sub_tf = 1.0 + count.ln();
            let idf = ((n as f64 + 1.0) / (df[id] as f64 + 1.0)).ln() + 1.0;
            v.insert(id, sub_tf * idf);
        }
        out.push(v);
    }
    out
}

fn cosine(a: &HashMap<usize, f64>, b: &HashMap<usize, f64>) -> f64 {
    let (mut dot, mut na, mut nb) = (0.0f64, 0.0f64, 0.0f64);
    for (k, v) in a { na += v * v; if let Some(w) = b.get(k) { dot += v * w; } }
    for v in b.values() { nb += v * v; }
    if na == 0.0 || nb == 0.0 { return 0.0; }
    dot / (na.sqrt() * nb.sqrt())
}

fn norm_url(u: &str) -> String {
    let mut s = u.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix("https://") { s = rest.to_string(); }
    if let Some(rest) = s.strip_prefix("http://") { s = rest.to_string(); }
    if let Some(rest) = s.strip_prefix("www.") { s = rest.to_string(); }
    s.trim_end_matches('/').to_string()
}

fn keyword_from_title(title: &str) -> String {
    let cut = title.split([':', '-', '|']).next().unwrap_or(title).trim();
    let words: Vec<&str> = cut.split_whitespace().collect();
    if words.len() > 7 { words[..6].join(" ") } else { cut.to_string() }
}

fn find_context(content: &str, keyword: &str) -> (String, String) {
    let kw_low = keyword.to_lowercase();
    let sentences: Vec<&str> = content.split(['.', '!', '?']).map(|s| s.trim()).filter(|s| s.chars().count() > 15).collect();
    for s in &sentences {
        if s.to_lowercase().contains(&kw_low) {
            return (keyword.to_string(), s.to_string());
        }
    }
    let kw_tokens: Vec<String> = tokenize(keyword).into_iter().filter(|t| t.chars().count() > 2).collect();
    let mut best: Option<(&str, usize)> = None;
    for s in &sentences {
        let sl = s.to_lowercase();
        let hits = kw_tokens.iter().filter(|t| sl.contains(t.as_str())).count();
        if hits >= 2 && best.map(|(_, b)| hits > b).unwrap_or(true) {
            best = Some((s, hits));
        }
    }
    if let Some((s, _)) = best {
        return (keyword.to_string(), s.to_string());
    }
    let first: String = content.chars().take(120).collect();
    (keyword.to_string(), format!("[chèn anchor vào đầu bài] {first}"))
}

pub fn run(args: &[String]) {
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let csv_path = get("--csv").expect("thiếu --csv (cột: url,title,content)");
    let text = std::fs::read_to_string(&csv_path).unwrap_or_else(|_| panic!("không đọc được {csv_path}"));
    let rows = crate::striking::parse_csv(&text);
    if rows.len() < 3 {
        eprintln!("Cần tối thiểu 2 bài viết trong CSV (cột url,title,content).");
        std::process::exit(2);
    }
    let header: Vec<String> = rows[0].iter().map(|h| h.to_lowercase()).collect();
    let ui = header.iter().position(|h| h.contains("url")).unwrap_or(0);
    let ti = header.iter().position(|h| h.contains("title") || h.contains("tiêu đề")).unwrap_or(1);
    let ci = header.iter().position(|h| h.contains("content") || h.contains("nội dung")).unwrap_or(2);
    let mut articles: Vec<Article> = Vec::new();
    for r in rows.iter().skip(1) {
        let g = |i: usize| r.get(i).cloned().unwrap_or_default();
        if !g(ui).is_empty() {
            articles.push(Article { url: g(ui), title: g(ti), content: g(ci) });
        }
    }
    let threshold: f64 = get("--threshold").and_then(|v| v.parse().ok()).unwrap_or(0.25);
    let max_per_target: usize = get("--max").and_then(|v| v.parse().ok()).unwrap_or(3);
    let max_out_per_source: usize = get("--max-out").and_then(|v| v.parse().ok()).unwrap_or(5);

    // Văn bản TF-IDF: title nhân đôi trọng số (như bản gốc)
    let docs: Vec<Vec<String>> = articles.iter().map(|a| {
        let combined = format!("{} {} {}", a.title, a.title, a.content);
        let toks = tokenize(&combined);
        let mut terms = toks.clone();
        terms.extend(ngrams(&toks, 2));
        terms.extend(ngrams(&toks, 3));
        terms
    }).collect();
    let vecs = tfidf_vectors(&docs);

    let mut out_rows: Vec<(String, String, String, String, f64, String, String)> = Vec::new();
    let mut source_used: HashMap<usize, usize> = HashMap::new();
    for (t, target) in articles.iter().enumerate() {
        let keyword = keyword_from_title(&target.title);
        let t_host = norm_url(&target.url).split('/').next().unwrap_or("").to_string();
        let mut cands: Vec<(usize, f64)> = Vec::new();
        for (s, src) in articles.iter().enumerate() {
            if s == t { continue; }
            let s_host = norm_url(&src.url).split('/').next().unwrap_or("").to_string();
            if s_host != t_host { continue; }
            // Đã có link sẵn thì bỏ qua (bản gốc thiếu bước này)
            if src.content.contains(&target.url) || src.content.contains(&norm_url(&target.url)) { continue; }
            let sim = cosine(&vecs[s], &vecs[t]);
            if sim >= threshold { cands.push((s, sim)); }
        }
        cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if cands.is_empty() {
            // Fallback như bản gốc: lấy tối đa 2 bài có sim > 0.01
            for (s, src) in articles.iter().enumerate() {
                if s == t { continue; }
                let s_host = norm_url(&src.url).split('/').next().unwrap_or("").to_string();
                if s_host != t_host { continue; }
                if src.content.contains(&target.url) { continue; }
                let sim = cosine(&vecs[s], &vecs[t]);
                if sim > 0.01 { cands.push((s, sim)); }
            }
            cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            cands.truncate(2);
        }
        let mut taken = 0;
        for (s, sim) in cands {
            if taken >= max_per_target { break; }
            let used = *source_used.get(&s).unwrap_or(&0);
            if used >= max_out_per_source { continue; }
            source_used.insert(s, used + 1);
            let (anchor, snippet) = find_context(&articles[s].content, &keyword);
            out_rows.push((target.url.clone(), target.title.clone(), keyword.clone(),
                articles[s].url.clone(), sim, anchor, snippet));
            taken += 1;
        }
    }

    let out_dir = get("--out").unwrap_or_else(|| "seo-out".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut csv = String::from("target_url,target_keyword,source_url,similarity,anchor,context_snippet\n");
    for (tu, _tt, kw, su, sim, anchor, snippet) in &out_rows {
        csv.push_str(&format!("{},{},{},{:.3},{},{}\n",
            crate::esc_pub(tu), crate::esc_pub(kw), crate::esc_pub(su), sim, crate::esc_pub(anchor), crate::esc_pub(snippet)));
    }
    std::fs::write(format!("{out_dir}/interlink.csv"), csv).unwrap();
    println!("[interlink] {} bài · {} gợi ý liên kết nội bộ (ngưỡng {:.2})", articles.len(), out_rows.len(), threshold);
    for (tu, _, kw, su, sim, _, _) in out_rows.iter().take(10) {
        println!("  {:.3} · {} → {} (anchor: {})", sim, su, tu, kw);
    }
    println!("[XONG] → {out_dir}/interlink.csv");
}
