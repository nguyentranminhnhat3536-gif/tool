"""Local dashboard for the tools included in the portable release."""

import argparse
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Lock, Timer
from urllib.parse import urlsplit
import webbrowser

ROOT = Path(__file__).resolve().parent
TOOLS = ROOT / "marketing-suite"
sys.path[:0] = [str(TOOLS), str(ROOT / "fanpage")]

import heybay_daily_report as reports
import soan_binh_luan as drafts
import verify_live_comments as audit
from suite_bridge import FanpageService


def required(body, key):
    value = body.get(key)
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"Vui lòng nhập {key}.")
    return value.strip()


def run_tool(name, args, folder, **env):
    import os

    subprocess.run(
        [sys.executable, "-B", "-X", "utf8", str(TOOLS / name), *args],
        cwd=folder,
        env={**os.environ, **env},
        timeout=120,
        capture_output=True,
        check=True,
    )


def compare_seo(body):
    home = required(body, "website")
    others = required(body, "đối thủ").replace(",", "\n").replace(";", "\n").splitlines()
    urls = [home] + [url.strip() for url in others if url.strip()]
    if not 2 <= len(urls) <= 5:
        raise ValueError("Nhập từ 1 đến 4 URL đối thủ.")
    for url in urls:
        parts = urlsplit(url)
        if parts.scheme not in ("http", "https") or not parts.hostname or parts.username or parts.password:
            raise ValueError("Dùng URL đầy đủ, bắt đầu bằng http:// hoặc https://.")
    with TemporaryDirectory(prefix="marketing-seo-") as tmp:
        run_tool("seo_competitor.py", ["--url", home, "--competitors", "\n".join(urls[1:]), "--out", tmp], tmp)
        folder = Path(tmp)
        return {
            "summary": json.loads((folder / "summary.json").read_text(encoding="utf-8")),
            "html": (folder / "compare.html").read_text(encoding="utf-8"),
            "csv": (folder / "compare.csv").read_text(encoding="utf-8-sig"),
        }


def weekly_report():
    with TemporaryDirectory(prefix="marketing-reports-") as tmp:
        run_tool(
            "heybay_weekly_report.py", [], tmp,
            HEYBAY_REPORT_DIR=tmp, PANEL_DATA=str(TOOLS / "data"),
        )
        output = next(Path(tmp).glob("Bao-Cao*.csv"))
        return {"filename": output.name, "csv": output.read_text(encoding="utf-8-sig")}


def make_handler(fanpage, token):
    draft_lock = Lock()
    fanpage_lock = Lock()
    static = {
        "/": ("index.html", "text/html; charset=utf-8"),
        "/dashboard.css": ("dashboard.css", "text/css; charset=utf-8"),
        "/dashboard.js": ("dashboard.js", "text/javascript; charset=utf-8"),
    }

    def get_drafts():
        with draft_lock:
            return {"drafts": list(reversed(drafts.read_rows()))}

    def get_pages():
        state = fanpage.get_state()
        return {key: state[key] for key in ("pages", "posts", "scheduler", "graph_version")}

    def create_draft(body):
        link = required(body, "link bài")
        owner = required(body, "người viết")
        article = required(body, "nội dung bài")
        with draft_lock:
            return drafts.soan(link, owner, article)

    def verify(body):
        snapshot = json.loads(required(body, "dữ liệu JSON"))
        author = required(body, "tác giả")
        comment = required(body, "nội dung bình luận")
        return audit.evaluate_dom_snapshot(snapshot, expected_author=author, expected_comment=comment)

    def save_page(body):
        page_name = required(body, "tên Fanpage")
        graph_page_id = required(body, "Page ID")
        if not graph_page_id.isascii() or not graph_page_id.isdecimal():
            raise ValueError("Page ID phải là dãy chữ số.")
        with fanpage_lock:
            return fanpage.upsert_page_setup({
                "page_name": page_name, "graph_page_id": graph_page_id,
                "access_token": required(body, "Page Access Token"),
                "account_name": f"Fanpage {graph_page_id}",
            })

    def create_post(body):
        action = body.get("action")
        schedule = ""
        if action == "scheduled":
            schedule = datetime.fromisoformat(required(body, "giờ đăng"))
            if schedule.tzinfo or schedule <= datetime.now():
                raise ValueError("Chọn giờ đăng trong tương lai theo giờ máy.")
            schedule = schedule.isoformat(timespec="seconds")
        return fanpage.create_posts({
            "caption": required(body, "nội dung bài"),
            "page_id": int(required(body, "Fanpage")),
            "action": "scheduled" if schedule else "draft",
            "scheduled_at": schedule,
        })

    def scheduler(body):
        if body.get("running") is True:
            fanpage.scheduler.start()
        else:
            fanpage.scheduler.stop()
        return fanpage.scheduler.status()

    get_actions = {
        "/api/report": lambda: reports.report(TOOLS / "data", datetime.now(reports.VIETNAM)),
        "/api/drafts": get_drafts,
        "/api/pages": get_pages,
    }
    post_actions = {
        "/api/report/weekly": lambda body: weekly_report(),
        "/api/drafts": create_draft,
        "/api/verify": verify,
        "/api/seo": compare_seo,
        "/api/pages": save_page,
        "/api/pages/test": lambda body: fanpage.test_page(int(required(body, "id"))),
        "/api/posts": create_post,
        "/api/posts/publish": lambda body: fanpage.publish_one(int(required(body, "id"))),
        "/api/scheduler": scheduler,
    }

    class Handler(BaseHTTPRequestHandler):
        def respond(self, data, mime_type, code=200):
            self.send_response(code)
            self.send_header("Content-Type", mime_type)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Referrer-Policy", "no-referrer")
            self.send_header("Content-Security-Policy",
                             "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'")
            self.end_headers()
            self.wfile.write(data)

        def reply(self, result, code=200):
            self.respond(json.dumps(result, ensure_ascii=False).encode("utf-8"),
                         "application/json; charset=utf-8", code)

        def valid_host(self):
            return self.headers.get("Host") == f"127.0.0.1:{self.server.server_port}"

        def authorized(self):
            return self.headers.get("X-Marketing-Session") == token

        def perform(self, action, *args):
            try:
                result = action(*args)
            except json.JSONDecodeError:
                return self.reply({"error": "Dữ liệu JSON không hợp lệ."}, 400)
            except (ValueError, drafts.AgentError) as error:
                return self.reply({"error": str(error)}, 400)
            except subprocess.TimeoutExpired:
                return self.reply({"error": "Công cụ phản hồi quá lâu. Thử lại."}, 504)
            except Exception:
                return self.reply({"error": "Không hoàn thành được tác vụ. Kiểm tra dữ liệu và môi trường."}, 500)
            self.reply(result)

        def do_GET(self):
            if not self.valid_host():
                return self.reply({"error": "Địa chỉ không hợp lệ."}, 403)
            path = urlsplit(self.path).path
            if path == "/favicon.ico":
                return self.respond(b"", "image/x-icon", 204)
            if path in static:
                name, mime_type = static[path]
                data = (ROOT / name).read_bytes()
                return self.respond(data.replace(b"__LOCAL_SESSION__", token.encode()) if path == "/" else data, mime_type)
            if not self.authorized():
                return self.reply({"error": "Tải lại giao diện để tiếp tục."}, 403)
            if path in get_actions:
                return self.perform(get_actions[path])
            self.reply({"error": "Không tìm thấy mục này."}, 404)

        def do_POST(self):
            origin = f"http://127.0.0.1:{self.server.server_port}"
            if not self.valid_host() or not self.authorized() or self.headers.get("Origin") != origin:
                return self.reply({"error": "Tải lại giao diện để tiếp tục."}, 403)
            if self.headers.get_content_type() != "application/json":
                return self.reply({"error": "Yêu cầu dữ liệu JSON."}, 415)
            action = post_actions.get(urlsplit(self.path).path)
            if not action:
                return self.reply({"error": "Không tìm thấy tác vụ."}, 404)
            try:
                length = int(self.headers.get("Content-Length", 0))
                if not 0 < length <= 2_000_000:
                    return self.reply({"error": "Dữ liệu trống hoặc vượt 2 MB."}, 400)
                self.connection.settimeout(10)
                body = json.loads(self.rfile.read(length))
                if not isinstance(body, dict):
                    raise ValueError()
            except (ValueError, OSError):
                return self.reply({"error": "Dữ liệu JSON không hợp lệ."}, 400)
            self.perform(action, body)

    return Handler


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()
    fanpage = FanpageService()
    with ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(fanpage, secrets.token_urlsafe(24))) as server:
        url = f"http://127.0.0.1:{server.server_port}/"
        print(url, flush=True)
        if not args.no_browser:
            timer = Timer(0.1, webbrowser.open, args=(url,))
            timer.daemon = True
            timer.start()
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            fanpage.scheduler.stop()


if __name__ == "__main__":
    main()
