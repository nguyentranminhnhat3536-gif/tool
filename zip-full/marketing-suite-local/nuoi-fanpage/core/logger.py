"""Activity logging bridge between DB and in-memory stream for UI."""

from __future__ import annotations

import logging
import threading
from collections import deque
from typing import Deque

from models.database import get_db


class ActivityLogger:
    """Writes structured logs to SQLite and keeps a recent memory buffer."""

    def __init__(self, buffer_size: int = 200) -> None:
        self._buffer: Deque[dict] = deque(maxlen=buffer_size)
        self._lock = threading.Lock()
        self._py_logger = logging.getLogger("fb_marketing")
        if not self._py_logger.handlers:
            handler = logging.StreamHandler()
            handler.setFormatter(
                logging.Formatter("%(asctime)s [%(levelname)s] %(message)s")
            )
            self._py_logger.addHandler(handler)
            self._py_logger.setLevel(logging.INFO)

    def log(
        self,
        message: str,
        level: str = "INFO",
        category: str = "system",
        details: str = "",
        account_id: int | None = None,
        post_id: int | None = None,
    ) -> None:
        level = level.upper()
        entry = {
            "level": level,
            "category": category,
            "message": message,
            "details": details,
            "account_id": account_id,
            "post_id": post_id,
        }
        with self._lock:
            self._buffer.appendleft(entry)

        try:
            get_db().add_log(
                message=message,
                level=level,
                category=category,
                details=details,
                account_id=account_id,
                post_id=post_id,
            )
        except Exception as exc:  # noqa: BLE001
            self._py_logger.warning("Failed to persist log: %s", exc)

        log_fn = {
            "DEBUG": self._py_logger.debug,
            "INFO": self._py_logger.info,
            "WARNING": self._py_logger.warning,
            "ERROR": self._py_logger.error,
            "SUCCESS": self._py_logger.info,
        }.get(level, self._py_logger.info)
        log_fn("[%s] %s", category, message)
        if details:
            self._py_logger.debug("details: %s", details)

    def info(self, message: str, **kwargs) -> None:
        self.log(message, level="INFO", **kwargs)

    def success(self, message: str, **kwargs) -> None:
        self.log(message, level="SUCCESS", **kwargs)

    def warning(self, message: str, **kwargs) -> None:
        self.log(message, level="WARNING", **kwargs)

    def error(self, message: str, **kwargs) -> None:
        self.log(message, level="ERROR", **kwargs)

    def recent(self, n: int = 50) -> list[dict]:
        with self._lock:
            return list(self._buffer)[:n]


_activity: ActivityLogger | None = None
_activity_lock = threading.Lock()


def get_activity_logger() -> ActivityLogger:
    global _activity
    if _activity is None:
        with _activity_lock:
            if _activity is None:
                _activity = ActivityLogger()
    return _activity
