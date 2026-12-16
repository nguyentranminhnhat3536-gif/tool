#!/usr/bin/env python3
"""Sua phat hien login cua playwright_engine:
1) LOGIN_MARKERS dang ASCII khong dau -> khong bao gio khop text tieng Viet co dau
   FB tra ve. Them ban co dau dung cua marker cu.
2) fetch_group_members / fetch_group_posts: khi trich xuat ra 0 ket qua ma trang
   chua form dang nhap (Email hoac dien thoai / Mat khau) -> login_required,
   khong bao ok/0 gia nua. Marker form chi ap dung o nhanh ket-qua-rong nen
   khong dung nham trang feed cong khai (van co bai viet)."""
import shutil, sys

P = "/home/ethan/fb-crawler/worker/engines/playwright_engine.py"
src = open(P).read()
if "đăng nhập để tiếp tục" in src:
    print("already patched"); sys.exit(0)
shutil.copy(P, P + ".bak-login-20261121")

old_markers = '''LOGIN_MARKERS = ("/login", "dang nhap de tiep tuc", "log in to continue",
                 "you must log in")'''
new_markers = '''LOGIN_MARKERS = ("/login", "dang nhap de tiep tuc", "log in to continue",
                 "you must log in", "đăng nhập để tiếp tục")
LOGIN_FORM_MARKERS = ("email hoặc điện thoại", "email or phone", "mật khẩu")'''
assert old_markers in src
src = src.replace(old_markers, new_markers, 1)

old_members = '''        return {"members": members[:max_members], "status": "ok"}
    except Exception as exc:
        return {"members": [], "status": "error", "detail": str(exc)[:300]}'''
new_members = '''        if not members:
            body_low = page.inner_text("body")[:3000].lower()
            if any(m in body_low for m in LOGIN_FORM_MARKERS):
                return {"members": [], "status": "login_required"}
        return {"members": members[:max_members], "status": "ok"}
    except Exception as exc:
        return {"members": [], "status": "error", "detail": str(exc)[:300]}'''
assert old_members in src
src = src.replace(old_members, new_members, 1)

old_posts = '''        posts = page.evaluate(_EXTRACT_POSTS_JS)
        return {"posts": posts, "status": "ok"}'''
new_posts = '''        posts = page.evaluate(_EXTRACT_POSTS_JS)
        if not posts:
            body_low = page.inner_text("body")[:3000].lower()
            if any(m in body_low for m in LOGIN_FORM_MARKERS):
                return {"posts": [], "status": "login_required"}
        return {"posts": posts, "status": "ok"}'''
assert old_posts in src
src = src.replace(old_posts, new_posts, 1)

open(P, "w").write(src)
print("patched OK")
