"""Playwright browser / persistent-context helpers."""

from __future__ import annotations

from pathlib import Path
from typing import Any, Optional

from playwright.sync_api import BrowserContext, Page, Playwright, sync_playwright

from config import settings
from core.logger import get_activity_logger


class BrowserManager:
    """
    Manages Playwright lifecycle with persistent profiles so Facebook
    sessions (cookies, localStorage) survive restarts.
    """

    def __init__(self) -> None:
        self._playwright: Optional[Playwright] = None
        self._contexts: dict[str, BrowserContext] = {}
        self._log = get_activity_logger()

    def start(self) -> None:
        if self._playwright is None:
            self._playwright = sync_playwright().start()
            self._log.info("Playwright engine started", category="browser")

    def stop(self) -> None:
        for name, ctx in list(self._contexts.items()):
            try:
                ctx.close()
            except Exception:  # noqa: BLE001
                pass
            self._contexts.pop(name, None)
        if self._playwright is not None:
            try:
                self._playwright.stop()
            except Exception:  # noqa: BLE001
                pass
            self._playwright = None
            self._log.info("Playwright engine stopped", category="browser")

    def get_context(
        self,
        profile_dir: str | Path,
        *,
        headless: bool | None = None,
        channel: str | None = None,
    ) -> BrowserContext:
        """Open or reuse a persistent browser context for a profile folder."""
        self.start()
        assert self._playwright is not None

        profile_path = Path(profile_dir)
        profile_path.mkdir(parents=True, exist_ok=True)
        key = str(profile_path.resolve())

        if key in self._contexts:
            return self._contexts[key]

        use_headless = settings.HEADLESS_DEFAULT if headless is None else headless
        use_channel = channel or settings.BROWSER_CHANNEL

        launch_args: dict[str, Any] = {
            "user_data_dir": str(profile_path),
            "headless": use_headless,
            "slow_mo": settings.SLOW_MO_MS,
            "viewport": {"width": 1280, "height": 900},
            "locale": "vi-VN",
            "timezone_id": "Asia/Ho_Chi_Minh",
            "args": [
                "--disable-blink-features=AutomationControlled",
                "--no-first-run",
                "--no-default-browser-check",
            ],
            "ignore_default_args": ["--enable-automation"],
        }

        # Prefer installed Chrome/Edge for better anti-detection
        try:
            if use_channel in ("chrome", "msedge"):
                launch_args["channel"] = use_channel
            context = self._playwright.chromium.launch_persistent_context(**launch_args)
        except Exception as exc:
            self._log.warning(
                f"Channel '{use_channel}' failed ({exc}); falling back to Chromium",
                category="browser",
            )
            launch_args.pop("channel", None)
            context = self._playwright.chromium.launch_persistent_context(**launch_args)

        # Light stealth: hide webdriver flag
        context.add_init_script(
            """
            Object.defineProperty(navigator, 'webdriver', { get: () => undefined });
            window.chrome = window.chrome || { runtime: {} };
            """
        )

        self._contexts[key] = context
        self._log.info(f"Opened browser profile: {profile_path.name}", category="browser")
        return context

    def get_page(self, profile_dir: str | Path, **kwargs) -> Page:
        context = self.get_context(profile_dir, **kwargs)
        if context.pages:
            return context.pages[0]
        return context.new_page()

    def close_context(self, profile_dir: str | Path) -> None:
        key = str(Path(profile_dir).resolve())
        ctx = self._contexts.pop(key, None)
        if ctx:
            try:
                ctx.close()
                self._log.info(f"Closed browser profile: {Path(profile_dir).name}", category="browser")
            except Exception as exc:  # noqa: BLE001
                self._log.warning(f"Error closing context: {exc}", category="browser")

    def is_open(self, profile_dir: str | Path) -> bool:
        key = str(Path(profile_dir).resolve())
        return key in self._contexts


# Process-wide manager (Streamlit re-runs must reuse the same instance carefully)
_manager: BrowserManager | None = None


def get_browser_manager() -> BrowserManager:
    global _manager
    if _manager is None:
        _manager = BrowserManager()
    return _manager
