"""Facebook UI automation: create posts on profile or Fanpage."""

from __future__ import annotations

from pathlib import Path
from typing import Optional

from playwright.sync_api import Page, TimeoutError as PlaywrightTimeout

from config import settings
from core.browser import get_browser_manager
from core.logger import get_activity_logger
from core.session import SessionService
from core.worker import run_browser
from models.database import get_db
from utils.human import human_delay, random_typing_delay_ms, with_retries


class FacebookPoster:
    """Automates composing and publishing posts via the Facebook web UI."""

    def __init__(self) -> None:
        self.browser = get_browser_manager()
        self.db = get_db()
        self.log = get_activity_logger()
        self.sessions = SessionService()

    def publish_post(self, post_id: int, headless: bool = False) -> bool:
        """
        Publish a stored post. Returns True on success.
        Updates post status and activity logs.
        Playwright work runs on a dedicated worker thread (Streamlit-safe).
        """
        return run_browser(lambda: self._publish_post_sync(post_id, headless), timeout=360)

    def _publish_post_sync(self, post_id: int, headless: bool = False) -> bool:
        post = self.db.get_post(post_id)
        if not post:
            self.log.error(f"Post #{post_id} not found", category="post", post_id=post_id)
            return False

        account = self.db.get_account(post["account_id"])
        if not account:
            self.log.error(
                f"Account missing for post #{post_id}",
                category="post",
                post_id=post_id,
            )
            self.db.update_post(post_id, status="failed", error_message="Account not found")
            return False

        self.db.update_post(post_id, status="publishing", error_message="")
        self.log.info(
            f"Publishing post #{post_id} as '{account['name']}'…",
            category="post",
            account_id=account["id"],
            post_id=post_id,
        )

        def _attempt() -> bool:
            page = self.browser.get_page(account["profile_dir"], headless=headless)
            if not self.sessions._is_logged_in(page):
                page.goto(settings.FB_HOME, wait_until="domcontentloaded", timeout=60000)
                human_delay(2, 3)
                if not self.sessions._is_logged_in(page):
                    raise RuntimeError(
                        "Not logged in. Open Accounts → Login and complete login in the browser."
                    )

            page_row = None
            if post.get("page_id"):
                pages = self.db.list_pages(account["id"])
                page_row = next((p for p in pages if p["id"] == post["page_id"]), None)

            target = (post.get("target_type") or "page").lower()
            if target == "page" and page_row and page_row.get("page_url"):
                self._goto_page_composer(page, page_row["page_url"])
            elif target == "page" and page_row:
                self._goto_page_by_name(page, page_row["page_name"])
            else:
                self._goto_profile_composer(page)

            human_delay(1.5, 3.0)
            self._compose_and_publish(
                page,
                caption=post.get("caption") or "",
                media_paths=post.get("media_paths") or [],
                link_url=post.get("link_url") or "",
            )
            return True

        try:
            with_retries(
                _attempt,
                on_retry=lambda attempt, exc: self._on_retry(post_id, account["id"], attempt, exc),
            )
            from datetime import datetime

            published_at = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
            self.db.update_post(
                post_id,
                status="published",
                published_at=published_at,
                error_message="",
            )
            self.log.success(
                f"Post #{post_id} published successfully",
                category="post",
                account_id=account["id"],
                post_id=post_id,
            )
            return True
        except Exception as exc:  # noqa: BLE001
            post_now = self.db.get_post(post_id) or post
            retries = int(post_now.get("retry_count") or 0)
            self.db.update_post(
                post_id,
                status="failed",
                error_message=str(exc)[:500],
                retry_count=retries,
            )
            self.log.error(
                f"Post #{post_id} failed: {exc}",
                category="post",
                account_id=account["id"],
                post_id=post_id,
                details=str(exc),
            )
            return False

    def _on_retry(self, post_id: int, account_id: int, attempt: int, exc: Exception) -> None:
        post = self.db.get_post(post_id)
        retries = int((post or {}).get("retry_count") or 0) + 1
        self.db.update_post(post_id, retry_count=retries, error_message=str(exc)[:500])
        self.log.warning(
            f"Retry {attempt} for post #{post_id}: {exc}",
            category="post",
            account_id=account_id,
            post_id=post_id,
            details=str(exc),
        )
        human_delay(2, 5)

    # ── Navigation ────────────────────────────────────────────

    def _goto_profile_composer(self, page: Page) -> None:
        page.goto(settings.FB_HOME, wait_until="domcontentloaded", timeout=60000)
        human_delay(1.5, 3)

    def _goto_page_composer(self, page: Page, page_url: str) -> None:
        url = page_url if page_url.startswith("http") else f"https://www.facebook.com/{page_url}"
        page.goto(url, wait_until="domcontentloaded", timeout=60000)
        human_delay(2, 3.5)
        # Switch to Page identity if a switcher appears
        self._try_switch_to_page(page)

    def _goto_page_by_name(self, page: Page, page_name: str) -> None:
        page.goto(settings.FB_PAGES, wait_until="domcontentloaded", timeout=60000)
        human_delay(2, 3.5)
        # Click page by visible name
        try:
            page.get_by_role("link", name=page_name, exact=False).first.click(timeout=8000)
            human_delay(2, 3.5)
            self._try_switch_to_page(page)
        except Exception:
            # Fallback: search box
            page.goto(
                f"https://www.facebook.com/search/pages/?q={page_name}",
                wait_until="domcontentloaded",
                timeout=60000,
            )
            human_delay(2, 3)
            page.get_by_role("link", name=page_name, exact=False).first.click(timeout=10000)
            human_delay(2, 3.5)

    def _try_switch_to_page(self, page: Page) -> None:
        switch_labels = [
            "Switch Now",
            "Chuyển ngay",
            "Switch",
            "Chuyển",
            "Use Page",
            "Dùng Trang",
        ]
        for label in switch_labels:
            try:
                btn = page.get_by_role("button", name=label, exact=False)
                if btn.first.is_visible(timeout=1200):
                    btn.first.click()
                    human_delay(1.5, 2.5)
                    return
            except Exception:  # noqa: BLE001
                continue

    # ── Compose ───────────────────────────────────────────────

    def _compose_and_publish(
        self,
        page: Page,
        caption: str,
        media_paths: list[str],
        link_url: str,
    ) -> None:
        self._open_composer(page)
        human_delay(1, 2)

        # Caption
        if caption:
            self._type_caption(page, caption)
            human_delay(0.8, 1.8)

        # Media uploads
        valid_media = [p for p in media_paths if p and Path(p).is_file()]
        if valid_media:
            self._upload_media(page, valid_media)
            human_delay(2, 4)

        # Link (append to caption area / as text — FB auto-previews many links)
        if link_url and link_url not in (caption or ""):
            self._type_caption(page, f"\n{link_url}", append=True)
            human_delay(2, 4)  # allow preview to load

        self._click_publish(page)
        human_delay(2.5, 4.5)
        self._assert_published(page)

    def _open_composer(self, page: Page) -> None:
        triggers = [
            page.get_by_role("button", name=re_name("create a post")),
            page.get_by_role("button", name=re_name("tạo bài viết")),
            page.locator('[aria-label="Create a post"]'),
            page.locator('[aria-label="Tạo bài viết"]'),
            page.get_by_text("What's on your mind", exact=False),
            page.get_by_text("Bạn đang nghĩ gì", exact=False),
            page.get_by_text("Write something", exact=False),
            page.get_by_text("Viết gì đó", exact=False),
        ]
        last_err: Exception | None = None
        for locator in triggers:
            try:
                loc = locator.first
                if loc.is_visible(timeout=2000):
                    loc.click()
                    human_delay(1, 2)
                    return
            except Exception as exc:  # noqa: BLE001
                last_err = exc
                continue
        raise RuntimeError(
            "Could not open post composer. Facebook UI may have changed or "
            f"you are not on a page with posting rights. ({last_err})"
        )

    def _type_caption(self, page: Page, text: str, append: bool = False) -> None:
        # Dialog contenteditable or textbox
        editors = [
            page.locator('div[role="dialog"] div[contenteditable="true"]').first,
            page.locator('div[contenteditable="true"][role="textbox"]').first,
            page.locator('div[aria-label*="What"][contenteditable="true"]').first,
            page.locator('div[aria-label*="Bạn"][contenteditable="true"]').first,
            page.locator('div[aria-label*="Write"][contenteditable="true"]').first,
            page.locator('div[aria-label*="Viết"][contenteditable="true"]').first,
            page.locator('[contenteditable="true"]').first,
        ]
        editor = None
        for cand in editors:
            try:
                if cand.is_visible(timeout=2000):
                    editor = cand
                    break
            except Exception:  # noqa: BLE001
                continue
        if editor is None:
            raise RuntimeError("Could not find caption editor.")

        editor.click()
        human_delay(0.3, 0.8)
        if not append:
            # Select all + replace
            page.keyboard.press("Control+A")
            human_delay(0.1, 0.3)

        # Type with human-like delay for natural keystrokes
        delay = random_typing_delay_ms()
        # For long captions, paste is more reliable than per-char typing
        if len(text) > 80:
            page.evaluate(
                """(t) => {
                    const el = document.activeElement;
                    if (!el) return;
                    el.focus();
                    document.execCommand('insertText', false, t);
                }""",
                text,
            )
        else:
            page.keyboard.type(text, delay=delay)

    def _upload_media(self, page: Page, media_paths: list[str]) -> None:
        abs_paths = [str(Path(p).resolve()) for p in media_paths]

        # Prefer file input inside dialog
        file_inputs = page.locator('div[role="dialog"] input[type="file"]')
        try:
            count = file_inputs.count()
        except Exception:  # noqa: BLE001
            count = 0

        if count == 0:
            # Click Photo/Video button to reveal input
            for label in (
                "Photo/video",
                "Photo/Video",
                "Ảnh/video",
                "Ảnh/Video",
                "Photo",
                "Ảnh",
            ):
                try:
                    btn = page.get_by_role("button", name=label, exact=False)
                    if btn.first.is_visible(timeout=1500):
                        btn.first.click()
                        human_delay(0.8, 1.5)
                        break
                except Exception:  # noqa: BLE001
                    continue
            file_inputs = page.locator('input[type="file"]')

        # Attach files (first matching input that accepts images/videos)
        attached = False
        try:
            n = file_inputs.count()
        except Exception:  # noqa: BLE001
            n = 0

        for i in range(n):
            inp = file_inputs.nth(i)
            try:
                accept = (inp.get_attribute("accept") or "").lower()
                if accept and not any(x in accept for x in ("image", "video", "/*", "")):
                    continue
                inp.set_input_files(abs_paths)
                attached = True
                break
            except Exception:  # noqa: BLE001
                continue

        if not attached:
            # Last resort: any file input
            try:
                page.locator('input[type="file"]').first.set_input_files(abs_paths)
                attached = True
            except Exception as exc:  # noqa: BLE001
                raise RuntimeError(f"Failed to upload media: {exc}") from exc

        # Wait for upload preview
        human_delay(2, 5)
        try:
            page.wait_for_selector(
                'div[role="dialog"] img, div[role="dialog"] video, [aria-label*="Remove"]',
                timeout=30000,
            )
        except PlaywrightTimeout:
            self.log.warning(
                "Media preview not confirmed; continuing publish attempt",
                category="post",
            )

    def _click_publish(self, page: Page) -> None:
        labels = ["Post", "Đăng", "Publish", "Share", "Chia sẻ", "Next", "Tiếp"]
        for label in labels:
            try:
                # Prefer buttons inside dialog
                btn = page.locator(f'div[role="dialog"] [role="button"]:has-text("{label}")')
                if btn.count() == 0:
                    btn = page.get_by_role("button", name=label, exact=True)
                # Choose an enabled button
                for i in range(min(btn.count(), 5)):
                    candidate = btn.nth(i)
                    try:
                        if not candidate.is_visible(timeout=800):
                            continue
                        aria_disabled = candidate.get_attribute("aria-disabled")
                        if aria_disabled == "true":
                            continue
                        candidate.click(timeout=3000)
                        # If "Next" (for multi-step), try Post again shortly
                        if label.lower() in ("next", "tiếp"):
                            human_delay(1, 2)
                            continue
                        return
                    except Exception:  # noqa: BLE001
                        continue
            except Exception:  # noqa: BLE001
                continue
        raise RuntimeError("Could not click Post/Publish button.")

    def _assert_published(self, page: Page) -> None:
        # Soft success signals — FB rarely shows a stable toast
        human_delay(1.5, 3)
        # If dialog closed, treat as likely success
        try:
            dialogs = page.locator('div[role="dialog"]')
            # Composer dialog usually disappears after post
            if dialogs.count() == 0:
                return
        except Exception:  # noqa: BLE001
            return
        # Check for common error banners
        error_texts = [
            "Something went wrong",
            "Đã xảy ra lỗi",
            "You can't post",
            "Try again later",
            "temporarily blocked",
            "bị hạn chế",
        ]
        content = ""
        try:
            content = page.locator("body").inner_text(timeout=3000)
        except Exception:  # noqa: BLE001
            pass
        for err in error_texts:
            if err.lower() in content.lower():
                raise RuntimeError(f"Facebook blocked or failed the post: detected '{err}'")


def re_name(text: str):
    """Case-insensitive name matcher for Playwright get_by_role."""
    import re

    return re.compile(re.escape(text), re.IGNORECASE)


def get_facebook_poster() -> FacebookPoster:
    return FacebookPoster()
