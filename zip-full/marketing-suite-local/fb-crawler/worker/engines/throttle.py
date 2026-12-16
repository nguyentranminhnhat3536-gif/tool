"""Per-domain politeness throttle + circuit breaker.

Why (2026-11-21): burst crawling got the VPS egress IP flagged by
masothue/Cloudflare — detail pages and deep listing pages return 403
while shallow pages still pass. The fix is pacing, not tooling: keep
every domain under a slow, jittered rate and STOP touching a domain
that has just refused us, for a long backoff, instead of hammering it.

State persists to data/throttle_state.json so a service restart does
not reset a backoff window and re-trip the site.
"""
from __future__ import annotations

import json
import os
import random
import threading
import time
from urllib.parse import urlparse

_STATE_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                           "..", "..", "data", "throttle_state.json")

# domain -> (base interval seconds, jitter seconds)
_RULES = {
    "masothue.com": (8.0, 6.0),
}
_DEFAULT_RULE = (0.4, 0.4)
# breaker ladder for masothue.com on HTTP 403 (seconds)
_BREAKER_LADDER = (45 * 60, 3 * 3600, 6 * 3600)
_BREAKER_DOMAINS = {"masothue.com"}

_lock = threading.Lock()
_state: dict = {"next_slot": {}, "strikes": {}, "open_until": {}}


def _load() -> None:
    try:
        with open(_STATE_PATH, "r", encoding="utf-8") as f:
            data = json.load(f)
        if isinstance(data, dict):
            _state.update(data)
    except Exception:
        pass


def _save() -> None:
    try:
        os.makedirs(os.path.dirname(_STATE_PATH), exist_ok=True)
        with open(_STATE_PATH, "w", encoding="utf-8") as f:
            json.dump(_state, f)
    except Exception:
        pass


_load()


class DomainBlocked(RuntimeError):
    """Raised when a domain's circuit breaker is open."""


def _domain(url: str) -> str:
    host = (urlparse(url).hostname or "").lower()
    return host[4:] if host.startswith("www.") else host


import re as _re
_DETAIL_PATH = _re.compile(r"/\d{10}(?:-\d{3})?-")


def _breaker_key(url: str) -> str:
    """Breakers are per path class: masothue DETAIL pages (/<mst>-<slug>)
    are bot-checked far harder than LISTING pages, and a detail 403 must
    not take the listings down with it (seen live 2026-11-21 afternoon:
    listings recovered while details still refused, and the shared
    breaker let hourly detail fetches re-block the whole domain)."""
    dom = _domain(url)
    cls = "detail" if _DETAIL_PATH.search(urlparse(url).path) else "listing"
    return f"{dom}|{cls}"


def guard(url: str) -> None:
    """Wait for this domain's next slot; raise DomainBlocked if the
    breaker for this path class is open. Call BEFORE fetching."""
    dom = _domain(url)
    now = time.time()
    with _lock:
        if dom in _BREAKER_DOMAINS:
            open_until = float(_state["open_until"].get(_breaker_key(url), 0.0))
            if now < open_until:
                raise DomainBlocked(
                    f"{dom} breaker open for {int(open_until - now)}s more")
        base, jitter = _RULES.get(dom, _DEFAULT_RULE)
        slot = max(now, float(_state["next_slot"].get(dom, 0.0)))
        _state["next_slot"][dom] = slot + base + random.uniform(0, jitter)
        _save()
        wait = slot - now
    if wait > 0:
        time.sleep(wait)


def note(url: str, status: int) -> None:
    """Record a fetch outcome. Call AFTER fetching (any status)."""
    dom = _domain(url)
    if dom not in _BREAKER_DOMAINS:
        return
    key = _breaker_key(url)
    with _lock:
        if status == 403:
            strikes = int(_state["strikes"].get(key, 0)) + 1
            _state["strikes"][key] = strikes
            backoff = _BREAKER_LADDER[min(strikes - 1, len(_BREAKER_LADDER) - 1)]
            _state["open_until"][key] = time.time() + backoff
        elif 200 <= status < 400:
            _state["strikes"][key] = 0
            _state["open_until"][key] = 0.0
        _save()
