"""Contact enrichment v2 (Workflow C) — phone-first, verified pages only.

Why v2: v1 fetched https://masothue.com/<mst> with plain httpx — that URL
404s (real detail URLs carry a slug) and masothue blocks httpx at the TLS
layer anyway, so enrichment silently returned empty contacts for 100% of
companies. The company REQUIRES phone numbers, so v2 is built around the
one source that provably prints a labelled phone: the masothue detail
page ("Điện thoại: 0xxx" in its info table).

Flow per company:
1. seed URLs (e.g. the registry listing's own detail URL) — fetched with
   curl_cffi Chrome impersonation; a page only counts when it contains
   the company's MST, and only the LABELLED phone is taken (registry
   mirror pages list other companies' numbers in sidebars — a generic
   regex would harvest strangers' phones).
2. DuckDuckGo HTML search by MST -> mirror detail pages (masothue first),
   same verified + labelled-only rule.
3. the company's own website (homepage + contact paths) — generic
   extraction is safe there, the site belongs to the company.
4. DuckDuckGo search by company name — verified pages only, labelled
   phones; own-site results also get generic extraction.

Nothing is ever fabricated: no verified phone found -> empty list, and
the caller drops the company (DS data tuong lai holds callable rows
only). Emails follow the same verification; a mirror's own domain email
(e.g. @masothue.com) is never attributed to the company.
"""
from __future__ import annotations

import re
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from typing import Optional
from urllib.parse import parse_qs, quote_plus, urljoin, urlparse

from ..filters import (extract_emails, extract_phones, norm,
                       normalise_phone, parse_date)

USER_AGENT = ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
              "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
BROWSER_HEADERS = {"User-Agent": USER_AGENT,
                   "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                   "Accept-Language": "vi-VN,vi;q=0.9,en;q=0.5"}
CONTACT_PATHS = ["", "/lien-he", "/contact", "/lienhe", "/lien-he.html"]
MIRROR_RANK = ("masothue.com", "thuvienphapluat.vn", "tramasothue.com.vn",
               "topmst.io", "dulieuphapluat.vn", "thongtindoanhnghiep.co",
               "tratencongty.com", "doanhnghiep.me", "hosocongty.vn",
               "thongtincongty.com", "dailychukyso.com.vn")

_LABELLED_PHONE = re.compile(
    r"(?:Số điện thoại|Điện thoại|Phone|Hotline|Tel)\s*(?:/\s*Fax)?\s*:?\s*(\+?[\d][\d\s.\-()]{7,18}\d)",
    re.IGNORECASE)

_ddg_lock = threading.Semaphore(2)
# DDG throttles datacenter IPs under bulk load (seen live 2026-11-20:
# 20s timeouts after ~300 lookups). Circuit breaker: after 3 consecutive
# failures, skip DDG for 30 minutes instead of burning 20s per company.
_ddg_state = {"fails": 0, "dead_until": 0.0}
_ddg_state_lock = threading.Lock()


def _fetch(url: str, timeout: float = 18.0) -> str:
    # All fetches pass the per-domain throttle + circuit breaker (see
    # throttle.py): masothue.com is paced slowly and skipped entirely
    # while its breaker is open, so enrichment falls through to mirrors
    # instead of hammering a domain that just refused us.
    from . import throttle
    throttle.guard(url)
    try:
        from curl_cffi import requests as cffi_requests
        resp = cffi_requests.get(url, headers=BROWSER_HEADERS,
                                 impersonate="chrome", timeout=timeout,
                                 allow_redirects=True)
        throttle.note(url, resp.status_code)
        if resp.status_code >= 400:
            raise RuntimeError(f"HTTP {resp.status_code}")
        return resp.text
    except ImportError:
        import httpx
        with httpx.Client(headers=BROWSER_HEADERS, follow_redirects=True,
                          timeout=timeout) as client:
            resp = client.get(url)
            throttle.note(url, resp.status_code)
            resp.raise_for_status()
            return resp.text


def _page_text(html: str) -> str:
    from bs4 import BeautifulSoup
    return BeautifulSoup(html or "", "html.parser").get_text(" ", strip=True)


_FOUNDED_LABELS = ("Ngày hoạt động", "Ngày thành lập", "Ngày cấp",
                   "Ngay hoat dong", "Ngay thanh lap", "Ngay cap")


def _founded_date(text: str) -> str:
    """Founding date printed on registry/mirror detail pages. Workflow C
    needs it for the <4-year filter now that the registry scan no longer
    fetches masothue detail pages (their bot wall is far stricter)."""
    import datetime as _dt
    for label in _FOUNDED_LABELS:
        m = re.search(re.escape(label) +
                      r"\s*:?\s*(\d{1,2}/\d{1,2}/\d{4}|\d{4}-\d{2}-\d{2})",
                      text or "", re.IGNORECASE)
        if m:
            d = parse_date(m.group(1))
            if d and d <= _dt.date.today():
                return d.isoformat()
    return ""


def _labelled_phones(text: str) -> list[str]:
    out: list[str] = []
    for m in _LABELLED_PHONE.finditer(text or ""):
        p = normalise_phone(m.group(1))
        if p and p not in out:
            out.append(p)
    return out


def _facebook_link(html: str) -> str:
    for m in re.findall(r'href=["\']([^"\']+)["\']', html or ""):
        if "facebook.com" in m.lower():
            return m
    return ""


def _ddg_result_urls(query: str, limit: int = 6) -> list[str]:
    with _ddg_state_lock:
        if time.time() < _ddg_state["dead_until"]:
            raise RuntimeError("ddg circuit open (throttled)")
    url = "https://html.duckduckgo.com/html/?q=" + quote_plus(query)
    try:
        with _ddg_lock:
            time.sleep(0.35)
            html = _fetch(url, timeout=20.0)
    except Exception:
        with _ddg_state_lock:
            _ddg_state["fails"] += 1
            if _ddg_state["fails"] >= 3:
                _ddg_state["dead_until"] = time.time() + 1800
                _ddg_state["fails"] = 0
        raise
    with _ddg_state_lock:
        _ddg_state["fails"] = 0
    from bs4 import BeautifulSoup
    soup = BeautifulSoup(html or "", "html.parser")
    urls: list[str] = []
    for a in soup.select("a.result__a"):
        href = a.get("href") or ""
        parsed = urlparse(href)
        qs = parse_qs(parsed.query)
        real = qs.get("uddg", [href])[0]
        if real.startswith("http") and real not in urls:
            urls.append(real)
        if len(urls) >= limit:
            break

    def rank(u: str) -> int:
        host = urlparse(u).netloc.lower()
        for i, m in enumerate(MIRROR_RANK):
            if m in host:
                return i
        return len(MIRROR_RANK)

    return sorted(urls, key=rank)


def _bing_result_urls(query: str, limit: int = 6) -> list[str]:
    """Bing indexes doanhnghiep.me and other mirrors that DDG misses
    (seen live: ICOPARK 2401093936 — DDG found nothing, Bing's index has
    the doanhnghiep.me page carrying its phone). Result links are Bing
    redirect URLs with the target base64-encoded in the u parameter."""
    import base64
    url = "https://www.bing.com/search?q=" + quote_plus(query) + "&setlang=vi"
    html = _fetch(url, timeout=20.0)
    from bs4 import BeautifulSoup
    soup = BeautifulSoup(html or "", "html.parser")
    urls: list[str] = []
    for a in soup.select("li.b_algo h2 a"):
        href = a.get("href") or ""
        real = href
        if "bing.com/ck/a" in href:
            u = parse_qs(urlparse(href).query).get("u", [""])[0]
            if u.startswith("a1"):
                try:
                    pad = "=" * (-len(u[2:]) % 4)
                    real = base64.urlsafe_b64decode(u[2:] + pad).decode("utf-8", "replace")
                except Exception:
                    continue
        if real.startswith("http") and real not in urls:
            urls.append(real)
        if len(urls) >= limit:
            break

    def rank(u: str) -> int:
        host = urlparse(u).netloc.lower()
        for i, m in enumerate(MIRROR_RANK):
            if m in host:
                return i
        return len(MIRROR_RANK)

    return sorted(urls, key=rank)


def enrich_company(company_name: str, tax_code: str,
                   website: Optional[str] = None,
                   seed_urls: Optional[list[str]] = None,
                   timeout: float = 18.0) -> dict:
    phones: list[str] = []
    emails: list[str] = []
    found_site = website or ""
    facebook = ""
    founded_date = ""
    sources: list[str] = []
    tax_digits = re.sub(r"\D", "", tax_code or "")
    name_norm = norm(company_name or "")

    def add_phones(cands, source):
        for p in cands:
            if p and p != tax_digits and p not in phones:
                phones.append(p)
                sources.append(source)

    def absorb_verified(html: str, url: str) -> bool:
        """Registry-mirror page: must contain the MST; labelled phone only."""
        nonlocal facebook, founded_date
        text = _page_text(html)
        digits_text = re.sub(r"\D", "", text)
        if not tax_digits or tax_digits not in digits_text:
            return False
        # Founding dates are trusted ONLY from structured registry
        # detail pages (masothue.com, ctymoi.com — the date sits in the
        # company's own info block). Loose mirror pages carry template
        # dates (one batch showed the same 2026-10-15 for 21 companies).
        if not founded_date and any(h in url for h in
                                    ("masothue.com", "ctymoi.com")):
            founded_date = _founded_date(text)
        # FIRST labelled phone only: mirror pages also list OTHER
        # companies (sidebars, "same industry" blocks) with their own
        # labelled phones — the company's own block comes first
        # (verified on masothue + doanhnghiep.me).
        labelled = _labelled_phones(text)
        if labelled:
            add_phones([labelled[0]], url)
        host = urlparse(url).netloc.lower().replace("www.", "")
        for e in extract_emails(text):
            if not e.endswith("@" + host) and e not in emails:
                emails.append(e)
        # NOTE: no facebook here — a mirror page's first facebook.com link
        # is the MIRROR's own fanpage, not the company's.
        return True

    def absorb_own_site(html: str, url: str):
        nonlocal facebook, found_site
        add_phones(extract_phones(_page_text(html)), url)
        for e in extract_emails(html):
            if e not in emails:
                emails.append(e)
        if not facebook:
            facebook = _facebook_link(html)
        if not found_site:
            found_site = url

    # 1) seed URLs — known detail pages first.
    for url in (seed_urls or []):
        try:
            html = _fetch(url, timeout)
        except Exception:
            continue
        if tax_digits:
            absorb_verified(html, url)
        else:
            absorb_own_site(html, url)
        if phones:
            break

    # 2) Search by MST -> mirror detail pages (DDG first, Bing as the
    # second index — their coverage differs per mirror).
    if not phones and tax_digits:
        for finder in (_ddg_result_urls, _bing_result_urls):
            try:
                for url in finder(tax_digits)[:3]:
                    try:
                        html = _fetch(url, timeout)
                    except Exception:
                        continue
                    if absorb_verified(html, url) and phones:
                        break
            except Exception:
                pass
            if phones:
                break

    # 3) the company's own website.
    if website:
        root = website if website.startswith("http") else "https://" + website
        for path in CONTACT_PATHS:
            try:
                absorb_own_site(_fetch(urljoin(root, path), timeout), root)
            except Exception:
                continue
            if phones and emails:
                break

    # 4) DuckDuckGo by name — verified pages, labelled phones.
    if not phones and company_name:
        try:
            for url in _ddg_result_urls(f"{company_name} điện thoại")[:2]:
                try:
                    html = _fetch(url, timeout)
                except Exception:
                    continue
                text = _page_text(html)
                digits_text = re.sub(r"\D", "", text)
                # Accept on MST match. On name-only match, reject the page
                # if it prominently carries a DIFFERENT enterprise code —
                # same-name companies with another MST must not inherit
                # each other's phone (seen live: INNO LABS 0319750399 vs
                # 0319246907).
                other_mst = any(m != tax_digits for m in
                                re.findall(r"\b\d{10}\b", text))
                if (tax_digits and tax_digits in digits_text) or \
                        (name_norm and name_norm in norm(text) and not other_mst):
                    if not founded_date and any(h in url for h in
                                                ("masothue.com", "ctymoi.com")):
                        founded_date = _founded_date(text)
                    labelled = _labelled_phones(text)
                    if labelled:
                        add_phones([labelled[0]], url)
                if phones:
                    break
        except Exception:
            pass

    return {"phones": phones, "emails": emails,
            "website": found_site, "facebook": facebook,
            "founded_date": founded_date,
            "sources": sources}


def enrich_batch(companies: list[dict], max_workers: int = 5) -> list[dict]:
    def one(c: dict) -> dict:
        r = enrich_company(c.get("company_name", ""), c.get("tax_code", ""),
                           website=c.get("website"),
                           seed_urls=c.get("seed_urls"))
        return {"tax_code": c.get("tax_code", ""), **r}

    with ThreadPoolExecutor(max_workers=max(1, max_workers)) as ex:
        return list(ex.map(one, companies))
