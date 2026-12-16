"""Resolve facebook.com/share/g/<code> links to real groups using the
worker's phụ session. Prints one JSON line per link: final URL, title,
member count (parsed), group id/slug.

Usage: .venv/bin/python resolve_groups.py <links.txt>
"""
import json
import re
import sys
import time

sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.playwright_engine import _open_context


def parse_members(text):
    m = re.search(r"([\d][\d.,]*)\s*(triệu|trieu|nghìn|nghin|K|k)?\s*(thành viên|thanh vien|members)", text)
    if not m:
        return None
    num = m.group(1).replace(".", "").replace(",", ".")
    try:
        v = float(num)
    except Exception:
        return None
    unit = (m.group(2) or "").lower()
    if unit in ("triệu", "trieu"):
        v *= 1_000_000
    elif unit in ("nghìn", "nghin", "k"):
        v *= 1_000
    return int(v)


def main():
    links = [l.strip() for l in open(sys.argv[1]) if l.strip()]
    for link in links:
        out = {"share": link}
        pw = ctx = None
        try:
            pw, ctx = _open_context()
            page = ctx.pages[0] if ctx.pages else ctx.new_page()
            page.goto(link, wait_until="domcontentloaded", timeout=60000)
            page.wait_for_timeout(6000)
            out["final_url"] = page.url
            try:
                out["title"] = page.title()
            except Exception:
                out["title"] = ""
            try:
                body = page.inner_text("body")[:6000]
            except Exception:
                body = ""
            out["members"] = parse_members(body)
            m = re.search(r"/groups/([^/?#]+)", page.url)
            out["group_ref"] = m.group(1) if m else None
            h = re.search(r'"groupID":"(\d+)"|"group_id":"(\d+)"|fb://group/(\d+)', page.content() or "")
            if h:
                out["group_id_num"] = next(g for g in h.groups() if g)
        except Exception as e:
            out["error"] = str(e)[:200]
        finally:
            try:
                if ctx: ctx.close()
                if pw: pw.stop()
            except Exception:
                pass
        print(json.dumps(out, ensure_ascii=False), flush=True)
        time.sleep(8)


if __name__ == "__main__":
    main()
