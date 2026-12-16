---
name: chuoi-email-giao-qua
description: Viết email 0 giao quà, lên lịch gửi, và chốt thời điểm bắn 2 email vớt. Email 1→7 nhận từ ⑤. Bước 5 của Agent ⑥ /phanphoi.
---

# Chuỗi email giao quà

## Phạm vi — ai viết email nào

Ranh giới đã chốt ở ⑤ skill 5, nhắc lại để không viết đè:

| Phần | Ai viết |
|---|---|
| **Email 0** — giao quà | **⑥ — ở đây** |
| Email 1 → 7 — ruột khoá học | ⑤ `lam-series-email`, **nhận về, không viết lại** |
| 2 email vớt | ⑤ viết chữ, **⑥ chốt thời điểm bắn** |
| Lịch gửi, cấu hình nền tảng | **⑥ — ở đây** |

## Đầu vào

- **Email 1→7 và 2 email vớt** từ ⑤
- Nền tảng email đã chốt ở bước 1
- Link quà đã thử mở được, tên người gửi và email trả lời
- `templates/chuoi-email-7-ngay.md` — khung bàn giao email và lịch automation

## Cách làm

1. Nhận nguyên văn email 1→7 và hai email vớt từ `05-qua-tang/`; không biên tập lại ruột email. Thiếu bất kỳ phần nào thì báo đúng phần thiếu cho ⑤.
2. Viết **Email 0** theo khung: tiêu đề rõ quà đã tới → chào bằng tên → nút/link mở quà → một câu nói email tiếp theo đến khi nào → email trả lời khi không mở được. Gửi ngay sau khi form xác nhận, không đưa khách qua thêm bước nào mới thấy quà.
3. Dùng link quà không yêu cầu đăng nhập sai tài khoản. Mở thử bằng cửa sổ ẩn danh và trên điện thoại; nếu link có hạn dùng thì ghi hạn đúng sự thật vào Email 0.
4. Cấu hình lịch theo giờ Việt Nam:

| Email | Điều kiện | Thời điểm |
|---|---|---|
| 0 — giao quà | Form hợp lệ | Ngay lập tức |
| 1 → 7 | Đã nhận Email 0 | Mỗi ngày một email, 08:00; Email 1 là sáng kế tiếp sau khi đăng ký |
| Vớt mở mail | Chưa mở **bất kỳ** Email 0→2 nào | 36 giờ sau Email 0 |
| Vớt click | Đã mở ít nhất một email nhưng chưa bấm CTA cuối chuỗi | 24 giờ sau Email 7 |

   Hai email vớt là nhánh bổ sung: không dừng chuỗi 1→7. Nếu nền tảng không theo dõi được mở mail đáng tin, bỏ nhánh *vớt mở* và ghi rõ giới hạn; không gắn điều kiện giả.
5. Chốt các event/tag tối thiểu: `da-nhan-qua`, `mo-email`, `bam-cta-cuoi`. Ghi chính xác event nào nền tảng đo được. Không suy ra `bam-cta-cuoi` từ việc mở email.
6. Đặt tên người gửi, email reply-to và dòng huỷ nhận; gửi thử Email 0, một email trong chuỗi và từng email vớt tới hộp thư thật. Kiểm nút/link, hiển thị di động và không vào spam trước khi bật automation.
7. Xuất `chuoi-email-7-ngay.md` vào `du-an/{slug}/06-phan-phoi/`, gồm Email 0, bản bàn giao nguyên vẹn từ ⑤, lịch và ảnh/chú thích cấu hình.

## Đầu ra

1. Email 0 hoàn chỉnh: tiêu đề, nội dung, link quà, người gửi và reply-to
2. Bản bàn giao nguyên vẹn Email 1→7 và hai email vớt từ ⑤
3. Lịch automation, điều kiện và tag/event cho từng nhánh
4. Kết quả gửi thử: mở link quà, hiển thị di động và unsubscribe

## Luật cấm

- **Không viết lại email 1→7.** Nhận từ ⑤.
- **Phải chốt thời điểm bắn 2 email vớt** — ⑤ để ngỏ chỗ này chờ ⑥.
- Email 0 phải giao được quà ngay, không bắt chờ.
- Không thay chữ của Email 1→7 hay hai email vớt do ⑤ bàn giao.
- Không gửi Email 0 chỉ có lời cảm ơn hoặc link về landing/nhóm; phải có link quà.
- Không dùng điều kiện mở/click nếu nền tảng không đo được event đó.
- Có email trả lời và đường huỷ nhận hoạt động; không gửi chuỗi bằng hộp thư cá nhân.

## Ví dụ

*Tệp A nhận series email “7 ngày xử lý khách chê đắt”. Link trang bắt đầu đã thử mở được: `{{link quà}}`.*

**Email 0 — gửi ngay**

**Tiêu đề:** *Bộ 7 ngày xử lý khách chê đắt của anh/chị đây*

> Chào {{tên}},
>
> Đây là email xác nhận bộ 7 ngày đã sẵn sàng. Xem trang bắt đầu ở đây: **{{link quà}}**.
>
> Từ sáng mai lúc 08:00, mỗi ngày em gửi thêm một tình huống để anh/chị mang vào cuộc gọi. Link không mở được thì trả lời thẳng email này nhé.
>
> {{Tên người gửi}}

| Nhánh | Điều kiện trong công cụ email | Thời điểm |
|---|---|---|
| Chuỗi chính | `da-nhan-qua` | Email 1 lúc 08:00 sáng kế tiếp, rồi mỗi ngày tới Email 7 |
| Vớt mở | Không có event `mo-email` ở Email 0, 1 hoặc 2 | 36 giờ sau Email 0; dùng nguyên email vớt mở của ⑤ |
| Vớt click | Có `mo-email` nhưng không có `bam-cta-cuoi` | 24 giờ sau Email 7; dùng nguyên email vớt click của ⑤ |

Nếu người đăng ký lúc 07:50, Email 0 vẫn đi ngay; Email 1 đi lúc 08:00 **ngày kế tiếp**, không đẩy dồn hai email trong 10 phút.
