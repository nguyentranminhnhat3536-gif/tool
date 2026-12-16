"""Daily nurture checklist."""

from __future__ import annotations

from datetime import date, datetime

import streamlit as st

from core.nurture import get_nurture_engine
from models.database import get_db


def render_checklist() -> None:
    db = get_db()
    engine = get_nurture_engine()

    st.subheader("✅ Checklist nuôi kênh mỗi ngày")
    st.caption(
        "Làm đủ checklist = kênh đều nhịp, giảm quên việc. "
        "Một số việc (trả lời comment, tương tác ngách) nên làm tay cho tự nhiên."
    )

    channels = db.list_channels()
    if not channels:
        st.warning("Chưa có kênh. Vào **Nuôi kênh** để tạo.")
        return

    cmap = {f"{c['name']} (#{c['id']})": c for c in channels}
    label = st.selectbox("Kênh", list(cmap.keys()))
    ch = cmap[label]
    day = st.date_input("Ngày", value=date.today())
    day_s = day.strftime("%Y-%m-%d")

    b1, b2 = st.columns(2)
    with b1:
        if st.button("Tạo / làm mới checklist ngày này", type="primary"):
            engine.generate_daily_checklist(ch["id"], day_s)
            st.success("Đã tạo checklist")
            st.rerun()
    with b2:
        done, total = db.checklist_progress(ch["id"], day_s)
        pct = int(100 * done / total) if total else 0
        st.metric("Tiến độ", f"{done}/{total}", f"{pct}%")

    items = db.list_checklist(ch["id"], day_s)
    if not items:
        st.info("Chưa có checklist — bấm **Tạo / làm mới**.")
        return

    st.progress(pct / 100 if total else 0)

    for item in items:
        cols = st.columns([0.1, 3.5, 0.8])
        with cols[0]:
            checked = st.checkbox(
                "done",
                value=bool(item["is_done"]),
                key=f"chk_{item['id']}",
                label_visibility="collapsed",
            )
            if checked != bool(item["is_done"]):
                db.set_checklist_done(item["id"], checked)
                st.rerun()
        with cols[1]:
            title = item["title"]
            if item["is_done"]:
                st.markdown(f"~~**{title}**~~")
            else:
                prio = "🔴" if item["priority"] == 1 else "🟡" if item["priority"] == 2 else "⚪"
                st.markdown(f"{prio} **{title}**")
            if item.get("description"):
                st.caption(item["description"])
        with cols[2]:
            if item.get("done_at"):
                st.caption(str(item["done_at"])[11:16])

    st.markdown("---")
    st.markdown(
        """
        ### Gợi ý vàng khi nuôi Fanpage
        1. **Đều > nhiều** — 1 bài chất lượng mỗi ngày thắng 5 bài spam.
        2. **1 value : 1 tương tác : 1 soft promo** theo tuần.
        3. **Trả lời comment sớm** trong 60–120 phút sau post.
        4. **Không tool spam like/follow** — dễ checkpoint.
        5. Cuối tuần **đo Insights** và chỉnh mode (Grow / Maintain / Recover).
        """
    )
