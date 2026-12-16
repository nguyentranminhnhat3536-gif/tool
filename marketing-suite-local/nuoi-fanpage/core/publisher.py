"""
Unified publish router — compliance-first.

Priority:
1. Meta Graph API (official Page tokens)  ← default, recommended
2. Browser automation (Playwright)        ← optional, high-risk, off by default
"""

from __future__ import annotations

from datetime import datetime
import threading
from typing import Optional

from config import settings
from core.graph_api import GraphAPIClient, GraphAPIError
from core.logger import get_activity_logger
from core.safety import SafetyGuard, get_account_lock
from models.database import get_db


class PublishResult:
    def __init__(
        self,
        ok: bool,
        method: str,
        message: str = "",
        remote_id: str = "",
    ) -> None:
        self.ok = ok
        self.method = method
        self.message = message
        self.remote_id = remote_id


class Publisher:
    def __init__(self) -> None:
        self.db = get_db()
        self.log = get_activity_logger()
        self.safety = SafetyGuard()

    def publish_post(
        self,
        post_id: int,
        *,
        headless: bool = False,
        force_browser: bool = False,
        skip_safety: bool = False,
    ) -> bool:
        post = self.db.get_post(post_id)
        if not post:
            self.log.error(f"Post #{post_id} không tồn tại", category="post", post_id=post_id)
            return False

        account_id = post["account_id"]
        with get_account_lock(account_id):
            return self._publish_locked(
                post_id,
                account_id,
                headless=headless,
                force_browser=force_browser,
                skip_safety=skip_safety,
            )

    def _publish_locked(
        self,
        post_id: int,
        account_id: int,
        *,
        headless: bool = False,
        force_browser: bool = False,
        skip_safety: bool = False,
    ) -> bool:
        post = self.db.get_post(post_id)
        if not post:
            return False
        if post.get("status") == "published":
            return True

        if not skip_safety:
            decision = self.safety.check_can_publish(
                account_id,
                page_id=post.get("page_id"),
                channel_id=post.get("channel_id"),
            )
            if not decision.allowed:
                self.db.update_post(
                    post_id,
                    status="failed" if decision.code == "session" else post.get("status") or "scheduled",
                    error_message=decision.reason[:500],
                )
                if decision.code in ("spacing", "daily_limit") and decision.wait_until:
                    self.db.update_post(
                        post_id,
                        status="scheduled",
                        scheduled_at=decision.wait_until,
                        error_message=decision.reason[:500],
                    )
                self.log.warning(
                    f"Safety chặn post #{post_id}: {decision.reason}",
                    category="post",
                    post_id=post_id,
                    account_id=account_id,
                )
                return False

        # Atomic claim so two concurrent ticks/workers never double-publish
        if not self.db.try_claim_post(post_id):
            self.log.warning(
                f"Post #{post_id} đang được worker khác xử lý hoặc đã đăng",
                category="post",
                post_id=post_id,
                account_id=account_id,
            )
            return False
        prefer_graph = settings.PUBLISH_MODE in ("graph", "auto") and not force_browser

        # 1) Official Graph API
        if prefer_graph:
            result = self._try_graph(post)
            if result.ok:
                self._mark_published(post_id, account_id, result)
                return True
            # auto mode: optional browser fallback only if explicitly enabled
            if settings.PUBLISH_MODE == "graph" or not settings.BROWSER_AUTOMATION_ENABLED:
                self.db.update_post(
                    post_id,
                    status="failed",
                    error_message=result.message[:500],
                )
                self.log.error(
                    f"Graph API thất bại post #{post_id}: {result.message}",
                    category="post",
                    post_id=post_id,
                    account_id=account_id,
                    details=result.message,
                )
                return False
            self.log.warning(
                f"Graph API không dùng được, thử browser (rủi ro): {result.message}",
                category="post",
                post_id=post_id,
            )

        # 2) Browser — only if enabled in settings + policy accepted
        if not settings.BROWSER_AUTOMATION_ENABLED:
            msg = (
                "Browser automation đang TẮT (mặc định an toàn). "
                "Cấu hình Page Access Token (Graph API) hoặc bật Advanced mode trong Cài đặt."
            )
            self.db.update_post(post_id, status="failed", error_message=msg)
            self.log.error(msg, category="post", post_id=post_id, account_id=account_id)
            return False

        if not settings.POLICY_BROWSER_ACK:
            msg = (
                "Chưa xác nhận rủi ro browser automation. "
                "Vào Cài đặt → đọc POLICY → tick xác nhận."
            )
            self.db.update_post(post_id, status="failed", error_message=msg)
            self.log.error(msg, category="post", post_id=post_id)
            return False

        return self._try_browser(post_id, headless=headless)

    def _try_graph(self, post: dict) -> PublishResult:
        page_row = None
        if post.get("page_id"):
            page_row = self.db.get_page(int(post["page_id"]))
        if not page_row:
            return PublishResult(
                False,
                "graph",
                "Cần gắn Fanpage có Page ID + Page Access Token (Graph API).",
            )

        token = (page_row.get("access_token") or "").strip()
        graph_page_id = (page_row.get("graph_page_id") or page_row.get("page_id") or "").strip()
        if not token or not graph_page_id:
            return PublishResult(
                False,
                "graph",
                "Thiếu graph_page_id hoặc access_token trên Fanpage. Vào Tài khoản → cấu hình Graph API.",
            )

        if (post.get("target_type") or "page").lower() == "profile":
            return PublishResult(
                False,
                "graph",
                "Graph API không hỗ trợ đăng profile cá nhân theo cách Page token. "
                "Chỉ dùng cho Fanpage, hoặc đăng tay trên profile.",
            )

        try:
            client = GraphAPIClient(token)
            media = post.get("media_paths") or []
            caption = post.get("caption") or ""
            link = post.get("link_url") or ""
            res = client.publish_post_bundle(
                graph_page_id,
                message=caption,
                media_paths=media,
                link=link,
            )
            remote = str(res.get("id") or res.get("post_id") or "")
            return PublishResult(True, "graph", "OK via Graph API", remote_id=remote)
        except (GraphAPIError, ValueError, OSError) as exc:
            return PublishResult(False, "graph", str(exc))

    def _try_browser(self, post_id: int, headless: bool = False) -> bool:
        from core.facebook import get_facebook_poster

        self.log.warning(
            f"Đăng post #{post_id} bằng browser automation (không phải kênh chính thức)",
            category="post",
            post_id=post_id,
        )
        return get_facebook_poster().publish_post(post_id, headless=headless)

    def _mark_published(self, post_id: int, account_id: int, result: PublishResult) -> None:
        published_at = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        self.db.update_post(
            post_id,
            status="published",
            published_at=published_at,
            error_message="",
        )
        self.log.success(
            f"Post #{post_id} đăng thành công via {result.method}"
            + (f" (id={result.remote_id})" if result.remote_id else ""),
            category="post",
            post_id=post_id,
            account_id=account_id,
        )


_publisher: Optional[Publisher] = None
_publisher_lock = threading.Lock()


def get_publisher() -> Publisher:
    global _publisher
    if _publisher is None:
        with _publisher_lock:
            if _publisher is None:
                _publisher = Publisher()
    return _publisher


def reset_publisher() -> None:
    global _publisher
    with _publisher_lock:
        _publisher = None
