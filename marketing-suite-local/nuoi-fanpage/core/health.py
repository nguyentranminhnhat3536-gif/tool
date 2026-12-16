"""Channel health score (0–100) + recommendations."""

from __future__ import annotations

from datetime import datetime
from typing import Any

from core.safety import MODE_LIMITS, SafetyGuard
from models.database import get_db


def _grade(score: int) -> str:
    if score >= 90:
        return "S"
    if score >= 80:
        return "A"
    if score >= 65:
        return "B"
    if score >= 50:
        return "C"
    if score >= 35:
        return "D"
    return "F"


class HealthEngine:
    def __init__(self) -> None:
        self.db = get_db()
        self.safety = SafetyGuard()

    def evaluate(self, channel_id: int, persist: bool = True) -> dict[str, Any]:
        ch = self.db.get_channel(channel_id)
        if not ch:
            raise ValueError(f"Channel {channel_id} not found")

        limits = self.safety.effective_limits(ch)
        today = datetime.now().strftime("%Y-%m-%d")
        details: dict[str, Any] = {}
        recs: list[str] = []
        score = 0.0

        # 1) Connection / Session health (20) — Graph API token OR browser session
        acc_status = ch.get("account_status") or "inactive"
        has_graph = False
        if ch.get("page_id"):
            page = self.db.get_page(int(ch["page_id"]))
            if page and (page.get("access_token") or "").strip() and (
                page.get("graph_page_id") or page.get("page_id") or ""
            ).strip():
                has_graph = True
        if has_graph or acc_status == "active":
            session_pts = 20
        elif acc_status == "awaiting_login":
            session_pts = 8
            recs.append("Hoàn tất đăng nhập & Check session để kênh hoạt động ổn định.")
        else:
            session_pts = 0
            recs.append("Chưa có Graph API Page Token (hoặc session chưa active) — ưu tiên cấu hình Page Token.")
        details["session"] = {
            "points": session_pts,
            "max": 20,
            "status": "graph_api" if has_graph else acc_status,
        }
        score += session_pts

        # 2) Posting consistency last 7 days (25)
        week_posts = self.db.posts_in_range(
            account_id=ch["account_id"],
            channel_id=channel_id,
            days=7,
            status="published",
        )
        # also count by account+page if channel_id not set on old posts
        if not week_posts:
            week_posts = self.db.posts_in_range(
                account_id=ch["account_id"], days=7, status="published"
            )
        n_week = len(week_posts)
        target = max(1, limits["posts_per_week_target"])
        ratio = min(1.0, n_week / target)
        consistency_pts = round(25 * ratio, 1)
        details["consistency"] = {
            "points": consistency_pts,
            "max": 25,
            "published_7d": n_week,
            "target_7d": target,
        }
        score += consistency_pts
        if n_week < target:
            recs.append(
                f"Tuần này mới {n_week}/{target} bài. Lên lịch thêm để giữ nhịp nuôi kênh."
            )

        # 3) Content variety / pillars (15)
        pillars_used = {p.get("pillar") for p in week_posts if p.get("pillar")}
        planned_pillars = set(ch.get("content_pillars") or [])
        if not planned_pillars:
            planned_pillars = {"value", "story", "engagement", "edu", "promo"}
        variety_ratio = len(pillars_used) / max(1, min(5, len(planned_pillars)))
        variety_pts = round(15 * min(1.0, variety_ratio), 1)
        details["variety"] = {
            "points": variety_pts,
            "max": 15,
            "pillars_used": sorted(pillars_used),
        }
        score += variety_pts
        if variety_pts < 10:
            recs.append(
                "Đa dạng nội dung hơn: xen kẽ Value / Story / Hỏi đáp / Promo nhẹ."
            )

        # 4) Daily checklist (15)
        done, total = self.db.checklist_progress(channel_id, today)
        if total == 0:
            checklist_pts = 5  # not generated yet — partial
            recs.append("Tạo checklist hôm nay và tick đủ các việc nuôi kênh.")
        else:
            checklist_pts = round(15 * (done / total), 1)
            if done < total:
                recs.append(f"Checklist hôm nay còn {total - done}/{total} việc chưa xong.")
        details["checklist"] = {
            "points": checklist_pts,
            "max": 15,
            "done": done,
            "total": total,
        }
        score += checklist_pts

        # 5) Reliability / low failures (15)
        fails = self.db.count_failed_recent(ch["account_id"], hours=48)
        if fails == 0:
            fail_pts = 15
        elif fails == 1:
            fail_pts = 10
            recs.append("Có 1 bài lỗi gần đây — xem Activity Logs và sửa session/URL page.")
        elif fails == 2:
            fail_pts = 5
            recs.append("Nhiều bài lỗi — giảm tần suất, kiểm tra checkpoint Facebook.")
        else:
            fail_pts = 0
            recs.append("Quá nhiều lỗi — bật mode Recover và tạm dừng auto-post.")
        details["reliability"] = {"points": fail_pts, "max": 15, "fails_48h": fails}
        score += fail_pts

        # 6) Metrics hygiene (10) — did user log KPIs recently?
        metrics = self.db.list_metrics(channel_id, limit=7)
        if metrics:
            metric_pts = 10
            # trend bonus already capped in 10
            if len(metrics) >= 2 and metrics[0].get("followers", 0) < metrics[1].get(
                "followers", 0
            ):
                recs.append("Followers đang giảm nhẹ — tăng value content, giảm hard-sell.")
        else:
            metric_pts = 0
            recs.append("Nhập số liệu Insights (followers/reach) mỗi tuần để theo dõi sức khỏe.")
        details["metrics"] = {"points": metric_pts, "max": 10, "entries": len(metrics)}
        score += metric_pts

        # Mode-specific tip
        mode = ch.get("mode") or "grow"
        if mode == "warmup" and n_week > 5:
            recs.append("Mode Warm-up nhưng đăng khá nhiều — giữ chậm & đều để giảm risk.")
        if mode == "recover":
            recs.append("Mode Recover: ưu tiên 1 bài value/ngày, không promo liên tục.")

        if not recs:
            recs.append("Kênh đang ổn. Giữ nhịp hiện tại và tiếp tục đo chỉ số cuối tuần.")

        score_i = int(round(min(100, max(0, score))))
        grade = _grade(score_i)
        result = {
            "channel_id": channel_id,
            "score": score_i,
            "grade": grade,
            "details": details,
            "recommendations": recs[:8],
            "limits": limits,
            "mode": mode,
            "evaluated_at": datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        }
        if persist:
            self.db.save_health_snapshot(
                channel_id, score_i, grade, details, result["recommendations"]
            )
        return result
