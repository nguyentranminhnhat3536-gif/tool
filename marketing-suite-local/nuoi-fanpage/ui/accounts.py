"""Account, Graph API credentials & optional browser session."""

from __future__ import annotations

import streamlit as st

from config import settings
from core.session import get_session_service
from models.database import get_db
from ui.styles import status_pill


def render_accounts() -> None:
    db = get_db()
    sessions = get_session_service()
    headless = st.session_state.get("headless", False)

    st.subheader("👤 Tài khoản · Graph API · Session")
    st.success(
        "**Khuyên dùng:** cấu hình **Page Access Token** (Meta Graph API) để đăng bài chính thức. "
        "Browser session chỉ là tuỳ chọn nâng cao (tắt mặc định)."
    )
    with st.expander("Hướng dẫn lấy Page Access Token (chính thức)", expanded=False):
        st.markdown(
            """
1. Vào [Meta for Developers](https://developers.facebook.com/) → tạo App (type Business)  
2. Thêm sản phẩm **Facebook Login** / quyền Page  
3. Dùng [Graph API Explorer](https://developers.facebook.com/tools/explorer/)  
4. Chọn Page → lấy **Page Access Token** với quyền tối thiểu:  
   `pages_show_list`, `pages_read_engagement`, `pages_manage_posts`  
5. (Khuyến nghị) đổi sang **long-lived token**  
6. Dán **Page ID** + **Token** vào form Fanpage bên dưới  

Token lưu **local** trong SQLite — không commit lên Git (xem `.gitignore` + SECURITY.md).
            """
        )

    st.caption(
        "Account vẫn dùng để tổ chức kênh/nuôi content. Browser login chỉ cần nếu bật automation."
    )
    with st.form("add_account_form", clear_on_submit=True):
        name = st.text_input("Tên hiển thị", placeholder="VD: TK chính, Ads shop")
        notes = st.text_input("Ghi chú", placeholder="Chủ sở hữu, SĐT…")
        submitted = st.form_submit_button("Tạo profile tài khoản", type="primary")
        if submitted:
            if not name.strip():
                st.error("Nhập tên hiển thị.")
            else:
                try:
                    account_id = sessions.create_account_profile(name.strip(), notes.strip())
                    st.success(f"Đã tạo account #{account_id}. Bấm Login tiếp theo.")
                    st.rerun()
                except Exception as exc:  # noqa: BLE001
                    st.error(f"Không tạo được: {exc}")

    st.markdown("---")
    st.subheader("Danh sách tài khoản")
    accounts = db.list_accounts()
    if not accounts:
        st.info("Chưa có account — tạo ở form trên.")
        return

    for acc in accounts:
        with st.container(border=True):
            cols = st.columns([2.5, 1.2, 2.8])
            with cols[0]:
                st.markdown(f"### {acc['name']}")
                st.caption(f"Profile: `{acc['profile_dir']}`")
                if acc.get("notes"):
                    st.caption(acc["notes"])
                if acc.get("last_login"):
                    st.caption(f"Last login: {acc['last_login']}")
            with cols[1]:
                st.markdown(status_pill(acc.get("status", "inactive")), unsafe_allow_html=True)
            with cols[2]:
                b1, b2, b3 = st.columns(3)
                with b1:
                    if st.button("Login", key=f"login_{acc['id']}", use_container_width=True):
                        try:
                            with st.spinner("Đang mở browser…"):
                                sessions.open_login_window(acc["id"], headless=False)
                            st.info(
                                "Browser đã mở. Đăng nhập Facebook (kể cả 2FA), "
                                "rồi bấm **Check session**."
                            )
                        except Exception as exc:  # noqa: BLE001
                            st.error(str(exc))
                with b2:
                    if st.button("Check session", key=f"check_{acc['id']}", use_container_width=True):
                        try:
                            with st.spinner("Đang kiểm tra…"):
                                ok = sessions.check_logged_in(acc["id"], headless=headless)
                            if ok:
                                st.success("Đã login — session lưu OK.")
                            else:
                                st.warning("Chưa login. Bấm Login và hoàn tất trên browser.")
                            st.rerun()
                        except Exception as exc:  # noqa: BLE001
                            st.error(str(exc))
                with b3:
                    if st.button("Đóng browser", key=f"close_{acc['id']}", use_container_width=True):
                        sessions.close_browser(acc["id"])
                        st.toast("Đã đóng browser")

            pages = db.list_pages(acc["id"])
            with st.expander(f"Fanpages ({len(pages)})", expanded=False):
                pcol1, pcol2 = st.columns([1, 1])
                with pcol1:
                    if st.button("Tự quét pages", key=f"disc_{acc['id']}"):
                        with st.spinner("Đang quét Facebook Pages…"):
                            found = sessions.discover_pages(acc["id"], headless=headless)
                        st.success(f"Tìm thấy ~{len(found)} ứng viên. Có thể sửa bên dưới.")
                        st.rerun()
                with pcol2:
                    st.caption("Nên thêm tay URL page cho chắc.")

                with st.form(f"add_page_{acc['id']}"):
                    pn = st.text_input("Tên page", key=f"pn_{acc['id']}")
                    pu = st.text_input(
                        "URL page",
                        key=f"pu_{acc['id']}",
                        placeholder="https://www.facebook.com/yourpage",
                    )
                    gpid = st.text_input(
                        "Graph Page ID (số)",
                        key=f"gpid_{acc['id']}",
                        placeholder="VD: 123456789012345",
                    )
                    tok = st.text_input(
                        "Page Access Token",
                        key=f"tok_{acc['id']}",
                        type="password",
                        placeholder="EAAB… (giữ bí mật)",
                    )
                    if st.form_submit_button("Thêm page + token"):
                        if pn.strip():
                            db.upsert_page(
                                acc["id"],
                                pn.strip(),
                                pu.strip(),
                                page_id=gpid.strip(),
                                graph_page_id=gpid.strip(),
                                access_token=tok.strip(),
                            )
                            st.success("Đã lưu page")
                            st.rerun()
                        else:
                            st.error("Cần tên page")

                if pages:
                    for pg in pages:
                        with st.container(border=True):
                            r1, r2 = st.columns([3, 1])
                            r1.markdown(f"**{pg['page_name']}**")
                            r1.caption(pg.get("page_url") or "—")
                            gid = pg.get("graph_page_id") or pg.get("page_id") or ""
                            has_t = bool((pg.get("access_token") or "").strip())
                            r1.caption(
                                f"Graph ID: `{gid or '—'}` · Token: "
                                f"{'✓ đã lưu' if has_t else '✗ chưa có'}"
                            )
                            if r2.button("🗑", key=f"delpg_{pg['id']}"):
                                db.delete_page(pg["id"])
                                st.rerun()

                            with st.form(f"upd_tok_{pg['id']}"):
                                ng = st.text_input(
                                    "Cập nhật Graph Page ID",
                                    value=gid,
                                    key=f"ug_{pg['id']}",
                                )
                                nt = st.text_input(
                                    "Cập nhật Page Access Token",
                                    type="password",
                                    key=f"ut_{pg['id']}",
                                )
                                if st.form_submit_button("Lưu Graph credentials"):
                                    if not ng.strip() or not nt.strip():
                                        st.error("Cần cả Page ID và token")
                                    else:
                                        db.update_page_graph_credentials(
                                            pg["id"], ng.strip(), nt.strip()
                                        )
                                        # quick test
                                        try:
                                            from core.graph_api import test_page_token

                                            info = test_page_token(nt.strip(), ng.strip())
                                            name = (info.get("page") or {}).get("name") or (
                                                info.get("me") or {}
                                            ).get("name")
                                            st.success(f"Token OK · {name}")
                                        except Exception as exc:  # noqa: BLE001
                                            st.warning(
                                                f"Đã lưu nhưng test API lỗi: {exc}"
                                            )
                                        st.rerun()

                if settings.BROWSER_AUTOMATION_ENABLED:
                    st.caption("Browser automation đang BẬT — chỉ dùng khi thật cần.")
                else:
                    st.caption(
                        "Browser automation đang TẮT (an toàn). Login browser bên trên chỉ hữu ích nếu anh bật Advanced mode."
                    )

            danger = st.checkbox("Cho phép xóa", key=f"del_enable_{acc['id']}")
            if danger and st.button(
                "Xóa account & profile",
                key=f"delacc_{acc['id']}",
                type="secondary",
            ):
                sessions.delete_account(acc["id"], remove_profile=True)
                st.success("Đã xóa")
                st.rerun()
