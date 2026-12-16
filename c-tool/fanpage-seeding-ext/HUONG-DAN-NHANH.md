# HƯỚNG DẪN NHANH — Fanpage & Group Marketing Safe

Dành cho Sale/Marketer. Tool chạy **miễn phí** ngay trong trình duyệt, xoay quanh
**Page/Via của chính mình**, có 7 lớp chống die. Làm theo đúng thứ tự dưới đây.

---

## BƯỚC 0 — Chuẩn bị (1 lần)
- Dùng **Chrome / Cốc Cốc / Microsoft Edge** (bản máy tính). **Không** dùng Facebook trên
  điện thoại hay `m.facebook.com` — tool chỉ chạy đúng trên `www.facebook.com` bản máy tính.
- Đăng nhập Facebook bằng **Via phụ** (tài khoản phụ), **tuyệt đối không** đăng nhập bằng
  nick chính/Page thương hiệu chính.

## BƯỚC 1 — Cài tiện ích vào trình duyệt
1. Mở trình duyệt, gõ vào thanh địa chỉ:
   - Chrome: `chrome://extensions`
   - Cốc Cốc: `browser://extensions`
   - Edge: `edge://extensions`
2. Bật **"Chế độ nhà phát triển" (Developer mode)** — nút gạt góc trên bên phải.
3. Bấm **"Tải tiện ích đã giải nén" (Load unpacked)** → chọn thư mục:
   `C:\TOOL\fanpage-seeding-ext`
4. Tiện ích hiện ra → bấm biểu tượng **ghim (pin)** để nó nằm cạnh thanh địa chỉ.
5. Bấm vào biểu tượng tiện ích → mở **Bảng điều khiển** (toàn màn hình hoặc panel bên).

> Khi cập nhật code mới: quay lại trang extensions, bấm nút **🔄 (Reload)** trên thẻ tiện ích.

## BƯỚC 2 — Cấu hình MẶC ĐỊNH AN TOÀN (1 lần, vào tab "AI & Chống Die")
Đây là phần quan trọng nhất để **không bị khoá**:

| Mục | Đặt là | Ý nghĩa |
|---|---|---|
| **Từ khoá Page bảo vệ** (`protectedPageKeywords`) | `Green Power`, `HeyBay`, `HeySoft`, `Green Power Sài Gòn` | Tool sẽ **chặn** mọi thao tác nếu đang đứng tên Page chính → không bao giờ seeding nhầm bằng thương hiệu chính |
| **Yêu cầu Page vệ tinh** (`requirePageProfile`) | ✅ BẬT | Chỉ cho chạy khi đã chuyển sang Page vệ tinh |
| **Tự check 30 phút** (`enableSelfCheck30m`) | ✅ BẬT | Sau 30p tự kiểm bình luận còn sống không; mất 2 cái sẽ tự dừng |
| **Cho SĐT trong bình luận** (`allowPhoneInComment`) | ❌ TẮT | Không rải số điện thoại trong CMT (an toàn hơn) |
| **CMT/ngày** | để ≤ 12 | Giới hạn cứng, không vượt được |
| **Share / Đăng / Up tin mỗi ngày** | để ≤ 10 | Giới hạn cứng |
| **Số thao tác/giờ** | để ≤ 3 | Giới hạn cứng mỗi Page |
| **Khung giờ hoạt động** | 08:00 – 21:30 | Ngoài giờ này tool tự nghỉ |
| **Nguồn nội dung A.I** | Bắt đầu bằng **Spintax (offline)** hoặc **AI Pool** (127.0.0.1:18720) | Chưa cần API key vẫn chạy được |

Bấm **Lưu cấu hình**. (Các giới hạn trên là **mức trần cứng** — có nhập cao hơn tool cũng tự kéo về.)

> Chế độ chạy: để **BÁN TỰ ĐỘNG (semi)** khi mới dùng — ông duyệt từng nội dung trước khi gửi.
> Khi đã quen và yên tâm mới chuyển **Tự động**.

## BƯỚC 3 — Chọn Page vệ tinh của mình
1. Mở 1 tab `www.facebook.com` (đã đăng nhập Via phụ).
2. Trong Bảng điều khiển → tab **Fanpage** → bấm **🔎 Quét Fanpage từ FB**.
3. Chọn 1 **Page vệ tinh** (không phải Page chính) → bấm **🔄 Chuyển ngay**.
4. Nhìn ô danh tính phía trên: phải hiện **"✅ Fanpage vệ tinh sẵn sàng"**.
   - Nếu hiện **⚠️ giao diện điện thoại (m.facebook)** → mở lại `www.facebook.com` rồi bấm 🔄.
   - Nếu hiện **🛑 cảnh báo rủi ro** hay **🛑 chặn Page chính** → DỪNG, không chạy.

## BƯỚC 4 — Chạy thử 1 việc nhỏ (an toàn)

**A. Đăng 1 bài lên Page của mình**
1. Tab **Share, Đăng & Up tin** → ô Đăng bài: nhập nội dung → chọn đích là **Page của mình** →
   (tuỳ chọn) chọn ảnh → bấm **Tạo chiến dịch**.
2. Sang tab **Hàng đợi & CMT** → bấm **✍️ Soạn & Chạy** ở lệnh vừa tạo → xem/sửa nội dung →
   bấm **Điền & Gửi** (hoặc **Điền sẵn** để tự bấm đăng).

**B. Seeding CMT 1 bài đông bình luận**
1. Mở bài viết (có **> 5 bình luận**) trên tab Facebook.
2. Tab **Hàng đợi & CMT** → bấm **🔎 Quét bài trên tab** → **Soạn & Chạy** → **Điền & Gửi**.

## BƯỚC 5 — Theo dõi
- Tab **Nhật ký**: mỗi hành động có trạng thái (đã gửi / lỗi) và cột **check 30p**
  (✅ Pass / ⏳ Chờ / ❌ Mất). Xuất CSV nếu cần báo cáo.
- Nếu Page bị **khoá tạm** (cầu dao 24h bật do FB cảnh báo): để yên, **đừng** cố mở khoá liên tục.

---

## NÊN & KHÔNG NÊN
✅ Nên: chạy bằng Via phụ + Page vệ tinh; giữ giới hạn thấp; bán tự động; nội dung đa dạng.
❌ Không nên: đăng nhập nick chính; vượt giới hạn; chạy xuyên đêm; rải SĐT trong CMT;
   quét số điện thoại/khách của người lạ (dễ vi phạm + mất Page).

## Khi gặp lỗi
- "Không thấy tab Facebook" → mở `www.facebook.com` rồi bấm 🔄 Làm mới.
- "Chưa nhận diện rõ tên" → mở **Trang chủ FB** 1 nhịp rồi bấm 🔄.
- Tiện ích không phản hồi → vào `chrome://extensions` bấm **Reload** thẻ tiện ích.
