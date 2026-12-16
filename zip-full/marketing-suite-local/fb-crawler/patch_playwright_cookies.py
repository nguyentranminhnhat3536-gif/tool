import os

p = "/home/ethan/fb-crawler/worker/engines/playwright_engine.py"
src = open(p).read()

helper = '''
def _inject_cookies_file(ctx) -> None:
    """Inject FB_COOKIES_FILE (Netscape format) into a fresh context.

    Cookies added this way do not reliably persist into the on-disk
    profile, so every launch re-injects from the file — replacing the
    file is enough to refresh the session.
    """
    path = os.environ.get("FB_COOKIES_FILE")
    if not path or not os.path.exists(path):
        return
    cookies = []
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                line = line.rstrip("\\n")
                if not line or line.startswith("#"):
                    continue
                parts = line.split("\\t")
                if len(parts) < 7:
                    continue
                domain, _flag, cpath, secure, expires, name, value = parts[:7]
                c = {"name": name, "value": value, "domain": domain,
                     "path": cpath or "/", "secure": secure.upper() == "TRUE"}
                try:
                    exp = int(expires)
                    if exp > 0:
                        c["expires"] = exp
                except ValueError:
                    pass
                cookies.append(c)
    except OSError:
        return
    if cookies:
        try:
            ctx.add_cookies(cookies)
        except Exception:
            pass


'''
anchor = "def _open_context():"
assert anchor in src, "anchor missing"
if "_inject_cookies_file" not in src:
    src = src.replace(anchor, helper + anchor, 1)

old = """    ctx = pw.chromium.launch_persistent_context(
        user_data_dir(), headless=True,
        args=["--no-sandbox", "--disable-dev-shm-usage"])
    return pw, ctx"""
new = """    ctx = pw.chromium.launch_persistent_context(
        user_data_dir(), headless=True,
        args=["--no-sandbox", "--disable-dev-shm-usage"])
    _inject_cookies_file(ctx)
    return pw, ctx"""
if new not in src:
    assert old in src, "launch block missing"
    src = src.replace(old, new, 1)
open(p, "w").write(src)
print("patched OK")
