"""Pure filtering / extraction / dedupe logic — no browser, no network.

Shared by the FastAPI worker and mirrored in JavaScript inside the n8n
Code nodes (n8n/*.json). Keep the two implementations semantically equal:
same include/exclude sets live in config/keywords.json.

Hard rules (from the approved design doc, 2026-11-20):
- B2B only for both companies; student work (do an, bai tap, luan van,
  khoa luan, do an tot nghiep...) is dropped entirely, never recorded.
- Never fabricate a phone/email: if nothing public is found the caller
  records the lead with the marker "(khong cong khai SDT/email)".
- Dedupe before writing, incrementally per batch.
"""
from __future__ import annotations

import re
import unicodedata
from datetime import date, datetime
from typing import Iterable, Optional
from urllib.parse import urlparse, urlunparse

# ---------------------------------------------------------------------------
# Text normalisation
# ---------------------------------------------------------------------------

def strip_accents(text: str) -> str:
    if not text:
        return ""
    text = text.replace("đ", "d").replace("Đ", "D")
    nfkd = unicodedata.normalize("NFD", text)
    return "".join(c for c in nfkd if unicodedata.category(c) != "Mn")


def norm(text: str) -> str:
    """Lowercase, accent-free, collapsed whitespace — for keyword matching."""
    return re.sub(r"\s+", " ", strip_accents(text or "").lower()).strip()


# ---------------------------------------------------------------------------
# Keyword sets (mirror of config/keywords.json)
# ---------------------------------------------------------------------------

HEYSOFT_INCLUDE = [
    "can lam web", "can lam website", "lam website", "lam web ban hang",
    "thiet ke web", "thiet ke website", "can lam app", "lam app",
    "lam phan mem", "phan mem quan ly", "he thong quan ly",
    "lam he thong", "can lam tool", "lam tool", "lam bot", "viet bot",
    "viet script", "lam script", "tu dong hoa", "automation",
    "sua bug", "fix bug", "bi loi code", "nang cap web", "nang cap app",
    "nang cap phan mem", "tich hop api", "tich hop thanh toan",
    "tich hop van chuyen", "crm", "erp", "odoo", "chuyen doi so",
    "them tinh nang", "lam tinh nang", "lam landing page",
    "can bao gia lam web", "bao gia lam website", "tu van lam web",
]

HEYSOFT_HIRE_SIGNALS = [
    "can tim", "can thue", "can don vi", "can team", "can nguoi lam",
    "tim don vi", "tim team lam", "nho lam", "muon lam web",
    "muon lam app", "co nhu cau lam", "can lam", "can tu van",
]

HEYSOFT_SELLER = [
    "nhan lam web", "nhan lam website", "nhan thiet ke web",
    "nhan lam app", "nhan lam phan mem", "ben em nhan", "ben minh nhan",
    "chuyen thiet ke web gia re", "dich vu thiet ke web gia re",
    "thiet ke web gia re chi tu", "web gia re chi tu", "chi tu 999k",
    "chi tu 1 trieu", "uu dai giam", "khuyen mai giam",
    "ban code", "ban source", "ban theme", "share code", "share source",
    "source code gia re", "theme ban san", "code ban san",
    "inbox de nhan bao gia", "ib de nhan bao gia",
]

STUDENT_MARKERS = [
    "do an", "bai tap", "luan van", "khoa luan", "do an tot nghiep",
    "bai tap lon", "du an mon hoc", "lam ho do an", "thue lam do an",
    "can nguoi lam do an", "sinh vien", "nien luan", "tieu luan",
]

B2B_SIGNALS = [
    "cong ty", "cty", "doanh nghiep", "cua hang", "shop", "ho kinh doanh",
    "kinh doanh", "ban hang", "nha hang", "quan an", "phong kham", "spa",
    "salon", "khach san", "nha thuoc", "trung tam", "he thong cua hang",
    "chuoi cua hang", "dai ly", "xuong", "nha may", "van phong",
    "showroom", "thuong hieu", "brand",
]


def _matched(text_norm: str, keywords: Iterable[str]) -> list[str]:
    return [kw for kw in keywords if kw in text_norm]


# ---------------------------------------------------------------------------
# Target industries for HeySoft (Workflow A + HeySoft stream of Workflow C)
# Prioritisation + classification ONLY by default — other valid B2B leads
# are still kept (standing scope: every B2B hiring post). The config flag
# `industries_hard_filter` in config/target_industries.json can be flipped
# to true later if only these 6 industries should be kept.
# ---------------------------------------------------------------------------

TARGET_INDUSTRIES: dict[str, list[str]] = {
    "Logistics": [
        "logistic", "logistics", "van tai", "giao nhan", "kho bai",
        "xuat nhap khau", "freight", "shipping", "chuoi cung ung",
        "supply chain", "chuyen phat", "forwarder", "container", "cang bien",
        "van chuyen hang hoa",
    ],
    "Xây dựng": [
        "xay dung", "construction", "thi cong", "nha thau",
        "vat lieu xay dung", "xay lap", "kien truc xay dung", "be tong",
        "nha xuong", "co dien",
    ],
    "Thời trang": [
        "thoi trang", "fashion", "quan ao", "giay dep", "phu kien",
        "my pham", "lam dep", "beauty", "tui xach", "trang suc",
        "dong ho thoi trang", "va li",
    ],
    "Du lịch": [
        "du lich", "travel", "tour", "lu hanh", "khach san", "homestay",
        "ve may bay", "resort", "hostel", "dat phong khach san",
    ],
    "Giáo dục": [
        "giao duc", "education", "du hoc", "trung tam tieng anh",
        "tieng anh", "dao tao", "truong hoc", "e-learning", "elearning",
        "hoc truc tuyen", "gia su", "luyen thi", "mam non", "day kem",
    ],
    "Nội thất": [
        "noi that", "interior", "furniture", "decor", "thiet ke noi that",
        "do go", "sofa", "tu bep", "ban ghe",
    ],
}

# Tie-break order when match counts are equal (specific beats generic).
_INDUSTRY_TIE_BREAK = ["Nội thất", "Logistics", "Du lịch", "Giáo dục",
                       "Thời trang", "Xây dựng"]


def classify_industry(text: str) -> str:
    """Return one of the 6 target industry labels, or 'Khác'."""
    t = norm(text)
    if not t:
        return "Khác"
    best, best_hits = "Khác", 0
    for label in _INDUSTRY_TIE_BREAK:
        hits = len(_matched(t, TARGET_INDUSTRIES[label]))
        if hits > best_hits:
            best, best_hits = label, hits
    return best


def industry_priority(text: str) -> int:
    """1 = target industry (process/enrich first), 2 = other B2B."""
    return 1 if classify_industry(text) != "Khác" else 2


# ---------------------------------------------------------------------------
# HeySoft need filter (Workflow A)
# ---------------------------------------------------------------------------

def heysoft_filter(text: str) -> dict:
    """Classify a Facebook group post.

    Returns {keep, borderline, reason, matched_keywords}.
    Student and seller posts are always dropped. A genuine hire-need post
    without a clear business signal is kept but flagged borderline.
    """
    t = norm(text)
    if not t:
        return {"keep": False, "borderline": False, "reason": "empty", "matched_keywords": []}
    student = _matched(t, STUDENT_MARKERS)
    if student:
        return {"keep": False, "borderline": False, "reason": "student_project",
                "matched_keywords": student}
    seller = _matched(t, SELLER_MARKERS := HEYSOFT_SELLER)
    include = _matched(t, HEYSOFT_INCLUDE)
    hire = _matched(t, HEYSOFT_HIRE_SIGNALS)
    # Seller pitch wins over a coincidental include keyword, unless the post
    # clearly speaks as a buyer ("can thue", "can don vi"...).
    if seller and not hire:
        return {"keep": False, "borderline": False, "reason": "seller_pitch",
                "matched_keywords": seller}
    if include:
        b2b = _matched(t, B2B_SIGNALS)
        industry = classify_industry(text)
        return {"keep": True, "borderline": not bool(b2b),
                "reason": "hire_need_b2b" if b2b else "hire_need_no_b2b_signal",
                "matched_keywords": include, "industry": industry,
                "industry_priority": 1 if industry != "Khác" else 2}
    return {"keep": False, "borderline": False, "reason": "no_hire_need", "matched_keywords": []}


# ---------------------------------------------------------------------------
# HeyBay B2B member filter (Workflow B)
# ---------------------------------------------------------------------------

TITLE_MARKERS = [
    "ceo", "founder", "co-founder", "co founder", "giam doc", "director",
    "tong giam doc", "pho giam doc", "manager", "truong phong", "head of",
    "chu tich", "president", "owner", "chu doanh nghiep", "dieu hanh",
    "hr", "nhan su", "human resources", "admin", "quan tri vien",
    "business development", "sale manager", "marketing manager",
]

TRAVEL_MARKERS = ["du lich", "lu hanh", "travel", "tour", "tourism", "ve may bay", "hang khong"]
STUDY_MARKERS = ["du hoc", "study abroad", "tu van du hoc", "hoc bong"]
VISA_MARKERS = ["visa", "immigration", "dinh cu", "xuat khau lao dong", "thuc tap sinh"]
BUSINESS_MARKERS = [
    "cong ty", "cty", "doanh nghiep", "company", "ltd", "co., ltd",
    "limited", "group", "holdings", "tnhh", "co phan", "jsc", "corp",
]


def heybay_member_filter(member: dict) -> dict:
    """Classify a group member / participating Page.

    member: {name, profile_url, headline, intro, is_page, company}
    Any language counts; company names are kept in the original language.
    Returns {keep, category, reason}.
    """
    blob = norm(" ".join(str(member.get(k) or "") for k in
                         ("name", "headline", "intro", "company")))
    if _matched(blob, STUDENT_MARKERS):
        return {"keep": False, "category": None, "reason": "student"}
    titles = _matched(blob, TITLE_MARKERS)
    category = None
    if _matched(blob, TRAVEL_MARKERS):
        category = "Du lịch"
    elif _matched(blob, STUDY_MARKERS):
        category = "Du học"
    elif _matched(blob, VISA_MARKERS):
        # "dinh cu" / immigration outranks generic visa when both appear
        category = "Định cư" if ("dinh cu" in blob or "immigration" in blob) else "Visa"
    elif _matched(blob, BUSINESS_MARKERS):
        category = "Doanh nghiệp thường"
    has_business = bool(category) or bool(member.get("company"))
    if member.get("is_page") and category:
        return {"keep": True, "category": category, "reason": "business_page"}
    if titles and has_business:
        return {"keep": True, "category": category or "Doanh nghiệp thường",
                "reason": "decision_maker"}
    if titles and not has_business:
        return {"keep": False, "category": None, "reason": "title_without_business"}
    return {"keep": False, "category": None, "reason": "no_title_no_business"}


# ---------------------------------------------------------------------------
# Company filter (Workflow C) — founded < 3 years, MST checks
# ---------------------------------------------------------------------------

def subtract_months(d: date, months: int) -> date:
    total = (d.year * 12 + (d.month - 1)) - months
    year, month0 = divmod(total, 12)
    month = month0 + 1
    # clamp day to last day of target month
    if month == 12:
        next_month = date(year + 1, 1, 1)
    else:
        next_month = date(year, month + 1, 1)
    last_day = (next_month - date(year, month, 1)).days
    return date(year, month, min(d.day, last_day))


def age_months(founded: date, run_date: date) -> int:
    months = (run_date.year - founded.year) * 12 + (run_date.month - founded.month)
    if run_date.day < founded.day:
        months -= 1
    return months


def parse_date(value) -> Optional[date]:
    if value is None:
        return None
    if isinstance(value, datetime):
        return value.date()
    if isinstance(value, date):
        return value
    s = str(value).strip()
    for fmt in ("%d/%m/%Y", "%Y-%m-%d", "%d-%m-%Y", "%Y/%m/%d", "%d/%m/%y"):
        try:
            return datetime.strptime(s, fmt).date()
        except ValueError:
            continue
    return None


_TAX_RE = re.compile(r"^(\d{10})(?:-(\d{3}))?$")


def validate_tax_code(raw) -> dict:
    """MST: 10 digits, or branch form 10 digits + '-' + 3 digits
    (also accepts the plain 13-digit concatenation).
    Returns {valid, normalised, is_branch}."""
    if raw is None:
        return {"valid": False, "normalised": "", "is_branch": False}
    s = re.sub(r"[\s.]", "", str(raw).strip())
    m = _TAX_RE.match(s)
    if m:
        return {"valid": True, "normalised": m.group(1) + (m.group(2) or ""),
                "is_branch": bool(m.group(2))}
    if re.fullmatch(r"\d{13}", s):
        return {"valid": True, "normalised": s, "is_branch": True}
    return {"valid": False, "normalised": "", "is_branch": False}


ACTIVE_STATUS = ["dang hoat dong", "active", "dang ky hoat dong"]
INACTIVE_STATUS = ["tam ngung", "giai the", "khong hoat dong", "ngung hoat dong",
                   "da giai the", "pha san", "bi thu hoi"]
BRANCH_MARKERS = ["chi nhanh", "van phong dai dien", "dia diem kinh doanh"]


def company_filter(company: dict, run_date: Optional[date] = None) -> dict:
    """company: {company_name, tax_code, founded_date, status, company_type}
    Returns {keep, is_branch, age_months, cutoff, reason}."""
    run_date = run_date or date.today()
    cutoff = subtract_months(run_date, 36)
    tax = validate_tax_code(company.get("tax_code"))
    if not tax["valid"]:
        return {"keep": False, "is_branch": False, "age_months": None,
                "cutoff": cutoff.isoformat(), "reason": "invalid_tax_code"}
    founded = parse_date(company.get("founded_date"))
    if founded is None:
        return {"keep": False, "is_branch": tax["is_branch"], "age_months": None,
                "cutoff": cutoff.isoformat(), "reason": "missing_founded_date"}
    status_n = norm(str(company.get("status") or ""))
    if status_n and _matched(status_n, INACTIVE_STATUS):
        return {"keep": False, "is_branch": tax["is_branch"],
                "age_months": age_months(founded, run_date),
                "cutoff": cutoff.isoformat(), "reason": "inactive_status"}
    if founded < cutoff:
        return {"keep": False, "is_branch": tax["is_branch"],
                "age_months": age_months(founded, run_date),
                "cutoff": cutoff.isoformat(), "reason": "older_than_3_years"}
    if founded > run_date:
        return {"keep": False, "is_branch": tax["is_branch"], "age_months": None,
                "cutoff": cutoff.isoformat(), "reason": "founded_in_future"}
    name_type = norm((company.get("company_name") or "") + " " + (company.get("company_type") or ""))
    is_branch = tax["is_branch"] or bool(_matched(name_type, BRANCH_MARKERS))
    return {"keep": True, "is_branch": is_branch,
            "age_months": age_months(founded, run_date),
            "cutoff": cutoff.isoformat(),
            "reason": "branch_flagged" if is_branch else "ok"}


# ---------------------------------------------------------------------------
# Contact extraction — VN phones + emails, from public text only
# ---------------------------------------------------------------------------

_PHONE_CANDIDATE = re.compile(r"(?:\+84|0)(?:[\s.\-]?\d){8,10}")
_EMAIL_RE = re.compile(r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}")
_MOBILE_PREFIX = set("35789")


def normalise_phone(raw: str) -> Optional[str]:
    digits = re.sub(r"\D", "", raw or "")
    if digits.startswith("84") and len(digits) == 11:
        digits = "0" + digits[2:]
    if not digits.startswith("0"):
        return None
    if len(digits) == 10 and digits[1] in _MOBILE_PREFIX:
        return digits  # mobile 03/05/07/08/09x
    if len(digits) == 11 and digits[1] == "2":
        return digits  # landline 02x + 8 digits
    return None


def extract_phones(text: str) -> list[str]:
    out: list[str] = []
    for cand in _PHONE_CANDIDATE.findall(text or ""):
        p = normalise_phone(cand)
        if p and p not in out:
            out.append(p)
    return out


def extract_emails(text: str) -> list[str]:
    out: list[str] = []
    for m in _EMAIL_RE.findall(text or ""):
        e = m.lower().strip(".")
        # drop image/asset false positives like icon@2x.png
        if e.rsplit(".", 1)[-1] in ("png", "jpg", "jpeg", "gif", "svg", "webp"):
            continue
        if e not in out:
            out.append(e)
    return out


def extract_contacts(text: str) -> dict:
    return {"phones": extract_phones(text), "emails": extract_emails(text)}


def collect_post_contacts(post: dict) -> dict:
    """HeySoft 5-place rule: post body, image texts, author's own comments
    (incl. nested replies, already flattened by the worker), author About,
    mentioned Page/business name text."""
    sources = [
        post.get("text") or "",
        " ".join(post.get("image_texts") or []),
        " ".join(c.get("text", "") if isinstance(c, dict) else str(c)
                 for c in (post.get("author_comments") or [])),
        post.get("author_about") or "",
        post.get("mentioned_page_text") or "",
    ]
    phones: list[str] = []
    emails: list[str] = []
    for s in sources:
        for p in extract_phones(s):
            if p not in phones:
                phones.append(p)
        for e in extract_emails(s):
            if e not in emails:
                emails.append(e)
    return {"phones": phones, "emails": emails,
            "has_contact": bool(phones or emails)}


# ---------------------------------------------------------------------------
# Dedupe
# ---------------------------------------------------------------------------

def normalise_post_url(url: str) -> str:
    if not url:
        return ""
    try:
        p = urlparse(url.strip())
        return urlunparse((p.scheme, p.netloc, p.path.rstrip("/"), "", "", ""))
    except Exception:
        return url.strip()


def normalise_company_name(name: str) -> str:
    n = norm(name)
    n = re.sub(r"\b(cong ty|cty|tnhh|co phan|mtv|co\.,? ltd|ltd|limited|jsc|corp|company)\b", " ", n)
    n = re.sub(r"[^a-z0-9 ]", " ", n)
    return re.sub(r"\s+", " ", n).strip()


def extract_domain(value: str) -> str:
    if not value:
        return ""
    v = value.strip().lower()
    if "@" in v and "/" not in v:  # an email — domain is after @
        return v.split("@", 1)[1]
    if not v.startswith(("http://", "https://")):
        v = "https://" + v
    try:
        host = urlparse(v).netloc
    except Exception:
        return ""
    return host[4:] if host.startswith("www.") else host


def heysoft_key(post: dict) -> str:
    url = normalise_post_url(post.get("post_url") or "")
    if url:
        return "url:" + url
    phones = post.get("phones") or extract_phones(post.get("text") or "")
    return "phone:" + (phones[0] if phones else "")


def heysoft_is_duplicate(new: dict, existing: Iterable[dict]) -> bool:
    new_url = normalise_post_url(new.get("post_url") or "")
    new_phones = set(new.get("phones") or extract_phones(new.get("text") or ""))
    for old in existing:
        if new_url and new_url == normalise_post_url(old.get("post_url") or ""):
            return True
        old_phones = set(old.get("phones") or extract_phones(old.get("text") or ""))
        if new_phones and new_phones & old_phones:
            return True
    return False


def company_key(company: dict) -> str:
    tax = validate_tax_code(company.get("tax_code"))
    if tax["valid"]:
        return "mst:" + tax["normalised"]
    name = normalise_company_name(company.get("company_name") or "")
    phones = company.get("phones") or []
    domain = extract_domain(company.get("website") or "")
    return "cmp:" + "|".join([name, phones[0] if phones else "", domain])


def company_is_duplicate(new: dict, existing: Iterable[dict]) -> bool:
    n_tax = validate_tax_code(new.get("tax_code"))
    n_name = normalise_company_name(new.get("company_name") or "")
    n_phones = set(new.get("phones") or [])
    n_domain = extract_domain(new.get("website") or "")
    for old in existing:
        o_tax = validate_tax_code(old.get("tax_code"))
        if n_tax["valid"] and o_tax["valid"] and n_tax["normalised"] == o_tax["normalised"]:
            return True
        o_name = normalise_company_name(old.get("company_name") or "")
        if n_name and n_name == o_name:
            o_phones = set(old.get("phones") or [])
            o_domain = extract_domain(old.get("website") or "")
            if (n_phones and n_phones & o_phones) or (n_domain and n_domain == o_domain):
                return True
    return False


def dedupe_items(items: list[dict], key_fn) -> tuple[list[dict], list[dict]]:
    seen: set[str] = set()
    unique, dupes = [], []
    for it in items:
        k = key_fn(it)
        if k in seen:
            dupes.append(it)
        else:
            seen.add(k)
            unique.append(it)
    return unique, dupes
