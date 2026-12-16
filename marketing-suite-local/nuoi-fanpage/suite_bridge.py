#!/usr/bin/env python3
"""
Marketing Suite Bridge for Nuôi Kênh Facebook Pro (Graph API + Parallel Per-Account Scheduler).

Chay doc lap khong can Streamlit:
    FB_DATA_DIR=/home/ethan/marketing-suite/data/fanpage FANPAGE_PORT=18725 python3 suite_bridge.py

Cung cap REST JSON tren 127.0.0.1:18725 (chi loopback, Marketing Suite Panel 3462 proxy qua /api/fanpage/*):
- Quan ly Fanpage & Page Access Token (KHONG bao gio tra token goc ra API)
- Kiem tra token song qua Meta Graph API
- Ho so nuoi kenh (warmup / grow / maintain / recover) + Health score 0-100 + Checklist ngay
- Len lich & dang bai song song theo tung tai khoan (ThreadPoolExecutor + SafetyGuard + atomic claim)
"""

from __future__ import annotations

import base64
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import sys
import uuid
from typing import Any
from urllib.parse import urlparse

ROOT_DIR = Path(__file__).resolve().parent
if str(ROOT_DIR) not in sys.path:
    sys.path.insert(0, str(ROOT_DIR))

from config import settings
from core.graph_api import GraphAPIError, test_page_token
from core.health import HealthEngine
from core.logger import get_activity_logger
from core.nurture import NurtureEngine
from core.personal_workflow import PersonalWorkflow, WorkflowConflict
from core.publisher import get_publisher
from core.safety import MODE_LIMITS, SafetyGuard
from core.scheduler import get_scheduler
from models.database import get_db


def mask_token(tok: str) -> str:
    t = (tok or "").strip()
    if not t:
        return ""
    if len(t) <= 10:
        return "***"
    return f"{t[:6]}…{t[-4:]}"


def sanitize_page(p: dict[str, Any]) -> dict[str, Any]:
    out = dict(p)
    raw_tok = out.pop("access_token", "") or ""
    out["has_token"] = bool(raw_tok.strip())
    out["token_masked"] = mask_token(raw_tok)
    return out


class FanpageService:
    """Testable business logic layer backing the HTTP bridge."""

    def __init__(self) -> None:
        self.db = get_db()
        self.personal = PersonalWorkflow(self.db)
        self.log = get_activity_logger()
        self.nurture = NurtureEngine()
        self.health = HealthEngine()
        self.safety = SafetyGuard()
        self.publisher = get_publisher()
        self.scheduler = get_scheduler()
        try:
            self.nurture.ensure_seed_templates()
        except Exception:
            pass

    def get_state(self) -> dict[str, Any]:
        today = datetime.now().strftime("%Y-%m-%d")
        accounts = self.db.list_accounts()
        pages_raw = self.db.list_pages()
        pages = [sanitize_page(p) for p in pages_raw]
        channels_raw = self.db.list_channels()
        channels = []
        for ch in channels_raw:
            cid = int(ch["id"])
            try:
                h = self.health.evaluate(cid, persist=False)
            except Exception:
                h = {"score": 0, "grade": "F", "recommendations": []}
            done, total = self.db.checklist_progress(cid, today)
            today_pub = self.db.count_published_on_date(
                int(ch["account_id"]), today, page_id=ch.get("page_id")
            )
            item = dict(ch)
            item["health"] = {
                "score": h.get("score", 0),
                "grade": h.get("grade", "F"),
                "recommendations": h.get("recommendations", [])[:4],
            }
            item["today_published"] = today_pub
            item["checklist_done"] = done
            item["checklist_total"] = total
            channels.append(item)

        posts = self.db.list_posts(limit=120)
        counts = self.db.count_posts_by_status()
        logs = self.db.list_logs(limit=60)
        return {
            "ok": True,
            "service_alive": True,
            "graph_version": settings.GRAPH_API_VERSION,
            "publish_mode": settings.PUBLISH_MODE,
            "accounts": accounts,
            "pages": pages,
            "channels": channels,
            "posts": posts,
            "counts": counts,
            "scheduler": self.scheduler.status(),
            "logs": logs,
            "mode_limits": MODE_LIMITS,
        }

    def upsert_page_setup(self, body: dict[str, Any]) -> dict[str, Any]:
        """Create or update an Account + Fanpage Graph API + Nurture Channel in one call."""
        page_name = (body.get("page_name") or "").strip()
        graph_page_id = (body.get("graph_page_id") or body.get("page_id") or "").strip()
        access_token = (body.get("access_token") or "").strip()
        if not page_name:
            raise ValueError("Thiếu tên Fanpage (page_name)")
        if not graph_page_id:
            raise ValueError("Thiếu Graph Page ID (graph_page_id)")

        account_id = body.get("account_id")
        account_name = (body.get("account_name") or "").strip()
        if account_id:
            acc = self.db.get_account(int(account_id))
            if not acc:
                raise ValueError(f"Không tìm thấy account_id={account_id}")
            acc_id = int(account_id)
        else:
            acc_label = account_name or f"Acc - {page_name}"
            existing = next((a for a in self.db.list_accounts() if a["name"] == acc_label), None)
            if existing:
                acc_id = int(existing["id"])
            else:
                slug = re.sub(r"[^a-zA-Z0-9_-]+", "_", acc_label).strip("_")[:40] or "acc"
                prof_dir = str(settings.SESSIONS_DIR / f"acc_{slug}")
                acc_id = self.db.create_account(
                    name=acc_label,
                    profile_dir=prof_dir,
                    notes=(body.get("notes") or "Graph API Fanpage").strip(),
                )

        if access_token:
            self.db.update_account_status(acc_id, "active")

        page_row_id = self.db.upsert_page(
            account_id=acc_id,
            page_name=page_name,
            page_url=(body.get("page_url") or f"https://www.facebook.com/{graph_page_id}").strip(),
            page_id=graph_page_id,
            is_default=bool(body.get("is_default", True)),
            graph_page_id=graph_page_id,
            access_token=access_token,
            token_note=(body.get("token_note") or "").strip(),
        )

        # Ensure a nurture channel exists for this page
        mode = (body.get("mode") or "grow").strip().lower()
        if mode not in MODE_LIMITS:
            mode = "grow"
        niche = (body.get("niche") or "").strip()
        existing_ch = next(
            (c for c in self.db.list_channels(acc_id) if c.get("page_id") == page_row_id),
            None,
        )
        limits = MODE_LIMITS[mode]
        max_day = int(body.get("max_posts_per_day") or limits["max_posts_per_day"])
        min_hours = float(body.get("min_hours_between_posts") or limits["min_hours"])
        if existing_ch:
            channel_id = int(existing_ch["id"])
            self.db.update_channel(
                channel_id,
                name=page_name,
                niche=niche or existing_ch.get("niche") or "",
                mode=mode,
                max_posts_per_day=max(1, min(5, max_day)),
                min_hours_between_posts=max(0.5, min_hours),
            )
        else:
            channel_id = self.nurture.create_channel_with_defaults(
                account_id=acc_id,
                name=page_name,
                page_id=page_row_id,
                niche=niche,
                mode=mode,
            )
            self.db.update_channel(
                channel_id,
                max_posts_per_day=max(1, min(5, max_day)),
                min_hours_between_posts=max(0.5, min_hours),
            )

        self.log.success(
            f"Lưu Fanpage '{page_name}' (Page ID={graph_page_id}, mode={mode})",
            category="account",
            account_id=acc_id,
        )
        page_safe = sanitize_page(self.db.get_page(page_row_id) or {})
        return {
            "ok": True,
            "account_id": acc_id,
            "page_id": page_row_id,
            "channel_id": channel_id,
            "page": page_safe,
        }

    def delete_page(self, page_row_id: int) -> dict[str, Any]:
        page = self.db.get_page(page_row_id)
        if not page:
            raise ValueError(f"Không tìm thấy Fanpage #{page_row_id}")
        self.db.delete_page(page_row_id)
        self.log.info(f"Đã xóa Fanpage #{page_row_id} ({page.get('page_name')})", category="account")
        return {"ok": True}

    def test_page(self, page_row_id: int) -> dict[str, Any]:
        page = self.db.get_page(page_row_id)
        if not page:
            raise ValueError(f"Không tìm thấy Fanpage #{page_row_id}")
        tok = (page.get("access_token") or "").strip()
        gpid = (page.get("graph_page_id") or page.get("page_id") or "").strip()
        if not tok:
            raise ValueError("Fanpage chưa cấu hình Page Access Token")
        try:
            res = test_page_token(tok, gpid)
            self.db.update_account_status(int(page["account_id"]), "active")
            self.log.success(
                f"Test Graph API OK cho '{page.get('page_name')}' (id={gpid})",
                category="account",
                account_id=int(page["account_id"]),
            )
            return {"ok": True, "result": res}
        except (GraphAPIError, ValueError) as exc:
            self.log.error(
                f"Test Graph API lỗi cho '{page.get('page_name')}': {exc}",
                category="account",
                account_id=int(page["account_id"]),
            )
            return {"ok": False, "error": str(exc)}

    def update_channel_mode(self, channel_id: int, body: dict[str, Any]) -> dict[str, Any]:
        ch = self.db.get_channel(channel_id)
        if not ch:
            raise ValueError(f"Không tìm thấy kênh #{channel_id}")
        mode = (body.get("mode") or ch.get("mode") or "grow").strip().lower()
        if mode not in MODE_LIMITS:
            raise ValueError("Mode phải là warmup | grow | maintain | recover")
        defaults = MODE_LIMITS[mode]
        max_day = int(body.get("max_posts_per_day") or defaults["max_posts_per_day"])
        min_hours = float(body.get("min_hours_between_posts") or defaults["min_hours"])
        self.db.update_channel(
            channel_id,
            mode=mode,
            max_posts_per_day=max(1, min(5, max_day)),
            min_hours_between_posts=max(0.5, min_hours),
            niche=(body.get("niche") if body.get("niche") is not None else ch.get("niche", "")),
        )
        return {"ok": True, "channel": self.db.get_channel(channel_id)}

    def channel_checklist(self, channel_id: int, body: dict[str, Any] | None = None) -> dict[str, Any]:
        body = body or {}
        day = (body.get("day") or datetime.now().strftime("%Y-%m-%d")).strip()
        if body.get("toggle_id") is not None:
            self.db.set_checklist_done(int(body["toggle_id"]), bool(body.get("done", True)))
        items = self.db.list_checklist(channel_id, day)
        if not items:
            items = self.nurture.generate_daily_checklist(channel_id, day)
        done, total = self.db.checklist_progress(channel_id, day)
        return {"ok": True, "day": day, "done": done, "total": total, "items": items}

    def create_posts(self, body: dict[str, Any]) -> dict[str, Any]:
        """Create 1 or many posts (fan-out across multiple Fanpages if page_ids is provided)."""
        caption = (body.get("caption") or "").strip()
        link_url = (body.get("link_url") or "").strip()
        media_paths = body.get("media_paths") or []
        if isinstance(media_paths, str):
            media_paths = [x.strip() for x in media_paths.splitlines() if x.strip()]
        if not caption and not link_url and not media_paths:
            raise ValueError("Cần nhập nội dung caption, link hoặc ảnh")

        page_ids = body.get("page_ids") or []
        if not page_ids and body.get("page_id") is not None:
            page_ids = [int(body["page_id"])]
        if not page_ids:
            raise ValueError("Chưa chọn Fanpage để đăng (page_ids)")

        action = (body.get("action") or body.get("status") or "scheduled").strip().lower()
        scheduled_at = (body.get("scheduled_at") or "").strip() or None
        if scheduled_at and "T" in scheduled_at:
            scheduled_at = scheduled_at.replace("T", " ")
            if len(scheduled_at) == 16:
                scheduled_at += ":00"
        if action == "scheduled" and not scheduled_at:
            scheduled_at = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        db_status = "scheduled" if action in ("scheduled", "publish_now") else "draft"
        pillar = (body.get("pillar") or "value").strip()

        created_ids: list[int] = []
        for pid in page_ids:
            page = self.db.get_page(int(pid))
            if not page:
                continue
            acc_id = int(page["account_id"])
            ch = next((c for c in self.db.list_channels(acc_id) if c.get("page_id") == int(pid)), None)
            post_id = self.db.create_post(
                account_id=acc_id,
                caption=caption,
                media_paths=media_paths,
                link_url=link_url,
                page_id=int(pid),
                target_type="page",
                status=db_status,
                scheduled_at=scheduled_at if db_status == "scheduled" else None,
                channel_id=int(ch["id"]) if ch else None,
                pillar=pillar,
            )
            created_ids.append(post_id)

        if not created_ids:
            raise ValueError("Không tìm thấy Fanpage hợp lệ nào")

        publish_summary = None
        if action == "publish_now":
            publish_summary = self.scheduler.publish_batch_parallel(created_ids)

        return {
            "ok": True,
            "created_ids": created_ids,
            "publish_summary": publish_summary,
        }

    def publish_one(self, post_id: int, skip_safety: bool = False) -> dict[str, Any]:
        ok = self.publisher.publish_post(post_id, skip_safety=skip_safety)
        post = self.db.get_post(post_id)
        return {
            "ok": ok,
            "post": post,
            "error": (post or {}).get("error_message", "") if not ok else "",
        }

    def publish_parallel(self, post_ids: list[int] | None = None) -> dict[str, Any]:
        if not post_ids:
            due = self.db.get_due_scheduled_posts()
            if not due:
                due = self.db.list_posts(status="scheduled", limit=50)
            post_ids = [int(p["id"]) for p in due]
        return self.scheduler.publish_batch_parallel(post_ids)

    def delete_post(self, post_id: int) -> dict[str, Any]:
        self.db.delete_post(post_id)
        return {"ok": True}

    def save_upload(self, filename: str, data_b64: str) -> dict[str, Any]:
        ext = Path(filename or "img.jpg").suffix.lower()
        if ext not in {".jpg", ".jpeg", ".png", ".gif", ".webp"}:
            raise ValueError("Chỉ hỗ trợ ảnh JPG / PNG / GIF / WEBP")
        raw = base64.b64decode(data_b64)
        if len(raw) > 10 * 1024 * 1024:
            raise ValueError("Ảnh tối đa 10 MB")
        safe_name = f"{datetime.now().strftime('%Y%m%d_%H%M%S')}_{uuid.uuid4().hex[:8]}{ext}"
        dest = settings.UPLOADS_DIR / safe_name
        dest.write_bytes(raw)
        return {"ok": True, "path": str(dest), "filename": safe_name}


def make_handler(service: FanpageService):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def _json(self, code: int, obj: Any) -> None:
            b = json.dumps(obj, ensure_ascii=False).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(b)))
            self.end_headers()
            try:
                self.wfile.write(b)
            except (BrokenPipeError, ConnectionResetError):
                pass

        def _body(self) -> dict[str, Any]:
            n = int(self.headers.get("Content-Length", "0") or 0)
            if n <= 0:
                return {}
            raw = self.rfile.read(n)
            return json.loads(raw.decode("utf-8"))

        def _blocked(self, need_json: bool = False) -> bool:
            # Any web page can reach loopback. A foreign Host means DNS rebinding; a non-JSON body
            # means a cross-site form/no-cors POST (JSON from another origin needs a preflight we never answer).
            port = self.server.server_address[1]
            if (self.headers.get("Host") or "").lower() not in {f"127.0.0.1:{port}", f"localhost:{port}"}:
                self._json(403, {"ok": False, "error": "forbidden_host"})
                return True
            if need_json and not (self.headers.get("Content-Type") or "").lower().startswith("application/json"):
                self._json(415, {"ok": False, "error": "Content-Type phải là application/json"})
                return True
            return False

        def do_GET(self) -> None:
            if self._blocked():
                return
            path = urlparse(self.path).path.rstrip("/") or "/"
            try:
                if path == "/healthz":
                    return self._json(200, {"ok": True, "scheduler": service.scheduler.status()})
                if path == "/state":
                    return self._json(200, service.get_state())
                if path == "/personal/profile-drafts":
                    return self._json(200, service.personal.drafts())
                if path == "/personal/draft-agent":
                    return self._json(200, service.personal.agent_settings())
                if path == "/personal/invite-tasks":
                    return self._json(200, service.personal.invites())
                m = re.fullmatch(r"/channels/(\d+)/checklist", path)
                if m:
                    return self._json(200, service.channel_checklist(int(m.group(1))))
                return self._json(404, {"ok": False, "error": f"not_found: {path}"})
            except Exception as exc:  # noqa: BLE001
                return self._json(500, {"ok": False, "error": str(exc)})

        def do_POST(self) -> None:
            if self._blocked(need_json=True):
                return
            path = urlparse(self.path).path.rstrip("/") or "/"
            try:
                body = self._body()
                if not isinstance(body, dict):
                    raise ValueError("Expected JSON object")
            except Exception:
                return self._json(400, {"ok": False, "error": "JSON không hợp lệ"})
            try:
                if path == "/personal/profile-drafts":
                    return self._json(200, service.personal.change_draft(body))
                if path == "/personal/draft-agent":
                    return self._json(200, service.personal.change_agent(body))
                if path == "/personal/invite-tasks":
                    return self._json(200, service.personal.change_invite(body))
                if path == "/personal/caption":
                    return self._json(200, service.personal.caption(body))
                if path == "/pages":
                    return self._json(200, service.upsert_page_setup(body))
                m = re.fullmatch(r"/pages/(\d+)/test", path)
                if m:
                    res = service.test_page(int(m.group(1)))
                    return self._json(200 if res.get("ok") else 400, res)
                m = re.fullmatch(r"/channels/(\d+)/mode", path)
                if m:
                    return self._json(200, service.update_channel_mode(int(m.group(1)), body))
                m = re.fullmatch(r"/channels/(\d+)/checklist", path)
                if m:
                    return self._json(200, service.channel_checklist(int(m.group(1)), body))
                if path == "/posts":
                    return self._json(200, service.create_posts(body))
                m = re.fullmatch(r"/posts/(\d+)/publish", path)
                if m:
                    res = service.publish_one(int(m.group(1)), skip_safety=bool(body.get("skip_safety", False)))
                    return self._json(200 if res.get("ok") else 400, res)
                if path == "/publish-parallel":
                    return self._json(200, service.publish_parallel(body.get("post_ids")))
                if path == "/scheduler/start":
                    service.scheduler.start(headless=True)
                    return self._json(200, {"ok": True, "scheduler": service.scheduler.status()})
                if path == "/scheduler/stop":
                    service.scheduler.stop()
                    return self._json(200, {"ok": True, "scheduler": service.scheduler.status()})
                if path == "/scheduler/tick":
                    summaries = service.scheduler._tick()
                    return self._json(200, {"ok": True, "summaries": summaries, "scheduler": service.scheduler.status()})
                if path == "/upload":
                    return self._json(
                        200,
                        service.save_upload(body.get("filename", "image.jpg"), body.get("data_b64", "")),
                    )
                return self._json(404, {"ok": False, "error": f"not_found: {path}"})
            except WorkflowConflict as exc:
                return self._json(409, {"ok": False, "error": str(exc)})
            except ValueError as exc:
                return self._json(400, {"ok": False, "error": str(exc)})
            except Exception as exc:  # noqa: BLE001
                return self._json(500, {"ok": False, "error": str(exc)})

        def do_DELETE(self) -> None:
            if self._blocked():
                return
            path = urlparse(self.path).path.rstrip("/") or "/"
            try:
                m = re.fullmatch(r"/pages/(\d+)", path)
                if m:
                    return self._json(200, service.delete_page(int(m.group(1))))
                m = re.fullmatch(r"/posts/(\d+)", path)
                if m:
                    return self._json(200, service.delete_post(int(m.group(1))))
                return self._json(404, {"ok": False, "error": f"not_found: {path}"})
            except ValueError as exc:
                return self._json(400, {"ok": False, "error": str(exc)})
            except Exception as exc:  # noqa: BLE001
                return self._json(500, {"ok": False, "error": str(exc)})

    return Handler


def main() -> None:
    port = int(os.environ.get("FANPAGE_PORT", "18725"))
    auto_sched = os.environ.get("FANPAGE_AUTO_SCHEDULER", "1").strip() in ("1", "true", "yes")
    svc = FanpageService()
    if auto_sched:
        svc.scheduler.start(headless=True)
    server = ThreadingHTTPServer(("127.0.0.1", port), make_handler(svc))
    print(
        f"Nuoi Fanpage Bridge (Graph API + Parallel): http://127.0.0.1:{port} "
        f"| db: {settings.DB_PATH} | scheduler: {'ON' if auto_sched else 'OFF'}",
        flush=True,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        svc.scheduler.stop()
        server.server_close()


if __name__ == "__main__":
    main()
