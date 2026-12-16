"""Company-registry engine (Workflow C) — plain HTTP + parsing.

Targets public listing pages in the masothue.com / doanhnghiepmoi.vn
style: pages that list newly-registered companies with a tax code (MST),
founding date, address and representative. Selectors are deliberately
tolerant (structure varies per site and over time): we look for tax-code
patterns and date patterns near company-name links rather than brittle
CSS paths.

Registry data has NO phone/email by design — contacts come from the
enrichment step (enrich_engine.py), public sources only.
"""
from __future__ import annotations

import re
from typing import Optional
from urllib.parse import quote_plus, urljoin, urlparse

import httpx

from ..filters import parse_date

DEFAULT_LISTING_URL = "https://masothue.com/tra-cuu-ma-so-thue-doanh-nghiep-moi-thanh-lap"
USER_AGENT = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
              "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
BROWSER_HEADERS = {"User-Agent": USER_AGENT, "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", "Accept-Language": "vi-VN,vi;q=0.9,en;q=0.5"}

_TAX_IN_TEXT = re.compile(r"\b(\d{10}(?:-\d{3})?)\b")
_DATE_IN_TEXT = re.compile(r"\b(\d{1,2}/\d{1,2}/\d{4}|\d{4}-\d{2}-\d{2})\b")


def fetch_listing_html(url: str, timeout: float = 30.0) -> str:
    # masothue.com (Cloudflare) fingerprints the TLS handshake: plain httpx
    # gets 403 even with a browser UA, curl from the same host gets 200.
    # curl_cffi with Chrome impersonation passes; httpx stays as fallback.
    # Every fetch passes the per-domain throttle + circuit breaker first:
    # burst crawling got this IP flagged on 2026-11-21 (see throttle.py).
    from . import throttle
    throttle.guard(url)
    try:
        from curl_cffi import requests as cffi_requests
        resp = cffi_requests.get(url, headers=BROWSER_HEADERS, impersonate="chrome",
                                 timeout=timeout, allow_redirects=True)
        throttle.note(url, resp.status_code)
        resp.raise_for_status()
        return resp.text
    except ImportError:
        with httpx.Client(headers=BROWSER_HEADERS, follow_redirects=True,
                          timeout=timeout) as client:
            resp = client.get(url)
            throttle.note(url, resp.status_code)
            resp.raise_for_status()
            return resp.text


_MST_ITEM = re.compile(r"^/(\d{10})-")


def _parse_masothue_items(soup, source_url: str) -> list[dict]:
    """masothue.com listing items: <div data-prefetch="/<mst>-<slug>"> with
    h3>a name, 'Mã số thuế' + 'Người đại diện' links and an <address>."""
    companies: list[dict] = []
    seen_tax: set[str] = set()
    for div in soup.find_all("div", attrs={"data-prefetch": True}):
        m = _MST_ITEM.match(div.get("data-prefetch", ""))
        if not m:
            continue
        tax = m.group(1)
        if tax in seen_tax:
            continue
        name_a = div.find("h3")
        name_a = name_a.find("a") if name_a else None
        name = name_a.get_text(" ", strip=True) if name_a else ""
        if len(name) < 4:
            continue
        rep = ""
        em = div.find("em")
        if em:
            rep_a = em.find("a")
            rep = (rep_a.get_text(" ", strip=True) if rep_a
                   else em.get_text(" ", strip=True))
        addr_tag = div.find("address")
        address = addr_tag.get_text(" ", strip=True) if addr_tag else ""
        seen_tax.add(tax)
        companies.append({
            "company_name": name,
            "tax_code": tax,
            "founded_date": "",
            "legal_rep": rep,
            "address": address,
            "province": "",
            "industries": [],
            "capital": "",
            "status": "Đang hoạt động",
            "source_url": urljoin(source_url, div.get("data-prefetch", "")),
            "raw_text": div.get_text(" ", strip=True)[:500],
        })
    return companies


def parse_detail_html(html: str) -> dict:
    """masothue detail page: pull founding date ('Ngày hoạt động' /
    'Ngày thành lập' / 'Ngày cấp giấy phép') from the info table text."""
    from bs4 import BeautifulSoup
    soup = BeautifulSoup(html or "", "html.parser")
    text = soup.get_text(" ", strip=True)
    out: dict = {}
    for label in ("Ngày hoạt động", "Ngày thành lập", "Ngày cấp"):
        m = re.search(re.escape(label) + r"\s*:?\s*(\d{1,2}/\d{1,2}/\d{4}|\d{4}-\d{2}-\d{2})", text)
        if m:
            d = parse_date(m.group(1))
            if d:
                out["founded_date"] = d.isoformat()
                break
    return out


def parse_listing_html(html: str, source_url: str = "") -> list[dict]:
    """Extract company records from a listing page's HTML."""
    from bs4 import BeautifulSoup
    soup = BeautifulSoup(html or "", "html.parser")
    companies: list[dict] = []
    seen_tax: set[str] = set()

    # Strategy 0: masothue.com structured items (verified live 2026-11-20).
    companies = _parse_masothue_items(soup, source_url)
    if companies:
        return companies

    # Strategy 0.5: ctymoi.com — province firehose pages whose company
    # anchors are /<mst>-<slug>. The generic pass below also catches the
    # site's own hotline/skip links (10-digit numbers in their hrefs get
    # mistaken for tax codes), so ctymoi gets a strict gate: only
    # company-form names pass. Verified live 2026-11-21.
    if "ctymoi.com" in (source_url or ""):
        prov = ""
        try:
            prov = [p for p in urlparse(source_url).path.split("/") if p][0]
        except Exception:
            pass
        out: list[dict] = []
        for a in soup.find_all("a", href=True):
            m = re.match(r"^/(\d{10})-[a-z0-9-]+$", a.get("href", ""))
            if not m or m.group(1) in seen_tax:
                continue
            name = a.get_text(" ", strip=True)
            up = name.upper()
            if len(name) < 10 or not any(k in up for k in (
                    "CÔNG TY", "DOANH NGHIỆP", "HỘ KINH DOANH",
                    "HỢP TÁC XÃ", "CHI NHÁNH", "VĂN PHÒNG ĐẠI DIỆN")):
                continue
            seen_tax.add(m.group(1))
            out.append({
                "company_name": name, "tax_code": m.group(1),
                "founded_date": "", "legal_rep": "", "address": "",
                "province": prov, "industries": [], "capital": "",
                "status": "Đang hoạt động",
                "source_url": urljoin(source_url, a.get("href", "")),
                "raw_text": name})
        if out:
            return out

    # Strategy 1: anchors whose href or text carries a tax code.
    # Junk guard (2026-11-21, from the multi-source survey): skip-links
    # ("Chuyen den noi dung") and product/blog anchors pick up a tax code
    # from their surrounding block and become fake companies. Keep a
    # record only if its name carries a company form OR the tax code is
    # in the anchor href itself (a true /<mst>-<slug> detail link).
    _FORMS = ("CÔNG TY", "DOANH NGHIỆP", "HỘ KINH DOANH", "HỢP TÁC XÃ",
              "CHI NHÁNH", "VĂN PHÒNG ĐẠI DIỆN", "CONG TY", "DOANH NGHIEP")
    for a in soup.find_all("a", href=True):
        href = a.get("href", "")
        text = a.get_text(" ", strip=True)
        m = _TAX_IN_TEXT.search(href) or _TAX_IN_TEXT.search(text)
        name = text
        if not m:
            # doanhnghiepmoi-style rows: link is the company name, the tax
            # code sits in the surrounding row/block text.
            block = a.find_parent(["tr", "li", "div"]) or a.parent
            block_text = block.get_text(" ", strip=True) if block else ""
            m = _TAX_IN_TEXT.search(block_text)
            if not m:
                continue
            company = _record_from_block(block_text, name, m.group(1),
                                         urljoin(source_url, href))
            if company and company["tax_code"] not in seen_tax:
                if any(f in company["company_name"].upper() for f in _FORMS):
                    seen_tax.add(company["tax_code"]); companies.append(company)
            continue
        block = a.find_parent(["tr", "li", "div"]) or a.parent
        block_text = block.get_text(" ", strip=True) if block else text
        company = _record_from_block(block_text, name, m.group(1),
                                     urljoin(source_url, href))
        if company and company["tax_code"] not in seen_tax:
            up = company["company_name"].upper()
            if any(f in up for f in _FORMS) or m.group(1) in href:
                seen_tax.add(company["tax_code"]); companies.append(company)

    # Strategy 2: table rows without anchors.
    if not companies:
        for tr in soup.find_all("tr"):
            row_text = tr.get_text(" ", strip=True)
            m = _TAX_IN_TEXT.search(row_text)
            if not m:
                continue
            cells = [c.get_text(" ", strip=True) for c in tr.find_all(["td", "th"])]
            name = cells[1] if len(cells) > 1 else row_text
            company = _record_from_block(row_text, name, m.group(1), source_url)
            if company and company["tax_code"] not in seen_tax:
                seen_tax.add(company["tax_code"]); companies.append(company)
    return companies


def _record_from_block(block_text: str, name: str, tax_code: str,
                       url: str) -> Optional[dict]:
    name = (name or "").strip()
    if not name or len(name) < 4:
        # name may be embedded in the block before the tax code
        name = block_text.split(tax_code)[0].strip(" -|·")[-120:]
        if len(name) < 4:
            return None
    date_m = _DATE_IN_TEXT.search(block_text)
    founded = parse_date(date_m.group(1)) if date_m else None
    return {
        "company_name": name,
        "tax_code": tax_code,
        "founded_date": founded.isoformat() if founded else "",
        "legal_rep": "",
        "address": "",
        "province": "",
        "industries": [],
        "capital": "",
        "status": "Đang hoạt động",
        "source_url": url,
        "raw_text": block_text[:500],
    }


def fetch_companies(date_from: str = "", date_to: str = "", province: str = "",
                    page: int = 1, listing_url: Optional[str] = None,
                    need_dates: bool = True) -> dict:
    url = listing_url or DEFAULT_LISTING_URL
    if page and page > 1:
        url = f"{url}?page={page}"
    try:
        html = fetch_listing_html(url)
        companies = parse_listing_html(html, url)
        # The listing carries no founding date; the age filter needs it, so
        # fetch detail pages for a bounded slice. Spacing comes from the
        # throttle in fetch_listing_html (no local sleep). A failed detail
        # leaves founded_date empty and the workflow flags it, never invents.
        # Callers that do not filter by age (HeyBay) pass need_dates=False
        # and cost exactly ONE fetch per listing page.
        if need_dates:
            for company in companies[:12]:
                if company.get("founded_date") or not company.get("source_url"):
                    continue
                try:
                    detail = parse_detail_html(fetch_listing_html(company["source_url"]))
                    if detail.get("founded_date"):
                        company["founded_date"] = detail["founded_date"]
                except Exception:
                    pass
        return {"companies": companies, "status": "ok", "source_url": url}
    except Exception as exc:
        return {"companies": [], "status": "error", "detail": str(exc)[:300],
                "source_url": url}
