"""Nuôi kênh — health score, mode, channel setup."""

from __future__ import annotations

import streamlit as st

from core.health import HealthEngine
from core.nurture import get_nurture_engine
from core.safety import MODE_LIMITS, SafetyGuard
from models.database import get_db
from ui.styles import status_pill


MODE_HELP = {
    "warmup": "Kênh mới / mới recover — đăng chậm, ít promo, ưu tiên value.",
    "grow": "Tăng trưởng đều — 1–2 bài/ngày, đa dạng trụ nội dung.",
    "maintain": "Giữ nhiệt — đủ đều, không đốt budget tương tác.",
    "recover": "Vừa dính checkpoint / giảm reach — cực chậm, không spam.",
}


def render_nurture() -> None:
    db = get_db()
    engine = get_nurture_engine()
    health = HealthEngine()
    safety = SafetyGuard()

    engine.ensure_seed_templates()

    st.subheader("🎯 Trung tâm nuôi kênh")
    st.caption(
        "Theo dõi sức khỏe Fanpage, chọn chế độ nuôi, checklist và lịch an toàn — "
        "giúp kênh ổn định lâu dài, không đốt tài khoản."
    )

    accounts = db.list_accounts()
    if not accounts:
        st.warning("Chưa có tài khoản. Vào **Tài khoản** để thêm & đăng nhập trước.")
        return

    # ── Create channel ────────────────────────────────────────
    with st.expander("➕ Tạo kênh nuôi mới", expanded=not db.list_channels()):
        with st.form("create_channel"):
            acc_map = {f"{a['name']} (#{a['id']})": a for a in accounts}
            acc_label = st.selectbox("Tài khoản Facebook", list(acc_map.keys()))
            account = acc_map[acc_label]
            pages = db.list_pages(account["id"])
            page_id = None
            if pages:
                pmap = {"(Profile cá nhân)": None}
                pmap.update({p["page_name"]: p["id"] for p in pages})
                pl = st.selectbox("Fanpage / đích", list(pmap.keys()))
                page_id = pmap[pl]
            else:
                st.info("Chưa có Fanpage — có thể nuôi profile, hoặc thêm page ở Tài khoản.")

            name = st.text_input("Tên kênh", placeholder="VD: Shop Áo — Fanpage chính")
            niche = st.text_input("Ngách nội dung", placeholder="VD: thời trang nữ, review skincare…")
            audience = st.text_input("Đối tượng", placeholder="VD: nữ 18–30, HCM")
            mode = st.selectbox(
                "Chế độ nuôi",
                ["warmup", "grow", "maintain", "recover"],
                format_func=lambda m: {
                    "warmup": "🌱 Warm-up (làm nóng)",
                    "grow": "🚀 Grow (tăng trưởng)",
                    "maintain": "⚖️ Maintain (giữ nhịp)",
                    "recover": "🛡️ Recover (phục hồi)",
                }[m],
            )
            st.caption(MODE_HELP[mode])
            goals = st.text_area("Mục tiêu 30 ngày", placeholder="VD: +500 follow, 5 inbox/ngày…")
            if st.form_submit_button("Tạo kênh", type="primary"):
                if not name.strip():
                    st.error("Nhập tên kênh.")
                else:
                    cid = engine.create_channel_with_defaults(
                        account_id=account["id"],
                        name=name.strip(),
                        page_id=page_id,
                        niche=niche.strip(),
                        mode=mode,
                        audience=audience.strip(),
                        goals=goals.strip(),
                    )
                    st.success(f"Đã tạo kênh #{cid}")
                    st.rerun()

    channels = db.list_channels()
    if not channels:
        st.info("Tạo ít nhất 1 kênh để bắt đầu nuôi.")
        return

    cmap = {f"{c['name']} · {c.get('mode')} (#{c['id']})": c for c in channels}
    label = st.selectbox("Chọn kênh đang nuôi", list(cmap.keys()))
    ch = cmap[label]
    cid = ch["id"]

    # ── Health + limits ───────────────────────────────────────
    if st.button("🔄 Tính điểm sức khỏe", type="primary"):
        with st.spinner("Đang chấm điểm…"):
            report = health.evaluate(cid, persist=True)
        st.session_state[f"health_{cid}"] = report

    report = st.session_state.get(f"health_{cid}") or db.latest_health(cid)
    if report and "score" in report:
        score = report["score"]
        grade = report.get("grade", "?")
    else:
        score, grade = None, None

    c1, c2, c3, c4 = st.columns(4)
    with c1:
        if score is not None:
            color = "#12b76a" if score >= 80 else "#f79009" if score >= 50 else "#f04438"
            st.markdown(
                f"""
                <div class="metric-card">
                    <div class="label">Điểm sức khỏe</div>
                    <div class="value" style="color:{color}">{score}<span style="font-size:1rem">/100</span></div>
                    <div class="label">Hạng {grade}</div>
                </div>
                """,
                unsafe_allow_html=True,
            )
        else:
            st.markdown(
                """<div class="metric-card"><div class="label">Điểm sức khỏe</div>
                <div class="value">—</div><div class="label">Bấm tính điểm</div></div>""",
                unsafe_allow_html=True,
            )
    limits = safety.effective_limits(ch)
    with c2:
        st.markdown(
            f"""<div class="metric-card"><div class="label">Mode</div>
            <div class="value" style="font-size:1.3rem">{ch.get('mode')}</div>
            <div class="label">≤ {limits['max_posts_per_day']} bài/ngày</div></div>""",
            unsafe_allow_html=True,
        )
    with c3:
        st.markdown(
            f"""<div class="metric-card"><div class="label">Khoảng cách tối thiểu</div>
            <div class="value" style="font-size:1.3rem">{limits['min_hours_between_posts']}h</div>
            <div class="label">Target {limits['posts_per_week_target']} bài/tuần</div></div>""",
            unsafe_allow_html=True,
        )
    with c4:
        st.markdown(
            f"""<div class="metric-card"><div class="label">Session</div>
            <div class="value" style="font-size:1.1rem">{status_pill(ch.get('account_status') or '')}</div>
            <div class="label">{ch.get('account_name')}</div></div>""",
            unsafe_allow_html=True,
        )

    if report and report.get("recommendations"):
        st.markdown("#### 💡 Gợi ý cải thiện")
        for r in report["recommendations"]:
            st.markdown(f"- {r}")
        if report.get("details"):
            with st.expander("Chi tiết điểm từng hạng mục"):
                st.json(report["details"])

    st.markdown("---")
    left, right = st.columns(2)

    with left:
        st.markdown("#### ⚙️ Cấu hình kênh")
        new_mode = st.selectbox(
            "Đổi chế độ nuôi",
            ["warmup", "grow", "maintain", "recover"],
            index=["warmup", "grow", "maintain", "recover"].index(ch.get("mode") or "grow"),
            format_func=lambda m: m.upper(),
            key=f"mode_{cid}",
        )
        if st.button("Áp dụng mode + giới hạn an toàn", key=f"apply_mode_{cid}"):
            engine.apply_mode_presets(cid, new_mode)
            st.success(f"Đã chuyển sang mode {new_mode}")
            st.rerun()

        max_day = st.number_input(
            "Max bài/ngày", 1, 5, int(ch.get("max_posts_per_day") or 2), key=f"md_{cid}"
        )
        min_h = st.number_input(
            "Cách nhau tối thiểu (giờ)",
            1.0,
            48.0,
            float(ch.get("min_hours_between_posts") or 4.0),
            0.5,
            key=f"mh_{cid}",
        )
        week_t = st.number_input(
            "Mục tiêu bài/tuần",
            1,
            21,
            int(ch.get("posts_per_week_target") or 7),
            key=f"wt_{cid}",
        )
        times_raw = st.text_input(
            "Khung giờ ưa thích (HH:MM, cách nhau dấu phẩy)",
            value=",".join(ch.get("preferred_times") or ["09:00", "12:30", "19:30"]),
            key=f"tm_{cid}",
        )
        niche = st.text_input("Ngách", value=ch.get("niche") or "", key=f"ni_{cid}")
        if st.button("Lưu cấu hình", key=f"save_ch_{cid}"):
            times = [t.strip() for t in times_raw.split(",") if t.strip()]
            db.update_channel(
                cid,
                max_posts_per_day=int(max_day),
                min_hours_between_posts=float(min_h),
                posts_per_week_target=int(week_t),
                preferred_times=times,
                niche=niche,
            )
            st.success("Đã lưu")
            st.rerun()

        if st.button("🗑️ Xóa kênh này", key=f"del_ch_{cid}"):
            db.delete_channel(cid)
            st.rerun()

    with right:
        st.markdown("#### 📅 Lịch thông minh từ kho nội dung")
        n_posts = st.slider("Số bài lên lịch", 1, 14, 5, key=f"np_{cid}")
        n_days = st.slider("Trong vòng (ngày)", 3, 14, 7, key=f"nd_{cid}")
        if st.button("✨ Sinh lịch nuôi kênh", type="primary", key=f"smart_{cid}"):
            try:
                ids = engine.schedule_from_content_bank(cid, count=n_posts, days=n_days)
                st.success(f"Đã schedule {len(ids)} bài: {ids}")
                st.info("Bật Scheduler ở Dashboard để tự đăng đúng giờ.")
            except Exception as exc:  # noqa: BLE001
                st.error(str(exc))

        slots = engine.suggest_slots(cid, days=7)
        if slots:
            st.caption("Gợi ý khung giờ 7 ngày tới:")
            st.write([s.strftime("%a %d/%m %H:%M") for s in slots[:12]])

        st.markdown("#### 🛡️ Kiểm tra an toàn đăng ngay")
        if st.button("Check safety", key=f"safe_{cid}"):
            d = safety.check_can_publish(
                ch["account_id"], page_id=ch.get("page_id"), channel_id=cid
            )
            if d.allowed:
                st.success(d.reason)
            else:
                st.warning(d.reason)

    st.markdown("---")
    st.markdown("#### 📈 Nhập chỉ số Insights (thủ công)")
    st.caption("Vào Facebook Insights copy số liệu — tool chấm điểm & theo dõi trend.")
    with st.form(f"metrics_{cid}"):
        from datetime import date

        md = st.date_input("Ngày", value=date.today())
        m1, m2, m3 = st.columns(3)
        followers = m1.number_input("Followers", 0, 50_000_000, 0)
        reach = m2.number_input("Reach", 0, 50_000_000, 0)
        eng = m3.number_input("Engagement", 0, 50_000_000, 0)
        notes = st.text_input("Ghi chú")
        if st.form_submit_button("Lưu chỉ số"):
            db.upsert_metrics(
                cid,
                md.strftime("%Y-%m-%d"),
                followers=int(followers),
                reach=int(reach),
                engagement=int(eng),
                notes=notes,
            )
            st.success("Đã lưu metrics")
            st.rerun()

    metrics = db.list_metrics(cid, limit=14)
    if metrics:
        import pandas as pd

        st.dataframe(pd.DataFrame(metrics), use_container_width=True, hide_index=True)
