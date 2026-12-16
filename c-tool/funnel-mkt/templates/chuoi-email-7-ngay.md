# Chuỗi email giao quà — {{tên quà}}

> Khung của ⑥ `/phanphoi` bước 5. Email 1→7 và hai email vớt được **dán nguyên văn** từ ⑤; chỉ ⑥ viết Email 0 và cấu hình lịch.

## Thông tin gửi

| Mục | Nội dung |
|---|---|
| Nền tảng email | {{...}} |
| Người gửi | {{tên hiển thị}} |
| Email trả lời | {{reply-to}} |
| Link quà đã thử | {{URL}} |
| Kết quả thử ẩn danh / điện thoại | {{đạt / lỗi và cách sửa}} |

## Email 0 — gửi ngay sau form

**Tiêu đề:** {{...}}

> {{Chào bằng tên}}  
> {{Nút hoặc link mở quà ngay}}  
> {{Khi nào nhận email tiếp theo}}  
> {{Cách liên hệ nếu link lỗi}}

## Bàn giao từ ⑤

### Email 1 → 7

{{Dán nguyên văn nội dung ⑤ đã viết — không sửa tại đây}}

### Email vớt mở mail

{{Dán nguyên văn từ ⑤}}

### Email vớt click CTA

{{Dán nguyên văn từ ⑤}}

## Lịch và automation

| Email / nhánh | Điều kiện | Thời điểm (giờ Việt Nam) | Event/tag cần có |
|---|---|---|---|
| Email 0 | Form hợp lệ | Ngay lập tức | `da-nhan-qua` |
| Email 1 → 7 | Đã nhận Email 0 | 08:00, mỗi ngày; Email 1 vào sáng kế tiếp | `mo-email` (nếu nền tảng đo được) |
| Vớt mở | Chưa mở Email 0→2 | 36 giờ sau Email 0 | `mo-email` |
| Vớt click | Đã mở nhưng chưa bấm CTA cuối chuỗi | 24 giờ sau Email 7 | `bam-cta-cuoi` |

## Kiểm trước khi bật

- [ ] Email 0 đã giao link quà mở được, không chỉ cảm ơn.
- [ ] Tên người gửi, reply-to và huỷ nhận hiển thị đúng.
- [ ] Đã gửi thử Email 0, một email chuỗi và hai nhánh vớt.
- [ ] Nút/link mở đúng trên điện thoại.
- [ ] Event/tag trong bảng là event nền tảng đo được, không phải suy đoán.
