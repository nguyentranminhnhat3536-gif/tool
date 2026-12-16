"""PRIMARY Facebook engine — adapter over kevinzg/facebook-scraper.

Why an adapter: the upstream library is the best free option for public
Page/group posts (get_posts with a `group` parameter, cookies support),
but its last tagged release (v0.2.59, 2022) is old and it breaks whenever
Facebook changes markup. Treat it as BEST-EFFORT. All calls go through
this module only, so the engine can be swapped in one place when it dies.
The Playwright engine (playwright_engine.py) is the fallback.

No credentials live here: a cookies file is only referenced by path via
the FB_COOKIES_FILE env var and must be loaded once on the server itself
(never through chat or git — see README).
"""
from __future__ import annotations

import os
from datetime import datetime
from typing import Optional

ENGINE_NAME = "facebook-scraper (kevinzg)"


class EngineUnavailable(Exception):
    pass


def _load_get_posts():
    try:
        from facebook_scraper import get_posts  # type: ignore
    except Exception as exc:  # ImportError or broken upstream deps
        raise EngineUnavailable(f"facebook-scraper not importable: {exc}") from exc
    return get_posts


def _normalise_post(raw: dict) -> dict:
    comments = []
    for c in raw.get("comments_full") or []:
        if isinstance(c, dict):
            comments.append({"author": c.get("commenter_name") or "",
                             "text": c.get("comment_text") or ""})
            for r in c.get("replies") or []:
                if isinstance(r, dict):
                    comments.append({"author": r.get("commenter_name") or "",
                                     "text": r.get("comment_text") or ""})
    t = raw.get("time")
    post_url = raw.get("post_url") or (
        f"https://www.facebook.com/{raw.get('post_id')}" if raw.get("post_id") else "")
    return {
        "post_url": post_url,
        "author_name": raw.get("username") or "",
        "author_url": raw.get("user_url") or "",
        "time": t.isoformat() if isinstance(t, datetime) else (str(t) if t else ""),
        "text": raw.get("text") or "",
        "image_texts": [],
        "author_comments": comments,
    }


def fetch_group_posts(group_id: str, pages: int = 5,
                      cookies_path: Optional[str] = None) -> list[dict]:
    """Public group posts via the library. Raises EngineUnavailable /
    RuntimeError on failure so the caller can fall back to Playwright."""
    get_posts = _load_get_posts()
    kwargs = {"group": group_id, "pages": max(1, pages),
              "options": {"comments": True, "allow_extra_requests": False}}
    cookies = cookies_path or os.environ.get("FB_COOKIES_FILE") or None
    if cookies:
        kwargs["cookies"] = cookies
    try:
        posts = [_normalise_post(p) for p in get_posts(**kwargs)]
    except Exception as exc:
        raise RuntimeError(f"facebook-scraper failed: {exc}") from exc
    return posts


def fetch_group_search(group_id: str, keywords: list[str], pages: int = 8,
                       cookies_path: Optional[str] = None) -> list[dict]:
    """The library has no in-group search endpoint; emulate the design's
    second pass by fetching more pages and filtering on keywords locally
    (accent-insensitive, via worker.filters.norm)."""
    from ..filters import norm
    posts = fetch_group_posts(group_id, pages=pages, cookies_path=cookies_path)
    if not keywords:
        return posts
    keys = [norm(k) for k in keywords]
    return [p for p in posts if any(k in norm(p.get("text") or "") for k in keys)]
