#!/usr/bin/env python3
"""Khoa tuan tu cho cac endpoint dung trinh duyet FB (feed/search/members/about):
A chay 02:00 co the con dang chay khi B (04:00) va lan nong (07:00) goi vao —
khong khoa thi loi profile-dang-dung. Registry/enrich (HTTP thuan) khong khoa."""
import re, shutil, sys

P = "/home/ethan/fb-crawler/worker/app.py"
src = open(P).read()
if "_BROWSER_LOCK" in src:
    print("already patched"); sys.exit(0)
shutil.copy(P, P + ".bak-lock-20261120")

helper = '''
import threading
_BROWSER_LOCK = threading.Lock()

def _browser_locked(fn):
    def wrapper(*a, **kw):
        with _BROWSER_LOCK:
            return fn(*a, **kw)
    return wrapper
'''
anchor = '_state = {"last_run": None}'
assert anchor in src
src = src.replace(anchor, anchor + "\n" + helper, 1)

for path, fn in (("/crawl/group-feed", "group_feed"),
                 ("/crawl/group-search", "group_search"),
                 ("/crawl/group-members", "group_members"),
                 ("/crawl/profile-about", "profile_about")):
    old = f'@app.post("{path}")\ndef {fn}'
    assert old in src, fn
    src = src.replace(old, f'@app.post("{path}")\n@_browser_locked\ndef {fn}', 1)

open(P, "w").write(src)
print("patched OK")
