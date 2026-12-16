#!/usr/bin/env python3
"""READ-ONLY health probe: open facebook.com once per pool profile, classify, read display name. No login, no clicks."""
import sys, time, json
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe

DIRS = [
    ("main", "/home/ethan/fb-crawler/data/fb-profile"),
    ("acc3", "/home/ethan/fb-crawler/data/fb-profile-acc3"),
    ("acc4", "/home/ethan/fb-crawler/data/fb-profile-acc4"),
    ("acc5", "/home/ethan/fb-crawler/data/fb-profile-acc5"),
    ("acc6", "/home/ethan/fb-crawler/data/fb-profile-acc6"),
    ("acc7", "/home/ethan/fb-crawler/data/fb-profile-acc7"),
]

NAME_JS = r"""
() => {
  const out = {name: "", profileHref: ""};
  const links = [...document.querySelectorAll(a[href])];
  // left-nav / top profile link: href ends with profile slug or profile.php, text = name
  for (const a of links) {
    const h = a.getAttribute(href) || ;
    if (h === /me/ || h === /me || h.includes(facebook.com/me)) {
      const t = (a.innerText || a.getAttribute(aria-label) || ).trim();
      if (t) { out.name = t.split(n)[0]; out.profileHref = h; return out; }
    }
  }
  // fallback: aria-label on account button / avatar
  const cand = document.querySelector([aria-label*=Trang cá nhân], [aria-label*=profile i]);
  if (cand) { out.name = cand.getAttribute(aria-label) || ; }
  return out;
}
"""

print("POOL_STATUS:", json.dumps(pe.pool_status(), ensure_ascii=False))
results = []
for label, d in DIRS:
    rec = {"label": label, "dir": d}
    pw = ctx = None
    try:
        pw, ctx = pe._open_context(d)
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto("https://www.facebook.com/", wait_until="domcontentloaded", timeout=60000)
        time.sleep(6)
        url = page.url
        try:
            text = page.inner_text("body")[:3000]
        except Exception:
            text = ""
        cls = pe._classify_page(url, text)
        cookies = {c["name"] for c in ctx.cookies()}
        rec["has_c_user"] = "c_user" in cookies
        rec["has_xs"] = "xs" in cookies
        if cls:
            rec["status"] = cls
            rec["url"] = url[:110]
        else:
            info = page.evaluate(NAME_JS)
            rec["status"] = "ok"
            rec["display_name"] = (info.get("name") or "")[:60]
            rec["url"] = url[:110]
            rec["text_hint"] = text[:120].replace("\n", " | ")
    except Exception as e:
        rec["status"] = "error"
        rec["error"] = f"{type(e).__name__}: {str(e)[:160]}"
    finally:
        try:
            if ctx: ctx.close()
        except Exception: pass
        try:
            if pw: pw.stop()
        except Exception: pass
    results.append(rec)
    print("RESULT:", json.dumps(rec, ensure_ascii=False), flush=True)
    time.sleep(8)
print("DONE")
