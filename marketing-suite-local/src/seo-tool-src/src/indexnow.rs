// IndexNow client — port từ modules/indexer.py (SEO Command Center v4.5), phần Bing IndexNow.
// Khác bản gốc: KHÔNG có MOCK_SUCCESS. Thiếu key thì báo lỗi rõ ràng;
// dry-run ghi rõ DRY_RUN chứ không giả làm thành công.

pub async fn run(args: &[String]) {
    let get = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());
    let host = get("--host").unwrap_or_default();
    let key = get("--key").unwrap_or_default();
    let dry = args.iter().any(|a| a == "--dry-run");
    let mut urls: Vec<String> = Vec::new();
    if let Some(list) = get("--urls") {
        urls = list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    }
    if let Some(f) = get("--file") {
        if let Ok(t) = std::fs::read_to_string(&f) {
            urls.extend(t.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
        }
    }
    if urls.is_empty() {
        eprintln!("Thiếu URL: dùng --urls \"u1,u2\" hoặc --file urls.txt");
        std::process::exit(2);
    }
    if !dry && (host.is_empty() || key.is_empty() || key.contains("your-") || key.len() < 8) {
        eprintln!("Thiếu --host hoặc --key IndexNow hợp lệ. Tạo key tại indexnow.org, đặt file {{key}}.txt lên gốc website rồi chạy lại. (Không có chế độ giả lập thành công.)");
        std::process::exit(2);
    }
    let key_location = get("--key-location").unwrap_or_else(|| format!("https://{host}/{key}.txt"));
    let out_dir = get("--out").unwrap_or_else(|| "seo-out".into());
    std::fs::create_dir_all(&out_dir).unwrap();
    let now = chrono_now();
    let mut log = String::from("engine,url,action,status,http_code,timestamp\n");

    if dry {
        for u in &urls {
            println!("[DRY_RUN] {} (chưa gửi thật)", u);
            log.push_str(&format!("indexnow,{},URL_UPDATED,DRY_RUN,0,{}\n", crate::esc_pub(u), now));
        }
        std::fs::write(format!("{out_dir}/indexing_log.csv"), log).unwrap();
        println!("[XONG] Dry-run {} URL → {out_dir}/indexing_log.csv", urls.len());
        return;
    }

    let cl = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build().expect("client");
    // IndexNow nhận tối đa 10.000 URL/lượt; chia mẻ 500 cho an toàn
    let mut ok = 0usize;
    for chunk in urls.chunks(500) {
        let payload = serde_json::json!({
            "host": host, "key": key, "keyLocation": key_location, "urlList": chunk
        });
        let res = cl.post("https://api.indexnow.org/indexnow")
            .header("Content-Type", "application/json; charset=utf-8")
            .json(&payload).send().await;
        match res {
            Ok(r) => {
                let code = r.status().as_u16();
                let status = if code == 200 || code == 202 { "SUCCESS" } else { "FAILED" };
                if status == "SUCCESS" { ok += chunk.len(); }
                for u in chunk {
                    log.push_str(&format!("indexnow,{},URL_UPDATED,{},{},{}\n", crate::esc_pub(u), status, code, now));
                }
                println!("[indexnow] mẻ {} URL → HTTP {} ({})", chunk.len(), code, status);
            }
            Err(e) => {
                for u in chunk {
                    log.push_str(&format!("indexnow,{},URL_UPDATED,ERROR,0,{}\n", crate::esc_pub(u), now));
                }
                println!("[indexnow] Lỗi mạng: {e}");
            }
        }
    }
    std::fs::write(format!("{out_dir}/indexing_log.csv"), log).unwrap();
    println!("[XONG] {ok}/{} URL gửi IndexNow thành công → {out_dir}/indexing_log.csv", urls.len());
}

fn chrono_now() -> String {
    // Timestamp UTC đơn giản từ SystemTime (tránh thêm crate chrono)
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("unix:{secs}")
}
