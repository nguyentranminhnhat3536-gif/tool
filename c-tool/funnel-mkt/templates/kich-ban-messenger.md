# Kịch bản messenger — {{tên sản phẩm}}

> Khung điền sẵn cho ⑥ `/phanphoi` bước 2 `kich-ban-messenger`.
> Thay mọi chỗ `{{...}}` rồi xoá dòng hướng dẫn in nghiêng.
> **Inbox không giao quà và không lọc tệp** — nó chỉ đưa người sang landing.

---

## Từ trigger

| Mục | Nội dung |
|---|---|
| **Từ đã chốt** | `{{TUTRIGGER}}` |
| Rút từ từ khoá trụ | {{từ khoá trụ điểm cao nhất của ①}} |
| Gõ nhanh được không | {{đạt / không}} |
| Khách có hiểu không | {{đạt / không}} |
| Có trùng từ thông dụng không | {{không trùng / trùng — nêu rõ}} |

**Hai phương án đã loại**

| Phương án | Rút từ | Loại vì |
|---|---|---|
| `{{...}}` | {{...}} | {{...}} |
| `{{...}}` | {{...}} | {{...}} |

---

## Bốn tin nhắn

*Mỗi tin 2–3 dòng. Viết bằng chữ khách lấy từ `kho/ngon-ngu-khach.md`.*

### Tin 1 — Chào và xác nhận

> {{Nói đã thấy comment. Gọi đúng nỗi đau bằng chữ khách, không bằng lời marketing.}}

### Tin 2 — Quà và link landing

*Tin quan trọng nhất. Bắt buộc có đủ bốn thứ dưới đây.*

> {{Tên quà và lời hứa — lấy đúng từ ⑤ bước 3, không nới thêm}}
> {{link landing}}
> {{Vì sao phải điền form chứ không gửi thẳng — lý do thật, khách nghe là thông}}
> {{Gợi có phần tiếp theo sẽ gửi sau}}

### Tin 3 — Nhắc lần 1

*Bắn khi chưa bấm link sau {{số}} giờ.*

> {{Nhắc nhẹ, để lại link lần nữa}}

### Tin 4 — Nhắc lần 2

*Lần cuối. Khan hiếm theo độ hợp — nói rõ quà dành cho ai, không doạ hết suất.*

> {{Nói quà này làm cho ai. Người sai vai tự thấy không phải của mình}}
> {{link landing}}

---

## Câu trả lời ngoài kịch bản

| Khách hỏi | Đáp |
|---|---|
| *"Gửi luôn đây được không?"* | {{Câu nguy hiểm nhất — phải có đáp án sẵn}} |
| *"Có mất phí không?"* | {{...}} |
| *"Tôi không có email"* | {{Phải có đường xử lý, thường là chuyển sang người thật}} |
| {{câu khác hay gặp}} | {{...}} |

---

## Dòng điền vào `04-thong-diep.csv`

*④ để trống kênh tin nhắn chờ ⑥. Điền vào đây.*

| Tệp | Kênh | Headline | Sub | Body | Nguồn |
|---|---|---|---|---|---|
| Dùng chung | Tin nhắn | {{...}} | {{...}} | 4 tin ở trên | Viết mới ở ⑥ bước 2. Một bộ chung vì inbox không rẽ theo tệp |

---

## Dựng trên nền tảng

| Mục | Nội dung |
|---|---|
| Nền tảng đã chốt ở bước 1 | {{...}} |
| Mức kỹ thuật người vận hành | {{không rành / có kỹ thuật}} |
| Các bước dựng | {{viết theo đúng mức kỹ thuật — không rành thì ghi từng bước bấm}} |
