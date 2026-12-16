#!/usr/bin/env python3
"""Probe (READ-ONLY): phien phu con song khong, acc phu co quyen dung
danh tinh Fanpage HeyBay khong, group HANG CHINA co dau hieu cho Page
tham gia khong. Khong bam nut dang/join nao."""
import sys, time, json
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe

DUMP_JS = r"""
() => {
  const vis = el => !!(el.offsetWidth || el.offsetHeight);
  const btns = [];
  document.querySelectorAll('button, [role="button"], a[role="button"]').forEach(b => {
    if (!vis(b)) return;
    const t = ((b.getAttribute('aria-label') || '') + ' ' + (b.innerText || '')).trim().slice(0, 70);
    if (t) btns.push(t);
  });
  return {buttons: [...new Set(btns)].slice(0, 50), url: location.href,
          title: document.title};
}
"""

ADMIN_MARKERS = ("professional dashboard", "bảng điều khiển", "switch to page",
                 "chuyển sang trang", "chuyển sang Trang", "meta business",
                 "manage page", "quản lý trang", "tạo bài viết", "create post",
                 "quảng cáo", "advertise")
PUBLIC_MARKERS = ("theo dõi", "follow", "nhắn tin", "message", "thích", "like")


def probe(page, url, label):
    page.goto(url, wait_until="domcontentloaded", timeout=60000)
    time.sleep(6)
    body = page.inner_text("body")
    status = pe._classify_page(page.url, body[:2000])
    dump = page.evaluate(DUMP_JS)
    print(f"== {label} ==")
    print("url:", dump["url"])
    print("classify:", status)
    print("buttons:", json.dumps(dump["buttons"], ensure_ascii=False)[:1200])
    low = body.lower()
    print("admin markers found:",
          [m for m in ADMIN_MARKERS if m in low])
    print("body[:400]:", body[:400].replace("\n", " | "))
    return body


pw, ctx = pe._open_context()
try:
    page = ctx.pages[0] if ctx.pages else ctx.new_page()
    probe(page, "https://www.facebook.com/", "HOME / session")
    probe(page, "https://www.facebook.com/profile.php?id=109150128681056",
          "HEYBAY PAGE as phu session")
    probe(page, "https://www.facebook.com/groups/703103771709510",
          "GROUP HANG CHINA")
    # Members: tim link khong phai /user/ va profile.php -> ung vien Page
    page.goto("https://www.facebook.com/groups/703103771709510/members",
              wait_until="domcontentloaded", timeout=60000)
    time.sleep(6)
    links = page.evaluate(r"""
    () => {
      const out = [];
      document.querySelectorAll('a[href]').forEach(l => {
        const h = l.getAttribute('href') || '';
        out.push(h);
      });
      return out;
    }""")
    cand = [h for h in links
            if h.startswith("/") and h.count("/") <= 2
            and "/user/" not in h and "profile.php" not in h
            and "/groups/" not in h and len(h) > 2]
    print("== MEMBERS page-type link candidates ==")
    print("total links:", len(links), "| vanity candidates:", len(set(cand)))
    print("sample:", json.dumps(sorted(set(cand))[:15], ensure_ascii=False))
finally:
    ctx.close(); pw.stop()
