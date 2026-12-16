import sys, json, re
sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines import playwright_engine as pe
from worker.engines.share_engine import _find_clickable, _SHARE_LABELS, _GROUP_OPTION_LABELS

POST = "https://www.facebook.com/1406830809182431/posts/122113924647516872"
pw, ctx = pe._open_context()
try:
    page = ctx.pages[0] if ctx.pages else ctx.new_page()
    page.goto(POST, wait_until="domcontentloaded", timeout=60000)
    pe._human_pause(page)
    btn = None
    for _ in range(3):
        btn = _find_clickable(page, _SHARE_LABELS)
        if btn is not None: break
        page.mouse.wheel(0, 600); pe._human_pause(page, 3.0, 5.0)
    print("share btn:", btn is not None)
    btn.click(); pe._human_pause(page)
    opt = _find_clickable(page, _GROUP_OPTION_LABELS, role="menuitem") or _find_clickable(page, _GROUP_OPTION_LABELS)
    print("group option:", opt is not None)
    opt.click(); pe._human_pause(page, 3.0, 4.0)
    dump = page.evaluate(r"""() => {
      const out = {inputs: [], textboxes: [], dialogs: []};
      document.querySelectorAll('[role="dialog"]').forEach((d, di) => {
        out.dialogs.push((d.innerText || '').slice(0, 200).replace(/\n/g, ' | '));
        d.querySelectorAll('input').forEach(el => out.inputs.push({dlg: di, type: el.type || '', ph: el.placeholder || '', aria: el.getAttribute('aria-label') || '', vis: !!(el.offsetWidth || el.offsetHeight)}));
        d.querySelectorAll('[role="textbox"], [contenteditable="true"]').forEach(el => out.textboxes.push({dlg: di, aria: el.getAttribute('aria-label') || '', ph: el.getAttribute('data-placeholder') || el.getAttribute('placeholder') || '', vis: !!(el.offsetWidth || el.offsetHeight), txt: (el.innerText || '').slice(0, 40)}));
      });
      return out;
    }""")
    print(json.dumps(dump, ensure_ascii=False, indent=1)[:2500])
finally:
    try: ctx.close()
    except Exception: pass
    try: pw.stop()
    except Exception: pass
