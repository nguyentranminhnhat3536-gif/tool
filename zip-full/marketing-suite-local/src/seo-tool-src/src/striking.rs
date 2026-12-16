// GSC Striking Distance — port từ modules/gsc_striking_distance.py (SEO Command Center v4.5)
// Khác bản gốc: KHÔNG có mock. Đọc CSV xuất từ Google Search Console thật;
// thiếu dữ liệu thì báo rõ, không bịa số.
use std::collections::HashMap;

pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_q = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_q {
            if c == '"' {
                if chars.peek() == Some(&'"') { field.push('"'); chars.next(); } else { in_q = false; }
            } else { field.push(c); }
        } else {
            match c {
                '"' => in_q = true,
                ',' => { row.push(field.trim().to_string()); field = String::new(); }
                '\n' => { row.push(field.trim().to_string()); field = String::new(); rows.push(std::mem::take(&mut row)); }
                '\r' => {}
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        rows.push(row);
    }
    rows.into_iter().filter(|r| r.iter().any(|c| !c.is_empty())).collect()
}

#[derive(Clone)]
pub struct GscRow {
    pub query: String,
    pub page: String,
    pub clicks: f64,
    pub impressions: f64,
    pub ctr: f64,
    pub position: f64,
}

fn parse_num(s: &str) -> f64 {
    s.replace([' ', ','], "").parse().unwrap_or(0.0)
}

fn parse_ctr(s: &str) -> f64 {
    let t = s.trim();
    if let Some(p) = t.strip_suffix('%') {
        return parse_num(p) / 100.0;
    }
    let v = parse_num(t);
    if v > 1.0 { v / 100.0 } else { v }
}

pub fn opportunity(r: &GscRow) -> f64 {
    (r.impressions * (1.0 - r.ctr) * (21.0 - r.position) / 100.0 * 100.0).round() / 100.0
}

pub fn page_status(position: f64, impressions: f64, ctr_percent: f64) -> (&'static str, &'static str, Vec<&'static str>) {
    if (4.0..=20.0).contains(&position) {
        ("striking", "Tiềm năng bứt phá Top 3", vec![
            "Bổ sung H2/H3 chứa từ khóa chính và trả lời đúng search intent",
            "Thêm 2–3 internal link từ bài liên quan",
            "Thêm FAQPage/Article schema",
        ])
    } else if impressions >= 20.0 && ctr_percent < 2.5 {
        ("low_ctr", "CTR thấp", vec![
            "Viết lại title: thêm năm/số liệu/yếu tố kích thích",
            "Meta description mục tiêu 145–155 ký tự",
            "Thêm Review/FAQ schema để chiếm diện tích SERP",
        ])
    } else if position <= 3.0 {
        ("top_performer", "Đang ở Top 3", vec![
            "Duy trì và cập nhật nội dung định kỳ",
            "Tối ưu CRO: form/hotline/Zalo",
            "Dùng làm pillar truyền link equity",
        ])
    } else {
        ("needs_depth", "Cần đào sâu nội dung", vec![
            "Mở rộng bài trên 1.500 từ",
            "Thêm internal link từ các bài cùng chủ đề",
            "Bổ sung dữ liệu/thông số cụ thể",
        ])
    }
}

pub fn run(args: &[String]) {
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let csv_path = get("--csv").expect("thiếu --csv (file xuất từ Google Search Console)");
    let text = std::fs::read_to_string(&csv_path).unwrap_or_else(|_| panic!("không đọc được {csv_path}"));
    let rows = parse_csv(&text);
    if rows.len() < 2 {
        eprintln!("CSV không có dữ liệu. Cần các cột: query,page,clicks,impressions,ctr,position (hoặc bản xuất GSC tiếng Việt: Truy vấn,Trang, Số lần nhấp,Số lần hiển thị,CTR,Vị trí).");
        std::process::exit(2);
    }
    let header: Vec<String> = rows[0].iter().map(|h| h.to_lowercase()).collect();
    let idx = |names: &[&str]| header.iter().position(|h| names.iter().any(|n| h.contains(n)));
    let qi = idx(&["query", "truy vấn", "truy van"]).unwrap_or(0);
    let pi = idx(&["page", "trang", "url"]).unwrap_or(1);
    let ci = idx(&["click", "nhấp", "nhap"]).unwrap_or(2);
    let ii = idx(&["impression", "hiển thị", "hien thi"]).unwrap_or(3);
    let ti = idx(&["ctr"]).unwrap_or(4);
    let oi = idx(&["position", "vị trí", "vi tri"]).unwrap_or(5);

    let mut data: Vec<GscRow> = Vec::new();
    for r in rows.iter().skip(1) {
        let g = |i: usize| r.get(i).cloned().unwrap_or_default();
        data.push(GscRow {
            query: g(qi), page: g(pi),
            clicks: parse_num(&g(ci)), impressions: parse_num(&g(ii)),
            ctr: parse_ctr(&g(ti)), position: parse_num(&g(oi)),
        });
    }
    let min_pos: f64 = get("--min-pos").and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let max_pos: f64 = get("--max-pos").and_then(|v| v.parse().ok()).unwrap_or(20.0);
    let min_imp: f64 = get("--min-imp").and_then(|v| v.parse().ok()).unwrap_or(3.0);
    let max_ctr: f64 = get("--max-ctr").and_then(|v| v.parse().ok()).unwrap_or(0.15);

    let mut hits: Vec<(GscRow, f64)> = data.iter()
        .filter(|r| r.position >= min_pos && r.position <= max_pos && r.impressions >= min_imp && r.ctr <= max_ctr)
        .map(|r| (r.clone(), opportunity(r)))
        .collect();
    hits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let out_dir = get("--out").unwrap_or_else(|| "seo-out".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut csv = String::from("query,page,clicks,impressions,ctr,position,opportunity_score\n");
    for (r, s) in &hits {
        csv.push_str(&format!("{},{},{},{},{:.4},{:.1},{}\n",
            crate::esc_pub(&r.query), crate::esc_pub(&r.page), r.clicks as i64, r.impressions as i64, r.ctr, r.position, s));
    }
    std::fs::write(format!("{out_dir}/striking.csv"), csv).unwrap();

    // Tổng hợp theo trang: trang nào có nhiều cơ hội nhất + khuyến nghị
    let mut by_page: HashMap<String, (f64, f64, f64, f64)> = HashMap::new(); // page -> (score, imp, clicks, best_pos)
    for r in &data {
        let e = by_page.entry(r.page.clone()).or_insert((0.0, 0.0, 0.0, 999.0));
        e.0 += opportunity(r);
        e.1 += r.impressions;
        e.2 += r.clicks;
        if r.position > 0.0 && r.position < e.3 { e.3 = r.position; }
    }
    let mut pages: Vec<(String, f64, f64, f64, f64)> = by_page.into_iter()
        .map(|(p, (s, i, c, pos))| (p, s, i, c, pos)).collect();
    pages.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut pj = Vec::new();
    for (p, s, imp, clicks, pos) in pages.iter().take(50) {
        let ctr_pct = if *imp > 0.0 { clicks / imp * 100.0 } else { 0.0 };
        let (status, label, recs) = page_status(*pos, *imp, ctr_pct);
        pj.push(serde_json::json!({
            "page": p, "total_opportunity": (s * 100.0).round() / 100.0, "impressions": imp,
            "clicks": clicks, "best_position": pos, "status": status, "label": label, "recommendations": recs
        }));
    }
    std::fs::write(format!("{out_dir}/striking-pages.json"), serde_json::to_string_pretty(&pj).unwrap()).unwrap();

    println!("[striking] {} dòng GSC · {} từ khóa trong tầm bứt phá (vị trí {min_pos}–{max_pos})", data.len(), hits.len());
    for (r, s) in hits.iter().take(15) {
        println!("  {:>7.2}đ · vị trí {:>4.1} · {:>6.0} hiển thị · CTR {:.1}% · {} → {}", s, r.position, r.impressions, r.ctr * 100.0, r.query, r.page);
    }
    println!("[XONG] → {out_dir}/striking.csv + striking-pages.json ({} trang)", pj.len());
}
