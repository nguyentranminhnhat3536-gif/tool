"""Search Facebook groups with the phụ session (worker profile + cookies).

Read-only: opens group-search result pages for a list of keywords and
extracts group name / URL / member-count text. Never joins or posts.

Usage: .venv/bin/python find_groups.py keywords.txt out.json
"""
import json
import os
import random
import re
import sys
import urllib.parse

# Auto-load the worker .env (FB_USER_DATA_DIR[S], cookies) so this script
# works when run standalone; without it _open_context falls back to /data
# and dies with EACCES -> zero results. Added 2026-11-24.
_ENV_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".env")
if os.path.exists(_ENV_PATH):
    for _ln in open(_ENV_PATH, encoding="utf-8"):
        _ln = _ln.strip()
        if _ln and not _ln.startswith("#") and "=" in _ln:
            _k, _v = _ln.split("=", 1)
            os.environ.setdefault(_k.strip(), _v.strip())

sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.playwright_engine import _open_context, _classify_page

EXTRACT_JS = r"""
() => {
  const out = [];
  const seen = new Set();
  document.querySelectorAll('a[href*="/groups/"]').forEach(a => {
    const h = a.getAttribute('href') || '';
    const m = h.match(/\/groups\/([0-9]{5,}|[a-zA-Z0-9.]{3,})\/?($|\?)/);
    if (!m) return;
    const id = m[1];
    if (['search', 'discover', 'feed', 'joins', 'create'].includes(id)) return;
    if (seen.has(id)) return;
    seen.add(id);
    const block = a.closest('div[role="article"], div[role="listitem"], li')
      || (a.parentElement && a.parentElement.parentElement) || a;
    const txt = (block.textContent || a.textContent || '')
      .replace(/\s+/g, ' ').trim().slice(0, 400);
    out.push({group: id, url: 'https://www.facebook.com/groups/' + id,
              text: txt});
  });
  return out;
}
"""

MEMBER_RE = re.compile(r"([\d.,]+)\s*(k|K|nghìn|ngàn|triệu|thành viên|members)", re.I)


def member_score(text):
    m = MEMBER_RE.search(text or "")
    if not m:
        return 0
    try:
        val = float(m.group(1).replace(".", "").replace(",", ".")
                    if m.group(2).lower() in ("k", "nghìn", "ngàn") else m.group(1).replace(",", ""))
    except ValueError:
        return 0
    unit = m.group(2).lower()
    if unit in ("k", "nghìn", "ngàn"):
        val *= 1000
    elif unit == "triệu":
        val *= 1000000
    return int(val)


def main():
    keywords = [ln.strip() for ln in open(sys.argv[1], encoding="utf-8") if ln.strip()]
    found = {}
    pw, ctx = _open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        for kw in keywords:
            url = "https://www.facebook.com/groups/search/?q=" + urllib.parse.quote(kw)
            done_kw = False
            for attempt in (1, 2):
                try:
                    page.goto(url, wait_until="domcontentloaded", timeout=45000)
                    page.wait_for_timeout(random.randint(4000, 6500))
                    status = _classify_page(page.url, page.inner_text("body")[:2000])
                    if status:
                        print("ABORT:", status, flush=True)
                        done_kw = "abort"
                        break
                    for _ in range(3):
                        page.mouse.wheel(0, 3000)
                        page.wait_for_timeout(random.randint(1800, 3000))
                    for item in page.evaluate(EXTRACT_JS):
                        g = item["group"]
                        score = member_score(item["text"])
                        if g not in found or score > found[g]["member_score"]:
                            item["member_score"] = score
                            item["keyword"] = kw
                            found[g] = item
                    done_kw = True
                    break
                except Exception as exc:
                    print(f"keyword '{kw}' attempt {attempt} failed: {str(exc)[:100]}", flush=True)
                    page.wait_for_timeout(5000)
            if done_kw == "abort":
                break
            print(f"keyword '{kw}': total unique so far {len(found)}", flush=True)
            out = sorted(found.values(), key=lambda x: -x["member_score"])
            json.dump(out, open(sys.argv[2], "w", encoding="utf-8"),
                      ensure_ascii=False, indent=1)
            page.wait_for_timeout(random.randint(5000, 9000))
    finally:
        ctx.close()
        pw.stop()
    out = sorted(found.values(), key=lambda x: -x["member_score"])
    json.dump(out, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("FOUND:", len(out), "groups ->", sys.argv[2], flush=True)


if __name__ == "__main__":
    main()
