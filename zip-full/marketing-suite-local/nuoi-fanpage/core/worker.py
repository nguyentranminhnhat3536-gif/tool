"""
Dedicated thread for Playwright sync API.

Streamlit runs an asyncio loop in the main thread; Playwright's sync_api
must not share that thread. All browser work is marshalled here.
"""

from __future__ import annotations

import queue
import threading
import traceback
from typing import Any, Callable, Optional, TypeVar

from core.logger import get_activity_logger

T = TypeVar("T")


class PlaywrightWorker:
    """Single background thread that owns the Playwright engine."""

    def __init__(self) -> None:
        self._jobs: queue.Queue = queue.Queue()
        self._thread: Optional[threading.Thread] = None
        self._ready = threading.Event()
        self._stop = threading.Event()
        self._log = get_activity_logger()

    def start(self) -> None:
        if self._thread and self._thread.is_alive():
            return
        self._stop.clear()
        self._thread = threading.Thread(
            target=self._run,
            name="playwright-worker",
            daemon=True,
        )
        self._thread.start()
        self._ready.wait(timeout=10)

    def stop(self) -> None:
        self._stop.set()
        # Unblock queue
        self._jobs.put(None)
        t = self._thread
        if t and t.is_alive():
            t.join(timeout=8)
        self._thread = None

    def submit(self, fn: Callable[[], T], timeout: float = 300.0) -> T:
        """Run fn on the Playwright thread and return its result (or raise)."""
        self.start()
        result_q: queue.Queue = queue.Queue(maxsize=1)

        def job() -> None:
            try:
                result_q.put(("ok", fn()))
            except Exception as exc:  # noqa: BLE001
                result_q.put(("err", exc, traceback.format_exc()))

        self._jobs.put(job)
        kind, *payload = result_q.get(timeout=timeout)
        if kind == "ok":
            return payload[0]  # type: ignore[return-value]
        exc, tb = payload[0], payload[1]
        self._log.error(
            f"Playwright worker error: {exc}",
            category="browser",
            details=str(tb),
        )
        raise exc

    def _run(self) -> None:
        self._ready.set()
        while not self._stop.is_set():
            job = self._jobs.get()
            if job is None:
                break
            try:
                job()
            except Exception as exc:  # noqa: BLE001
                self._log.error(f"Unhandled worker job error: {exc}", category="browser")


_workers: dict[int, PlaywrightWorker] = {}
_worker_lock = threading.Lock()


def get_worker(account_id: int | None = None) -> PlaywrightWorker:
    """Return a dedicated PlaywrightWorker per account_id (0 = default shared worker)."""
    key = int(account_id) if account_id is not None else 0
    with _worker_lock:
        w = _workers.get(key)
        if w is None:
            w = PlaywrightWorker()
            _workers[key] = w
        return w


def stop_all_workers() -> None:
    with _worker_lock:
        workers = list(_workers.values())
        _workers.clear()
    for w in workers:
        w.stop()


def run_browser(
    fn: Callable[[], T],
    timeout: float = 300.0,
    account_id: int | None = None,
) -> T:
    """Convenience: execute a callable on the account's Playwright worker thread."""
    return get_worker(account_id=account_id).submit(fn, timeout=timeout)
