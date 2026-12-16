"""Share engine — PILOT: share a Facebook Page post into a group.

WHY THIS EXISTS: Meta removed the Groups API + publish_to_groups on
2024-04-22, so no API/n8n node can post into a group. The only remaining
route is a real logged-in browser session — the same session this worker
already reuses for crawling (see playwright_engine). n8n orchestrates
(queue, rotation, captions, logging); this engine is only the hand that
clicks Share.

SAFETY DESIGN:
- dry_run=True is the DEFAULT and touches nothing on Facebook: it only
  validates inputs and reports whether a session file is present.
- Live mode stops immediately on login wall / checkpoint and reports the
  status (login_required / checkpoint) — it never tries to log in, never
  sees a password, never bypasses a check.
- One call = one share into one group. Pacing/rotation/circuit-breaking
  live in n8n, not here.
- The Facebook share-dialog DOM changes often: every step that cannot be
  found returns a precise status (share_button_not_found,
  group_option_not_found, group_not_found_in_dialog, post_button_not_found)
  so the first live pilot run can calibrate selectors from real evidence
  instead of guessing silently.
"""
from __future__ import annotations

import re

from . import playwright_engine as pe

ENGINE_NAME = "share-playwright"

_POST_URL_HINTS = ("/posts/", "story_fbid", "/share/", "/videos/", "photo")
# NOTE: the pilot account's Facebook UI language is RUSSIAN (learned from
# the live dialog sample on 2026-11-21: header "Публикация"), so Russian
# labels are first-class here, not a fallback.
_SHARE_LABELS = ("share", "chia se", "chia sẻ", "поделиться")
_GROUP_OPTION_LABELS = ("share to a group", "share in a group",
                        "chia sẻ lên nhóm", "chia sẻ vào nhóm",
                        "chia se len nhom", "chia se vao nhom",
                        "поделиться в группе", "в группе")
_POST_BUTTON_LABELS = ("post", "share now", "share", "đăng bài", "đăng",
                       "chia sẻ ngay", "chia sẻ", "dang",
                       "опубликовать", "поделиться")


_PICK_GROUP_JS = r"""
(groupName) => {
  const norm = (s) => (s || '').normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd').replace(/Đ/g, 'D').toLowerCase();
  const words = norm(groupName).split(/\s+/).filter(Boolean);
  if (!words.length) return null;
  // Tien to dai nhat truoc (7 -> 2 tu): nhieu nhom bat dau giong nhau
  // ("Cong Dong Thiet Ke Website..." x2) — token 2 tu se chon nham nhom.
  const tokens = [];
  for (let n = Math.min(7, words.length); n >= 2; n--) {
    tokens.push(words.slice(0, n).join(' '));
  }
  if (words.length === 1) tokens.push(words[0]);
  const vis = (el) => !!(el.offsetWidth || el.offsetHeight);
  const dlgs = document.querySelectorAll('[role="dialog"]');
  for (const token of tokens) {
    for (let i = dlgs.length - 1; i >= 0; i--) {
      const sels = ['[role="option"], [role="listitem"], [role="button"]', 'div, span'];
      for (const sel of sels) {
        const els = dlgs[i].querySelectorAll(sel);
        for (const el of els) {
          if (!vis(el) || el.querySelector('input')) continue;
          if (norm(el.innerText).includes(token)) {
            const row = el.closest('[role="button"], [role="option"], [role="listitem"]') || el;
            // Chi tim + dua vao khung nhin; click THAT do Playwright lam
            // (click JS .click() khong kich duoc handler cua FB tren ban
            // headless — da chung minh 21/11: bao clicked nhung picker
            // khong chuyen). Tra ve element de ben ngoai click.
            row.scrollIntoView({ block: 'center' });
            return row;
          }
        }
      }
    }
  }
  return null;
}
"""


_SCROLL_DIALOG_JS = r"""
() => {
  const dlgs = document.querySelectorAll('[role="dialog"]');
  if (!dlgs.length) return false;
  const dlg = dlgs[dlgs.length - 1];
  let best = null;
  dlg.querySelectorAll('*').forEach((el) => {
    if (el.scrollHeight > el.clientHeight + 50) {
      if (!best || el.scrollHeight > best.scrollHeight) best = el;
    }
  });
  if (!best) return false;
  const before = best.scrollTop;
  best.scrollTop = before + 220;
  return best.scrollTop > before;
}
"""


def validate_share_inputs(post_url: str, group_id: str) -> str | None:
    """Return an error string, or None when inputs look shareable."""
    url = (post_url or "").strip()
    if "facebook.com" not in url:
        return "post_url must be a facebook.com URL"
    if not any(h in url for h in _POST_URL_HINTS):
        return "post_url does not look like a post/video/photo URL"
    gid = (group_id or "").strip()
    if not gid or "/" in gid or " " in gid:
        return "group_id must be a numeric id or group slug"
    return None


def _find_clickable(page, labels, role="button"):
    """First visible element whose accessible name / text matches a label."""
    for label in labels:
        try:
            loc = page.get_by_role(role, name=re.compile(label, re.I))
            if loc.count() and loc.first.is_visible():
                return loc.first
        except Exception:
            pass
    return None


_DEBUG_JS = r"""
() => {
  const vis = el => !!(el.offsetWidth || el.offsetHeight);
  const btns = [];
  document.querySelectorAll('button, [role="button"]').forEach(b => {
    if (!vis(b)) return;
    const t = ((b.getAttribute('aria-label') || '') + ' ' + (b.innerText || '')).trim().slice(0, 70);
    if (t) btns.push(t);
  });
  const dlgs = [];
  document.querySelectorAll('[role="dialog"]').forEach(d => {
    if (vis(d)) dlgs.push((d.innerText || '').slice(0, 220).replace(/\n/g, ' | '));
  });
  return {buttons: btns.slice(0, 60), dialogs: dlgs.slice(0, 5),
          url: location.href};
}
"""


def share_post_to_group(post_url: str, group_id: str, group_name: str = "",
                        caption: str = "", dry_run: bool = True,
                        debug: bool = False) -> dict:
    """Share one post into one group. Never raises for FB-side problems."""
    err = validate_share_inputs(post_url, group_id)
    if err:
        return {"status": "invalid_input", "detail": err,
                "group_id": group_id, "post_url": post_url}
    base = {"group_id": group_id, "group_name": group_name,
            "post_url": post_url, "engine_used": ENGINE_NAME}
    if dry_run:
        return {**base, "status": "dry_run_ok",
                "session_present": pe.session_present(),
                "detail": "validated only — nothing was clicked or posted"}
    if not pe.session_present():
        return {**base, "status": "login_required",
                "detail": "no browser session on worker"}
    # GHIM profile acc chinh cho SHARE (23/11): pool xoay vong chi dung
    # cho CAO (doc). Share ma xoay sang acc3/acc4 (moi vao 7/85 nhom)
    # thi nhom khong co trong picker la dung — sang 23/11 ~45% luot
    # share chet group_not_found vi ly do nay, khong phai loi tim nhom.
    pw, ctx = pe._open_context(pe.user_data_dir())
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(post_url, wait_until="domcontentloaded", timeout=60000)
        pe._human_pause(page)
        status = pe._classify_page(page.url, page.inner_text("body")[:2000])
        if status:
            return {**base, "status": status}
        # The action bar renders late on permalink pages — retry with
        # scroll + longer pauses before giving up (flaky on 2026-11-21).
        btn = None
        for _try in range(3):
            btn = _find_clickable(page, _SHARE_LABELS)
            if btn is not None:
                break
            try:
                page.mouse.wheel(0, 600)
            except Exception:
                pass
            pe._human_pause(page, 3.0, 5.0)
        if btn is None:
            detail = page.url
            if debug:
                try:
                    import json as _json
                    detail += " debug=" + _json.dumps(
                        page.evaluate(_DEBUG_JS), ensure_ascii=False)[:1800]
                except Exception as exc:
                    detail += f" debug failed: {exc}"
            return {**base, "status": "share_button_not_found",
                    "detail": detail}
        btn.click()
        pe._human_pause(page)
        opt = _find_clickable(page, _GROUP_OPTION_LABELS, role="menuitem") \
            or _find_clickable(page, _GROUP_OPTION_LABELS)
        if opt is None:
            return {**base, "status": "group_option_not_found",
                    "detail": page.url}
        opt.click()
        pe._human_pause(page)
        # Group picker (UI tieng Viet 2026-11-21): hop thoai "Chia se len
        # nhom" co o "Tim kiem nhom" + danh sach nhom. Ban cu tim o go
        # trang nen truot (typed=False) — ban nay cho picker render han
        # va chi tim o nhap TRONG dialog cuoi cung.
        query = (group_name or group_id).strip()
        short_q = query[:24].strip()
        # Chon nhom trong picker — 2 tang (cap nhat 23/11):
        # Tang 1: go nguyen ten nhom (CO DAU) vao o tim kiem cua picker.
        # Bai hoc 21/11 chi dung cho go KHONG DAU ("HANG CHINA" truot vi
        # ten that co dau). Luc do acc moi vao ~15 nhom nen quet cuon la
        # du; toi 23/11 acc da vao 85 nhom, danh sach ao hoa dai — quet
        # cuon truot hang loat nhom o giua danh sach (group_not_found
        # ~45% luot du nhom co that). Go tim kiem loc danh sach xuong
        # vai dong la het truot. Go xong khong thay thi xoa o tim kiem
        # va roi xuong tang 2.
        # Tang 2: quet cuon + khop JS khong dau nhu cu (du phong cho ten
        # nhom luu khong dau, o tim kiem khong khop duoc).
        picked = False
        pe._human_pause(page, 3.0, 4.0)
        search_q = query.split("|")[0].strip()
        try:
            inp = None
            # Chi dung o tim kiem CUA PICKER (placeholder "Tim kiem
            # nhom"). Probe 23/11: trang bai co 3 dialog chong nhau
            # (2 dialog xem bai + picker o tren cung) — quet input dai
            # tra se bat nham o nhap cua dialog xem bai phia duoi, go
            # vao do thi danh sach nhom khong loc duoc gi.
            try:
                by_ph = page.get_by_placeholder(
                    re.compile("tìm kiếm nhóm|tim kiem nhom|"
                               "search groups", re.I))
                if by_ph.count() and by_ph.first.is_visible():
                    inp = by_ph.first
            except Exception:
                inp = None
            if inp is None:
                last_dlg = page.locator('div[role="dialog"]').last
                cand = last_dlg.locator(
                    'input[type="search"], input[type="text"], '
                    'input:not([type])')
                for _i in range(cand.count()):
                    c = cand.nth(_i)
                    try:
                        if c.is_visible():
                            inp = c
                            break
                    except Exception:
                        continue
            if inp is not None and search_q:
                inp.click(timeout=5000)
                page.keyboard.type(search_q, delay=45)
                pe._human_pause(page, 1.8, 2.6)
                for _try in range(8):
                    el = None
                    try:
                        handle = page.evaluate_handle(_PICK_GROUP_JS, query)
                        el = handle.as_element() if handle else None
                    except Exception:
                        el = None
                    if el is not None:
                        try:
                            el.click(timeout=8000)
                            picked = True
                            break
                        except Exception:
                            try:
                                el.click(force=True, timeout=8000)
                                picked = True
                                break
                            except Exception:
                                pass
                    pe._human_pause(page, 0.7, 1.1)
                if not picked:
                    try:
                        inp.click(timeout=5000)
                        page.keyboard.press("Control+a")
                        page.keyboard.press("Backspace")
                    except Exception:
                        pass
                    pe._human_pause(page, 1.2, 1.8)
        except Exception:
            pass
        no_move = 0
        for _try in range(80):
            if picked:
                break
            el = None
            try:
                handle = page.evaluate_handle(_PICK_GROUP_JS, query)
                el = handle.as_element() if handle else None
            except Exception:
                el = None
            if el is not None:
                try:
                    el.click(timeout=8000)
                    picked = True
                    break
                except Exception:
                    try:
                        el.click(force=True, timeout=8000)
                        picked = True
                        break
                    except Exception:
                        pass
            try:
                moved = page.evaluate(_SCROLL_DIALOG_JS)
            except Exception:
                moved = False
            if not moved and el is None:
                # Picker render cham: vung cuon chua xuat hien thi
                # _SCROLL_DIALOG_JS tra False ngay — dung bo cuoc o
                # lan dau (loi 21/11 17:15+17:30: thoat sau 1 lan thu
                # du nhom co trong picker). Chi bo sau 5 lan lien tiep.
                no_move += 1
                if no_move >= 5:
                    break
            else:
                no_move = 0
            pe._human_pause(page, 0.8, 1.2)
        if not picked:
            sample = ""
            try:
                dlgs = page.locator('div[role="dialog"]')
                if dlgs.count():
                    sample = (dlgs.last.inner_text() or "")[:400].replace("\n", " | ")
            except Exception:
                pass
            return {**base, "status": "group_not_found_in_dialog",
                    "detail": f"scroll_scan query={short_q} dialog={sample}"}
        pe._human_pause(page)
        # Tim dialog composer that: co textbox nhin thay VA (chua
        # "Tao bai viet" HOAC khong phai post viewer "Bai viet cua..."),
        # va khong con la picker ("Tat ca cac nhom"). Composer co the
        # khong phai dialog cuoi cung (co lop phu de trong) nen quet
        # moi dialog tu cuoi ve dau. (Chung minh 21/11: click that mo
        # dialog "Tao bai viet" + nut "Dang".)
        composer = None
        for _try in range(8):
            try:
                dlgs = page.locator('div[role="dialog"]')
                for di in range(dlgs.count() - 1, -1, -1):
                    dlg = dlgs.nth(di)
                    tbs = dlg.locator('div[role="textbox"]')
                    any_vis = False
                    for k in range(tbs.count()):
                        try:
                            if tbs.nth(k).is_visible():
                                any_vis = True
                                break
                        except Exception:
                            pass
                    if not any_vis:
                        continue
                    txt = (dlg.inner_text() or "")[:300]
                    if "Tất cả các nhóm" in txt:
                        continue
                    if "Tạo bài viết" in txt or "Bài viết của" not in txt:
                        composer = dlg
                        break
            except Exception:
                pass
            if composer is not None:
                break
            pe._human_pause(page, 2.0, 3.0)
        if composer is None:
            detail = page.url
            if debug:
                try:
                    import json as _json
                    page.screenshot(path="/tmp/composer_fail.png")
                    dump = []
                    dlgs = page.locator('div[role="dialog"]')
                    for di in range(dlgs.count()):
                        tb = dlgs.nth(di).locator('div[role="textbox"]')
                        dump.append({
                            "dlg": di,
                            "textboxes": tb.count(),
                            "text": (dlgs.nth(di).inner_text() or "")[:160].replace("\n", " | "),
                        })
                    detail += " debug=" + _json.dumps(dump, ensure_ascii=False)[:1500]
                except Exception as exc:
                    detail += f" debug failed: {exc}"
            return {**base, "status": "group_click_no_composer",
                    "detail": detail}
        if caption:
            try:
                tbs = composer.locator('div[role="textbox"]')
                for k in range(tbs.count()):
                    box = tbs.nth(k)
                    if box.is_visible():
                        box.click()
                        page.keyboard.type(caption)
                        break
            except Exception:
                pass
            pe._human_pause(page)
        post_btn = None
        try:
            # Uu tien nut Dang ngay trong composer truoc
            for label in _POST_BUTTON_LABELS:
                loc = composer.get_by_role(
                    "button", name=re.compile(label, re.I))
                if loc.count() and loc.first.is_visible():
                    post_btn = loc.first
                    break
        except Exception:
            pass
        if post_btn is None:
            try:
                # The composer is usually the LAST dialog in the DOM (the
                # post viewer sits behind it) — scan dialogs back to front.
                dlgs = page.locator('div[role="dialog"]')
                for di in range(dlgs.count() - 1, -1, -1):
                    dlg = dlgs.nth(di)
                    for label in _POST_BUTTON_LABELS:
                        loc = dlg.get_by_role("button", name=re.compile(label, re.I))
                        if loc.count() and loc.first.is_visible():
                            post_btn = loc.first
                            break
                    if post_btn is not None:
                        break
            except Exception:
                pass
        if post_btn is None:
            post_btn = _find_clickable(page, _POST_BUTTON_LABELS)
        if post_btn is None:
            sample = ""
            try:
                dlg = page.locator('div[role="dialog"]').first
                if dlg.count():
                    sample = (dlg.inner_text() or "")[:400].replace("\n", " | ")
            except Exception:
                pass
            if debug:
                try:
                    import json as _json
                    sample = _json.dumps(page.evaluate(_DEBUG_JS),
                                         ensure_ascii=False)[:1800]
                except Exception as exc:
                    sample = f"debug failed: {exc}"
            return {**base, "status": "post_button_not_found",
                    "detail": f"{page.url} dialog={sample}"}
        post_btn.click()
        pe._human_pause(page, 3.0, 6.0)
        status = pe._classify_page(page.url, page.inner_text("body")[:2000])
        if status:
            return {**base, "status": status}
        return {**base, "status": "shared",
                "detail": "share dialog completed without a wall/error"}
    except Exception as exc:
        return {**base, "status": "error", "detail": str(exc)[:300]}
    finally:
        ctx.close()
        pw.stop()
