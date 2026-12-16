"""Join Facebook groups with the worker's phụ session (cookies auto-injected
by the patched _open_context). One context per group, human-paced.

Usage: .venv/bin/python join_groups.py groups.txt results.jsonl
- groups.txt: one group id/slug per line.
- Stops the whole batch on checkpoint/login (session trouble).
- Membership questions are NEVER answered: the group is logged as
  "question" for manual handling.
"""
import json
import random
import re
import sys
import time

sys.path.insert(0, "/home/ethan/fb-crawler")
from worker.engines.playwright_engine import _open_context, _classify_page

JOIN_TEXTS = ["tham gia nhóm", "tham gia", "join group", "join"]
MEMBER_TEXTS = ["đã tham gia", "joined", "đã là thành viên"]
PENDING_TEXTS = ["đang chờ", "chờ duyệt", "pending", "hủy yêu cầu", "cancel request"]


def find_button(page, texts):
    for t in texts:
        try:
            loc = page.get_by_role("button", name=re.compile(re.escape(t), re.I))
            if loc.count() > 0 and loc.first.is_visible():
                return loc.first
        except Exception:
            continue
    return None


def page_text(page):
    try:
        return page.inner_text("body")
    except Exception:
        return ""


def join_one(group):
    pw, ctx = _open_context()
    try:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(f"https://www.facebook.com/groups/{group}",
                  wait_until="domcontentloaded", timeout=60000)
        page.wait_for_timeout(random.randint(3500, 6000))
        status = _classify_page(page.url, page_text(page)[:2000])
        if status:
            return status  # checkpoint / login_required -> caller aborts
        text = page_text(page)
        low = text.lower()
        if any(t in low for t in MEMBER_TEXTS) and not find_button(page, JOIN_TEXTS[:2]):
            return "already_member"
        btn = find_button(page, JOIN_TEXTS)
        if btn is None:
            if any(t in low for t in MEMBER_TEXTS):
                return "already_member"
            return "no_button"
        btn.click()
        page.wait_for_timeout(random.randint(3000, 5000))
        # Membership-question dialog? Never answer — record and bail.
        try:
            dialog = page.locator("div[role='dialog']")
            if dialog.count() > 0 and dialog.first.is_visible():
                dtext = dialog.first.inner_text().lower()
                if any(k in dtext for k in ("câu hỏi", "question", "trả lời", "answer")):
                    page.keyboard.press("Escape")
                    return "question"
        except Exception:
            pass
        text2 = page_text(page).lower()
        if any(t in text2 for t in PENDING_TEXTS):
            return "pending"
        if any(t in text2 for t in MEMBER_TEXTS):
            return "joined"
        if find_button(page, JOIN_TEXTS) is None:
            return "pending"
        return "clicked_unknown"
    finally:
        ctx.close()
        pw.stop()


def main():
    groups_file, results_file = sys.argv[1], sys.argv[2]
    groups = [ln.strip() for ln in open(groups_file) if ln.strip()]
    print(f"batch: {len(groups)} groups", flush=True)
    for i, g in enumerate(groups, 1):
        try:
            res = join_one(g)
        except Exception as exc:
            res = "error:" + str(exc)[:120]
        with open(results_file, "a", encoding="utf-8") as f:
            f.write(json.dumps({"group": g, "result": res}) + "\n")
        print(f"[{i}/{len(groups)}] {g} -> {res}", flush=True)
        if res in ("checkpoint", "login_required"):
            print("ABORT: session trouble, stopping batch", flush=True)
            break
        if i < len(groups):
            time.sleep(random.randint(50, 110))
    print("JOIN BATCH DONE", flush=True)


if __name__ == "__main__":
    main()
