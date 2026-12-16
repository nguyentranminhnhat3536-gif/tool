---
name: thank-you-page
description: Dựng thank-you page đẩy khách vào nhóm kín, kèm cách vớt người chưa vào. Bước 4 của Agent ⑥ /phanphoi.
---

# Thank-you page

## Mục tiêu

Đẩy người vừa điền form vào **nhóm kín**, theo `KE-HOACH.md`:

Thông điệp *"chưa xong"* · nút to + QR · 3 mồi · khan hiếm 48h · **vớt người chưa vào**

Mô hình thật ở `KE-HOACH.md` mục 2 ghi tỷ lệ vào nhóm khoảng **65%** — tức một phần ba rơi ở đúng bước này.

## Đầu vào

- Nền tảng nhóm kín đã chốt ở bước 1
- Tên nhóm, link mời và ba nội dung sẽ có trong nhóm
- `templates/thank-you.html` — khung HTML để thay nội dung rồi đăng Vercel

## Cách làm

1. Chốt **một link mời nhóm duy nhất**, thử trong cửa sổ ẩn danh và kiểm rằng người mới vào được. Link hỏng thì chưa được xuất trang.
2. Viết câu mở đầu nói thẳng: **"Chưa xong — quà đã gửi vào email, còn một bước nữa."** Không dùng "Cảm ơn, đăng ký thành công" làm câu chính vì nó khiến người nhận đóng tab.
3. Chọn đúng **ba mồi có thật** trong nhóm: một nội dung nhận ngay, một lý do quay lại, một hoạt động/sự kiện tiếp theo. Mỗi mồi ghi hành động hoặc thời điểm thật; chưa chốt thì bỏ, không điền lời hứa chung chung.
4. Viết lời nhắc 48 giờ theo độ hợp: nhóm dành cho đúng tệp nào và họ nhận thêm gì khi vào. Không tạo hạn chót giả cho việc vào nhóm.
5. Thay nội dung vào `templates/thank-you.html`: nút lớn và QR cùng dẫn tới **cùng một URL**. QR chỉ là đường thay thế cho người đang mở máy tính, không phải một CTA khác.
6. Chọn cách đánh dấu trạng thái vào nhóm trước khi chạy:

| Cách | Dùng khi | Cách vớt |
|---|---|---|
| Xác nhận qua nút | Nền tảng nhóm không trả được sự kiện thành viên | Người bấm "Tôi đã vào nhóm" được gắn `da-vao-nhom`; người chưa bấm nhận nhắc |
| Đồng bộ thành viên | Nền tảng/công cụ cho biết ai đã vào | Gắn `da-vao-nhom` từ sự kiện thật; chỉ nhắc người chưa vào |

   Nếu chỉ biết *đã bấm link*, gọi đúng là `da-mo-link`, **không được ghi là đã vào nhóm**.
7. Tạo một tin nhắc sau 24 giờ cho lead chưa có tag `da-vao-nhom`; sau 48 giờ gửi lần cuối và dừng. Nội dung chỉ nhắc link nhóm, không giao lại quà hay mở luồng mới.
8. Mở trang trên điện thoại và máy tính; quét QR bằng điện thoại, thử nút nhóm và nút xác nhận. Xuất file vào `du-an/{slug}/06-phan-phoi/thank-you.html` cùng bảng cấu hình vớt.

## Đầu ra

1. File `thank-you.html` chạy được, nút và QR trỏ cùng link nhóm
2. Copy: câu "chưa xong", ba mồi, CTA và nhắc 48 giờ
3. Bảng cấu hình vớt: tag/trạng thái, điều kiện, thời điểm và nội dung gửi
4. Kết quả thử link mời, QR và hai nút trên desktop/mobile

## Luật cấm

- **Thông điệp phải nói rõ "chưa xong"** — người ta tưởng xong là đóng tab, mất luôn.
- **Phải có cách vớt người chưa vào nhóm**, không bỏ mặc một phần ba.
- QR và nút phải trỏ tới cùng một link nhóm đã thử.
- Không gọi người chỉ bấm link là đã vào nhóm.
- Không dùng giới hạn chỗ hoặc đồng hồ đếm ngược giả.
- Không đưa thông tin nhạy cảm của lead lên URL hoặc trang cảm ơn.

## Ví dụ

*Nhóm Zalo kín cho người trực tiếp đi gặp khách.*

**Câu đầu trang:** *"Chưa xong — bộ 'Mổ băng 200 cuộc gọi' đã được gửi vào email. Vào nhóm kín để nhận phần mang ca của chính anh/chị ra mổ cùng."*

| Mồi trong nhóm | Chữ trên trang |
|---|---|
| File đáp án của 5 ca video | Vào nhóm để lấy bản chữ của 5 ca, tiện mở cạnh lúc gọi khách |
| Ca mới mỗi tuần | Mỗi tuần có một ca mới: nghe thử cách người khác xử lý lúc khách chê đắt |
| Buổi hỏi đáp | Thứ Năm 20:00 có buổi hỏi đáp; mang đúng câu khách vừa nói tới |

| Khi nào | Ai nhận | Nội dung |
|---|---|---|
| Sau 24 giờ | Chưa có `da-vao-nhom` | *"Anh/chị đã nhận email rồi. Link vào nhóm để lấy bản chữ 5 ca vẫn ở đây: {{link nhóm}}"* |
| Sau 48 giờ | Vẫn chưa có `da-vao-nhom` | *"Em nhắc lần cuối để khỏi làm phiền: nhóm này chỉ hợp người đang trực tiếp gặp khách. Nếu đúng vai của anh/chị thì vào đây: {{link nhóm}}"* |

Người chỉ mở link nhóm mà không bấm xác nhận vẫn **chưa được coi là đã vào**; hệ thống chỉ có thể biết họ đã mở link.
