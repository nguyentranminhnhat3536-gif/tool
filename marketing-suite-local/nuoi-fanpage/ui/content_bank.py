"""Content bank / kho nội dung."""

from __future__ import annotations

import streamlit as st

from core.nurture import get_nurture_engine
from models.database import get_db

PILLAR_LABELS = {
    "value": "💎 Value",
    "story": "📖 Story",
    "engagement": "💬 Tương tác",
    "edu": "📚 Giáo dục",
    "promo": "🛒 Promo nhẹ",
    "bts": "🎬 Hậu trường",
    "social_proof": "⭐ Social proof",
}


def render_content_bank() -> None:
    db = get_db()
    engine = get_nurture_engine()

    st.subheader("📚 Kho nội dung nuôi kênh")
    st.caption(
        "Lưu caption/template theo trụ nội dung. Smart schedule sẽ lấy bài ít dùng trước."
    )

    if st.button("Seed 10 mẫu tiếng Việt (global)"):
        n = engine.ensure_seed_templates()
        if n:
            st.success(f"Đã thêm {n} mẫu")
        else:
            st.info("Mẫu global đã có sẵn.")
        st.rerun()

    channels = db.list_channels()
    ch_options = {"Toàn cục (dùng chung)": None}
    ch_options.update({c["name"]: c["id"] for c in channels})
    scope = st.selectbox("Phạm vi", list(ch_options.keys()))
    channel_id = ch_options[scope]

    pillar_f = st.selectbox(
        "Lọc trụ",
        ["Tất cả"] + list(PILLAR_LABELS.keys()),
        format_func=lambda x: PILLAR_LABELS.get(x, x),
    )

    st.markdown("#### Thêm nội dung")
    with st.form("add_content", clear_on_submit=True):
        title = st.text_input("Tiêu đề gợi nhớ")
        body = st.text_area(
            "Nội dung (dùng {niche} để thay ngách kênh)",
            height=160,
            placeholder="Viết caption…",
        )
        c1, c2, c3 = st.columns(3)
        pillar = c1.selectbox("Trụ", list(PILLAR_LABELS.keys()), format_func=lambda x: PILLAR_LABELS[x])
        ctype = c2.selectbox("Loại", ["post", "reel", "story", "carousel"])
        cta = c3.text_input("CTA", placeholder="Inbox TUVAN")
        hashtags = st.text_input("Hashtags")
        media_hint = st.text_input("Gợi ý ảnh/video", placeholder="Ảnh trước/sau, screenshot…")
        if st.form_submit_button("Lưu vào kho", type="primary"):
            if not title.strip() or not body.strip():
                st.error("Cần tiêu đề + nội dung")
            else:
                db.create_content_item(
                    title=title.strip(),
                    body=body.strip(),
                    pillar=pillar,
                    content_type=ctype,
                    channel_id=channel_id,
                    hashtags=hashtags,
                    cta=cta,
                    media_hint=media_hint,
                )
                st.success("Đã lưu")
                st.rerun()

    items = db.list_content_items(
        channel_id=channel_id,
        pillar=None if pillar_f == "Tất cả" else pillar_f,
        status="ready",
        limit=100,
    )
    # When filtering global-only scope, list_content_items with channel_id None returns all with null channel
    if channel_id is None:
        items = [i for i in items if i.get("channel_id") is None]

    st.markdown(f"#### Danh sách ({len(items)})")
    niche_default = ""
    if channel_id:
        ch = db.get_channel(channel_id)
        niche_default = (ch or {}).get("niche") or ""

    for item in items:
        with st.container(border=True):
            h1, h2 = st.columns([4, 1])
            with h1:
                st.markdown(
                    f"**{item['title']}** · {PILLAR_LABELS.get(item['pillar'], item['pillar'])} · "
                    f"`{item['content_type']}` · dùng {item.get('times_used') or 0} lần"
                )
                preview = engine.fill_caption_from_template(item, niche_default or "ngách của bạn")
                st.text(preview[:400] + ("…" if len(preview) > 400 else ""))
            with h2:
                if st.button("Xóa", key=f"delc_{item['id']}"):
                    db.delete_content_item(item["id"])
                    st.rerun()
                if channel_id and st.button("→ Lên lịch 1 slot", key=f"sch_{item['id']}"):
                    ch = db.get_channel(channel_id)
                    if not ch:
                        st.error("Kênh không tồn tại")
                    else:
                        slots = engine.suggest_slots(channel_id, days=5, posts_needed=1)
                        if not slots:
                            st.error("Không còn slot phù hợp")
                        else:
                            body = engine.fill_caption_from_template(
                                item, ch.get("niche") or "ngách"
                            )
                            pid = db.create_post(
                                account_id=ch["account_id"],
                                caption=body,
                                page_id=ch.get("page_id"),
                                target_type="page" if ch.get("page_id") else "profile",
                                status="scheduled",
                                scheduled_at=slots[0].strftime("%Y-%m-%d %H:%M:%S"),
                                channel_id=channel_id,
                                pillar=item.get("pillar") or "",
                                content_type=item.get("content_type") or "post",
                            )
                            db.mark_content_used(item["id"])
                            st.success(f"Post #{pid} @ {slots[0]}")
