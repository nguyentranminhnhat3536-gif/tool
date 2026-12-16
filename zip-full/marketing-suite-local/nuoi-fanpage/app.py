"""
Nuôi Kênh Facebook Pro v4 — Perfect Edition
Compliance-first · Graph API · Nurture · Caption Studio

    streamlit run app.py
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import streamlit as st

from config import settings
from core.backup import create_backup, list_backups, restore_backup
from core.nurture import get_nurture_engine
from core.report import export_weekly_html
from core.scheduler import get_scheduler
from models.database import get_db
from ui.accounts import render_accounts
from ui.checklist_page import render_checklist
from ui.content_bank import render_content_bank
from ui.create_post import render_create_post
from ui.dashboard import render_dashboard
from ui.logs_page import render_logs
from ui.nurture_page import render_nurture
from ui.onboarding import render_onboarding
from ui.planner import render_planner
from ui.playbook import render_playbook
from ui.studio import render_studio
from ui.styles import CUSTOM_CSS

st.set_page_config(
    page_title=settings.APP_TITLE,
    page_icon="🌱",
    layout="wide",
    initial_sidebar_state="expanded",
)

st.markdown(CUSTOM_CSS, unsafe_allow_html=True)

db = get_db()
if db.get_setting("browser_enabled"):
    settings.BROWSER_AUTOMATION_ENABLED = db.get_setting("browser_enabled") == "1"
if db.get_setting("policy_browser_ack"):
    settings.POLICY_BROWSER_ACK = db.get_setting("policy_browser_ack") == "1"
if db.get_setting("publish_mode"):
    settings.PUBLISH_MODE = db.get_setting("publish_mode")
# optional AI key into env for caption studio
if db.get_setting("xai_api_key") and not os.getenv("XAI_API_KEY"):
    os.environ["XAI_API_KEY"] = db.get_setting("xai_api_key")

try:
    get_nurture_engine().ensure_seed_templates()
except Exception:  # noqa: BLE001
    pass

if "headless" not in st.session_state:
    st.session_state.headless = False
if "scheduler_autostart" not in st.session_state:
    st.session_state.scheduler_autostart = True

if st.session_state.scheduler_autostart:
    get_scheduler().start(headless=st.session_state.headless)
    st.session_state.scheduler_autostart = False

# Onboarding gate
if render_onboarding():
    st.stop()

NAV = {
    "🏠 Tổng quan": "dashboard",
    "🎯 Nuôi kênh": "nurture",
    "✅ Checklist ngày": "checklist",
    "🪄 Caption Studio": "studio",
    "📚 Kho nội dung": "content",
    "✍️ Tạo bài / Đăng": "create",
    "📅 Hàng đợi & Lịch": "planner",
    "👤 Tài khoản / Graph API": "accounts",
    "📋 Nhật ký": "logs",
    "📘 Playbook & Policy": "playbook",
    "⚙️ Cài đặt": "settings",
}

with st.sidebar:
    st.markdown(f"## 🌱 {settings.APP_TITLE}")
    st.caption(f"v{settings.APP_VERSION} · {settings.APP_TAGLINE}")
    st.markdown(
        f'<span class="badge-safe">Graph: {settings.PUBLISH_MODE}</span> ',
        unsafe_allow_html=True,
    )
    if settings.BROWSER_AUTOMATION_ENABLED:
        st.markdown('<span class="badge-risk">Browser ON</span>', unsafe_allow_html=True)
    else:
        st.markdown('<span class="badge-safe">Browser OFF</span>', unsafe_allow_html=True)
    st.markdown("---")
    page_label = st.radio("Menu", list(NAV.keys()), label_visibility="collapsed")
    page = NAV[page_label]
    st.markdown("---")
    st.session_state.headless = st.toggle(
        "Headless browser",
        value=st.session_state.headless,
        disabled=not settings.BROWSER_AUTOMATION_ENABLED,
    )
    sched = get_scheduler()
    st.caption(f"Scheduler: {'🟢 on' if sched.running else '⚪ off'}")
    st.markdown(
        '<p class="footer-note">Page bạn sở hữu · Graph API first<br/>'
        "Đọc POLICY.md · MIT License</p>",
        unsafe_allow_html=True,
    )

st.markdown(
    f"""
    <div class="main-header">
        <h1>🌱 {settings.APP_TITLE}</h1>
        <p>Perfect Edition — nuôi Fanpage bền: Graph API · sức khỏe kênh · checklist ·
        caption studio · lịch an toàn · backup &amp; báo cáo.</p>
    </div>
    """,
    unsafe_allow_html=True,
)

if page == "dashboard":
    render_dashboard()
elif page == "nurture":
    render_nurture()
elif page == "checklist":
    render_checklist()
elif page == "studio":
    render_studio()
elif page == "content":
    render_content_bank()
elif page == "create":
    render_create_post()
elif page == "planner":
    render_planner()
elif page == "accounts":
    render_accounts()
elif page == "logs":
    render_logs()
elif page == "playbook":
    render_playbook()
    policy_path = ROOT / "POLICY.md"
    if policy_path.exists():
        with st.expander("📜 POLICY.md", expanded=False):
            st.markdown(policy_path.read_text(encoding="utf-8"))
elif page == "settings":
    st.subheader("⚙️ Cài đặt Perfect Edition")

    tab_p, tab_b, tab_a, tab_s = st.tabs(
        ["Publish & an toàn", "Backup / Báo cáo", "AI (tuỳ chọn)", "Hệ thống"]
    )

    with tab_p:
        mode = st.selectbox(
            "PUBLISH_MODE",
            ["graph", "auto", "browser"],
            index=["graph", "auto", "browser"].index(
                settings.PUBLISH_MODE
                if settings.PUBLISH_MODE in ("graph", "auto", "browser")
                else "graph"
            ),
        )
        browser_on = st.toggle(
            "Bật browser automation",
            value=settings.BROWSER_AUTOMATION_ENABLED,
        )
        ack = st.checkbox(
            "Đã đọc POLICY.md và chấp nhận rủi ro browser",
            value=settings.POLICY_BROWSER_ACK,
        )
        if st.button("Lưu publish settings", type="primary"):
            db.set_setting("publish_mode", mode)
            db.set_setting("browser_enabled", "1" if browser_on else "0")
            db.set_setting("policy_browser_ack", "1" if ack else "0")
            settings.PUBLISH_MODE = mode
            settings.BROWSER_AUTOMATION_ENABLED = browser_on
            settings.POLICY_BROWSER_ACK = ack
            st.success("Đã lưu")
            st.rerun()

    with tab_b:
        if st.button("Tạo backup ZIP"):
            p = create_backup("settings")
            st.success(str(p))
            st.download_button("Tải backup", data=p.read_bytes(), file_name=p.name)
        backs = list_backups()
        if backs:
            choice = st.selectbox("Restore từ", [b.name for b in backs])
            if st.button("Restore (cẩn thận — ghi đè DB)"):
                path = next(b for b in backs if b.name == choice)
                info = restore_backup(path)
                st.warning(f"Restored: {info}. Hãy refresh app.")
        if st.button("Xuất báo cáo tuần HTML"):
            rp = export_weekly_html()
            st.download_button(
                "Tải HTML", data=rp.read_bytes(), file_name=rp.name, mime="text/html"
            )

    with tab_a:
        st.caption(
            "SpaceXAI / xAI — optional. Key lưu local DB (gitignore). "
            "Không key vẫn dùng Làm đẹp local."
        )
        key = st.text_input(
            "XAI_API_KEY",
            type="password",
            value=db.get_setting("xai_api_key") or "",
            help="https://console.x.ai",
        )
        if st.button("Lưu API key"):
            db.set_setting("xai_api_key", key.strip())
            if key.strip():
                os.environ["XAI_API_KEY"] = key.strip()
            st.success("Đã lưu key local")

    with tab_s:
        st.json(
            {
                "version": settings.APP_VERSION,
                "data": str(settings.DATA_DIR),
                "db": str(settings.DB_PATH),
                "graph": settings.GRAPH_API_VERSION,
                "publish_mode": settings.PUBLISH_MODE,
            }
        )
        c1, c2, c3 = st.columns(3)
        with c1:
            if st.button("Start scheduler"):
                get_scheduler().start(headless=st.session_state.headless)
                st.success("ON")
        with c2:
            if st.button("Stop scheduler"):
                get_scheduler().stop()
                st.success("OFF")
        with c3:
            if st.button("Chạy lại onboarding"):
                db.set_setting("onboarding_done", "0")
                st.session_state.force_onboarding = True
                st.session_state.ob_step = 1
                st.rerun()
