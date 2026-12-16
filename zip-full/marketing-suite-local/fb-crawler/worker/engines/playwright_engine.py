"""Playwright engine — FALLBACK for group feed/search, and the ONLY
engine for the HeyBay member list and profile About.

No open-source tool scrapes Facebook group member lists reliably, so
/crawl/group-members stays on a real logged-in browser session. The
session lives in a persistent-context directory on the server volume
(env FB_USER_DATA_DIR, default /data/fb-profile). It is created ONCE by
a human logging in on the server itself — this code never logs in, never
sees a password, and stops immediately on checkpoint / login walls.

All Playwright imports are lazy so unit tests (and /health) never launch
a browser.
"""
from __future__ import annotations

import json
import os
import random
import re
import threading
import time
from typing import Optional

ENGINE_NAME = "playwright"

CHECKPOINT_MARKERS = ("checkpoint", "xac minh danh tinh", "verify your identity",
                      "security check")
LOGIN_MARKERS = ("/login", "dang nhap de tiep tuc", "log in to continue",
                 "you must log in", "đăng nhập để tiếp tục",
                 "tiếp tục dưới tên", "continue as")
LOGIN_FORM_MARKERS = ("email hoặc điện thoại", "email or phone", "mật khẩu")


def user_data_dir() -> str:
    return os.environ.get("FB_USER_DATA_DIR", "/data/fb-profile")


# ------------------------------------------------------------ account pool
# Rotation (added 2026-11-23, user order): the worker holds several
# logged-in profiles and rotates them per browser call. Pool comes from
# env FB_USER_DATA_DIRS (comma-separated profile dirs); when unset it
# falls back to the single FB_USER_DATA_DIR, preserving old behaviour.
# An account that hits a login/checkpoint wall is cooled down in a
# persisted state file so rotation skips it until the cooldown expires.

_POOL_STATE_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                "..", "..", "data", "account_pool.json")
_WALL_COOLDOWN = {"checkpoint": 6 * 3600, "login_required": 3600}
_pool_lock = threading.Lock()
_pool_state: dict = {"next": 0, "bad_until": {}}
_current = threading.local()


def _pool_dirs() -> list:
    raw = os.environ.get("FB_USER_DATA_DIRS", "")
    dirs = [d.strip() for d in raw.split(",") if d.strip()]
    if not dirs:
        dirs = [user_data_dir()]
    return dirs


def pool_size() -> int:
    return len(_pool_dirs())


def _pool_load() -> None:
    try:
        with open(_POOL_STATE_PATH, encoding="utf-8") as f:
            data = json.load(f)
        if isinstance(data, dict):
            _pool_state.update(data)
    except Exception:
        pass


def _pool_save() -> None:
    try:
        os.makedirs(os.path.dirname(_POOL_STATE_PATH), exist_ok=True)
        with open(_POOL_STATE_PATH, "w", encoding="utf-8") as f:
            json.dump(_pool_state, f)
    except Exception:
        pass


def account_label(profile_dir: str) -> str:
    base = os.path.basename((profile_dir or "").rstrip("/"))
    if base == "fb-profile":
        return "main"
    if base.startswith("fb-profile-"):
        return base[len("fb-profile-"):]
    return base or "main"


def _dir_present(d: str) -> bool:
    try:
        return os.path.isdir(d) and len(os.listdir(d)) > 0
    except OSError:
        return False


def _pick_profile() -> str:
    """Next healthy profile in round-robin order (bad accounts skipped
    until their cooldown expires). Falls back to any present profile when
    every account is cooling down, so a call never fails on pool state."""
    dirs = _pool_dirs()
    now = time.time()
    with _pool_lock:
        _pool_load()
        bad = _pool_state.get("bad_until", {})
        start = int(_pool_state.get("next", 0)) % max(1, len(dirs))
        for step in range(len(dirs)):
            idx = (start + step) % len(dirs)
            d = dirs[idx]
            if _dir_present(d) and float(bad.get(d, 0)) <= now:
                _pool_state["next"] = (idx + 1) % len(dirs)
                _pool_save()
                _current.dir = d
                return d
        for d in dirs:
            if _dir_present(d):
                _current.dir = d
                return d
        _current.dir = dirs[0]
        return dirs[0]


def current_account() -> str:
    return account_label(getattr(_current, "dir", "") or user_data_dir())


def mark_current_bad(status: str) -> None:
    """Cool down the account that just hit a wall so rotation skips it."""
    d = getattr(_current, "dir", None)
    cooldown = _WALL_COOLDOWN.get(status)
    if not d or not cooldown:
        return
    with _pool_lock:
        _pool_load()
        _pool_state.setdefault("bad_until", {})[d] = time.time() + cooldown
        _pool_save()


def pool_status() -> dict:
    now = time.time()
    with _pool_lock:
        _pool_load()
        bad = dict(_pool_state.get("bad_until", {}))
    return {"accounts": [
        {"account": account_label(d), "present": _dir_present(d),
         "cooling_down": float(bad.get(d, 0)) > now}
        for d in _pool_dirs()]}


def session_present() -> bool:
    return any(_dir_present(d) for d in _pool_dirs())


def _classify_page(url: str, text_sample: str) -> Optional[str]:
    low = (url + " " + (text_sample or "")).lower()
    if any(m in low for m in CHECKPOINT_MARKERS):
        return "checkpoint"
    if any(m in low for m in LOGIN_MARKERS):
        return "login_required"
    return None



def _inject_cookies_file(ctx) -> None:
    """Inject FB_COOKIES_FILE (Netscape format) into a fresh context.

    Cookies added this way do not reliably persist into the on-disk
    profile, so every launch re-injects from the file — replacing the
    file is enough to refresh the session.
    """
    path = os.environ.get("FB_COOKIES_FILE")
    if not path or not os.path.exists(path):
        return
    cookies = []
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                line = line.rstrip("\n")
                if not line or line.startswith("#"):
                    continue
                parts = line.split("\t")
                if len(parts) < 7:
                    continue
                domain, _flag, cpath, secure, expires, name, value = parts[:7]
                c = {"name": name, "value": value, "domain": domain,
                     "path": cpath or "/", "secure": secure.upper() == "TRUE"}
                try:
                    exp = int(expires)
                    if exp > 0:
                        c["expires"] = exp
                except ValueError:
                    pass
                cookies.append(c)
    except OSError:
        return
    if cookies:
        try:
            ctx.add_cookies(cookies)
        except Exception:
            pass


def _open_context(profile_dir: str | None = None):
    try:
        from playwright.sync_api import sync_playwright
    except Exception as exc:
        raise RuntimeError(f"playwright not installed: {exc}") from exc
    pw = sync_playwright().start()
    ctx = pw.chromium.launch_persistent_context(
        profile_dir or _pick_profile(), headless=True,
        args=["--no-sandbox", "--disable-dev-shm-usage"])
    _inject_cookies_file(ctx)
    return pw, ctx


def _human_pause(page, lo=2.0, hi=5.0):
    page.wait_for_timeout(int(random.uniform(lo, hi) * 1000))


_EXTRACT_POSTS_JS = r"""
() => {
  const arts = document.querySelectorAll('div[role="article"]');
  const out = [];
  arts.forEach(a => {
    const text = (a.innerText || '').trim();
    if (!text) return;
    let postUrl = '', authorName = '', authorUrl = '';
    a.querySelectorAll('a[href]').forEach(l => {
      const h = l.getAttribute('href') || '';
      if (!postUrl && (h.includes('/posts/') || h.includes('story_fbid')) && !h.includes('comment_id')) postUrl = l.href;
      if (!authorUrl && (h.includes('/user/') || h.includes('profile.php'))) {
        authorUrl = l.href; authorName = (l.innerText || '').trim();
      }
    });
    if (!postUrl) return;  // comment/activity unit: only comment_id links -> not a post (fix 2026-11-23)
    const imgs = [];
    a.querySelectorAll('img[alt]').forEach(im => { if (im.alt) imgs.push(im.alt); });
    out.push({post_url: postUrl, author_name: authorName, author_url: authorUrl,
              time: '', text: text, image_texts: imgs, author_comments: []});
  });
  return out;
}
"""

_EXTRACT_CANDIDATES_JS = r"""
() => {
  const ids = [];
  const seen = new Set();
  document.querySelectorAll('a[href]').forEach(l => {
    const h = l.getAttribute('href') || '';
    const m = h.match(/\/posts\/(\d+)/);
    if (m && !seen.has(m[1])) { seen.add(m[1]); ids.push(m[1]); }
  });
  return ids;
}
"""

_EXTRACT_POST_PAGE_JS = r"""
() => {
  // Permalink pages render the POST outside role=article (its message
  // lives in div[data-ad-preview="message"]); every role=article on the
  // page is a comment. Verified by DOM probes 2026-11-23.
  const msg = document.querySelector('div[data-ad-preview="message"]');
  const comments = [];
  document.querySelectorAll('div[role="article"]').forEach(a => {
    const t = (a.innerText || '').trim();
    if (!t || comments.length >= 10) return;
    let cAuthor = '';
    a.querySelectorAll('a[href]').forEach(l => {
      const h = l.getAttribute('href') || '';
      if (!cAuthor && (h.includes('/user/') || h.includes('profile.php')) && (l.innerText || '').trim()) {
        cAuthor = (l.innerText || '').trim();
      }
    });
    comments.push({author: cAuthor, text: t.slice(0, 400)});
  });
  if (!msg) return {post: null, comments: comments};
  const text = (msg.innerText || '').trim();
  if (text.length < 10) return {post: null, comments: comments};
  let authorName = '', authorUrl = '';
  let n = msg, hops = 0;
  while (n && hops < 9 && !authorUrl) {
    n = n.parentElement; hops++;
    if (!n) break;
    n.querySelectorAll('a[href]').forEach(l => {
      const h = l.getAttribute('href') || '';
      if (!authorUrl && (h.includes('/user/') || h.includes('profile.php')) && (l.innerText || '').trim()) {
        authorUrl = l.href; authorName = (l.innerText || '').trim();
      }
    });
  }
  const imgs = [];
  document.querySelectorAll('img[alt]').forEach(im => { if (im.alt) imgs.push(im.alt); });
  return {post: {post_url: location.href.split('?')[0], author_name: authorName,
                 author_url: authorUrl, time: '', text: text,
                 image_texts: imgs.slice(0, 12), author_comments: []},
          comments: comments};
}
"""

# PATCH 2026-11-23 (membersfix): FB's current UI leaves the avatar
# profile link text-empty — the member name sits in the link's
# aria-label, the avatar img alt, or a sibling name anchor inside the
# member row. The old extractor read ONLY the link's innerText and then
# dropped every empty name, so /crawl/group-members returned 0 for
# every group. Name is now derived from several sources (aria-label ->
# innerText -> img alt -> title -> sibling same-profile anchors found
# by climbing ancestors -> first line of the row text); a member is
# dropped only when NO source yields a name. URL cleaning, dedupe,
# is_page and headline extraction are unchanged.
# PATCH 2026-11-23 (uilabel): one row of the first successful members
# run carried the FB UI label "Share with another" as the member name —
# an action link inside the member row leaked through the fallback
# chain. Name candidates are now passed through an exact-phrase UI
# denylist (EN+VI, case-insensitive, whole-candidate match only, so
# real names are never eaten). The tool-side parser
# (all-in-scraper/modules/members_parse.py) applies the same list.
# PATCH 2026-11-23 (memberfields): each member dict now also carries
# join_date + verified, harvested from the SAME member row block (no
# extra page loads): join_date = the raw row line matching EN
# "Joined on ..." / "Joined in ..." or VI "Đã tham gia vào ..." /
# "Tham gia vào ..." (stored verbatim, never normalised or invented —
# the members list view often shows no join line at all, then it stays
# ''); verified = true only when a verified badge (aria-label / title /
# svg <title> mentioning Verified / Đã xác minh) sits inside the row.
# Ancestor climbing for both fields is guarded: stop as soon as the
# container holds a SECOND distinct member or grows past 600 chars, so
# a neighbour's badge/date can never bleed into this row.
_EXTRACT_MEMBERS_JS = r"""
() => {
  const out = []; const seen = new Set();
  const cleanName = (s) => (s || '').replace(/\s+/g, ' ').trim();
  const UI_LABELS = new Set(['share with another', 'share', 'see more',
    'add friend', 'message', 'follow', 'invite', 'joined',
    'xem thêm', 'kết bạn', 'nhắn tin', 'theo dõi', 'mời', 'đã tham gia']);
  const okName = (s) => { const c = cleanName(s);
    return (c && !UI_LABELS.has(c.toLowerCase())) ? c : ''; };
  const nameFrom = (a) => okName(a.getAttribute('aria-label'))
    || okName(a.innerText)
    || okName((a.querySelector('img[alt]') || {}).alt)
    || okName(a.getAttribute('title'));
  const JOIN_RE = /(joined on .+|joined in .+|đã tham gia( vào)? .+|tham gia vào .+)/i;
  const joinFrom = (text) => {
    for (const line of (text || '').split('\n')) {
      const m = cleanName(line).match(JOIN_RE);
      if (m) return m[1].split(' · ')[0].trim().slice(0, 120);
    }
    return '';
  };
  const VERIFIED_RE = /verified|đã xác minh/i;
  const verifiedIn = (root) => {
    if (!root || !root.querySelectorAll) return false;
    const els = root.querySelectorAll('[aria-label], [title], svg title');
    for (const el of els) {
      const t = (el.getAttribute && (el.getAttribute('aria-label')
        || el.getAttribute('title'))) || el.textContent || '';
      if (VERIFIED_RE.test(t)) return true;
    }
    return false;
  };
  const memberKey = (href) => {
    const m = (href || '').match(/\/user\/(\d+)/)
      || (href || '').match(/profile\.php\?id=(\d+)/);
    return m ? m[1] : (href || '').split('?')[0];
  };
  const memberCount = (root) => {
    const s = new Set();
    root.querySelectorAll('a[href]').forEach(x => {
      const hh = x.getAttribute('href') || '';
      if (hh.includes('/user/') || hh.includes('profile.php?id='))
        s.add(memberKey(x.href));
    });
    return s.size;
  };
  document.querySelectorAll('a[href]').forEach(l => {
    const h = l.getAttribute('href') || '';
    if (!(h.includes('/user/') || h.includes('profile.php?id='))) return;
    const clean = l.href.split('?')[0];
    if (seen.has(clean)) return; seen.add(clean);
    let block = l.closest('div[role="listitem"], div') || l;
    let name = nameFrom(l);
    if (!name) {
      let node = l.parentElement;
      for (let depth = 0; depth < 6 && node && !name; depth++) {
        const sibs = node.querySelectorAll ? node.querySelectorAll('a[href]') : [];
        for (const a of sibs) {
          if ((a.href || '').split('?')[0] !== clean) continue;
          name = nameFrom(a);
          if (name) { block = node; break; }
        }
        node = node.parentElement;
      }
    }
    if (!name) {
      const lines = (block.innerText || '').split('\n').map(okName).filter(Boolean);
      if (lines.length) name = lines[0];
    }
    let joinDate = joinFrom(block.innerText || '');
    let verified = verifiedIn(block) || verifiedIn(l);
    if (!joinDate || !verified) {
      let node = (block.contains(l) ? block : l).parentElement;
      for (let depth = 0; depth < 4 && node && (!joinDate || !verified);
           depth++) {
        if ((node.innerText || '').length > 600) break;
        if (memberCount(node) > 1) break;
        if (!joinDate) joinDate = joinFrom(node.innerText || '');
        if (!verified) verified = verifiedIn(node);
        node = node.parentElement;
      }
    }
    out.push({name: name,
              profile_url: clean,
              headline: (block.innerText || '').trim().slice(0, 300),
              intro: '', is_page: h.includes('/pages/') || false,
              join_date: joinDate, verified: verified});
  });
  return out.filter(m => m.name && !UI_LABELS.has(m.name.toLowerCase()));
}
"""


def fetch_group_posts(group_id: str, max_scrolls: int = 10,
                      max_posts: int = 8) -> dict:
    """Returns {posts, status}. Never raises for FB-side problems.

    Feed-fix 2026-11-22: extract after EVERY scroll and merge, reload
    once if a full pass finds nothing (virtualised feed unmounts
    articles while scrolling).

    Two-phase fix 2026-11-23: the group feed renders ACTIVITY units —
    in seller-heavy groups nearly all of them are comments, not posts,
    and a comment unit's only /posts/ link carries comment_id. Phase 1
    scrolls the feed keeping only units with a clean post permalink
    (genuine posts) and collects candidate post ids from every /posts/
    link. Phase 2 opens each candidate's permalink page (bounded by
    max_posts) and extracts the post article there, plus its comments
    for the contact check.
    """
    if not session_present():
        return {"posts": [], "status": "login_required"}
    pw, ctx = _open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        direct: dict = {}
        candidates: list = []
        seen_ids: set = set()
        for _attempt in range(2):
            direct = {}
            candidates = []
            seen_ids = set()
            page.goto(f"https://www.facebook.com/groups/{group_id}",
                      wait_until="domcontentloaded", timeout=60000)
            _human_pause(page)
            status = _classify_page(page.url, page.inner_text("body")[:2000])
            if status:
                return {"posts": [], "status": status}
            try:
                page.wait_for_selector('div[role="article"]', timeout=15000)
            except Exception:
                pass
            stalls = 0
            for _ in range(max(1, max_scrolls)):
                try:
                    batch = page.evaluate(_EXTRACT_POSTS_JS)
                except Exception:
                    batch = []
                try:
                    ids = page.evaluate(_EXTRACT_CANDIDATES_JS)
                except Exception:
                    ids = []
                added = 0
                for p in batch or []:
                    key = (p.get("post_url") or "").split("?")[0]
                    if key and key not in direct:
                        direct[key] = p
                        added += 1
                        m = re.search(r"/posts/(\d+)", key)
                        if m:
                            seen_ids.add(m.group(1))
                for pid in ids or []:
                    if pid not in seen_ids:
                        seen_ids.add(pid)
                        candidates.append(pid)
                        added += 1
                stalls = stalls + 1 if added == 0 else 0
                if stalls >= 3 and (direct or candidates):
                    break
                page.mouse.wheel(0, 3000)
                _human_pause(page)
            if direct or candidates:
                break
        posts = list(direct.values())
        seen_ids = set()
        for p in posts:
            m = re.search(r"/posts/(\d+)", p.get("post_url") or "")
            if m:
                seen_ids.add(m.group(1))
        for pid in candidates:
            if len(posts) >= max_posts:
                break
            if pid in seen_ids:
                continue
            seen_ids.add(pid)
            try:
                page.goto(
                    f"https://www.facebook.com/groups/{group_id}/posts/{pid}",
                    wait_until="domcontentloaded", timeout=30000)
                _human_pause(page, 1.5, 3.5)
                data = page.evaluate(_EXTRACT_POST_PAGE_JS)
            except Exception as exc:
                if "TargetClosed" in type(exc).__name__ or \
                        "Target page" in str(exc):
                    break  # browser died; keep whatever was collected
                continue
            post = (data or {}).get("post")
            if post:
                post["author_comments"] = (data or {}).get("comments") or []
                posts.append(post)
        if not posts:
            try:
                body_low = page.inner_text("body")[:3000].lower()
                if any(m in body_low for m in LOGIN_FORM_MARKERS):
                    return {"posts": [], "status": "login_required"}
            except Exception:
                pass
        return {"posts": posts, "status": "ok"}
    except Exception as exc:
        return {"posts": [], "status": "error", "detail": str(exc)[:300]}
    finally:
        try:
            ctx.close()
        except Exception:
            pass
        try:
            pw.stop()
        except Exception:
            pass


def fetch_group_members(group_id: str, max_members: int = 500) -> dict:
    if not session_present():
        return {"members": [], "status": "login_required"}
    pw, ctx = _open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(f"https://www.facebook.com/groups/{group_id}/members",
                  wait_until="domcontentloaded", timeout=60000)
        _human_pause(page)
        status = _classify_page(page.url, page.inner_text("body")[:2000])
        if status:
            return {"members": [], "status": status}
        members: list[dict] = []
        seen: set[str] = set()
        stalls = 0
        while len(members) < max_members and stalls < 3:
            batch = page.evaluate(_EXTRACT_MEMBERS_JS)
            added = 0
            for m in batch:
                if m["profile_url"] not in seen:
                    seen.add(m["profile_url"]); members.append(m); added += 1
            stalls = stalls + 1 if added == 0 else 0
            page.mouse.wheel(0, 3000)
            _human_pause(page)
        if not members:
            body_low = page.inner_text("body")[:3000].lower()
            if any(m in body_low for m in LOGIN_FORM_MARKERS):
                return {"members": [], "status": "login_required"}
        return {"members": members[:max_members], "status": "ok"}
    except Exception as exc:
        return {"members": [], "status": "error", "detail": str(exc)[:300]}
    finally:
        try:
            ctx.close()
        except Exception:
            pass
        try:
            pw.stop()
        except Exception:
            pass


def fetch_profile_about(profile_url: str) -> dict:
    if not session_present():
        return {"about_text": "", "page_name": "", "status": "login_required"}
    pw, ctx = _open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(profile_url, wait_until="domcontentloaded", timeout=60000)
        _human_pause(page)
        status = _classify_page(page.url, page.inner_text("body")[:2000])
        if status:
            return {"about_text": "", "page_name": "", "status": status}
        text = page.inner_text("body")
        title = page.title()
        return {"about_text": text[:5000], "page_name": title, "status": "ok"}
    except Exception as exc:
        return {"about_text": "", "page_name": "", "status": "error",
                "detail": str(exc)[:300]}
    finally:
        try:
            ctx.close()
        except Exception:
            pass
        try:
            pw.stop()
        except Exception:
            pass
