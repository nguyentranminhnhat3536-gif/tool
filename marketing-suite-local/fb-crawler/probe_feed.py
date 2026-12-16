#!/usr/bin/env python3
"""Probe trang chu group cong khai: FB tra noi dung hay tuong dang nhap?"""
import sys, time
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe

pw, ctx = pe._open_context()
try:
    page = ctx.pages[0] if ctx.pages else ctx.new_page()
    page.goto("https://www.facebook.com/groups/293243112049270",
              wait_until="domcontentloaded", timeout=60000)
    time.sleep(6)
    print("URL:", page.url)
    print("TITLE:", page.title())
    body = page.inner_text("body")
    print("BODY[:700]:", body[:700].replace("\n", " | "))
    posts = page.evaluate(pe._EXTRACT_POSTS_JS)
    print("posts extracted:", len(posts))
    page.mouse.wheel(0, 3000); time.sleep(4)
    posts2 = page.evaluate(pe._EXTRACT_POSTS_JS)
    print("posts after scroll:", len(posts2))
finally:
    ctx.close(); pw.stop()
