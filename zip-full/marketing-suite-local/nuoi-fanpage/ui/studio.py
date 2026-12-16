"""Caption Studio — local polish + optional AI."""

from __future__ import annotations

import os

import streamlit as st

from core.caption_studio import (
    ai_rewrite_caption,
    local_improve_caption,
    suggest_ctas,
    suggest_hooks,
)
from models.database import get_db


def render_studio() -> None:
    db = get_db()
    st.subheader("🪄 Caption Studio")
    st.caption(
        "Làm đẹp caption offline (miễn phí) hoặc rewrite bằng SpaceXAI/xAI nếu có API key."
    )

    channels = db.list_channels()
    niche = "ngách của bạn"
    if channels:
        cmap = {c["name"]: c for c in channels}
        pick = st.selectbox("Lấy ngách từ kênh", ["(tự nhập)"] + list(cmap.keys()))
        if pick != "(tự nhập)":
            niche = cmap[pick].get("niche") or niche

    niche = st.text_input("Ngách", value=niche)
    tone = st.selectbox("Tone", ["friendly", "pro", "story"])
    draft = st.text_area("Caption nháp", height=180, placeholder="Dán ý thô vào đây…")

    c1, c2, c3 = st.columns(3)
    with c1:
        if st.button("✨ Làm đẹp local", type="primary", use_container_width=True):
            st.session_state.studio_out = local_improve_caption(
                draft, niche=niche, tone=tone
            )
    with c2:
        if st.button("🤖 AI rewrite (xAI)", use_container_width=True):
            key = db.get_setting("xai_api_key") or os.getenv("XAI_API_KEY", "")
            try:
                st.session_state.studio_out = ai_rewrite_caption(
                    draft or local_improve_caption("", niche=niche),
                    niche=niche,
                    api_key=key or None,
                )
            except Exception as exc:  # noqa: BLE001
                st.error(str(exc))
    with c3:
        if st.button("🎲 Gợi ý hooks", use_container_width=True):
            st.session_state.studio_hooks = suggest_hooks(niche)

    if st.session_state.get("studio_hooks"):
        st.markdown("**Hooks gợi ý**")
        for h in st.session_state.studio_hooks:
            st.code(h, language=None)

    st.markdown("**CTA gợi ý**")
    for c in suggest_ctas():
        st.caption(f"• {c}")

    out = st.session_state.get("studio_out", "")
    if out:
        st.markdown("### Kết quả")
        st.text_area("Caption hoàn chỉnh", value=out, height=220, key="studio_result")
        st.download_button(
            "Tải caption .txt",
            data=out.encode("utf-8"),
            file_name="caption.txt",
            mime="text/plain",
        )
        if st.button("Lưu vào Kho nội dung"):
            db.create_content_item(
                title=(out[:40] + "…") if len(out) > 40 else out,
                body=out,
                pillar="value",
                content_type="post",
                channel_id=None,
            )
            st.success("Đã lưu kho nội dung global")
