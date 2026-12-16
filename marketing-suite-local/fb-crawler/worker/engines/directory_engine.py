"""Directory-listing engine (HeyBay-Web v2) — plain HTTP + parsing.

Fetches a public directory / toplist page (Google-Maps-style listings,
toplist articles, association directories) and extracts candidate
companies: the heading of each listing block plus the VN mobile numbers
and the company website found inside that block.

Only blocks that contain at least one personal mobile number
(0[35789]xxxxxxxx) are returned — landlines and 1900/1800 hotlines are
dropped here, matching the HeyBay data standard.
"""
from __future__ import annotations

import html as _html
import re
from urllib.parse import urlparse

USER_AGENT = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
              "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
BROWSER_HEADERS = {"User-Agent": USER_AGENT,
                   "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                   "Accept-Language": "vi-VN,vi;q=0.9,en;q=0.5"}

_MOBILE = re.compile(r"(?:\+?84|0)\d[\d\s.\-]{7,13}\d")
_HEADING = re.compile(r"<h[234][^>]*>(.*?)</h[234]>", re.S | re.I)
_TAG = re.compile(r"<[^>]+>")
_HREF = re.compile(r'href="(https?://[^"]+)"', re.I)
_SKIP_NAME = re.compile(r"(top\s*\d|ket luan|tong ket|cau hoi|faq|chon the nao|muc luc|"
                        r"danh muc|lien he chung toi|bai viet|doc tiep|xem them|gioi thieu chung|"
                        r"^(neu|khi|de|cac|nhung|tai sao|vi sao|luu y|trong|voi|theo)\b|"
                        r"\s(hoac|thi|la|se|duoc|khong)\s)",
                        re.I)
_SOCIAL = ("facebook.com", "zalo.me", "youtube.com", "instagram.com", "tiktok.com",
           "google.", "shopee", "lazada", "tiki.vn", "sendo")


def _clean(html_fragment: str) -> str:
    txt = _TAG.sub(" ", _html.unescape(html_fragment))
    txt = (txt.replace("&amp;", "&").replace("&nbsp;", " ")
           .replace("&#39;", "'").replace("&quot;", '"'))
    return re.sub(r"\s+", " ", txt).strip()


def _norm_phone(raw: str) -> str:
    d = re.sub(r"\D", "", raw)
    if d.startswith("84") and len(d) == 11:
        d = "0" + d[2:]
    return d


def fetch_directory(url: str, timeout: float = 30.0) -> dict:
    try:
        from curl_cffi import requests as cffi_requests
        resp = cffi_requests.get(url, headers=BROWSER_HEADERS, impersonate="chrome",
                                 timeout=timeout, allow_redirects=True)
        resp.raise_for_status()
        html = resp.text
    except ImportError:
        import httpx
        with httpx.Client(headers=BROWSER_HEADERS, follow_redirects=True, timeout=timeout) as client:
            resp = client.get(url)
            resp.raise_for_status()
            html = resp.text
    except Exception as e:
        return {"status": "error", "error": str(e)[:200], "candidates": []}

    host = urlparse(url).netloc.lower().replace("www.", "")
    heads = [(m.start(), m.end(), _clean(m.group(1))) for m in _HEADING.finditer(html)]
    candidates: list[dict] = []
    seen: set[str] = set()
    for idx, (start, end, name) in enumerate(heads):
        block_end = heads[idx + 1][0] if idx + 1 < len(heads) else len(html)
        block = html[end:block_end]
        if not name or len(name) < 3 or len(name) > 90:
            continue
        if _SKIP_NAME.search(name):
            continue
        phones = sorted({_norm_phone(m.group(0)) for m in _MOBILE.finditer(_clean(block))})
        phones = [p for p in phones if re.fullmatch(r"0[35789]\d{8}", p)]
        if not phones or len(phones) > 3:
            continue
        website = ""
        for href in _HREF.findall(block):
            h = urlparse(href).netloc.lower().replace("www.", "")
            if h and h != host and not any(s in h for s in _SOCIAL):
                website = href
                break
        k = re.sub(r"[^a-z0-9]", "", name.lower())
        if k in seen:
            continue
        seen.add(k)
        area = ""
        am = re.search(r"·\s*(Nha Trang|Đà Lạt|Đà Nẵng|Hội An|Mũi Né|Phú Quốc|"
                       r"TP\. Hồ Chí Minh|Hà Nội|Huế|Cần Thơ|Hải Phòng|Vũng Tàu)",
                       _clean(block)[:300])
        if am:
            area = am.group(1)
        candidates.append({"company_name": name, "phones": phones,
                           "website": website, "source_url": url, "area": area})
        if len(candidates) >= 40:
            break
    if len(candidates) < 3:
        # Fallback for blog-style toplists: scan the whole text; for each
        # mobile, take the nearest preceding company-like fragment.
        text = _clean(html)
        kw = re.compile(r"(Travel|Tour|Tourist|Công ty|Trung tâm|Du lịch|Du học|"
                        r"Visa|Định cư|Group|Hotel|Resort|Education|International)", re.I)
        have = {p for c in candidates for p in c["phones"]}
        for m in _MOBILE.finditer(text):
            phone = _norm_phone(m.group(0))
            if not re.fullmatch(r"0[35789]\d{8}", phone) or phone in have:
                continue
            window = text[max(0, m.start() - 700):m.start()]
            frags = re.split(r"[|•·▪◆►\n\r]|\s{2,}|(?<=[.!?])\s+", window)
            name = ""
            for frag in reversed(frags):
                frag = frag.strip(" -–—:;,.")
                if 4 <= len(frag) <= 70 and kw.search(frag) and not _SKIP_NAME.search(frag):
                    name = frag
                    break
            if not name:
                continue
            k = re.sub(r"[^a-z0-9]", "", name.lower())
            if k in seen:
                continue
            seen.add(k)
            have.add(phone)
            candidates.append({"company_name": name, "phones": [phone],
                               "website": "", "source_url": url})
            if len(candidates) >= 40:
                break
    return {"status": "ok", "candidates": candidates}
