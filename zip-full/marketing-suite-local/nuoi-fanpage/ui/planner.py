"""Campaign queue / content planner."""

from __future__ import annotations

from datetime import datetime, timedelta

import pandas as pd
import streamlit as st

from core.publisher import get_publisher
from models.database import get_db
from ui.styles import status_pill


def render_planner() -> None:
    db = get_db()
    headless = st.session_state.get("headless", False)

    st.subheader("📅 Hàng đợi & lịch đăng")
    st.caption("Theo dõi scheduled / published / failed. SafetyGuard có thể hoãn bài nếu vượt limit.")

    # Week calendar strip
    week_posts = db.list_posts(status="scheduled", limit=200)
    days = [(datetime.now() + timedelta(days=i)) for i in range(7)]
    cols = st.columns(7)
    for i, d in enumerate(days):
        key = d.strftime("%Y-%m-%d")
        items = [p for p in week_posts if (p.get("scheduled_at") or "").startswith(key)]
        with cols[i]:
            st.markdown(f"**{d.strftime('%a %d/%m')}**")
            st.caption(f"{len(items)} bài")
            for p in items[:3]:
                st.markdown(f"`#{p['id']}` {(p.get('caption') or '')[:28]}")

    f1, f2, f3 = st.columns(3)
    with f1:
        status_filter = st.selectbox(
            "Trạng thái",
            ["All", "scheduled", "pending", "publishing", "published", "failed", "draft"],
        )
    with f2:
        accounts = db.list_accounts()
        acc_options = {"Tất cả account": None}
        acc_options.update({a["name"]: a["id"] for a in accounts})
        acc_label = st.selectbox("Tài khoản", list(acc_options.keys()))
        account_id = acc_options[acc_label]
    with f3:
        view = st.radio("Kiểu xem", ["Cards", "Table"], horizontal=True)

    status = None if status_filter == "All" else status_filter
    posts = db.list_posts(status=status, account_id=account_id, limit=300)

    counts = db.count_posts_by_status()
    chips = " · ".join(f"**{k}**: {v}" for k, v in sorted(counts.items()))
    st.caption(chips or "Chưa có bài.")

    if not posts:
        st.info("Không có bài khớp bộ lọc.")
        return

    if view == "Table":
        rows = []
        for p in posts:
            rows.append(
                {
                    "ID": p["id"],
                    "Status": p["status"],
                    "Account": p.get("account_name"),
                    "Page": p.get("page_name") or p.get("target_type"),
                    "Caption": (p.get("caption") or "")[:80],
                    "Scheduled": p.get("scheduled_at") or "",
                    "Published": p.get("published_at") or "",
                    "Retries": p.get("retry_count") or 0,
                    "Error": (p.get("error_message") or "")[:60],
                }
            )
        st.dataframe(pd.DataFrame(rows), use_container_width=True, hide_index=True)
    else:
        for p in posts:
            with st.container(border=True):
                h1, h2, h3 = st.columns([3, 1, 1.5])
                with h1:
                    st.markdown(f"**Post #{p['id']}** — {(p.get('caption') or '(no caption)')[:140]}")
                    st.caption(
                        f"{p.get('account_name')} · {p.get('page_name') or p.get('target_type')} · "
                        f"created {p.get('created_at')}"
                    )
                    if p.get("scheduled_at"):
                        st.caption(f"🕒 Scheduled: {p['scheduled_at']}")
                    if p.get("published_at"):
                        st.caption(f"✅ Published: {p['published_at']}")
                    if p.get("error_message"):
                        st.error(p["error_message"])
                    media = p.get("media_paths") or []
                    if media:
                        st.caption("Media: " + ", ".join(Path_name(m) for m in media[:5]))
                    if p.get("link_url"):
                        st.caption(f"Link: {p['link_url']}")
                with h2:
                    st.markdown(status_pill(p.get("status", "")), unsafe_allow_html=True)
                    st.caption(f"Retries: {p.get('retry_count') or 0}")
                with h3:
                    if p["status"] in ("draft", "failed", "scheduled", "pending"):
                        if st.button("Đăng ngay", key=f"pub_{p['id']}", use_container_width=True):
                            with st.spinner("Đang đăng (Graph API)…"):
                                ok = get_publisher().publish_post(
                                    p["id"], headless=headless
                                )
                            st.success("OK") if ok else st.error("Lỗi — xem Nhật ký")
                            st.rerun()
                    if p["status"] == "failed":
                        if st.button("Xếp lại hàng", key=f"rq_{p['id']}", use_container_width=True):
                            sched = p.get("scheduled_at")
                            if not sched:
                                sched = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
                            db.update_post(
                                p["id"],
                                status="scheduled",
                                scheduled_at=sched,
                                error_message="",
                            )
                            st.rerun()
                    if st.button("Xóa", key=f"dp_{p['id']}", use_container_width=True):
                        db.delete_post(p["id"])
                        st.rerun()


def Path_name(path: str) -> str:
    from pathlib import Path

    return Path(path).name
