"""Probe 2: chay dung _PICK_GROUP_JS cua engine tren picker that voi
query cua nhom bi truot, in ket qua tung token. Khong bam Dang."""
import sys

sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe
from worker.engines.share_engine import (
    _find_clickable, _SHARE_LABELS, _GROUP_OPTION_LABELS,
    _SCROLL_DIALOG_JS, _PICK_GROUP_JS)

DEBUG_JS = r"""
(groupName) => {
  const norm = (s) => (s || '').normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd').replace(/Đ/g, 'D').toLowerCase();
  const words = norm(groupName).split(/\s+/).filter(Boolean);
  const tokens = [];
  for (let n = Math.min(7, words.length); n >= 2; n--) {
    tokens.push(words.slice(0, n).join(' '));
  }
  const dlgs = document.querySelectorAll('[role="dialog"]');
  const report = {dialogs: dlgs.length, tokens: []};
  for (const token of tokens) {
    let hits = 0, sample = '';
    for (let i = 0; i < dlgs.length; i++) {
      const els = dlgs[i].querySelectorAll('div, span, [role="button"], [role="option"], [role="listitem"]');
      for (const el of els) {
        if (el.querySelector('input')) continue;
        const t = norm(el.innerText);
        if (t && t.includes(token) && t.length < 300) { hits++; if (!sample) sample = t.slice(0, 110); }
      }
    }
    report.tokens.push({token, hits, sample});
  }
  return report;
}
"""


def main():
    post_url, query = sys.argv[1], sys.argv[2]
    pw, ctx = pe._open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(post_url, wait_until="domcontentloaded", timeout=60000)
        pe._human_pause(page)
        btn = _find_clickable(page, _SHARE_LABELS)
        btn.click()
        pe._human_pause(page)
        opt = _find_clickable(page, _GROUP_OPTION_LABELS, role="menuitem") \
            or _find_clickable(page, _GROUP_OPTION_LABELS)
        opt.click()
        pe._human_pause(page, 3.0, 4.0)
        for attempt in range(8):
            rep = page.evaluate(DEBUG_JS, query)
            print(f"attempt {attempt}: dialogs={rep['dialogs']}")
            for t in rep["tokens"]:
                print("   token:", repr(t["token"]), "| hits:", t["hits"],
                      "| sample:", t["sample"][:80])
            handle = page.evaluate_handle(_PICK_GROUP_JS, query)
            el = handle.as_element() if handle else None
            if el is not None:
                txt = el.evaluate("e => (e.innerText || '').slice(0, 90)")
                print("   _PICK_GROUP_JS -> ELEMENT:", repr(txt))
                break
            else:
                print("   _PICK_GROUP_JS -> null")
            moved = page.evaluate(_SCROLL_DIALOG_JS)
            print("   scroll moved:", moved)
            if not moved:
                break
            pe._human_pause(page, 0.8, 1.2)
    finally:
        ctx.close()
        pw.stop()


if __name__ == "__main__":
    main()
