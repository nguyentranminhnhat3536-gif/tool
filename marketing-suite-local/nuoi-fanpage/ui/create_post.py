"""Create / schedule posts — Graph API first."""

from __future__ import annotations

from datetime import datetime, timedelta

import streamlit as st

from config import settings
from core.publisher import get_publisher
from core.safety import SafetyGuard
from models.database import get_db


def _save_uploads(files) -> list[str]:
    saved: list[str] = []
    if not files:
        return saved
    stamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    dest_dir = settings.UPLOADS_DIR / stamp
    dest_dir.mkdir(parents=True, exist_ok=True)
    for f in files:
        path = dest_dir / f.name
        with open(path, "wb") as out:
            out.write(f.getbuffer())
        saved.append(str(path.resolve()))
    return saved


def render_create_post() -> None:
    db = get_db()
    safety = SafetyGuard()
    accounts = db.list_accounts()
    headless = st.session_state.get("headless", False)

    if not accounts:
        st.warning("Thêm tài khoản trước (menu **Tài khoản**).")
        return

    st.subheader("✍️ Soạn & đăng bài")
    mode_label = {
        "graph": "Graph API (chính thức — khuyên dùng)",
        "auto": "Auto: Graph → browser (nếu bật)",
        "browser": "Browser only (không khuyên)",
    }.get(settings.PUBLISH_MODE, settings.PUBLISH_MODE)
    st.info(f"**Kênh publish hiện tại:** {mode_label}")

    account_map = {f"{a['name']} (#{a['id']})": a for a in accounts}
    acc_label = st.selectbox("Tài khoản", list(account_map.keys()))
    account = account_map[acc_label]

    channels = db.list_channels(account["id"])
    channel_id = None
    if channels:
        ch_map = {"(Không gắn kênh)": None}
        ch_map.update({c["name"]: c["id"] for c in channels})
        cl = st.selectbox("Kênh nuôi", list(ch_map.keys()))
        channel_id = ch_map[cl]

    pages = db.list_pages(account["id"])
    target_type = st.radio(
        "Đăng lên",
        options=["page", "profile"],
        format_func=lambda x: "Fanpage (Graph API)" if x == "page" else "Profile (chỉ browser / tay)",
        horizontal=True,
    )
    if target_type == "profile" and settings.PUBLISH_MODE == "graph":
        st.warning(
            "Graph API không đăng profile cá nhân. Hãy đăng tay trên Facebook "
            "hoặc (không khuyến khích) bật browser mode sau khi đọc POLICY.md."
        )

    page_id = None
    if target_type == "page":
        if not pages:
            st.warning("Chưa có Fanpage — thêm ở Tài khoản (kèm Page ID + token).")
            page_name = st.text_input("Tên page")
            page_url = st.text_input("URL page", placeholder="https://www.facebook.com/…")
            if page_name.strip():
                page_id = db.upsert_page(account["id"], page_name.strip(), page_url.strip())
                pages = db.list_pages(account["id"])
        if pages:
            page_map = {f"{p['page_name']}": p for p in pages}
            default_idx = 0
            if channel_id:
                ch = db.get_channel(channel_id)
                if ch and ch.get("page_id"):
                    for i, p in enumerate(pages):
                        if p["id"] == ch["page_id"]:
                            default_idx = i
                            break
            plabel = st.selectbox("Fanpage", list(page_map.keys()), index=default_idx)
            page_row = page_map[plabel]
            page_id = page_row["id"]
            has_tok = bool((page_row.get("access_token") or "").strip())
            has_gid = bool((page_row.get("graph_page_id") or page_row.get("page_id") or "").strip())
            if has_tok and has_gid:
                st.success("Page đã có Graph credentials ✓")
            else:
                st.error("Page chưa đủ Graph token/ID → vào **Tài khoản** cấu hình.")

    c1, c2 = st.columns(2)
    pillar = c1.selectbox(
        "Trụ nội dung",
        ["", "value", "story", "engagement", "edu", "promo", "bts", "social_proof"],
        format_func=lambda x: x or "(không chọn)",
    )
    content_type = c2.selectbox("Loại", ["post", "reel", "story", "carousel"])

    caption = st.text_area("Caption", height=160)
    link_url = st.text_input("Link (tuỳ chọn)")
    media_files = st.file_uploader(
        "Ảnh (khuyên dùng với Graph API) / video",
        type=["jpg", "jpeg", "png", "gif", "webp", "mp4", "mov", "avi"],
        accept_multiple_files=True,
    )
    st.caption("Video qua Graph API bị hạn chế — ưu tiên ảnh + caption hoặc đăng video tay.")

    st.markdown("### Thời điểm")
    mode = st.radio("Chế độ", ["Đăng ngay", "Hẹn giờ", "Lưu nháp"], horizontal=True)

    scheduled_at = None
    if mode == "Hẹn giờ":
        c1, c2 = st.columns(2)
        default_dt = datetime.now() + timedelta(hours=1)
        with c1:
            d = st.date_input("Ngày", value=default_dt.date())
        with c2:
            t = st.time_input("Giờ", value=default_dt.time().replace(second=0, microsecond=0))
        scheduled_at = datetime.combine(d, t).strftime("%Y-%m-%d %H:%M:%S")

    decision = safety.check_can_publish(
        account["id"], page_id=page_id, channel_id=channel_id
    )
    if decision.allowed:
        st.success(f"Safety: {decision.reason}")
    else:
        st.warning(f"Safety: {decision.reason}")

    force = st.checkbox("Bỏ qua safety (không khuyên)", value=False)
    go = st.button("Xác nhận", type="primary")

    if not go:
        return

    if target_type == "page" and not page_id:
        st.error("Chọn Fanpage.")
        return
    if not (caption or "").strip() and not media_files and not (link_url or "").strip():
        st.error("Cần caption, media hoặc link.")
        return

    media_paths = _save_uploads(media_files)

    if mode == "Lưu nháp":
        status = "draft"
    elif mode == "Hẹn giờ":
        status = "scheduled"
    else:
        status = "pending"

    if mode == "Đăng ngay" and not decision.allowed and not force:
        st.error("Bị safety chặn.")
        if decision.wait_until:
            post_id = db.create_post(
                account_id=account["id"],
                caption=caption or "",
                media_paths=media_paths,
                link_url=link_url or "",
                page_id=page_id,
                target_type=target_type,
                status="scheduled",
                scheduled_at=decision.wait_until,
                channel_id=channel_id,
                pillar=pillar,
                content_type=content_type,
            )
            st.info(f"Đã hẹn lại #{post_id} lúc {decision.wait_until}")
        return

    post_id = db.create_post(
        account_id=account["id"],
        caption=caption or "",
        media_paths=media_paths,
        link_url=link_url or "",
        page_id=page_id,
        target_type=target_type,
        status=status,
        scheduled_at=scheduled_at if status == "scheduled" else None,
        channel_id=channel_id,
        pillar=pillar,
        content_type=content_type,
    )
    st.success(f"Đã tạo post #{post_id} · **{status}**")

    if mode == "Đăng ngay":
        with st.spinner("Đang publish (Graph API ưu tiên)…"):
            ok = get_publisher().publish_post(
                post_id, headless=headless, skip_safety=force
            )
        if ok:
            st.success("Đăng thành công (xem Nhật ký để biết kênh Graph/browser).")
        else:
            post = db.get_post(post_id)
            st.error(f"Lỗi: {post.get('error_message') if post else 'unknown'}")
    elif mode == "Hẹn giờ":
        st.info(f"Hẹn **{scheduled_at}**. Giữ app + Scheduler bật.")
