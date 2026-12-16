"""Human-like timing helpers to reduce bot-like patterns."""

from __future__ import annotations

import random
import time
from typing import Callable, TypeVar

from config import settings

T = TypeVar("T")


def human_delay(min_s: float | None = None, max_s: float | None = None) -> float:
    """Sleep a random duration and return the actual wait time."""
    lo = settings.DELAY_MIN if min_s is None else min_s
    hi = settings.DELAY_MAX if max_s is None else max_s
    if hi < lo:
        lo, hi = hi, lo
    wait = random.uniform(lo, hi)
    time.sleep(wait)
    return wait


def random_typing_delay_ms() -> int:
    """Per-keystroke delay for Playwright type()."""
    return random.randint(settings.TYPING_DELAY_MIN_MS, settings.TYPING_DELAY_MAX_MS)


def with_retries(
    fn: Callable[[], T],
    *,
    max_retries: int | None = None,
    base_delay: float | None = None,
    on_retry: Callable[[int, Exception], None] | None = None,
) -> T:
    """Run fn with exponential backoff + jitter."""
    attempts = max_retries if max_retries is not None else settings.MAX_RETRIES
    base = base_delay if base_delay is not None else settings.RETRY_BASE_DELAY
    last_err: Exception | None = None

    for attempt in range(1, attempts + 1):
        try:
            return fn()
        except Exception as exc:  # noqa: BLE001 — surface FB automation errors
            last_err = exc
            if attempt >= attempts:
                break
            if on_retry:
                on_retry(attempt, exc)
            # Exponential backoff with jitter
            delay = base * (2 ** (attempt - 1)) + random.uniform(0.5, 2.5)
            time.sleep(delay)

    assert last_err is not None
    raise last_err
