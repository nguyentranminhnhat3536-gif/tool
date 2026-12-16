"""One-time: inject the user's cookies.txt into the worker's persistent
Playwright profile (FB_USER_DATA_DIR) and verify the session is logged in.
Run on the VPS with the worker venv python, from /home/ethan/fb-crawler.
"""
import os
import sys

sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.playwright_engine import _open_context, _classify_page, user_data_dir

COOKIES_FILE = os.environ.get("FB_COOKIES_FILE", "/home/ethan/fb-crawler/data/cookies/fb-cookies.txt")


def parse_netscape(path):
    cookies = []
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
    return cookies


def main():
    cookies = parse_netscape(COOKIES_FILE)
    names = sorted({c["name"] for c in cookies})
    print("parsed cookies:", len(cookies), "| names:", names)
    assert "c_user" in names and "xs" in names, "session cookies missing"
    print("profile dir:", user_data_dir())
    pw, ctx = _open_context()
    try:
        ctx.add_cookies(cookies)
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto("https://www.facebook.com/", wait_until="domcontentloaded", timeout=60000)
        page.wait_for_timeout(4000)
        status = _classify_page(page.url, page.inner_text("body")[:2000])
        print("homepage url:", page.url)
        print("classify:", status or "ok (no login/checkpoint markers)")
        jar = {c["name"] for c in ctx.cookies("https://www.facebook.com")}
        print("c_user in browser jar:", "c_user" in jar)
        title = page.title()
        print("title:", title)
    finally:
        ctx.close()
        pw.stop()
    print("BOOTSTRAP DONE")


if __name__ == "__main__":
    main()
