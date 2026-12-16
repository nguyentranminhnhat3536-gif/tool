"""Nurture engine: checklist generation, smart scheduling, content seeding."""

from __future__ import annotations

import random
from datetime import datetime, timedelta
from typing import Any, Optional

from core.logger import get_activity_logger
from core.safety import MODE_LIMITS, SafetyGuard
from models.database import get_db
from models.nurture_schema import SEED_TEMPLATES


class NurtureEngine:
    def __init__(self) -> None:
        self.db = get_db()
        self.log = get_activity_logger()
        self.safety = SafetyGuard()

    # ── Bootstrap ─────────────────────────────────────────────

    def ensure_seed_templates(self) -> int:
        """Insert global Vietnamese templates once."""
        if self.db.count_global_templates() > 0:
            return 0
        n = 0
        for t in SEED_TEMPLATES:
            self.db.create_content_item(
                title=t["title"],
                body=t["body"],
                pillar=t["pillar"],
                content_type=t.get("content_type", "post"),
                channel_id=None,
                hashtags=t.get("hashtags", ""),
                cta=t.get("cta", ""),
            )
            n += 1
        self.log.info(f"Đã seed {n} mẫu nội dung nuôi kênh", category="nurture")
        return n

    def create_channel_with_defaults(
        self,
        account_id: int,
        name: str,
        page_id: int | None = None,
        niche: str = "",
        mode: str = "grow",
        audience: str = "",
        goals: str = "",
    ) -> int:
        limits = MODE_LIMITS.get(mode, MODE_LIMITS["grow"])
        cid = self.db.create_channel(
            account_id=account_id,
            name=name,
            page_id=page_id,
            niche=niche,
            audience=audience,
            mode=mode,
            goals=goals,
            max_posts_per_day=limits["max_posts_per_day"],
            min_hours_between_posts=limits["min_hours"],
            posts_per_week_target=limits["week_target"],
        )
        self.ensure_seed_templates()
        self.generate_daily_checklist(cid)
        self.log.success(f"Tạo kênh nuôi '{name}' (mode={mode})", category="nurture")
        return cid

    # ── Daily checklist ───────────────────────────────────────

    def generate_daily_checklist(self, channel_id: int, day: str | None = None) -> list[dict]:
        ch = self.db.get_channel(channel_id)
        if not ch:
            raise ValueError("Channel not found")
        day = day or datetime.now().strftime("%Y-%m-%d")
        weekday = datetime.strptime(day, "%Y-%m-%d").weekday()  # 0=Mon
        mode = ch.get("mode") or "grow"
        niche = ch.get("niche") or "ngách của bạn"

        tasks = [
            (
                "session_check",
                "Kiểm tra session đăng nhập",
                "Accounts → Check session. Xử lý checkpoint nếu có.",
                1,
            ),
            (
                "post_value",
                "Đăng / duyệt 1 bài mang giá trị",
                f"Ưu tiên value/edu cho {niche}. Không hard-sell liên tục.",
                1,
            ),
            (
                "reply_comments",
                "Trả lời comment & inbox nóng",
                "Trả lời chân thành trong 1–2 giờ vàng sau khi đăng.",
                1,
            ),
            (
                "engage_niche",
                "Tương tác cộng đồng ngách (thủ công)",
                "Like/comment 5–10 bài liên quan — làm tay, tự nhiên, không tool spam.",
                2,
            ),
            (
                "story_or_reel",
                "Story hoặc Reel ngắn (nếu phù hợp)",
                "1 story behind-the-scene hoặc reel tip 15–30s.",
                2,
            ),
            (
                "prep_tomorrow",
                "Chuẩn bị 1 caption cho ngày mai",
                "Lấy từ Kho nội dung hoặc soạn nháp trong Create Post.",
                3,
            ),
        ]

        if weekday == 6:  # Sunday review
            tasks.append(
                (
                    "weekly_review",
                    "Review tuần + nhập Insights",
                    "Ghi followers/reach/engagement vào tab Chỉ số. Điều chỉnh lịch tuần sau.",
                    1,
                )
            )

        if mode == "warmup":
            tasks = [t for t in tasks if t[0] in (
                "session_check",
                "post_value",
                "reply_comments",
                "prep_tomorrow",
            )]
        elif mode == "recover":
            tasks = [t for t in tasks if t[0] in (
                "session_check",
                "post_value",
                "reply_comments",
            )]
            tasks.append(
                (
                    "rest_promo",
                    "Không đăng promo / link dày đặc",
                    "Recover: chỉ value + chăm comment.",
                    1,
                )
            )

        for key, title, desc, prio in tasks:
            self.db.upsert_checklist_item(
                channel_id=channel_id,
                task_date=day,
                task_key=key,
                title=title,
                description=desc,
                priority=prio,
            )
        return self.db.list_checklist(channel_id, day)

    # ── Smart schedule ────────────────────────────────────────

    def suggest_slots(
        self,
        channel_id: int,
        days: int = 7,
        posts_needed: int | None = None,
    ) -> list[datetime]:
        """Human-like slots based on preferred times + mode limits."""
        ch = self.db.get_channel(channel_id)
        if not ch:
            return []
        limits = self.safety.effective_limits(ch)
        times = ch.get("preferred_times") or ["09:00", "12:30", "19:30"]
        target = posts_needed if posts_needed is not None else limits["posts_per_week_target"]
        max_day = limits["max_posts_per_day"]
        min_hours = limits["min_hours_between_posts"]

        slots: list[datetime] = []
        start = datetime.now().replace(second=0, microsecond=0) + timedelta(minutes=30)

        # Warmup: ramp up over days
        mode = ch.get("mode") or "grow"
        warmup_day = int(ch.get("warmup_day") or 0)

        for d in range(days):
            day_date = (start + timedelta(days=d)).date()
            day_quota = max_day
            if mode == "warmup":
                # day 0-2: 1, then slowly 1-2
                day_quota = 1 if (warmup_day + d) < 5 else min(2, max_day)
            elif mode == "recover":
                day_quota = 1

            # Shuffle times slightly
            day_times = list(times)
            random.shuffle(day_times)
            placed = 0
            for tstr in day_times:
                if placed >= day_quota:
                    break
                if len(slots) >= target:
                    break
                try:
                    hh, mm = map(int, tstr.split(":")[:2])
                except ValueError:
                    continue
                # jitter ±20 minutes
                jitter = random.randint(-20, 20)
                dt = datetime.combine(day_date, datetime.min.time()).replace(
                    hour=hh, minute=max(0, min(59, mm))
                ) + timedelta(minutes=jitter)
                if dt <= datetime.now():
                    continue
                if slots and (dt - slots[-1]).total_seconds() < min_hours * 3600:
                    continue
                slots.append(dt)
                placed += 1
            if len(slots) >= target:
                break

        return sorted(slots)

    def schedule_from_content_bank(
        self,
        channel_id: int,
        count: int = 5,
        days: int = 7,
    ) -> list[int]:
        """Pull ready content items and create scheduled posts with smart slots."""
        ch = self.db.get_channel(channel_id)
        if not ch:
            raise ValueError("Channel not found")
        items = self.db.list_content_items(channel_id=channel_id, status="ready", limit=count * 2)
        # Prefer least used
        items = items[:count]
        if not items:
            raise ValueError("Kho nội dung trống — thêm mẫu hoặc bấm Seed templates.")

        slots = self.suggest_slots(channel_id, days=days, posts_needed=len(items))
        if not slots:
            raise ValueError("Không tạo được khung giờ — kiểm tra preferred times / mode.")

        niche = ch.get("niche") or "ngách của bạn"
        post_ids: list[int] = []
        for i, item in enumerate(items):
            slot = slots[i] if i < len(slots) else slots[-1] + timedelta(hours=6 * (i - len(slots) + 1))
            body = (item.get("body") or "").replace("{niche}", niche)
            if item.get("cta"):
                body = body.rstrip() + f"\n\n👉 {item['cta']}"
            if item.get("hashtags"):
                body = body.rstrip() + f"\n\n{item['hashtags']}"

            pid = self.db.create_post(
                account_id=ch["account_id"],
                caption=body,
                page_id=ch.get("page_id"),
                target_type="page" if ch.get("page_id") else "profile",
                status="scheduled",
                scheduled_at=slot.strftime("%Y-%m-%d %H:%M:%S"),
                channel_id=channel_id,
                pillar=item.get("pillar") or "",
                content_type=item.get("content_type") or "post",
            )
            self.db.mark_content_used(item["id"])
            post_ids.append(pid)

        self.log.success(
            f"Smart schedule: {len(post_ids)} bài cho kênh #{channel_id}",
            category="nurture",
        )
        # Advance warmup day counter lightly
        if ch.get("mode") == "warmup":
            self.db.update_channel(channel_id, warmup_day=int(ch.get("warmup_day") or 0) + 1)
        return post_ids

    def apply_mode_presets(self, channel_id: int, mode: str) -> None:
        limits = MODE_LIMITS.get(mode, MODE_LIMITS["grow"])
        self.db.update_channel(
            channel_id,
            mode=mode,
            max_posts_per_day=limits["max_posts_per_day"],
            min_hours_between_posts=limits["min_hours"],
            posts_per_week_target=limits["week_target"],
            warmup_day=0 if mode == "warmup" else (self.db.get_channel(channel_id) or {}).get(
                "warmup_day", 0
            ),
        )

    def fill_caption_from_template(
        self, item: dict, niche: str = "ngách của bạn"
    ) -> str:
        body = (item.get("body") or "").replace("{niche}", niche)
        if item.get("cta"):
            body += f"\n\n👉 {item['cta']}"
        if item.get("hashtags"):
            body += f"\n\n{item['hashtags']}"
        return body


def get_nurture_engine() -> NurtureEngine:
    return NurtureEngine()
