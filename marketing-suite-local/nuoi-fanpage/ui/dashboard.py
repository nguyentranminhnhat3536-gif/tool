"""Dashboard Pro — overview, quick actions, charts."""

from __future__ import annotations

from collections import Counter
from datetime import datetime, timedelta

import pandas as pd
import streamlit as st

from core.backup import create_backup, list_backups
from core.logger import get_activity_logger
from core.report import export_weekly_html
from core.scheduler import get_scheduler
from models.database import get_db
from ui.styles import status_pill


def render_dashboard() -> None:
    db = get_db()
    log = get_activity_logger()
    scheduler = get_scheduler()

    accounts = db.list_accounts()
    pages = db.list_pages()
    channels = db.list_channels()
    counts = db.count_posts_by_status()
    recent_posts = db.list_posts(limit=10)
    recent_logs = db.list_logs(limit=8)

    # readiness strip
    pages_with_token = sum(
        1
        for p in pages
        if (p.get("access_token") or "").strip()
        and (p.get("graph_page_id") or p.get("page_id") or "").strip()
    )
    ready = pages_with_token > 0
    if ready:
        st.success(
            f"Sẵn sàng đăng Graph API · {pages_with_token} page có token · "
            f"Scheduler {'🟢' if scheduler.running else '⚪'}"
        )
    else:
        st.warning(
            "Chưa có Page Access Token — vào **Tài khoản / Graph API** để dán token "
            "(đăng bài chính thức)."
        )

    c1, c2, c3, c4, c5 = st.columns(5)
    for col, label, value in [
        (c1, "Tài khoản", len(accounts)),
        (c2, "Fanpage", len(pages)),
        (c3, "Kênh nuôi", len(channels)),
        (c4, "Chờ đăng", counts.get("scheduled", 0) + counts.get("pending", 0)),
        (c5, "Đã đăng", counts.get("published", 0)),
    ]:
        with col:
            st.markdown(
                f"""<div class="metric-card"><div class="label">{label}</div>
                <div class="value">{value}</div></div>""",
                unsafe_allow_html=True,
            )

    st.markdown("")
    st.markdown("#### ⚡ Thao tác nhanh")
    q1, q2, q3, q4, q5 = st.columns(5)
    with q1:
        if st.button("Bật Scheduler", use_container_width=True, disabled=scheduler.running):
            scheduler.start(headless=st.session_state.get("headless", False))
            st.rerun()
    with q2:
        if st.button("Tắt Scheduler", use_container_width=True, disabled=not scheduler.running):
            scheduler.stop()
            st.rerun()
    with q3:
        if st.button("Backup ngay", use_container_width=True):
            path = create_backup("manual")
            st.success(f"Đã backup: `{path.name}`")
    with q4:
        if st.button("Xuất báo cáo HTML", use_container_width=True):
            path = export_weekly_html()
            st.success(f"Báo cáo: `{path}`")
            try:
                st.download_button(
                    "Tải báo cáo",
                    data=path.read_bytes(),
                    file_name=path.name,
                    mime="text/html",
                )
            except Exception:  # noqa: BLE001
                pass
    with q5:
        st.caption(f"Backups: {len(list_backups())}")

    # Charts
    left, right = st.columns([1.2, 1])
    with left:
        st.subheader("Phân bố trạng thái bài")
        if counts:
            df = pd.DataFrame(
                {"status": list(counts.keys()), "count": list(counts.values())}
            )
            st.bar_chart(df.set_index("status"))
        else:
            st.info("Chưa có bài — tạo từ **Caption Studio** / **Tạo bài** / **Nuôi kênh**.")

        st.subheader("7 ngày tới (scheduled)")
        upcoming = [
            p
            for p in db.list_posts(status="scheduled", limit=100)
            if p.get("scheduled_at")
        ]
        if upcoming:
            rows = []
            for p in upcoming[:20]:
                rows.append(
                    {
                        "ID": p["id"],
                        "Khi": p.get("scheduled_at"),
                        "Trụ": p.get("pillar") or "—",
                        "Caption": (p.get("caption") or "")[:60],
                    }
                )
            st.dataframe(pd.DataFrame(rows), use_container_width=True, hide_index=True)
        else:
            st.caption("Chưa có lịch — dùng Nuôi kênh → Sinh lịch thông minh.")

    with right:
        st.subheader("Kênh nuôi")
        if not channels:
            st.info("Tạo kênh trong **Nuôi kênh** hoặc chạy lại onboarding (Cài đặt).")
        else:
            for ch in channels[:6]:
                snap = db.latest_health(ch["id"])
                score = snap["score"] if snap else "—"
                grade = snap["grade"] if snap else "?"
                st.markdown(
                    f"""
                    <div class="metric-card">
                        <div class="label">{(ch.get('mode') or '').upper()} · {ch.get('account_status','')}</div>
                        <div class="value" style="font-size:1.25rem">{ch['name'][:32]}</div>
                        <div class="label">Sức khỏe <b>{score}</b> (hạng {grade}) · {ch.get('posts_per_week_target')}/tuần</div>
                    </div>
                    """,
                    unsafe_allow_html=True,
                )

        st.subheader("Nhật ký")
        for row in recent_logs:
            level = row.get("level", "INFO")
            st.markdown(
                f"""<div class="log-row log-{level}">
                <strong>{row.get('created_at','')}</strong> · <code>{level}</code> ·
                {row.get('message','')}</div>""",
                unsafe_allow_html=True,
            )

    st.markdown("---")
    st.subheader("Hàng đợi gần đây")
    if not recent_posts:
        st.caption("Trống.")
    else:
        for p in recent_posts:
            with st.container(border=True):
                a, b, c = st.columns([3, 1, 1])
                a.markdown(f"**#{p['id']}** · {(p.get('caption') or '(no caption)')[:100]}")
                a.caption(
                    f"{p.get('account_name')} · {p.get('page_name') or p.get('target_type')} · "
                    f"{p.get('scheduled_at') or p.get('created_at')}"
                )
                b.markdown(status_pill(p.get("status", "")), unsafe_allow_html=True)
                c.caption(f"📎 {len(p.get('media_paths') or [])}")

    # Mini calendar heatmap of next 14 days scheduled density
    st.markdown("#### 📅 Mật độ lịch 14 ngày")
    days = [(datetime.now() + timedelta(days=i)).strftime("%Y-%m-%d") for i in range(14)]
    counter: Counter[str] = Counter()
    for p in db.list_posts(status="scheduled", limit=300):
        sa = (p.get("scheduled_at") or "")[:10]
        if sa in days:
            counter[sa] += 1
    heat = pd.DataFrame({"Ngày": days, "Bài hẹn": [counter[d] for d in days]})
    st.bar_chart(heat.set_index("Ngày"))

    _ = log.recent(3)
