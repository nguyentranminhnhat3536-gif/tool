---
name: landing-optin
description: Viết copy 7 khối cho landing page và dựng file HTML. Bước 3 của Agent ⑥ /phanphoi.
---

# Landing opt-in


## Mục tiêu

**Copy 7 khối** theo `KE-HOACH.md`, kèm file HTML chạy được:

Headline gọi tên nghề · Sub tuyên bố loại trừ · Đánh nỗi đau · Lộ trình · Uy tín · Form lọc · CTA khan hiếm

## Đầu vào

- **`04-thong-diep.csv`** — Headline và Sub landing ④ đã viết sẵn, đây là **thông điệp lõi** để dựng 7 khối quanh nó
- Tên quà và lời hứa từ ⑤
- `templates/landing-optin.html` — khung HTML để thay nội dung rồi đăng lên Vercel
- `kho/ngon-ngu-khach.md`

## Cách làm

1. Đọc `04-thong-diep.csv`. Lấy nguyên **Headline** và **Sub** của đúng tệp; không viết lại.
2. Đọc ma trận insight của ②, tên quà/lời hứa/câu loại trừ của ⑤ và kho ngôn ngữ khách. Chỉ dùng chữ có nguồn; kho rỗng thì đánh dấu phần suy đoán.
3. Viết một landing **riêng cho mỗi tệp**, đủ bảy khối theo đúng thứ tự bên dưới. Mỗi khối trả lời một câu hỏi của khách, không thêm khối cho đẹp.

| Khối | Khách cần được trả lời | Phải lấy từ đâu |
|---|---|---|
| 1. Headline | Có đúng nói với mình không? | Headline ④ |
| 2. Sub loại trừ | Có phải quà này dành cho mình không? | Sub ④ + câu loại trừ ⑤ |
| 3. Nỗi đau | Người làm quà có hiểu cảnh mình gặp không? | ② + kho chữ khách |
| 4. Lộ trình | Mở quà ra sẽ nhận được gì, theo thứ tự nào? | Lời hứa và định dạng ⑤ |
| 5. Uy tín | Vì sao tin người làm quà? | Proof point ④; thiếu thì nói thẳng, không bịa logo/lời chứng thực |
| 6. Form lọc | Cần để lại gì, và quà có hợp mình không? | Tệp/tiêu chí lọc ② |
| 7. CTA | Làm gì ngay bây giờ, và vì sao không phải ai cũng nên lấy? | Lời hứa + câu loại trừ ⑤ |

4. Form chỉ hỏi: **tên, email, một câu phân tệp và một câu nỗi đau ưu tiên**. Câu phân tệp dùng nguyên văn từ ②; câu nỗi đau dùng lựa chọn từ ma trận insight. Cả hai phải là câu chọn được; không hỏi số điện thoại nếu luồng chưa dùng nó. Ghi nhãn đồng ý nhận email cạnh nút gửi.
5. Chép nội dung vào `templates/landing-optin.html`, thay toàn bộ `{{...}}`, đặt `action` bằng URL form đã chốt ở bước 1. Nếu chưa có URL, giữ `{{FORM_ACTION_URL}}` và ghi rõ landing chưa thể thu lead thật.
6. Mở file bằng trình duyệt, kiểm trên màn hình điện thoại và máy tính: CTA nhìn thấy ngay, form gửi được, chữ không tràn, không còn `{{...}}`.
7. Xuất HTML vào `du-an/{slug}/06-phan-phoi/landing-{ten-tep}.html`, kèm bản copy `.md` để sửa chữ không phải đụng HTML.

## Đầu ra

1. Bản copy 7 khối, ghi nguồn cho Headline/Sub/proof point
2. Một file HTML chạy được **cho mỗi tệp**
3. Câu phân tệp + câu nỗi đau ưu tiên và các lựa chọn trả lời
4. Kết quả kiểm tra: URL form, desktop, mobile và trạng thái placeholder

## Luật cấm

- **Không viết lại Headline và Sub từ đầu.** ④ đã viết, ⑥ dựng 7 khối quanh nó.
- **Khan hiếm phải thật** — cùng luật với ⑤ skill 3, khan hiếm theo độ hợp chứ không giới hạn số suất giả.
- Mỗi tệp một landing riêng.
- Không đặt form chỉ để "đăng ký ngay" mà không nói rõ quà gì và gửi qua đâu.
- Không dùng testimonial, logo đối tác, số người tải hoặc đồng hồ đếm ngược nếu không có bằng chứng.
- Không để `{{...}}` hay URL mẫu trong file HTML xuất cuối.

## Ví dụ

*Tệp A: nhân viên sale trực tiếp gặp khách. ④ đã chốt Headline: **"Khách chê đắt thì đáp sao?"**; quà ⑤: series *"Mổ băng 200 cuộc gọi"*.*

| Khối | Copy mẫu |
|---|---|
| Headline | Khách chê đắt thì đáp sao? |
| Sub | 5 ca gọi thật cho người đang trực tiếp đi gặp khách — không dành cho người mới chỉ học lý thuyết. |
| Nỗi đau | Khách gật đầu cả buổi rồi nói "để anh suy nghĩ thêm"; anh/chị biết mình cần nói gì nhưng đến lúc đó lại đứng hình. |
| Lộ trình | Xem 5 ca thật → nghe cách xử lý từng câu → đọc bản chữ để mang vào cuộc gọi sau. |
| Uy tín | Mỗi ca lấy từ bản ghi cuộc gọi thật đã được ⑤ kiểm kê; không dùng tình huống diễn. |
| Form lọc | Câu 1: Anh/chị đang trực tiếp gặp/gọi khách chứ? Câu 2: Khách thường dừng ở bước nào? |
| CTA | Gửi bộ video vào email của tôi — quà này chỉ hợp người đang trực tiếp đi gặp khách. |

Không có lời chứng thực thì khối Uy tín ở ví dụ chỉ nói đúng nguồn của 5 ca gọi; không thêm câu kiểu "đã giúp hàng nghìn người chốt đơn".
