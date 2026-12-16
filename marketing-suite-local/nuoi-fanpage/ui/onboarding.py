"""First-run onboarding wizard."""

from __future__ import annotations

import streamlit as st

from core.nurture import get_nurture_engine
from core.session import get_session_service
from models.database import get_db


def needs_onboarding() -> bool:
    db = get_db()
    if db.get_setting("onboarding_done") == "1":
        return False
    # Also skip if user already has data
    if db.list_accounts() or db.list_channels():
        db.set_setting("onboarding_done", "1")
        return False
    return True


def render_onboarding() -> bool:
    """
    Returns True if onboarding is still active (caller should stop other pages).
    """
    if not needs_onboarding() and not st.session_state.get("force_onboarding"):
        return False

    db = get_db()
    step = int(st.session_state.get("ob_step", 1))

    st.markdown("## 🚀 Chào mừng — Setup 3 phút")
    st.caption(
        "Nuôi Kênh Facebook Pro giúp anh vận hành Fanpage bền vững với Graph API "
        "(chính thức) + checklist + lịch an toàn."
    )
    st.progress(min(step / 4, 1.0), text=f"Bước {step}/4")

    if step == 1:
        st.subheader("1) Hiểu nguyên tắc an toàn")
        st.markdown(
            """
- ✅ Ưu tiên **Meta Graph API** + Page Access Token  
- ✅ Đăng đều, có khoảng cách, không spam  
- ✅ Reply comment **bằng tay**  
- ⛔ Browser bot **tắt mặc định**  
- ⛔ Không auto like/follow hàng loạt  
            """
        )
        c1, c2 = st.columns(2)
        if c1.button("Tôi đã hiểu — tiếp tục", type="primary"):
            st.session_state.ob_step = 2
            st.rerun()
        if c2.button("Bỏ qua onboarding"):
            db.set_setting("onboarding_done", "1")
            st.session_state.force_onboarding = False
            st.rerun()

    elif step == 2:
        st.subheader("2) Tạo tài khoản tổ chức")
        st.caption("Chỉ là tên quản lý trong tool — chưa cần login browser.")
        name = st.text_input("Tên gợi nhớ", placeholder="VD: Page chính / Shop A")
        if st.button("Tạo & tiếp", type="primary"):
            if not name.strip():
                st.error("Nhập tên")
            else:
                get_session_service().create_account_profile(name.strip(), "onboarding")
                st.session_state.ob_step = 3
                st.rerun()
        if st.button("← Quay lại"):
            st.session_state.ob_step = 1
            st.rerun()

    elif step == 3:
        st.subheader("3) Thêm Fanpage + Graph token (khuyên dùng)")
        accounts = db.list_accounts()
        if not accounts:
            st.warning("Chưa có account — quay lại bước 2.")
            if st.button("Về bước 2"):
                st.session_state.ob_step = 2
                st.rerun()
            return True
        acc = accounts[0]
        st.info(
            "Lấy token tại Meta Graph API Explorer. "
            "Có thể **bỏ qua** và dán sau trong menu Tài khoản."
        )
        with st.form("ob_page"):
            pn = st.text_input("Tên Fanpage")
            gpid = st.text_input("Graph Page ID (số)")
            tok = st.text_input("Page Access Token", type="password")
            skip = st.form_submit_button("Bỏ qua (làm sau)")
            save = st.form_submit_button("Lưu page", type="primary")
            if skip:
                st.session_state.ob_step = 4
                st.rerun()
            if save:
                if not pn.strip():
                    st.error("Cần tên page")
                else:
                    db.upsert_page(
                        acc["id"],
                        pn.strip(),
                        page_id=gpid.strip(),
                        graph_page_id=gpid.strip(),
                        access_token=tok.strip(),
                    )
                    if tok.strip() and gpid.strip():
                        try:
                            from core.graph_api import test_page_token

                            test_page_token(tok.strip(), gpid.strip())
                            st.success("Token OK")
                        except Exception as exc:  # noqa: BLE001
                            st.warning(f"Đã lưu nhưng test lỗi: {exc}")
                    st.session_state.ob_step = 4
                    st.rerun()

    elif step >= 4:
        st.subheader("4) Tạo kênh nuôi đầu tiên")
        accounts = db.list_accounts()
        pages = db.list_pages(accounts[0]["id"]) if accounts else []
        name = st.text_input("Tên kênh", value="Kênh chính")
        niche = st.text_input("Ngách", placeholder="VD: skincare, thời trang…")
        mode = st.selectbox(
            "Mode",
            ["warmup", "grow", "maintain", "recover"],
            format_func=lambda m: m.upper(),
        )
        if st.button("Hoàn tất setup ✨", type="primary"):
            if not accounts:
                st.error("Thiếu account")
            else:
                page_id = pages[0]["id"] if pages else None
                eng = get_nurture_engine()
                cid = eng.create_channel_with_defaults(
                    accounts[0]["id"],
                    name.strip() or "Kênh chính",
                    page_id=page_id,
                    niche=niche.strip(),
                    mode=mode,
                )
                eng.ensure_seed_templates()
                eng.generate_daily_checklist(cid)
                db.set_setting("onboarding_done", "1")
                st.session_state.force_onboarding = False
                st.success("Xong! Vào Tổng quan / Nuôi kênh / Checklist để bắt đầu.")
                st.balloons()
                st.rerun()
        if st.button("← Quay lại"):
            st.session_state.ob_step = 3
            st.rerun()

    return True
