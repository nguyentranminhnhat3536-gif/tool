"""Playbook — hướng dẫn nuôi kênh chuẩn."""

from __future__ import annotations

import streamlit as st


def render_playbook() -> None:
    st.subheader("📘 Playbook nuôi Fanpage khỏe")
    st.caption("Quy trình thực chiến — kết hợp tool + thao tác tay đúng cách.")

    tab0, tab1, tab2, tab3, tab4 = st.tabs(
        [
            "Graph API (chính thức)",
            "Lộ trình 30 ngày",
            "Công thức nội dung",
            "An toàn tài khoản",
            "Quy trình hàng ngày",
        ]
    )

    with tab0:
        st.markdown(
            """
            ### Vì sao Graph API an toàn hơn browser bot?
            Meta **thiết kế** Graph API cho Page đăng bài có kiểm soát quyền (token + scope).  
            Automation UI (giả lập click) dễ bị coi là hành vi không được hỗ trợ / bot.

            ### Setup tối thiểu
            1. Meta for Developers → App  
            2. Graph API Explorer → chọn Page → token  
            3. Quyền gợi ý: `pages_manage_posts`, `pages_read_engagement`, `pages_show_list`  
            4. Dán vào app: Page ID + token  
            5. `PUBLISH_MODE=graph`, browser **OFF**

            ### Giới hạn thực tế
            - Profile cá nhân: đăng **tay** (không dùng Page token)  
            - Video lớn: upload nâng cao hoặc đăng tay  
            - Token hết hạn: tạo long-lived / hệ thống Business
            """
        )

    with tab1:
        st.markdown(
            """
            ### Phase 0 — Setup (ngày 1)
            - Login session ổn định, bật 2FA
            - Tạo **kênh nuôi**, chọn mode **Warm-up** nếu page/profile mới
            - Điền ngách + persona khán giả
            - Seed kho nội dung + chỉnh 10 caption đầu

            ### Phase 1 — Warm-up (ngày 1–7)
            - Tối đa **1 bài/ngày**, cách ≥ 8 giờ
            - 80% value/story, 0–1 soft promo cả tuần
            - Trả lời **mọi comment** trong ngày
            - Tương tác tay 5–10 bài ngách (không tool)
            - Không join group spam, không mass add friend

            ### Phase 2 — Grow (ngày 8–21)
            - 1–2 bài/ngày, target ~7 bài/tuần
            - Mix trụ: Value · Story · Poll · Edu · Soft promo · BTS
            - 1 Reel/story ngắn xen kẽ nếu có
            - Đo Insights cuối tuần → nhập vào tool

            ### Phase 3 — Maintain / Scale
            - Giữ nhịp đều, tăng chất lượng thay vì số lượng
            - Promo có CTA rõ nhưng không dồn 3 bài bán liên tiếp
            - Nếu reach tụt / checkpoint → chuyển **Recover**
            """
        )

    with tab2:
        st.markdown(
            """
            ### Tỷ lệ gợi ý 1 tuần (7 bài)

            | Trụ | Số bài | Mục tiêu |
            |-----|--------|----------|
            | Value / Edu | 3 | Dạy, tips, checklist |
            | Story / BTS | 1–2 | Gần gũi, tin cậy |
            | Engagement (poll/hỏi) | 1 | Comment |
            | Soft promo / social proof | 1 | Chuyển đổi nhẹ |

            ### Cấu trúc caption hiệu quả
            1. **Hook** 1–2 dòng đầu (đau / tò mò)
            2. **Body** 3–5 ý rõ
            3. **CTA** 1 hành động (comment / save / inbox)
            4. **Hashtag** ít, đúng ngách (3–6)

            ### Giờ vàng gợi ý (VN)
            - Sáng: 07:30–09:30
            - Trưa: 11:30–13:00
            - Tối: 19:00–21:30  
            Tool cho phép set khung giờ + jitter ngẫu nhiên ±20 phút.
            """
        )

    with tab3:
        st.markdown(
            """
            ### Việc NÊN
            - Đăng nhập tay, giữ session lâu
            - Delay ngẫu nhiên, giới hạn bài/ngày (tool đã có SafetyGuard)
            - Headless **tắt** khi login / gặp checkpoint
            - Backup nội dung, đa dạng media

            ### Việc KHÔNG NÊN
            - Spam 10–20 bài/ngày
            - Auto like/follow/join group hàng loạt
            - Chia sẻ cookie/session cho người khác
            - Dùng nhiều tool automation song song 1 nick
            - Hard-sell link liên tục

            ### Khi bị hạn chế
            1. Đổi mode → **Recover**
            2. Stop scheduler
            3. Login xử lý checkpoint
            4. 3–7 ngày chỉ 1 bài value + reply comment
            5. Không promo đến khi ổn
            """
        )

    with tab4:
        st.markdown(
            """
            ### Routine 20–40 phút/ngày
            | Phút | Việc |
            |-----:|------|
            | 0–3 | Check session + mở checklist |
            | 3–10 | Duyệt/đăng 1 bài (hoặc để scheduler) |
            | 10–20 | Reply comment + inbox |
            | 20–30 | Tương tác ngách thủ công |
            | 30–40 | Soạn/nháp content ngày mai vào kho |

            ### Cuối tuần (30–45 phút)
            - Nhập Insights vào tab Nuôi kênh
            - Tính điểm sức khỏe
            - Smart schedule tuần sau
            - Điều chỉnh mode nếu cần
            """
        )

    st.info(
        "Tool hỗ trợ vận hành & kỷ luật nuôi kênh. "
        "**Chất lượng nội dung + tương tác thật** mới quyết định kênh có khỏe."
    )
