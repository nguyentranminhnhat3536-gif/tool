"""Safety guardrails — keep posting volume human-like and pause on risk."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime, timedelta
import threading
from typing import Optional

from models.database import get_db

_account_locks: dict[int, threading.RLock] = {}
_account_locks_guard = threading.Lock()


def get_account_lock(account_id: int) -> threading.RLock:
    """Per-account re-entrant lock: different accounts run in parallel, same account serializes."""
    with _account_locks_guard:
        lock = _account_locks.get(account_id)
        if lock is None:
            lock = threading.RLock()
            _account_locks[account_id] = lock
        return lock


@dataclass
class SafetyDecision:
    allowed: bool
    reason: str
    code: str = "ok"
    wait_until: Optional[str] = None


# Mode → default limits (can be overridden by channel settings)
MODE_LIMITS = {
    "warmup": {"max_posts_per_day": 1, "min_hours": 8.0, "week_target": 3, "fail_pause": 2},
    "grow": {"max_posts_per_day": 2, "min_hours": 4.0, "week_target": 7, "fail_pause": 3},
    "maintain": {"max_posts_per_day": 2, "min_hours": 5.0, "week_target": 5, "fail_pause": 3},
    "recover": {"max_posts_per_day": 1, "min_hours": 12.0, "week_target": 2, "fail_pause": 1},
}


class SafetyGuard:
    def __init__(self) -> None:
        self.db = get_db()

    def check_can_publish(
        self,
        account_id: int,
        *,
        page_id: int | None = None,
        channel_id: int | None = None,
    ) -> SafetyDecision:
        channel = self.db.get_channel(channel_id) if channel_id else None
        mode = (channel or {}).get("mode") or "grow"
        defaults = MODE_LIMITS.get(mode, MODE_LIMITS["grow"])

        max_day = int((channel or {}).get("max_posts_per_day") or defaults["max_posts_per_day"])
        min_hours = float(
            (channel or {}).get("min_hours_between_posts") or defaults["min_hours"]
        )
        fail_pause = defaults["fail_pause"]

        # Global hard ceiling
        max_day = min(max_day, 5)

        today = datetime.now().strftime("%Y-%m-%d")
        published_today = self.db.count_published_on_date(account_id, today, page_id=page_id)
        if published_today >= max_day:
            msg = (
                f"Đã đạt giới hạn {max_day} bài/ngày (mode: {mode}). "
                "Dừng để tránh spam / checkpoint."
            )
            self.db.add_safety_event(msg, "limit", account_id=account_id, channel_id=channel_id)
            return SafetyDecision(False, msg, code="daily_limit")

        # Recent failures → cool-down (isolated per Fanpage when page_id is set)
        fails = self.db.count_failed_recent(account_id, hours=12, page_id=page_id)
        if fails >= fail_pause:
            msg = (
                f"Có {fails} bài lỗi trong 12h. Tạm nghỉ đăng tự động. "
                "Hãy kiểm tra session / checkpoint rồi mới tiếp tục."
            )
            self.db.add_safety_event(msg, "cooldown", account_id=account_id, channel_id=channel_id)
            return SafetyDecision(False, msg, code="fail_cooldown")

        # Min spacing
        last = self.db.last_published_at(account_id, page_id=page_id)
        if last:
            try:
                last_dt = datetime.strptime(last, "%Y-%m-%d %H:%M:%S")
                delta = datetime.now() - last_dt
                need = timedelta(hours=min_hours)
                if delta < need:
                    wait_until = (last_dt + need).strftime("%Y-%m-%d %H:%M:%S")
                    remain = need - delta
                    hours = remain.total_seconds() / 3600
                    msg = (
                        f"Cách bài trước chưa đủ {min_hours}h "
                        f"(còn ~{hours:.1f}h). Chờ đến {wait_until}."
                    )
                    return SafetyDecision(False, msg, code="spacing", wait_until=wait_until)
            except ValueError:
                pass

        # Graph API path: allow when Fanpage has token (no browser session required)
        has_graph = False
        if page_id is not None:
            page = self.db.get_page(page_id)
            if page and (page.get("access_token") or "").strip() and (
                page.get("graph_page_id") or page.get("page_id") or ""
            ).strip():
                has_graph = True

        account = self.db.get_account(account_id)
        if not has_graph:
            if account and account.get("status") not in ("active", "awaiting_login"):
                if account.get("status") in ("inactive", "error"):
                    msg = (
                        "Chưa có Graph token và browser session cũng chưa active. "
                        "Cấu hình Page Access Token (khuyên dùng) hoặc Login session."
                    )
                    return SafetyDecision(False, msg, code="session")

        return SafetyDecision(True, "An toàn để đăng (trong hạn mức)", code="ok")

    def effective_limits(self, channel: dict | None) -> dict:
        mode = (channel or {}).get("mode") or "grow"
        defaults = MODE_LIMITS.get(mode, MODE_LIMITS["grow"])
        return {
            "mode": mode,
            "max_posts_per_day": int(
                (channel or {}).get("max_posts_per_day") or defaults["max_posts_per_day"]
            ),
            "min_hours_between_posts": float(
                (channel or {}).get("min_hours_between_posts") or defaults["min_hours"]
            ),
            "posts_per_week_target": int(
                (channel or {}).get("posts_per_week_target") or defaults["week_target"]
            ),
        }
