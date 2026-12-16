"""Activity logs dashboard."""

from __future__ import annotations

import streamlit as st

from models.database import get_db


def render_logs() -> None:
    db = get_db()

    st.subheader("Activity logs")
    c1, c2, c3, c4 = st.columns([1, 1, 1, 1])
    with c1:
        level = st.selectbox("Level", ["All", "SUCCESS", "INFO", "WARNING", "ERROR"])
    with c2:
        category = st.selectbox(
            "Category",
            ["All", "system", "session", "browser", "post", "scheduler"],
        )
    with c3:
        limit = st.selectbox("Show last", [50, 100, 200, 500], index=1)
    with c4:
        st.write("")
        st.write("")
        auto = st.checkbox("Auto-refresh", value=False)

    if auto:
        st.caption("Auto-refresh every ~10s (toggle off when done).")
        # Streamlit fragment-style soft refresh via meta is limited; use rerun timer note
        import time

        time.sleep(0.05)

    logs = db.list_logs(
        limit=limit,
        level=None if level == "All" else level,
        category=None if category == "All" else category,
    )

    a1, a2 = st.columns([1, 4])
    with a1:
        if st.button("Refresh"):
            st.rerun()
    with a2:
        if st.button("Clear all logs"):
            n = db.clear_logs()
            st.warning(f"Deleted {n} log rows.")
            st.rerun()

    if not logs:
        st.info("No log entries.")
        return

    for row in logs:
        lvl = row.get("level", "INFO")
        st.markdown(
            f"""
            <div class="log-row log-{lvl}">
                <div>
                    <strong>{row.get('created_at','')}</strong>
                    &nbsp;·&nbsp; <code>{lvl}</code>
                    &nbsp;·&nbsp; <em>{row.get('category','')}</em>
                    {f"&nbsp;·&nbsp; account #{row['account_id']}" if row.get('account_id') else ""}
                    {f"&nbsp;·&nbsp; post #{row['post_id']}" if row.get('post_id') else ""}
                </div>
                <div style="margin-top:0.25rem;">{row.get('message','')}</div>
                {f"<div style='color:#667085;font-size:0.82rem;margin-top:0.2rem;'>{row.get('details')}</div>" if row.get('details') else ""}
            </div>
            """,
            unsafe_allow_html=True,
        )

    if auto:
        import time

        time.sleep(10)
        st.rerun()
