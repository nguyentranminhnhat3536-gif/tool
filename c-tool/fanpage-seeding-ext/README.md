# Fanpage & Group Marketing Safe v2.0 — Chrome Extension (Thay thế 1:1 Zoo Page Marketing + Zoo Nhóm)

Bộ tiện ích Chrome (Manifest V3) **miễn phí vĩnh viễn**, chạy trực tiếp trên Chrome / GenLogin thật, thay thế đầy đủ tính năng lõi của **Zoo Page Marketing** và **Zoo Nhóm**, tích hợp sẵn **7 lớp khóa chống die** và **AI viết nội dung chống trùng**.

---

## Bảng đối chiếu 1:1 với Zoo Page Marketing + Zoo Nhóm

| Tab trong Extension | Tính năng thay thế Zoo | Bảo vệ Chống Die đi kèm |
| :--- | :--- | :--- |
| **1. Hàng đợi & CMT** | *Page Interact*: Quét bài trên tab FB (Page lớn / Reels / Feed / Group mở), lọc bài `> 5 CMT`, AI đọc bài viết câu tự nhiên, hỗ trợ **luân phiên nhiều Page vệ tinh**, hàng đợi chung 2 chế độ **Bán tự động / Tự động** | 0% link, 0% SĐT trần, chống trùng câu 60 bài gần nhất (`Jaccard < 58%`), tự check sống 30p (mất 2 bài liên tiếp tự dừng) |
| **2. Fanpage** | *Super Page Manager*: Quét toàn bộ Fanpage của Via, **Chọn tất cả / Bỏ chọn** nhanh, **Chuyển Page 1-click**, **Dẫn hướng Tạo Fanpage mới** | **Khóa cứng Fanpage chính** (`HeyBay`, `HeySoft`, `Green Power`...); **trần cứng Tạo Page ≤ 2/ngày/Via** |
| **3. Share & Đăng** | *Zoo Share + Zoo Nhóm*: Quét danh sách Group đã join + **lọc & chọn hàng loạt theo Nhãn nhóm**; **Share Bài/Reels lên Tường nhiều Page hoặc vào Group**; **Đăng bài hàng loạt giữ nguyên xuống dòng kèm ảnh + tự bắt link bài**; **Up tin tự động (Auto Bump) + chạy lại vòng Up tin cũ** | **Chống spam phối hợp** (cùng 1 link bài gốc các Page share cách nhau **≥ 15 phút**, giãn nhịp Via 65–110s giữa 2 Page); **tự đổi mã hash SHA-256 cho từng ảnh**; tự bỏ qua nhóm khóa/chặn Page |
| **4. Quét Khách** | *Comment Lead Scanner*: Quét khách bình luận trên bài bất kỳ → trích xuất **Tên FB, UID, Link, SĐT, Email** → xuất CSV UTF-8 | 100% chỉ đọc DOM thụ động (0 thao tác ghi), bung tối đa 6 nhịp |
| **5. AI & Chống Die** | Kết nối **AI Pool Local (`127.0.0.1:18720`)** / Gemini / OpenAI / Spin-text offline + nút **🔌 Test AI** + chỉnh 7 lớp khóa + **Sao lưu / Khôi phục JSON** chuyển máy trong 5 giây | Trần cứng không cho phá rào: CMT ≤ 12/ngày, Share ≤ 10/ngày, Đăng ≤ 10/ngày, Up tin ≤ 10/ngày, tổng ≤ 3/giờ, delay ≥ 180s, ngủ đêm 21:30–08:00, **Cầu dao ngắt 24h** |
| **6. Nhật ký** | Theo dõi toàn bộ lịch sử CMT / Share / Đăng bài / Up tin + trạng thái Check 30p + **Xuất CSV UTF-8** cho Excel | — |

---

## Cách cài & mở Bảng Điều Khiển trên Chrome / GenLogin (30 giây)

1. Mở **1 Chrome Profile mới riêng biệt** (hoặc profile **GenLogin** có proxy VN riêng) đăng nhập **Via phụ** — *tuyệt đối không dùng chung Chrome với nick chính / Fanpage chính*.
2. Vào địa chỉ `chrome://extensions` → bật **Developer mode (Chế độ dành cho nhà phát triển)**.
3. Bấm **Load unpacked (Tải tiện ích đã giải nén)** → chọn thư mục `C:\TOOL\fanpage-seeding-ext`.
4. **3 cách mở Bảng Điều Khiển cực tiện**:
   - **Bảng Điều Khiển Toàn Màn Hình (`panel.html`)**: Bấm thẳng vào **icon chiếc khiên xanh** trên thanh Chrome (hiển thị 2 cột rộng rãi giống Zoo: Sidebar trái + 5 thẻ KPI + chọn tab Facebook + bảng Khách/Nhật ký + khung xem trước ảnh).
   - **Cửa sổ nổi rời giống app desktop**: Bấm **🪟 Mở cửa sổ nổi rời** trong Panel để đặt song song cạnh cửa sổ Facebook.
   - **Thanh điều khiển nổi ngay trên Facebook**: Ở góc dưới bên phải trang `facebook.com` luôn có nút **🛡️ Safe v2 · Panel** thu gọn được để mở Panel / Quét bài / Quét khách / STOP ngay lập tức (hoặc chuột phải icon Extension → *Open side panel* nếu muốn dùng Side Panel gọn).

## Lộ trình dùng an toàn với Via mới mua (tránh khóa tạo Page & chết chùm)

- **Ngày 1–2**: Login Via lên Chrome riêng, **chưa tạo Page, chưa bật Auto** — lướt Newsfeed/Reels 10–15p/ngày cho FB quen máy/IP.
- **Ngày 3–5**: Vào tab **2. Fanpage** → dùng chức năng **Tạo Fanpage mới**, chỉ tạo **1–2 Page/ngày** (Extension đã khóa trần cứng 2/ngày), cập nhật avatar + ảnh bìa + 2–3 bài tự nhiên.
- **Từ ngày 6**: Vào tab **2. Fanpage** bấm **🔎 Quét Fanpage**, tích chọn các Page vệ tinh → chạy **Bán tự động** 1–2 ngày đầu (3–5 lượt/Page/ngày) → quen nhịp hãy bật **Tự động hàng đợi**.
- **Lưu ý bảo vệ dàn Page**: Khi tạo được 5–10 Page ổn định, chia sẻ quyền quản trị phụ sang **1 Via giữ Page riêng** (không chạy tool) để phòng rủi ro.
