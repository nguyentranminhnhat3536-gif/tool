"""Account session helpers: profiles, login checks, page discovery."""

from __future__ import annotations

import re
import shutil
from pathlib import Path
from typing import Optional

from playwright.sync_api import Page, TimeoutError as PlaywrightTimeout

from config import settings
from core.browser import get_browser_manager
from core.logger import get_activity_logger
from core.worker import run_browser
from models.database import get_db
from utils.human import human_delay


class SessionService:
    """Manage Facebook login sessions via persistent browser profiles."""

    def __init__(self) -> None:
        self.browser = get_browser_manager()
        self.db = get_db()
        self.log = get_activity_logger()

    def create_account_profile(self, name: str, notes: str = "") -> int:
        safe = re.sub(r"[^\w\-]+", "_", name.strip(), flags=re.UNICODE).strip("_")
        if not safe:
            raise ValueError("Account name is invalid.")
        profile_dir = settings.SESSIONS_DIR / safe
        profile_dir.mkdir(parents=True, exist_ok=True)
        account_id = self.db.create_account(name=name.strip(), profile_dir=str(profile_dir), notes=notes)
        self.log.success(
            f"Created account profile '{name}'",
            category="session",
            account_id=account_id,
        )
        return account_id

    def open_login_window(self, account_id: int, headless: bool = False) -> None:
        """
        Open a visible browser so the user can log in manually
        (handles 2FA / checkpoint safely).
        """
        account = self.db.get_account(account_id)
        if not account:
            raise ValueError(f"Account {account_id} not found")

        self.log.info(
            f"Opening login window for '{account['name']}' — complete login in the browser",
            category="session",
            account_id=account_id,
        )

        def _job() -> None:
            page = self.browser.get_page(account["profile_dir"], headless=headless)
            page.goto(settings.FB_LOGIN, wait_until="domcontentloaded", timeout=60000)
            human_delay(2, 4)
            self.db.update_account_status(account_id, "awaiting_login")

        run_browser(_job, timeout=120)

    def check_logged_in(self, account_id: int, headless: bool = False) -> bool:
        account = self.db.get_account(account_id)
        if not account:
            raise ValueError(f"Account {account_id} not found")

        def _job() -> bool:
            page = self.browser.get_page(account["profile_dir"], headless=headless)
            try:
                page.goto(settings.FB_HOME, wait_until="domcontentloaded", timeout=60000)
                human_delay(2, 3.5)
                logged_in = self._is_logged_in(page)
                if logged_in:
                    from datetime import datetime

                    self.db.update_account_status(
                        account_id,
                        "active",
                        last_login=datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
                    )
                    self.log.success(
                        f"Session active for '{account['name']}'",
                        category="session",
                        account_id=account_id,
                    )
                else:
                    self.db.update_account_status(account_id, "inactive")
                    self.log.warning(
                        f"Not logged in for '{account['name']}'",
                        category="session",
                        account_id=account_id,
                    )
                return logged_in
            except Exception as exc:  # noqa: BLE001
                self.log.error(
                    f"Session check failed: {exc}",
                    category="session",
                    account_id=account_id,
                    details=str(exc),
                )
                self.db.update_account_status(account_id, "error")
                return False

        return run_browser(_job, timeout=120)

    def _is_logged_in(self, page: Page) -> bool:
        url = page.url.lower()
        if "login" in url or "checkpoint" in url:
            return False
        # Common markers when logged in
        selectors = [
            '[aria-label="Your profile"]',
            '[aria-label="Trang cá nhân của bạn"]',
            'div[role="navigation"]',
            'a[href="/me/"]',
            '[data-pagelet="LeftRail"]',
            'div[aria-label="Create a post"]',
            'div[aria-label="Tạo bài viết"]',
            'span:has-text("What\'s on your mind")',
            'span:has-text("Bạn đang nghĩ gì")',
        ]
        for sel in selectors:
            try:
                if page.locator(sel).first.is_visible(timeout=1500):
                    return True
            except PlaywrightTimeout:
                continue
            except Exception:  # noqa: BLE001
                continue
        # Cookie-based fallback
        cookies = page.context.cookies()
        names = {c.get("name") for c in cookies}
        return "c_user" in names and "xs" in names

    def discover_pages(self, account_id: int, headless: bool = False) -> list[dict]:
        """
        Best-effort scrape of managed Pages from Facebook UI.
        Facebook frequently changes markup; user can also add pages manually.
        """
        account = self.db.get_account(account_id)
        if not account:
            raise ValueError(f"Account {account_id} not found")

        def _job() -> list[dict]:
            page = self.browser.get_page(account["profile_dir"], headless=headless)
            found: list[dict] = []

            try:
                page.goto(settings.FB_PAGES, wait_until="domcontentloaded", timeout=60000)
                human_delay(2.5, 4.5)

                links = page.locator('a[href*="facebook.com/"]').all()
                seen: set[str] = set()
                for link in links[:80]:
                    try:
                        href = link.get_attribute("href") or ""
                        text = (link.inner_text(timeout=500) or "").strip()
                        if not text or len(text) > 80:
                            continue
                        lower = href.lower()
                        if any(
                            x in lower
                            for x in (
                                "/login",
                                "/watch",
                                "/marketplace",
                                "/groups",
                                "/events",
                                "/help",
                                "/settings",
                                "photo",
                                "video",
                            )
                        ):
                            continue
                        key = text.lower()
                        if key in seen:
                            continue
                        seen.add(key)
                        found.append({"page_name": text, "page_url": href.split("?")[0]})
                    except Exception:  # noqa: BLE001
                        continue

                for item in found:
                    self.db.upsert_page(
                        account_id=account_id,
                        page_name=item["page_name"],
                        page_url=item.get("page_url", ""),
                    )

                self.log.info(
                    f"Discovered {len(found)} page candidate(s) for '{account['name']}'",
                    category="session",
                    account_id=account_id,
                )
            except Exception as exc:  # noqa: BLE001
                self.log.error(
                    f"Page discovery failed: {exc}",
                    category="session",
                    account_id=account_id,
                    details=str(exc),
                )
            return found

        return run_browser(_job, timeout=180)

    def close_browser(self, account_id: int) -> None:
        account = self.db.get_account(account_id)
        if account:
            profile = account["profile_dir"]

            def _job() -> None:
                self.browser.close_context(profile)

            try:
                run_browser(_job, timeout=30)
            except Exception:  # noqa: BLE001
                pass
            self.log.info(
                f"Closed browser for '{account['name']}'",
                category="session",
                account_id=account_id,
            )

    def delete_account(self, account_id: int, remove_profile: bool = True) -> None:
        account = self.db.get_account(account_id)
        if not account:
            return
        try:
            self.close_browser(account_id)
        except Exception:  # noqa: BLE001
            pass
        if remove_profile:
            profile = Path(account["profile_dir"])
            if profile.exists():
                shutil.rmtree(profile, ignore_errors=True)
        self.db.delete_account(account_id)
        self.log.warning(
            f"Deleted account '{account['name']}'",
            category="session",
            account_id=account_id,
        )


def get_session_service() -> SessionService:
    return SessionService()
