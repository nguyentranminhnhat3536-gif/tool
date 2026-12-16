"""Background scheduler for due posts — parallel per-account execution with nurture safety checks."""

from __future__ import annotations

from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import datetime, timedelta
import threading
import time
from typing import Any, Optional

from config import settings
from core.logger import get_activity_logger
from core.publisher import get_publisher
from core.safety import SafetyGuard
from models.database import get_db


class PostScheduler:
    """
    Background poller that publishes due posts concurrently across accounts:
    - Different accounts run in parallel (one worker per account in ThreadPoolExecutor).
    - Posts belonging to the SAME account execute sequentially with polite spacing & SafetyGuard.
    """

    def __init__(
        self,
        max_workers: int | None = None,
        inter_post_delay: float | None = None,
    ) -> None:
        self._thread: Optional[threading.Thread] = None
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self.log = get_activity_logger()
        self.db = get_db()
        self.safety = SafetyGuard()
        self.headless = False
        self.max_workers = max(1, int(max_workers or settings.SCHEDULER_MAX_WORKERS))
        self.inter_post_delay = (
            float(inter_post_delay)
            if inter_post_delay is not None
            else float(settings.SCHEDULER_POST_GAP_SECONDS)
        )
        # Live runtime stats for Marketing Suite dashboard
        self._stats_lock = threading.Lock()
        self._active_accounts: set[int] = set()
        self._last_tick: str = ""
        self._ticks: int = 0
        self._published_count: int = 0
        self._failed_count: int = 0
        self._deferred_count: int = 0

    @property
    def running(self) -> bool:
        return self._thread is not None and self._thread.is_alive()

    def status(self) -> dict[str, Any]:
        with self._stats_lock:
            return {
                "running": self.running,
                "max_workers": self.max_workers,
                "poll_seconds": settings.SCHEDULER_POLL_SECONDS,
                "active_accounts": sorted(self._active_accounts),
                "last_tick": self._last_tick,
                "ticks": self._ticks,
                "published_count": self._published_count,
                "failed_count": self._failed_count,
                "deferred_count": self._deferred_count,
            }

    def start(self, headless: bool = False) -> None:
        with self._lock:
            if self.running:
                return
            self.headless = headless
            self._stop.clear()
            self._thread = threading.Thread(
                target=self._loop,
                name="fb-post-scheduler",
                daemon=True,
            )
            self._thread.start()
            self.log.info(
                f"Post scheduler started (parallel max_workers={self.max_workers})",
                category="scheduler",
            )

    def stop(self) -> None:
        self._stop.set()
        t = self._thread
        if t and t.is_alive():
            t.join(timeout=5)
        self._thread = None
        self.log.info("Post scheduler stopped", category="scheduler")

    def _loop(self) -> None:
        while not self._stop.is_set():
            try:
                self._tick()
            except Exception as exc:  # noqa: BLE001
                self.log.error(
                    f"Scheduler tick error: {exc}",
                    category="scheduler",
                    details=str(exc),
                )
            self._stop.wait(settings.SCHEDULER_POLL_SECONDS)

    def _process_account_queue(
        self,
        account_id: int,
        posts: list[dict[str, Any]],
        *,
        skip_safety_defer: bool = False,
    ) -> dict[str, Any]:
        """Run one account's queue sequentially while other accounts run in parallel."""
        publisher = get_publisher()
        summary = {"account_id": account_id, "published": 0, "failed": 0, "deferred": 0, "results": []}
        with self._stats_lock:
            self._active_accounts.add(account_id)
        try:
            for idx, post in enumerate(posts):
                if self._stop.is_set():
                    break

                decision = self.safety.check_can_publish(
                    post["account_id"],
                    page_id=post.get("page_id"),
                    channel_id=post.get("channel_id"),
                )
                if not decision.allowed:
                    if not skip_safety_defer:
                        if decision.code in ("spacing", "daily_limit") and decision.wait_until:
                            new_t = decision.wait_until
                        elif decision.code == "spacing":
                            new_t = (datetime.now() + timedelta(hours=2)).strftime("%Y-%m-%d %H:%M:%S")
                        else:
                            new_t = (datetime.now() + timedelta(hours=1)).strftime("%Y-%m-%d %H:%M:%S")
                        self.db.update_post(
                            post["id"],
                            scheduled_at=new_t,
                            status="scheduled",
                            error_message=decision.reason[:500],
                        )
                    self.log.warning(
                        f"Hoãn post #{post['id']} (acc #{account_id}): {decision.reason}",
                        category="scheduler",
                        post_id=post["id"],
                        account_id=account_id,
                    )
                    summary["deferred"] += 1
                    summary["results"].append({"post_id": post["id"], "status": "deferred", "reason": decision.reason})
                    with self._stats_lock:
                        self._deferred_count += 1
                    continue

                self.log.info(
                    f"Đến giờ post #{post['id']} (acc #{account_id}) — publish song song (Graph API ưu tiên)",
                    category="scheduler",
                    post_id=post["id"],
                    account_id=account_id,
                )
                self.db.update_post(post["id"], status="pending", error_message="")
                try:
                    ok = publisher.publish_post(
                        post["id"],
                        headless=self.headless,
                        skip_safety=True,  # already checked above under this account worker
                    )
                    if ok:
                        summary["published"] += 1
                        summary["results"].append({"post_id": post["id"], "status": "published"})
                        with self._stats_lock:
                            self._published_count += 1
                    else:
                        summary["failed"] += 1
                        summary["results"].append({"post_id": post["id"], "status": "failed"})
                        with self._stats_lock:
                            self._failed_count += 1
                    try:
                        from core.notify import notify

                        if ok:
                            notify("Đăng bài thành công", f"Post #{post['id']} đã publish")
                        else:
                            notify("Đăng bài thất bại", f"Post #{post['id']} — xem Nhật ký")
                    except Exception:  # noqa: BLE001
                        pass
                except Exception as exc:  # noqa: BLE001
                    summary["failed"] += 1
                    summary["results"].append({"post_id": post["id"], "status": "failed", "reason": str(exc)})
                    with self._stats_lock:
                        self._failed_count += 1
                    self.log.error(
                        f"Scheduled publish crashed for #{post['id']}: {exc}",
                        category="scheduler",
                        post_id=post["id"],
                        account_id=account_id,
                        details=str(exc),
                    )

                # Polite gap only between multiple posts of the SAME account
                if idx + 1 < len(posts) and self.inter_post_delay > 0 and not self._stop.is_set():
                    self._stop.wait(self.inter_post_delay)
        finally:
            with self._stats_lock:
                self._active_accounts.discard(account_id)
        return summary

    def _tick(self) -> list[dict[str, Any]]:
        with self._stats_lock:
            self._last_tick = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
            self._ticks += 1

        due = self.db.get_due_scheduled_posts()
        if not due:
            return []

        return self._dispatch_parallel(due)

    def _dispatch_parallel(
        self,
        posts: list[dict[str, Any]],
        *,
        skip_safety_defer: bool = False,
    ) -> list[dict[str, Any]]:
        grouped: dict[int, list[dict[str, Any]]] = defaultdict(list)
        for post in posts:
            grouped[int(post["account_id"])].append(post)

        if not grouped:
            return []

        worker_count = min(self.max_workers, len(grouped))
        if worker_count <= 1:
            acc_id, acc_posts = next(iter(grouped.items()))
            return [self._process_account_queue(acc_id, acc_posts, skip_safety_defer=skip_safety_defer)]

        summaries: list[dict[str, Any]] = []
        with ThreadPoolExecutor(
            max_workers=worker_count,
            thread_name_prefix="fb-acc-worker",
        ) as pool:
            futures = {
                pool.submit(
                    self._process_account_queue,
                    acc_id,
                    acc_posts,
                    skip_safety_defer=skip_safety_defer,
                ): acc_id
                for acc_id, acc_posts in grouped.items()
            }
            for fut in as_completed(futures):
                acc_id = futures[fut]
                try:
                    summaries.append(fut.result())
                except Exception as exc:  # noqa: BLE001
                    self.log.error(
                        f"Parallel worker failed for account #{acc_id}: {exc}",
                        category="scheduler",
                        account_id=acc_id,
                        details=str(exc),
                    )
        return summaries

    def publish_batch_parallel(self, post_ids: list[int]) -> dict[str, Any]:
        """Publish a specific batch of posts in parallel grouped by account_id."""
        posts = []
        for pid in post_ids:
            p = self.db.get_post(int(pid))
            if p and p.get("status") in ("draft", "scheduled", "pending", "failed"):
                posts.append(p)
        if not posts:
            return {"ok": True, "accounts": 0, "published": 0, "failed": 0, "deferred": 0, "summaries": []}
        summaries = self._dispatch_parallel(posts, skip_safety_defer=True)
        return {
            "ok": True,
            "accounts": len(summaries),
            "published": sum(s["published"] for s in summaries),
            "failed": sum(s["failed"] for s in summaries),
            "deferred": sum(s["deferred"] for s in summaries),
            "summaries": summaries,
        }


_scheduler: Optional[PostScheduler] = None
_sched_lock = threading.Lock()


def get_scheduler() -> PostScheduler:
    global _scheduler
    if _scheduler is None:
        with _sched_lock:
            if _scheduler is None:
                _scheduler = PostScheduler()
    return _scheduler


def reset_scheduler() -> None:
    global _scheduler
    with _sched_lock:
        if _scheduler is not None:
            _scheduler.stop()
        _scheduler = None
