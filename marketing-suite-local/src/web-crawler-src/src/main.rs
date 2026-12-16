use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    io::Write,
    sync::OnceLock,
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use url::Url;

#[derive(Serialize, Deserialize, Clone)]
struct PageRec {
    url: String,
    status: u16,
    title: String,
    company_name: String,
    phones: Vec<String>,
    /// SĐT di động VN (đầu 03/05/07/08/09 hợp lệ) — loại đáng giá nhất cho săn lead
    mobiles: Vec<String>,
    /// Máy bàn (02x) + hotline 1800/1900
    others: Vec<String>,
    emails: Vec<String>,
    tax_code: String,
    address: String,
    facebook: Vec<String>,
    zalo: Vec<String>,
    links_found: usize,
    text_excerpt: String,
    depth: usize,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    note: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct WebLead {
    domain: String,
    company_name: String,
    mobiles: Vec<String>,
    zalo_link: String,
    others: Vec<String>,
    emails: Vec<String>,
    tax_code: String,
    address: String,
    facebook: Vec<String>,
    zalo: Vec<String>,
    source_url: String,
    pages_matched: usize,
}

fn b64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | b2 as u32;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn find_subseq(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[derive(Clone)]
struct UpstreamProxy {
    is_socks5: bool,
    host_port: String,
    username: String,
    password: String,
}

fn parse_upstream_proxy(raw: &str) -> Option<UpstreamProxy> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        let parts: Vec<&str> = trimmed.splitn(4, ':').collect();
        if parts.len() == 4 && parts[1].chars().all(|c| c.is_ascii_digit()) {
            format!("http://{}:{}@{}:{}", parts[2], parts[3], parts[0], parts[1])
        } else {
            format!("http://{trimmed}")
        }
    };
    let parsed = Url::parse(&normalized).ok()?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    let is_socks5 = scheme.starts_with("socks5");
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default().unwrap_or(if is_socks5 { 1080 } else { 8080 });
    Some(UpstreamProxy {
        is_socks5,
        host_port: format!("{host}:{port}"),
        username: parsed.username().to_string(),
        password: parsed.password().unwrap_or("").to_string(),
    })
}

async fn connect_socks5(
    ep: &UpstreamProxy,
    target_host: &str,
    target_port: u16,
) -> std::io::Result<TcpStream> {
    let mut s = TcpStream::connect(&ep.host_port).await?;
    let use_auth = !ep.username.is_empty() || !ep.password.is_empty();
    if use_auth {
        s.write_all(&[0x05, 0x02, 0x00, 0x02]).await?;
    } else {
        s.write_all(&[0x05, 0x01, 0x00]).await?;
    }
    let mut mresp = [0u8; 2];
    s.read_exact(&mut mresp).await?;
    if mresp[0] != 0x05 {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "Invalid SOCKS5 reply"));
    }
    if mresp[1] == 0x02 {
        let u = ep.username.as_bytes();
        let p = ep.password.as_bytes();
        let mut req = Vec::with_capacity(3 + u.len() + p.len());
        req.push(0x01);
        req.push(u.len() as u8);
        req.extend_from_slice(u);
        req.push(p.len() as u8);
        req.extend_from_slice(p);
        s.write_all(&req).await?;
        let mut aresp = [0u8; 2];
        s.read_exact(&mut aresp).await?;
        if aresp[1] != 0x00 {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "SOCKS5 auth failed"));
        }
    } else if mresp[1] != 0x00 {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "SOCKS5 method rejected"));
    }

    let hb = target_host.as_bytes();
    let mut creq = Vec::with_capacity(7 + hb.len());
    creq.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, hb.len() as u8]);
    creq.extend_from_slice(hb);
    creq.extend_from_slice(&target_port.to_be_bytes());
    s.write_all(&creq).await?;

    let mut rhdr = [0u8; 4];
    s.read_exact(&mut rhdr).await?;
    if rhdr[1] != 0x00 {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "SOCKS5 CONNECT failed"));
    }
    match rhdr[3] {
        0x01 => {
            let mut skip = [0u8; 6];
            s.read_exact(&mut skip).await?;
        }
        0x03 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l).await?;
            let mut skip = vec![0u8; l[0] as usize + 2];
            s.read_exact(&mut skip).await?;
        }
        0x04 => {
            let mut skip = [0u8; 18];
            s.read_exact(&mut skip).await?;
        }
        _ => {}
    }
    Ok(s)
}

async fn relay_conn(mut client: TcpStream, ep: UpstreamProxy) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 2048];
    let head_end = loop {
        if let Some(pos) = find_subseq(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        let n = timeout(Duration::from_secs(12), client.read(&mut tmp))
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "read timeout"))??;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > 65536 {
            return Ok(());
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("").to_string();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let auth_hdr = if !ep.username.is_empty() || !ep.password.is_empty() {
        Some(format!("Basic {}", b64_encode(format!("{}:{}", ep.username, ep.password).as_bytes())))
    } else {
        None
    };

    if method.eq_ignore_ascii_case("CONNECT") {
        let (thost, tport) = target
            .rsplit_once(':')
            .and_then(|(h, p)| p.parse::<u16>().ok().map(|port| (h.to_string(), port)))
            .unwrap_or((target.clone(), 443));

        let mut server = if ep.is_socks5 {
            timeout(Duration::from_secs(15), connect_socks5(&ep, &thost, tport))
                .await
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "socks5 timeout"))??
        } else {
            let mut s = timeout(Duration::from_secs(15), TcpStream::connect(&ep.host_port))
                .await
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "http proxy timeout"))??;
            let mut req = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\nProxy-Connection: keep-alive\r\n");
            if let Some(a) = &auth_hdr {
                req.push_str(&format!("Proxy-Authorization: {a}\r\n"));
            }
            req.push_str("\r\n");
            s.write_all(req.as_bytes()).await?;
            let mut rbuf = Vec::with_capacity(2048);
            let mut t2 = [0u8; 1024];
            let ok = loop {
                if let Some(pos) = find_subseq(&rbuf, b"\r\n\r\n") {
                    break String::from_utf8_lossy(&rbuf[..pos]).contains(" 200");
                }
                match timeout(Duration::from_secs(12), s.read(&mut t2)).await {
                    Ok(Ok(n)) if n > 0 => {
                        rbuf.extend_from_slice(&t2[..n]);
                        if rbuf.len() > 32768 {
                            break false;
                        }
                    }
                    _ => break false,
                }
            };
            if !ok {
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n").await;
                return Ok(());
            }
            s
        };

        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = timeout(Duration::from_secs(60), tokio::io::copy_bidirectional(&mut client, &mut server)).await;
    } else if ep.is_socks5 {
        let Ok(parsed) = Url::parse(&target) else { return Ok(()) };
        let Some(thost) = parsed.host_str() else { return Ok(()) };
        let tport = parsed.port_or_known_default().unwrap_or(80);
        let mut path_q = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            path_q.push('?');
            path_q.push_str(q);
        }
        let mut server = timeout(Duration::from_secs(15), connect_socks5(&ep, thost, tport))
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "socks5 timeout"))??;
        let mut fwd = format!("{method} {path_q} HTTP/1.1\r\n");
        for l in lines {
            if l.is_empty() || l.to_ascii_lowercase().starts_with("proxy-") {
                continue;
            }
            fwd.push_str(l);
            fwd.push_str("\r\n");
        }
        fwd.push_str("Connection: close\r\n\r\n");
        server.write_all(fwd.as_bytes()).await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = timeout(Duration::from_secs(45), tokio::io::copy_bidirectional(&mut client, &mut server)).await;
    } else {
        let mut server = timeout(Duration::from_secs(15), TcpStream::connect(&ep.host_port))
            .await
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "http proxy timeout"))??;
        let mut fwd = format!("{first}\r\n");
        for l in lines {
            if l.is_empty() || l.to_ascii_lowercase().starts_with("proxy-authorization:") {
                continue;
            }
            fwd.push_str(l);
            fwd.push_str("\r\n");
        }
        if let Some(a) = &auth_hdr {
            fwd.push_str(&format!("Proxy-Authorization: {a}\r\n"));
        }
        fwd.push_str("\r\n");
        server.write_all(fwd.as_bytes()).await?;
        if buf.len() > head_end {
            server.write_all(&buf[head_end..]).await?;
        }
        let _ = timeout(Duration::from_secs(45), tokio::io::copy_bidirectional(&mut client, &mut server)).await;
    }
    Ok(())
}

async fn start_local_proxy_relay(raw_proxy: &str) -> Option<String> {
    let ep = parse_upstream_proxy(raw_proxy)?;
    let listener = TcpListener::bind("127.0.0.1:0").await.ok()?;
    let addr = listener.local_addr().ok()?;
    tokio::spawn(async move {
        loop {
            if let Ok((client, _)) = listener.accept().await {
                let ep2 = ep.clone();
                tokio::spawn(async move {
                    let _ = relay_conn(client, ep2).await;
                });
            }
        }
    });
    Some(format!("http://{addr}"))
}

/// Optional headless Chromium fallback ONLY for normal HTTP 200 JS SPA shells (`<div id="root"></div>`).
/// Strictly respects anti-bot boundaries: NEVER used on 403/429/CAPTCHA pages.
async fn fetch_spa_dom_via_chromium(url: &str, local_proxy: Option<&str>) -> Option<String> {
    let bin = ["/usr/local/bin/chromium", "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())?;
    let mut cmd = tokio::process::Command::new(bin);
    cmd.arg("--headless=new")
        .arg("--no-sandbox")
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage")
        .arg("--virtual-time-budget=3500")
        .arg("--dump-dom");
    if let Some(px) = local_proxy {
        cmd.arg(format!("--proxy-server={px}"));
    }
    cmd.arg(url);
    let out = timeout(Duration::from_secs(14), cmd.output()).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    let html = String::from_utf8_lossy(&out.stdout).into_owned();
    if html.len() > 200 { Some(html) } else { None }
}

fn canonical_domain(host: &str) -> String {
    let h = host.trim().to_ascii_lowercase();
    h.strip_prefix("www.").unwrap_or(&h).to_string()
}

fn normalize_seed_url(raw: &str) -> Option<String> {
    let t = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    if t.is_empty() {
        return None;
    }
    let with_scheme = if t.starts_with("http://") || t.starts_with("https://") {
        t.to_string()
    } else {
        format!("https://{t}")
    };
    let mut u = Url::parse(&with_scheme).ok()?;
    u.set_fragment(None);
    if u.host_str().is_none() {
        return None;
    }
    Some(u.to_string())
}

fn normalize_crawl_url(u: &Url) -> String {
    let mut clean = u.clone();
    clean.set_fragment(None);
    // Strip noisy tracking params so we don't crawl duplicate URLs
    let pairs: Vec<(String, String)> = clean
        .query_pairs()
        .filter(|(k, _)| {
            let kl = k.to_ascii_lowercase();
            !kl.starts_with("utm_")
                && !matches!(kl.as_str(), "fbclid" | "gclid" | "yclid" | "mc_cid" | "mc_eid" | "replytocom")
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    clean.set_query(None);
    if !pairs.is_empty() {
        let mut qp = clean.query_pairs_mut();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
    }
    let s = clean.to_string();
    if s.ends_with('/') && clean.path() != "/" {
        s.trim_end_matches('/').to_string()
    } else {
        s
    }
}

fn is_high_value_contact_url(u: &str) -> bool {
    let low = u.to_ascii_lowercase();
    [
        "lien-he", "lienhe", "contact", "gioi-thieu", "gioithieu", "about",
        "ve-chung-toi", "chi-nhanh", "he-thong", "showroom", "van-phong", "doi-tac",
    ]
    .iter()
    .any(|k| low.contains(k))
}

fn decode_basic_entities(s: &str) -> String {
    static DEC_ENT_RE: OnceLock<Regex> = OnceLock::new();
    static HEX_ENT_RE: OnceLock<Regex> = OnceLock::new();

    let dec_re = DEC_ENT_RE.get_or_init(|| Regex::new(r"&#(\d{2,6});").unwrap());
    let hex_re = HEX_ENT_RE.get_or_init(|| Regex::new(r"(?i)&#x([0-9a-f]{2,6});").unwrap());

    let step1 = dec_re.replace_all(s, |caps: &regex::Captures| {
        caps.get(1)
            .and_then(|m| m.as_str().parse::<u32>().ok())
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_else(|| caps[0].to_string())
    });
    let step2 = hex_re.replace_all(&step1, |caps: &regex::Captures| {
        caps.get(1)
            .and_then(|m| u32::from_str_radix(m.as_str(), 16).ok())
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_else(|| caps[0].to_string())
    });

    step2
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Rejects anti-bot / error / challenge pages so bogus text or server IPs NEVER pollute leads.
fn is_blocked_or_challenge_page(status: u16, title: &str, html_lower: &str) -> Option<&'static str> {
    if status == 403 || status == 429 || status == 503 {
        return Some("http_blocked");
    }
    if status >= 400 || status == 0 {
        return Some("http_error");
    }
    let tl = title.to_ascii_lowercase();
    if tl.contains("attention required! | cloudflare")
        || tl.contains("just a moment...")
        || tl.contains("verify you are human")
        || tl.contains("access denied")
        || tl.contains("ddos-guard")
        || html_lower.contains("cf-chl-bypass")
        || (html_lower.contains("cloudflare") && html_lower.contains("why have i been blocked"))
    {
        return Some("antibot_challenge");
    }
    None
}

fn normalize_vn_phone(raw: &str) -> Option<(String, bool)> {
    const MOBILE_PREFIXES: &[&str] = &[
        "032", "033", "034", "035", "036", "037", "038", "039",
        "052", "055", "056", "058", "059",
        "070", "076", "077", "078", "079",
        "081", "082", "083", "084", "085", "086", "087", "088", "089",
        "090", "091", "092", "093", "094", "096", "097", "098", "099",
    ];
    let mut d: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.starts_with("840") && d.len() == 12 {
        d = format!("0{}", &d[3..]);
    } else if d.starts_with("84") && (d.len() == 11 || d.len() == 12) {
        d = format!("0{}", &d[2..]);
    }
    if d.len() == 10 && MOBILE_PREFIXES.iter().any(|p| d.starts_with(p)) {
        // Reject trivial fake placeholder sequences like 0900000000 / 0912345678? Keep real numbers, only reject 7+ identical trailing digits
        let tail = &d[3..];
        if tail.chars().all(|c| c == '0') {
            return None;
        }
        return Some((d, true));
    }
    if d.starts_with("02") && (d.len() == 10 || d.len() == 11) {
        return Some((d, false));
    }
    if (d.starts_with("1800") || d.starts_with("1900")) && (8..=10).contains(&d.len()) {
        return Some((d, false));
    }
    None
}

struct ExtractedContacts {
    mobiles: Vec<String>,
    others: Vec<String>,
    emails: Vec<String>,
    tax_code: String,
    address: String,
    company_name: String,
    facebook: Vec<String>,
    zalo: Vec<String>,
}

fn extract_page_intelligence(html: &str, text: &str, page_title: &str, host: &str) -> ExtractedContacts {
    static IPV4_RE: OnceLock<Regex> = OnceLock::new();
    static MST_RE: OnceLock<Regex> = OnceLock::new();
    static BANK_RE: OnceLock<Regex> = OnceLock::new();
    static TEL_HREF_RE: OnceLock<Regex> = OnceLock::new();
    static MAILTO_RE: OnceLock<Regex> = OnceLock::new();
    static ZALO_RE: OnceLock<Regex> = OnceLock::new();
    static FB_RE: OnceLock<Regex> = OnceLock::new();
    static PHONE_CAND_RE: OnceLock<Regex> = OnceLock::new();
    static EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    static BAD_EMAIL_RE: OnceLock<Regex> = OnceLock::new();
    static ADDR_RE: OnceLock<Regex> = OnceLock::new();
    static OG_SITE_RE: OnceLock<Regex> = OnceLock::new();
    static JSONLD_RE: OnceLock<Regex> = OnceLock::new();

    let ipv4_re = IPV4_RE.get_or_init(|| Regex::new(r"\b\d{1,3}(?:\.\d{1,3}){3}\b").unwrap());
    let mst_re = MST_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:mã số thuế|ma so thue|\bmst\b|\bmsdn\b|số đkkd|gpkd|mã số doanh nghiệp)\s*[:.\-#]?\s*(\d{10}(?:\s*-\s*\d{3})?)").unwrap()
    });
    let bank_re = BANK_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:stk|số tk|số tài khoản|vietcombank|techcombank|bidv|vietinbank|mbbank|acb|vpbank|tpbank|agribank|sacombank)\s*[:.\-#]?\s*[\d\s.\-]{8,20}").unwrap()
    });
    let tel_href_re = TEL_HREF_RE.get_or_init(|| Regex::new(r#"(?i)href\s*=\s*["']tel:([^"'<>]+)["']"#).unwrap());
    let mailto_re = MAILTO_RE.get_or_init(|| Regex::new(r#"(?i)href\s*=\s*["']mailto:([^"'?<>]+)"#).unwrap());
    let zalo_re = ZALO_RE.get_or_init(|| Regex::new(r#"(?i)https?://(?:oa\.|id\.)?zalo\.me/[A-Za-z0-9._\-]+"#).unwrap());
    let fb_re = FB_RE.get_or_init(|| Regex::new(r#"(?i)https?://(?:www\.|m\.|web\.)?facebook\.com/[A-Za-z0-9.\-_/?=&%]+"#).unwrap());
    let phone_cand_re = PHONE_CAND_RE.get_or_init(|| {
        Regex::new(r"(?:\+?84|\(\+?84\)|0)(?:[\s.\-()]?\d){8,10}|(?:1800|1900)(?:[\s.\-]?\d){4,6}").unwrap()
    });
    let email_re = EMAIL_RE.get_or_init(|| Regex::new(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,12}").unwrap());
    let bad_email_re = BAD_EMAIL_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:@2x\.|@3x\.|\.png$|\.jpg$|\.jpeg$|\.webp$|\.svg$|\.gif$|\.css$|\.js$|sentry\.io|wixpress\.com|example\.com|yourdomain|email@)").unwrap()
    });
    let addr_re = ADDR_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:địa chỉ|trụ sở(?: chính)?|văn phòng|address|showroom)\s*[:\-]\s*([^|<>•\r\n]{12,180})").unwrap()
    });
    let og_site_re = OG_SITE_RE.get_or_init(|| {
        Regex::new(r#"(?i)<meta[^>]+property=["']og:site_name["'][^>]+content=["']([^"']{2,120})["']"#).unwrap()
    });
    let jsonld_re = JSONLD_RE.get_or_init(|| {
        Regex::new(r#"(?is)<script[^>]+type=["']application/ld\+json["'][^>]*>(.*?)</script>"#).unwrap()
    });

    let mut mobiles = BTreeSet::new();
    let mut others = BTreeSet::new();
    let mut emails = BTreeSet::new();
    let mut zalo = BTreeSet::new();
    let mut facebook = BTreeSet::new();
    let mut tax_code = String::new();
    let mut ld_address = String::new();
    let mut ld_company = String::new();

    let decoded_html = decode_basic_entities(html);
    let decoded_text = decode_basic_entities(text);

    // 1. Extract MST tax code first (and record it!)
    if let Some(cap) = mst_re.captures(&decoded_text) {
        if let Some(m) = cap.get(1) {
            tax_code = m.as_str().replace(' ', "");
        }
    }

    // 2. Harvest <a href="tel:..."> & <a href="mailto:..."> BEFORE tag stripping
    for cap in tel_href_re.captures_iter(&decoded_html) {
        if let Some(m) = cap.get(1) {
            if let Some((norm, is_mob)) = normalize_vn_phone(m.as_str()) {
                if norm != tax_code {
                    if is_mob { mobiles.insert(norm); } else { others.insert(norm); }
                }
            }
        }
    }
    for cap in mailto_re.captures_iter(&decoded_html) {
        if let Some(m) = cap.get(1) {
            let em = m.as_str().trim().to_ascii_lowercase();
            if email_re.is_match(&em) && !bad_email_re.is_match(&em) {
                emails.insert(em);
            }
        }
    }

    // 3. Harvest zalo.me (and phone embedded in zalo.me/<phone>!) + facebook.com
    for m in zalo_re.find_iter(&decoded_html) {
        let u = m.as_str().trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ')' | '\'' | '"')).to_string();
        if let Some(tail) = u.rsplit('/').next() {
            if let Some((norm, true)) = normalize_vn_phone(tail) {
                if norm != tax_code {
                    mobiles.insert(norm);
                }
            }
        }
        if zalo.len() < 6 {
            zalo.insert(u);
        }
    }
    for m in fb_re.find_iter(&decoded_html) {
        let u = m.as_str().trim_end_matches(|c| matches!(c, '.' | ',' | ';' | ')' | '\'' | '"')).to_string();
        let ul = u.to_ascii_lowercase();
        if !ul.contains("/sharer")
            && !ul.contains("/plugins")
            && !ul.contains("/dialog")
            && !ul.contains("facebook.com/tr")
            && !ul.contains("/share.php")
            && facebook.len() < 6
        {
            facebook.insert(u);
        }
    }

    // 4. Harvest JSON-LD Schema.org Organization / LocalBusiness
    for cap in jsonld_re.captures_iter(&decoded_html) {
        let raw_ld = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_ld) {
            collect_jsonld(&val, &mut mobiles, &mut others, &mut emails, &mut ld_address, &mut ld_company, &mut tax_code, bad_email_re);
        }
    }

    // 5. Scrub IPv4 addresses, MST, and Bank accounts from visible text BEFORE phone regex!
    let scrubbed = ipv4_re.replace_all(&decoded_text, " ");
    let scrubbed = mst_re.replace_all(&scrubbed, " ");
    let scrubbed = bank_re.replace_all(&scrubbed, " ");

    for m in phone_cand_re.find_iter(&scrubbed) {
        let prev_bad = scrubbed[..m.start()]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '.' || c == '/');
        let next_bad = scrubbed[m.end()..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit());
        if prev_bad || next_bad {
            continue;
        }
        if let Some((norm, is_mob)) = normalize_vn_phone(m.as_str()) {
            if norm != tax_code {
                if is_mob { mobiles.insert(norm); } else { others.insert(norm); }
            }
        }
    }

    for m in email_re.find_iter(&decoded_text) {
        let em = m.as_str().to_ascii_lowercase();
        if !bad_email_re.is_match(&em) {
            emails.insert(em);
        }
    }

    // 6. Address
    let mut address = if !ld_address.is_empty() {
        ld_address
    } else if let Some(c) = addr_re.captures(&decoded_text) {
        let mut a = c.get(1).map(|m| m.as_str()).unwrap_or("").trim().to_string();
        for cut in [" | ", " · ", " Điện thoại", " Hotline", " Email", " ĐT:", " Tel:", " Mã số thuế", " MST"] {
            if let Some(i) = a.find(cut) {
                a.truncate(i);
            }
        }
        a.trim().trim_end_matches([',', '.', ';', '-']).to_string()
    } else {
        String::new()
    };
    if address.chars().count() < 10 {
        address.clear();
    } else {
        address = address.chars().take(180).collect();
    }

    // 7. Clean Company / Brand Name
    let og_site = og_site_re
        .captures(&decoded_html)
        .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
        .unwrap_or_default();
    let company_name = if !ld_company.is_empty() && ld_company.chars().count() >= 3 {
        ld_company
    } else if !og_site.is_empty() && og_site.chars().count() >= 3 {
        og_site
    } else {
        clean_brand_from_title(page_title, host)
    };

    ExtractedContacts {
        mobiles: mobiles.into_iter().collect(),
        others: others.into_iter().collect(),
        emails: emails.into_iter().collect(),
        tax_code,
        address,
        company_name,
        facebook: facebook.into_iter().collect(),
        zalo: zalo.into_iter().collect(),
    }
}

fn collect_jsonld(
    v: &serde_json::Value,
    mobiles: &mut BTreeSet<String>,
    others: &mut BTreeSet<String>,
    emails: &mut BTreeSet<String>,
    addr: &mut String,
    comp: &mut String,
    tax: &mut String,
    bad_email: &Regex,
) {
    match v {
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_jsonld(item, mobiles, others, emails, addr, comp, tax, bad_email);
            }
        }
        serde_json::Value::Object(map) => {
            let ty = map.get("@type").and_then(|x| x.as_str()).unwrap_or("");
            if matches!(ty, "Organization" | "LocalBusiness" | "Corporation" | "Store" | "MedicalBusiness" | "EducationalOrganization")
                || map.contains_key("telephone")
            {
                if comp.is_empty() {
                    if let Some(n) = map.get("name").and_then(|x| x.as_str()) {
                        let nt = n.trim();
                        if (3..=100).contains(&nt.chars().count()) {
                            *comp = nt.to_string();
                        }
                    }
                }
                if let Some(tel) = map.get("telephone").and_then(|x| x.as_str()) {
                    if let Some((norm, is_mob)) = normalize_vn_phone(tel) {
                        if is_mob { mobiles.insert(norm); } else { others.insert(norm); }
                    }
                }
                if let Some(em) = map.get("email").and_then(|x| x.as_str()) {
                    let eml = em.trim().trim_start_matches("mailto:").to_ascii_lowercase();
                    if eml.contains('@') && !bad_email.is_match(&eml) {
                        emails.insert(eml);
                    }
                }
                if tax.is_empty() {
                    if let Some(t) = map.get("taxID").or_else(|| map.get("vatID")).and_then(|x| x.as_str()) {
                        let d: String = t.chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
                        if d.len() >= 10 {
                            *tax = d;
                        }
                    }
                }
                if addr.is_empty() {
                    if let Some(a) = map.get("address") {
                        if let Some(s) = a.as_str() {
                            if s.chars().count() >= 10 {
                                *addr = s.trim().to_string();
                            }
                        } else if let Some(am) = a.as_object() {
                            let parts: Vec<&str> = ["streetAddress", "addressLocality", "addressRegion"]
                                .iter()
                                .filter_map(|k| am.get(*k).and_then(|x| x.as_str()))
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .collect();
                            let joined = parts.join(", ");
                            if joined.chars().count() >= 10 {
                                *addr = joined;
                            }
                        }
                    }
                }
            }
            for sub in map.values() {
                collect_jsonld(sub, mobiles, others, emails, addr, comp, tax, bad_email);
            }
        }
        _ => {}
    }
}

fn clean_brand_from_title(title: &str, host: &str) -> String {
    let t = title.trim();
    if t.is_empty() {
        return host.to_string();
    }
    let parts: Vec<&str> = t.split(|c| c == '|' || c == '–' || c == '—').collect();
    if parts.len() >= 2 {
        let last = parts.last().unwrap().trim();
        if (3..=65).contains(&last.chars().count()) {
            return last.to_string();
        }
    }
    let dash_parts: Vec<&str> = t.split(" - ").collect();
    if dash_parts.len() >= 2 {
        let last = dash_parts.last().unwrap().trim();
        if (3..=65).contains(&last.chars().count()) {
            return last.to_string();
        }
    }
    t.chars().take(80).collect()
}

fn extract_links(base_url: &Url, html: &str, skip_ext: &[&str]) -> Vec<String> {
    static HREF_RE: OnceLock<Regex> = OnceLock::new();
    let href_re = HREF_RE.get_or_init(|| {
        Regex::new(r##"(?i)\bhref\s*=\s*(?:"([^"#<>]+)"|'([^'#<>]+)')"##).unwrap()
    });
    let mut out = Vec::new();
    for cap in href_re.captures_iter(html) {
        let raw = cap
            .get(1)
            .or_else(|| cap.get(2))
            .map(|m| m.as_str().trim())
            .unwrap_or("");
        if raw.is_empty() {
            continue;
        }
        let low_raw = raw.to_ascii_lowercase();
        if low_raw.starts_with("javascript:")
            || low_raw.starts_with("mailto:")
            || low_raw.starts_with("tel:")
            || low_raw.starts_with("data:")
            || low_raw.starts_with("whatsapp:")
            || low_raw.starts_with("viber:")
        {
            continue;
        }
        let decoded = raw.replace("&amp;", "&");
        if let Ok(joined) = base_url.join(&decoded) {
            if !matches!(joined.scheme(), "http" | "https") {
                continue;
            }
            let path_low = joined.path().to_ascii_lowercase();
            if skip_ext.iter().any(|ext| path_low.ends_with(ext)) {
                continue;
            }
            out.push(normalize_crawl_url(&joined));
        }
    }
    out
}

async fn discover_sitemap_urls(
    client: &reqwest::Client,
    seed_url: &str,
    allowed_domain: &str,
    limit: usize,
) -> Vec<String> {
    static LOC_RE: OnceLock<Regex> = OnceLock::new();
    let loc_re = LOC_RE.get_or_init(|| Regex::new(r"(?is)<loc>\s*(https?://[^<\s]+)\s*</loc>").unwrap());

    let Ok(u) = Url::parse(seed_url) else { return Vec::new() };
    let origin = format!("{}://{}", u.scheme(), u.host_str().unwrap_or(""));
    let mut found = Vec::new();
    let mut sub_sitemaps = Vec::new();

    for path in ["/sitemap.xml", "/sitemap_index.xml"] {
        let sm_url = format!("{origin}{path}");
        let Ok(resp) = timeout(Duration::from_secs(8), client.get(&sm_url).send()).await else { continue };
        let Ok(r) = resp else { continue };
        if !r.status().is_success() {
            continue;
        }
        let xml = r.text().await.unwrap_or_default();
        if !xml.contains("<loc>") {
            continue;
        }
        for cap in loc_re.captures_iter(&xml) {
            let loc = cap.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            if loc.ends_with(".xml") || loc.contains("sitemap") {
                if sub_sitemaps.len() < 2 {
                    sub_sitemaps.push(loc.to_string());
                }
            } else if let Ok(pu) = Url::parse(loc) {
                if pu.host_str().map(canonical_domain).as_deref() == Some(allowed_domain) {
                    found.push(normalize_crawl_url(&pu));
                    if found.len() >= limit {
                        break;
                    }
                }
            }
        }
        if !found.is_empty() || !sub_sitemaps.is_empty() {
            break;
        }
    }

    for sub in sub_sitemaps {
        if found.len() >= limit {
            break;
        }
        if let Ok(Ok(r)) = timeout(Duration::from_secs(8), client.get(&sub).send()).await {
            if r.status().is_success() {
                let xml = r.text().await.unwrap_or_default();
                for cap in loc_re.captures_iter(&xml) {
                    let loc = cap.get(1).map(|m| m.as_str().trim()).unwrap_or("");
                    if let Ok(pu) = Url::parse(loc) {
                        if pu.host_str().map(canonical_domain).as_deref() == Some(allowed_domain) {
                            found.push(normalize_crawl_url(&pu));
                            if found.len() >= limit {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    // Put contact/about URLs first!
    found.sort_by_key(|u| if is_high_value_contact_url(u) { 0 } else { 1 });
    found
}

fn arg_val(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn csv_escape(s: &str) -> String {
    let flat = s.replace("\r\n", " ").replace('\n', " ").replace('\r', " ");
    if flat.contains([',', '"']) {
        format!("\"{}\"", flat.replace('"', "\"\""))
    } else {
        flat
    }
}

fn aggregate_leads(pages: &[PageRec]) -> Vec<WebLead> {
    let mut map: BTreeMap<String, WebLead> = BTreeMap::new();
    for p in pages {
        if p.status >= 400 || p.status == 0 || !p.note.is_empty() {
            continue;
        }
        let has_any = !p.mobiles.is_empty()
            || !p.others.is_empty()
            || !p.emails.is_empty()
            || !p.zalo.is_empty()
            || !p.facebook.is_empty()
            || !p.tax_code.is_empty();
        if !has_any {
            continue;
        }
        let dom = Url::parse(&p.url)
            .ok()
            .and_then(|u| u.host_str().map(canonical_domain))
            .unwrap_or_else(|| p.url.clone());

        // For directory portals (e.g. masothue / yellowpages / topcv / listing pages), key by first mobile/tax_code/path if multiple distinct companies exist on same domain!
        let is_directory_host = [
            "trangvangvietnam.com", "masothue.com", "hosocongty.vn", "thongtincongty.com",
            "topcv.vn", "itviec.com", "vietnamworks.com", "foody.vn", "oto.com.vn",
        ]
        .iter()
        .any(|d| dom.ends_with(d));
        let key = if is_directory_host && p.depth > 0 {
            if !p.tax_code.is_empty() {
                format!("{dom}::mst:{}", p.tax_code)
            } else if let Some(m0) = p.mobiles.first() {
                format!("{dom}::mob:{m0}")
            } else {
                format!("{dom}::url:{}", p.url)
            }
        } else {
            dom.clone()
        };

        let entry = map.entry(key).or_insert_with(|| WebLead {
            domain: dom.clone(),
            company_name: p.company_name.clone(),
            source_url: p.url.clone(),
            ..Default::default()
        });
        entry.pages_matched += 1;
        if is_high_value_contact_url(&p.url) {
            entry.source_url = p.url.clone();
        }
        if (entry.company_name.is_empty() || entry.company_name == dom || entry.company_name.to_lowercase().starts_with("liên hệ") || entry.company_name.to_lowercase().starts_with("contact"))
            && !p.company_name.is_empty()
            && !p.company_name.to_lowercase().starts_with("liên hệ")
        {
            entry.company_name = p.company_name.clone();
        }
        for m in &p.mobiles {
            if !entry.mobiles.contains(m) {
                entry.mobiles.push(m.clone());
            }
        }
        for o in &p.others {
            if !entry.others.contains(o) {
                entry.others.push(o.clone());
            }
        }
        for e in &p.emails {
            if !entry.emails.contains(e) {
                entry.emails.push(e.clone());
            }
        }
        for f in &p.facebook {
            if !entry.facebook.contains(f) && entry.facebook.len() < 5 {
                entry.facebook.push(f.clone());
            }
        }
        for z in &p.zalo {
            if !entry.zalo.contains(z) && entry.zalo.len() < 5 {
                entry.zalo.push(z.clone());
            }
        }
        if entry.tax_code.is_empty() && !p.tax_code.is_empty() {
            entry.tax_code = p.tax_code.clone();
        }
        if (entry.address.is_empty() || is_high_value_contact_url(&p.url)) && !p.address.is_empty() {
            entry.address = p.address.clone();
        }
        if entry.zalo_link.is_empty() {
            if let Some(z0) = entry.zalo.first() {
                entry.zalo_link = z0.clone();
            } else if let Some(m0) = entry.mobiles.first() {
                entry.zalo_link = format!("https://zalo.me/{m0}");
            }
        }
    }

    let mut list: Vec<WebLead> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.mobiles
            .len()
            .cmp(&a.mobiles.len())
            .then_with(|| b.emails.len().cmp(&a.emails.len()))
            .then_with(|| b.others.len().cmp(&a.others.len()))
    });
    list
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let raw_url_arg = arg_val(&args, "--url").unwrap_or_default();
    let urls_file = arg_val(&args, "--urls-file").unwrap_or_default();
    let max_pages: usize = arg_val(&args, "--max-pages")
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
        .clamp(1, 5000);
    let max_depth: usize = arg_val(&args, "--depth")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2)
        .min(6);
    let delay_ms: u64 = arg_val(&args, "--delay-ms")
        .and_then(|v| v.parse().ok())
        .unwrap_or(180);
    let use_sitemap: bool = arg_val(&args, "--sitemap")
        .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let render_js: bool = arg_val(&args, "--render-js")
        .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let proxy_arg = arg_val(&args, "--proxy").unwrap_or_default();
    let out_dir = arg_val(&args, "--out").unwrap_or_else(|| "web-out".into());
    std::fs::create_dir_all(&out_dir).expect("tạo thư mục out");

    let mut raw_seeds = Vec::new();
    for part in raw_url_arg.split(|c: char| c == '\n' || c == '\r' || c == ',' || c == ';' || c.is_whitespace()) {
        if let Some(u) = normalize_seed_url(part) {
            if !raw_seeds.contains(&u) {
                raw_seeds.push(u);
            }
        }
    }
    if !urls_file.is_empty() {
        if let Ok(content) = std::fs::read_to_string(&urls_file) {
            for line in content.lines() {
                if let Some(u) = normalize_seed_url(line) {
                    if !raw_seeds.contains(&u) {
                        raw_seeds.push(u);
                    }
                }
            }
        }
    }
    if raw_seeds.is_empty() {
        eprintln!("[lỗi] Thiếu địa chỉ website hợp lệ (--url)");
        std::process::exit(2);
    }

    let local_proxy = if !proxy_arg.trim().is_empty() {
        let lp = start_local_proxy_relay(&proxy_arg).await;
        if lp.is_some() {
            println!("[web] Đang chạy qua Proxy dân cư (đã ẩn thông tin xác thực)");
        }
        lp
    } else {
        None
    };

    let mut client_builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .default_headers({
            let mut h = reqwest::header::HeaderMap::new();
            h.insert("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8".parse().unwrap());
            h.insert("Accept-Language", "vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7".parse().unwrap());
            h
        })
        .cookie_store(true)
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::limited(8));

    if let Some(ref lp) = local_proxy {
        if let Ok(px) = reqwest::Proxy::all(lp) {
            client_builder = client_builder.proxy(px);
        }
    }
    let client = client_builder.build().expect("http client");

    let title_re = Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap();
    let tag_re = Regex::new(
        r"(?is)<script[^>]*>.*?</script>|<style[^>]*>.*?</style>|<noscript[^>]*>.*?</noscript>|<svg[^>]*>.*?</svg>|<!--.*?-->|<[^>]+>",
    )
    .unwrap();
    let skip_ext = [
        ".jpg", ".jpeg", ".png", ".gif", ".webp", ".svg", ".pdf", ".zip", ".rar",
        ".mp4", ".mp3", ".css", ".js", ".ico", ".xml", ".woff", ".woff2", ".ttf", ".eot",
    ];

    let mut allowed_domains: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    let mut seen: HashSet<String> = HashSet::new();

    for seed in &raw_seeds {
        if let Ok(u) = Url::parse(seed) {
            if let Some(h) = u.host_str() {
                allowed_domains.insert(canonical_domain(h));
            }
            let norm = normalize_crawl_url(&u);
            if seen.insert(norm.clone()) {
                queue.push_back((norm, 0));
            }
        }
    }

    let t0 = Instant::now();
    println!(
        "[web] Bắt đầu cào {} website gốc · trần {max_pages} trang · độ sâu {max_depth}",
        raw_seeds.len()
    );

    // Seed high-value pages from sitemap.xml if enabled
    if use_sitemap && max_depth > 0 {
        for seed in &raw_seeds {
            if let Ok(u) = Url::parse(seed) {
                if let Some(h) = u.host_str() {
                    let dom = canonical_domain(h);
                    let sm_urls = discover_sitemap_urls(&client, seed, &dom, max_pages.min(80)).await;
                    let mut added_sm = 0usize;
                    for su in sm_urls {
                        if seen.insert(su.clone()) {
                            if is_high_value_contact_url(&su) {
                                queue.push_front((su, 1));
                            } else {
                                queue.push_back((su, 1));
                            }
                            added_sm += 1;
                        }
                    }
                    if added_sm > 0 {
                        println!("[web] Sitemap {dom}: nạp thêm {added_sm} URL nội bộ (ưu tiên trang Liên hệ/Giới thiệu)");
                    }
                }
            }
        }
    }

    let mut jsonl = std::fs::File::create(format!("{out_dir}/pages.jsonl")).expect("pages.jsonl");
    let mut pages_csv = String::from(
        "\u{feff}url,status,company_name,title,phones,mobiles,others,emails,tax_code,address,facebook,zalo,links_found,depth,note\n",
    );
    let mut all_pages: Vec<PageRec> = Vec::new();
    let mut count = 0usize;
    let mut pages_ok = 0usize;
    let mut pages_blocked = 0usize;
    let mut with_phone = 0usize;
    let mut with_mobile = 0usize;
    let mut with_email = 0usize;
    let mut with_address = 0usize;
    let mut with_facebook = 0usize;
    let mut spa_renders = 0usize;

    while let Some((url, depth)) = queue.pop_front() {
        if count >= max_pages {
            break;
        }
        let resp = client.get(&url).send().await;
        let (status, final_url, mut html) = match resp {
            Ok(r) => {
                let s = r.status().as_u16();
                let fu = r.url().clone();
                if let Some(fh) = fu.host_str() {
                    // Follow legitimate root redirect (e.g. short domain -> main brand domain on seed depth 0)
                    if depth == 0 {
                        allowed_domains.insert(canonical_domain(fh));
                    }
                }
                let ct = r
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !ct.contains("html") && !ct.is_empty() {
                    (s, fu, String::new())
                } else {
                    (s, fu, r.text().await.unwrap_or_default())
                }
            }
            Err(_) => {
                let Ok(fu) = Url::parse(&url) else { continue };
                (0, fu, String::new())
            }
        };

        let mut title = title_re
            .captures(&html)
            .and_then(|c| c.get(1).map(|m| decode_basic_entities(m.as_str()).split_whitespace().collect::<Vec<_>>().join(" ")))
            .unwrap_or_default();
        let html_lower = html.to_ascii_lowercase();

        // Check if page is HTTP error or anti-bot challenge BEFORE extracting anything
        if let Some(block_reason) = is_blocked_or_challenge_page(status, &title, &html_lower) {
            pages_blocked += 1;
            let rec = PageRec {
                url: url.clone(),
                status,
                title: title.chars().take(180).collect(),
                company_name: String::new(),
                phones: vec![],
                mobiles: vec![],
                others: vec![],
                emails: vec![],
                tax_code: String::new(),
                address: String::new(),
                facebook: vec![],
                zalo: vec![],
                links_found: 0,
                text_excerpt: String::new(),
                depth,
                note: block_reason.to_string(),
            };
            let _ = writeln!(jsonl, "{}", serde_json::to_string(&rec).unwrap_or_default());
            pages_csv.push_str(&format!(
                "{},{},{},{},,,,,,,,,0,{},{}\n",
                csv_escape(&rec.url),
                rec.status,
                csv_escape(&rec.company_name),
                csv_escape(&rec.title),
                rec.depth,
                csv_escape(&rec.note)
            ));
            all_pages.push(rec);
            count += 1;
            continue;
        }

        // Optional SPA JS render fallback for HTTP 200 empty shells (<div id="root"></div>)
        let prelim_text: String = tag_re.replace_all(&html, " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let looks_like_spa_shell = status == 200
            && prelim_text.chars().count() < 160
            && (html_lower.contains("id=\"root\"")
                || html_lower.contains("id=\"__next\"")
                || html_lower.contains("id=\"app\""));
        if render_js && looks_like_spa_shell && spa_renders < 12 {
            if let Some(rendered) = fetch_spa_dom_via_chromium(&url, local_proxy.as_deref()).await {
                spa_renders += 1;
                html = rendered;
                title = title_re
                    .captures(&html)
                    .and_then(|c| c.get(1).map(|m| decode_basic_entities(m.as_str()).split_whitespace().collect::<Vec<_>>().join(" ")))
                    .unwrap_or(title);
            }
        }

        pages_ok += 1;
        let text: String = tag_re
            .replace_all(&html, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let host = final_url.host_str().map(canonical_domain).unwrap_or_default();
        let intel = extract_page_intelligence(&html, &text, &title, &host);

        let mut phones = intel.mobiles.clone();
        phones.extend(intel.others.iter().cloned());

        let links = extract_links(&final_url, &html, &skip_ext);
        let links_found = links.len();
        if depth < max_depth {
            for l in &links {
                if let Ok(lu) = Url::parse(l) {
                    let ldom = lu.host_str().map(canonical_domain).unwrap_or_default();
                    if allowed_domains.contains(&ldom) && seen.insert(l.clone()) {
                        if is_high_value_contact_url(l) {
                            queue.push_front((l.clone(), depth + 1));
                        } else {
                            queue.push_back((l.clone(), depth + 1));
                        }
                    }
                }
            }
        }

        if !phones.is_empty() {
            with_phone += 1;
        }
        if !intel.mobiles.is_empty() {
            with_mobile += 1;
        }
        if !intel.emails.is_empty() {
            with_email += 1;
        }
        if !intel.address.is_empty() {
            with_address += 1;
        }
        if !intel.facebook.is_empty() {
            with_facebook += 1;
        }

        let rec = PageRec {
            url: final_url.to_string(),
            status,
            title: title.chars().take(200).collect(),
            company_name: intel.company_name,
            phones,
            mobiles: intel.mobiles,
            others: intel.others,
            emails: intel.emails,
            tax_code: intel.tax_code,
            address: intel.address,
            facebook: intel.facebook,
            zalo: intel.zalo,
            links_found,
            text_excerpt: text.chars().take(450).collect(),
            depth,
            note: String::new(),
        };
        let _ = writeln!(jsonl, "{}", serde_json::to_string(&rec).unwrap_or_default());
        pages_csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&rec.url),
            rec.status,
            csv_escape(&rec.company_name),
            csv_escape(&rec.title),
            csv_escape(&rec.phones.join(" ")),
            csv_escape(&rec.mobiles.join(" ")),
            csv_escape(&rec.others.join(" ")),
            csv_escape(&rec.emails.join(" ")),
            csv_escape(&rec.tax_code),
            csv_escape(&rec.address),
            csv_escape(&rec.facebook.join(" ")),
            csv_escape(&rec.zalo.join(" ")),
            rec.links_found,
            rec.depth,
            csv_escape(&rec.note),
        ));
        all_pages.push(rec);
        count += 1;

        if count % 10 == 0 || count == 1 {
            let rate = count as f64 / t0.elapsed().as_secs_f64().max(0.5) * 60.0;
            println!(
                "[web] {count}/{max_pages} trang (OK {pages_ok}) · hàng chờ {} · ~{rate:.0} trang/phút",
                queue.len()
            );
        }
        if delay_ms > 0 && !queue.is_empty() {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }

    // Build deduplicated B2B Leads output (leads.csv + leads.jsonl)
    let leads = aggregate_leads(&all_pages);
    let mut leads_jsonl = String::new();
    let mut leads_csv = String::from(
        "\u{feff}STT,Tên Công ty / Website,Domain,SĐT Di động / Zalo,Link Chat Zalo,Hotline / Máy bàn,Email,Mã số thuế,Địa chỉ,Facebook,Zalo OA / Link,Trang nguồn,Số trang khớp\n",
    );
    let mut uniq_mob = BTreeSet::new();
    let mut uniq_email = BTreeSet::new();
    for (i, l) in leads.iter().enumerate() {
        for m in &l.mobiles {
            uniq_mob.insert(m.clone());
        }
        for e in &l.emails {
            uniq_email.insert(e.clone());
        }
        if let Ok(line) = serde_json::to_string(l) {
            leads_jsonl.push_str(&line);
            leads_jsonl.push('\n');
        }
        let mob_cell = if l.mobiles.is_empty() {
            String::new()
        } else {
            format!("'{}", l.mobiles.join(", "))
        };
        let oth_cell = if l.others.is_empty() {
            String::new()
        } else {
            format!("'{}", l.others.join(", "))
        };
        leads_csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            i + 1,
            csv_escape(&l.company_name),
            csv_escape(&l.domain),
            csv_escape(&mob_cell),
            csv_escape(&l.zalo_link),
            csv_escape(&oth_cell),
            csv_escape(&l.emails.join(", ")),
            csv_escape(&l.tax_code),
            csv_escape(&l.address),
            csv_escape(&l.facebook.join(" ")),
            csv_escape(&l.zalo.join(" ")),
            csv_escape(&l.source_url),
            l.pages_matched,
        ));
    }

    std::fs::write(format!("{out_dir}/pages.csv"), pages_csv).expect("pages.csv");
    std::fs::write(format!("{out_dir}/leads.csv"), leads_csv).expect("leads.csv");
    std::fs::write(format!("{out_dir}/leads.jsonl"), leads_jsonl).expect("leads.jsonl");

    let summary = serde_json::json!({
        "start_url": raw_seeds.join(", "),
        "seeds_count": raw_seeds.len(),
        "pages": count,
        "pages_ok": pages_ok,
        "pages_blocked": pages_blocked,
        "leads_count": leads.len(),
        "unique_mobiles": uniq_mob.len(),
        "unique_emails": uniq_email.len(),
        "pages_with_phone": with_phone,
        "pages_with_mobile": with_mobile,
        "pages_with_email": with_email,
        "pages_with_address": with_address,
        "pages_with_facebook": with_facebook,
        "seconds": t0.elapsed().as_secs(),
        "out_dir": out_dir
    });
    std::fs::write(
        format!("{out_dir}/summary.json"),
        serde_json::to_string_pretty(&summary).unwrap_or_default(),
    )
    .expect("summary");

    println!(
        "[XONG] {count} trang (OK {pages_ok}, chặn {pages_blocked}) → {} ĐƠN VỊ/LEAD SẠCH ({} SĐT di động, {} email) · {with_phone} trang có SĐT · {with_address} có địa chỉ · {} giây → {out_dir}",
        leads.len(),
        uniq_mob.len(),
        uniq_email.len(),
        t0.elapsed().as_secs()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_extracts_ipv4_or_mst_as_mobile_phone_and_reads_tel_mailto_jsonld() {
        let html = r#"
        <html><head>
          <title>Liên hệ - Công ty TNHH Giải Pháp Số ABC</title>
          <meta property="og:site_name" content="Công ty TNHH Giải Pháp Số ABC">
          <script type="application/ld+json">
          {"@type":"Organization","name":"Công ty TNHH Giải Pháp Số ABC","telephone":"+84 912 345 678","email":"ceo@abc.vn"}
          </script>
        </head><body>
          <p>Your IP: 103.77.243.252 | MST: 0312345678 | STK Vietcombank: 0901112223</p>
          <a href="tel:0987.654.321">Gọi ngay</a>
          <a href="mailto:sales@abc.vn?subject=Quote">Email</a>
          <a href="https://zalo.me/0977888999">Chat Zalo</a>
          <p>Địa chỉ: Tầng 5, 123 Nguyễn Trãi, Quận Thanh Xuân, Hà Nội | Hotline: 1900 636 467</p>
        </body></html>
        "#;
        let text = "Your IP: 103.77.243.252 | MST: 0312345678 | STK Vietcombank: 0901112223 Gọi ngay Email Chat Zalo Địa chỉ: Tầng 5, 123 Nguyễn Trãi, Quận Thanh Xuân, Hà Nội | Hotline: 1900 636 467";
        let intel = extract_page_intelligence(html, text, "Liên hệ - Công ty TNHH Giải Pháp Số ABC", "abc.vn");

        assert!(!intel.mobiles.contains(&"0377243252".to_string()), "leaked IPv4 as mobile!");
        assert!(!intel.mobiles.contains(&"0312345678".to_string()), "leaked MST as mobile!");
        assert!(!intel.mobiles.contains(&"0901112223".to_string()), "leaked bank STK as mobile!");
        assert!(intel.mobiles.contains(&"0912345678".to_string()));
        assert!(intel.mobiles.contains(&"0987654321".to_string()));
        assert!(intel.mobiles.contains(&"0977888999".to_string()));
        assert!(intel.others.contains(&"1900636467".to_string()));
        assert!(intel.emails.contains(&"ceo@abc.vn".to_string()));
        assert!(intel.emails.contains(&"sales@abc.vn".to_string()));
        assert_eq!(intel.tax_code, "0312345678");
        assert!(intel.address.contains("123 Nguyễn Trãi"));
    }

    #[test]
    fn canonical_domain_treats_www_and_bare_equally_and_resolves_relative_links() {
        assert_eq!(canonical_domain("www.trangvangvietnam.com"), canonical_domain("trangvangvietnam.com"));
        let base = Url::parse("https://www.example.vn/danh-muc/thiet-bi.html").unwrap();
        let html = r#"<a href='cong-ty-a.html'>A</a> <a href="/lien-he?utm_source=fb">LH</a>"#;
        let links = extract_links(&base, html, &[".jpg"]);
        assert!(links.contains(&"https://www.example.vn/danh-muc/cong-ty-a.html".to_string()));
        assert!(links.contains(&"https://www.example.vn/lien-he".to_string()));
    }

    #[test]
    fn detects_cloudflare_block_page() {
        assert_eq!(
            is_blocked_or_challenge_page(403, "Attention Required! | Cloudflare", "sorry, you have been blocked"),
            Some("http_blocked")
        );
        assert_eq!(is_blocked_or_challenge_page(200, "Trang chủ Công ty ABC", "<p>Xin chào</p>"), None);
    }
}
