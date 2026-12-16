#!/usr/bin/env python3
"""Probe trang members cua group HANG CHINA: FB dang tra ve cai gi?"""
import sys, time
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe

pw, ctx = pe._open_context()
try:
    page = ctx.pages[0] if ctx.pages else ctx.new_page()
    page.goto("https://www.facebook.com/groups/703103771709510/members",
              wait_until="domcontentloaded", timeout=60000)
    time.sleep(6)
    print("URL:", page.url)
    print("TITLE:", page.title())
    body = page.inner_text("body")
    print("BODY[:600]:", body[:600].replace("\n", " | "))
    n_links = page.evaluate("() => document.querySelectorAll('a[href*=\"/user/\"]').length")
    print("user links:", n_links)
    batch = page.evaluate(pe._EXTRACT_MEMBERS_JS)
    print("extract round 1:", len(batch))
    page.mouse.wheel(0, 3000); time.sleep(4)
    batch2 = page.evaluate(pe._EXTRACT_MEMBERS_JS)
    print("extract round 2 (after scroll):", len(batch2))
    for m in batch2[:5]:
        print(" -", m["name"], "|", (m["headline"] or "")[:80].replace("\n", " "))
finally:
    ctx.close(); pw.stop()
