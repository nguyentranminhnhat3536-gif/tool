"""fb-crawler worker — FastAPI service.

Facebook feed/search: PRIMARY engine kevinzg/facebook-scraper (adapter),
Playwright as fallback when the library errors or returns too little.
Members + profile About: Playwright only (no OSS tool does this reliably).
Company registry + enrich: plain HTTP, no login.

The service NEVER logs in to Facebook and holds no credentials: it only
reuses a persistent browser profile / cookies file that a human loaded
once on the server (see README). On checkpoint/login walls it stops and
reports the status — it never tries to bypass them.
"""
from __future__ import annotations

import os
from datetime import datetime, timezone
from typing import Optional

from fastapi import FastAPI, Request
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from .engines import directory_engine, enrich_engine, facebook_scraper_engine, playwright_engine, registry_engine, share_engine

app = FastAPI(title="fb-crawler", version="1.0.0")
_state = {"last_run": None}

import functools, threading
_BROWSER_LOCK = threading.Lock()

def _browser_locked(fn):
    @functools.wraps(fn)
    def wrapper(*a, **kw):
        with _BROWSER_LOCK:
            return fn(*a, **kw)
    return wrapper


# Optional shared-secret gate: when WORKER_TOKEN is set, every /crawl and
# /enrich call must carry the matching X-Worker-Token header. /health stays
# open (it exposes only status booleans). Unset = no gate (docker-network use).
WORKER_TOKEN = os.environ.get("WORKER_TOKEN", "")


@app.middleware("http")
async def _token_gate(request: Request, call_next):
    if WORKER_TOKEN and request.url.path.startswith(("/crawl", "/enrich", "/share")):
        if request.headers.get("x-worker-token") != WORKER_TOKEN:
            return JSONResponse({"detail": "unauthorized"}, status_code=401)
    return await call_next(request)

# Minimum posts the primary engine must return before we trust it;
# below this the Playwright fallback runs. Env-tunable.
MIN_PRIMARY_RESULTS = int(os.environ.get("MIN_PRIMARY_RESULTS", "3"))


def _stamp():
    _state["last_run"] = datetime.now(timezone.utc).isoformat()


# Account rotation (2026-11-23): Playwright calls run on a pool of
# logged-in profiles (see playwright_engine). On a login/checkpoint wall
# the account is cooled down and the call retries with the next pooled
# account, bounded by the pool size. Share calls are NOT retried (a wall
# there can follow a click) — rotation still advances per call, and a
# walled share account is cooled down for the next calls.
_WALL_STATUSES = ("checkpoint", "login_required")


def _with_account_rotation(call):
    result = call()
    tries = 1
    while (isinstance(result, dict)
           and result.get("status") in _WALL_STATUSES
           and tries < max(1, playwright_engine.pool_size())):
        playwright_engine.mark_current_bad(result["status"])
        result = call()
        tries += 1
    if isinstance(result, dict):
        result.setdefault("account", playwright_engine.current_account())
    return result


# ---------------------------------------------------------------- models

class GroupFeedIn(BaseModel):
    group_id: str
    since: Optional[str] = None
    until: Optional[str] = None
    max_scrolls: int = 10
    pages: int = 5


class GroupSearchIn(BaseModel):
    group_id: str
    keywords: list[str] = Field(default_factory=list)
    since: Optional[str] = None
    until: Optional[str] = None
    max_scrolls: int = 10
    pages: int = 8


class GroupMembersIn(BaseModel):
    group_id: str
    max_members: int = 500


class ProfileAboutIn(BaseModel):
    profile_url: str


class CompanyRegistryIn(BaseModel):
    date_from: Optional[str] = None
    date_to: Optional[str] = None
    province: Optional[str] = None
    page: int = 1
    listing_url: Optional[str] = None
    need_dates: bool = True


class EnrichIn(BaseModel):
    company_name: str
    tax_code: str
    website: Optional[str] = None
    seed_urls: list[str] = Field(default_factory=list)


# ---------------------------------------------------------------- health

@app.get("/health")
def health():
    logged_in = playwright_engine.session_present() or bool(
        os.environ.get("FB_COOKIES_FILE") and os.path.exists(os.environ["FB_COOKIES_FILE"]))
    return {"status": "ok", "logged_in": logged_in, "last_run": _state["last_run"],
            "accounts": playwright_engine.pool_status()["accounts"]}


# ------------------------------------------------------- facebook: posts

def _feed_with_fallback(group_id: str, pages: int, max_scrolls: int) -> dict:
    primary_error = None
    try:
        posts = facebook_scraper_engine.fetch_group_posts(group_id, pages=pages)
        if len(posts) >= MIN_PRIMARY_RESULTS:
            return {"posts": posts, "status": "ok",
                    "engine_used": facebook_scraper_engine.ENGINE_NAME}
        primary_error = f"primary returned only {len(posts)} posts"
        primary_posts = posts
    except Exception as exc:
        primary_error = str(exc)[:300]
        primary_posts = []
    fb = _with_account_rotation(
        lambda: playwright_engine.fetch_group_posts(group_id, max_scrolls=max_scrolls))
    if fb["status"] == "ok" and len(fb["posts"]) > len(primary_posts):
        return {"posts": fb["posts"], "status": "ok",
                "engine_used": playwright_engine.ENGINE_NAME,
                "account": fb.get("account"),
                "fallback_reason": primary_error}
    if primary_posts:
        return {"posts": primary_posts, "status": "ok",
                "engine_used": facebook_scraper_engine.ENGINE_NAME,
                "fallback_reason": primary_error, "fallback_status": fb["status"]}
    return {"posts": [], "status": fb["status"], "engine_used": None,
            "fallback_reason": primary_error}


@app.post("/crawl/group-feed")
@_browser_locked
def group_feed(body: GroupFeedIn):
    _stamp()
    result = _feed_with_fallback(body.group_id, body.pages, body.max_scrolls)
    # since/until filtering is applied by n8n's full-day window logic; the
    # worker returns what it fetched, newest first as served by Facebook.
    result.setdefault("posts", [])
    return result


@app.post("/crawl/group-search")
@_browser_locked
def group_search(body: GroupSearchIn):
    _stamp()
    try:
        posts = facebook_scraper_engine.fetch_group_search(
            body.group_id, body.keywords, pages=body.pages)
        if len(posts) >= 1:
            return {"posts": posts, "status": "ok",
                    "engine_used": facebook_scraper_engine.ENGINE_NAME}
        primary_error = f"primary search returned {len(posts)} posts"
    except Exception as exc:
        posts, primary_error = [], str(exc)[:300]
    fb = _with_account_rotation(
        lambda: playwright_engine.fetch_group_posts(body.group_id, max_scrolls=body.max_scrolls))
    if fb["status"] == "ok":
        from .filters import norm
        keys = [norm(k) for k in body.keywords]
        found = [p for p in fb["posts"]
                 if not keys or any(k in norm(p.get("text") or "") for k in keys)]
        return {"posts": found, "status": "ok",
                "engine_used": playwright_engine.ENGINE_NAME,
                "account": fb.get("account"),
                "fallback_reason": primary_error}
    if posts:
        return {"posts": posts, "status": "ok",
                "engine_used": facebook_scraper_engine.ENGINE_NAME,
                "fallback_status": fb["status"]}
    return {"posts": [], "status": fb["status"], "engine_used": None,
            "fallback_reason": primary_error}


# ----------------------------------------------------- facebook: members

@app.post("/crawl/group-members")
@_browser_locked
def group_members(body: GroupMembersIn):
    _stamp()
    # Playwright only — see playwright_engine docstring.
    return _with_account_rotation(
        lambda: playwright_engine.fetch_group_members(body.group_id, body.max_members))


@app.post("/crawl/profile-about")
@_browser_locked
def profile_about(body: ProfileAboutIn):
    _stamp()
    return _with_account_rotation(
        lambda: playwright_engine.fetch_profile_about(body.profile_url))


# ------------------------------------------------------------ companies

@app.post("/crawl/company-registry")
def company_registry(body: CompanyRegistryIn):
    _stamp()
    return registry_engine.fetch_companies(
        date_from=body.date_from or "", date_to=body.date_to or "",
        province=body.province or "", page=body.page,
        listing_url=body.listing_url, need_dates=body.need_dates)


class EnrichBatchIn(BaseModel):
    companies: list[EnrichIn] = Field(default_factory=list)
    max_workers: int = 5


class DirectoryIn(BaseModel):
    url: str = ""
    area: str = ""
    cat: str = ""


@app.post("/crawl/directory")
def crawl_directory(body: DirectoryIn):
    _stamp()
    res = directory_engine.fetch_directory(body.url)
    res["area"] = body.area
    res["cat"] = body.cat
    return res


class ShareIn(BaseModel):
    post_url: str
    group_id: str
    group_name: str = ""
    caption: str = ""
    dry_run: bool = True
    debug: bool = False


@app.post("/share/group-post")
@_browser_locked
def share_group_post(body: ShareIn):
    _stamp()
    # Pilot endpoint: n8n owns queue/rotation/pacing; the worker only
    # performs (or, in dry-run, validates) one share per call. The browser
    # account rotates per call via the playwright_engine pool; a walled
    # account is cooled down but the call is NOT retried (see above).
    result = share_engine.share_post_to_group(
        body.post_url, body.group_id, group_name=body.group_name,
        caption=body.caption, dry_run=body.dry_run, debug=body.debug)
    if isinstance(result, dict):
        if result.get("status") in _WALL_STATUSES:
            playwright_engine.mark_current_bad(result["status"])
        result.setdefault("account", playwright_engine.current_account())
    return result


@app.post("/enrich/company-contact")
def company_contact(body: EnrichIn):
    _stamp()
    return enrich_engine.enrich_company(
        body.company_name, body.tax_code, website=body.website,
        seed_urls=body.seed_urls)


@app.post("/enrich/batch")
def company_contact_batch(body: EnrichBatchIn):
    _stamp()
    items = [{"company_name": c.company_name, "tax_code": c.tax_code,
              "website": c.website, "seed_urls": c.seed_urls}
             for c in body.companies]
    return {"results": enrich_engine.enrich_batch(
        items, max_workers=body.max_workers)}
