import sys, json, urllib.parse
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.playwright_engine import _open_context, _classify_page

kw = "du học đức"
urls = [
  "https://www.facebook.com/groups/search/?q=" + urllib.parse.quote(kw),
  "https://www.facebook.com/search/groups/?q=" + urllib.parse.quote(kw),
]
pw, ctx = _open_context()
try:
    page = ctx.pages[0] if ctx.pages else ctx.new_page()
    for url in urls:
        try:
            page.goto(url, wait_until="domcontentloaded", timeout=45000)
            page.wait_for_timeout(6000)
            body = page.inner_text("body")
            cls = _classify_page(page.url, body[:2000])
            n_group_links = page.evaluate("""() => document.querySelectorAll("a[href*=\\"/groups/\\"]").length""")
            hrefs = page.evaluate("""() => Array.from(document.querySelectorAll("a[href*=\\"/groups/\\"]")).slice(0,8).map(a=>a.getAttribute("href"))""")
            print("REQ:", url)
            print("FINAL URL:", page.url)
            print("CLASSIFY:", cls)
            print("GROUP LINKS:", n_group_links, hrefs)
            print("BODY[:600]:", body[:600].replace("\n"," | "))
            print("=====")
        except Exception as e:
            print("ERR", url, str(e)[:200])
finally:
    ctx.close(); pw.stop()
