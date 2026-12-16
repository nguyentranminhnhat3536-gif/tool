---
name: lam-series-email
description: Viết nội dung email 1→7 và 2 email vớt cho khoá học qua email. Bước 5 của Agent ⑤ /quatang, chỉ chạy khi bước 1 chọn định dạng này.
---

# Làm series email

## Mục tiêu

Viết **ruột** của khoá học qua email: **email 1 → 7**, cộng **2 email vớt**.

Chỉ chạy khi bước 1 chọn định dạng này.

## Phạm vi — ai viết email nào

Đây là chỗ ⑤ và ⑥ dễ giẫm chân nhất, nên chốt ngay đầu file:

| Phần | Ai viết |
|---|---|
| **Email 0** — giao quà, gửi ngay sau khi điền form | **⑥** `chuoi-email-giao-qua` |
| **Email 1 → 7** — ruột khoá học | **⑤ — ở đây** |
| **2 email vớt** | **⑤ viết chữ**, ⑥ chốt thời điểm bắn |
| **Lịch gửi, cấu hình nền tảng** | **⑥** |

⑥ đọc file này là biết mình thừa kế cái gì và còn phải viết cái gì.

## Đầu vào

- **Tên quà và lời hứa** từ bước 3
- **Bảng kiểm kê** từ bước 2 — chất liệu nào tái dùng được
- Câu định vị và proof point từ ④
- `kho/ngon-ngu-khach.md`

## Nhịp gửi

**Mỗi ngày một email, 7 ngày liên tiếp.**

Khớp đúng mô hình thật đang chạy trong `KE-HOACH.md` mục 2: *"Quà tặng: Khóa Coaching 1-1 qua Email 7 ngày"*. Giữ nhịp thì khách không kịp nguội.

## Cấu trúc mỗi email

| Phần | Viết chi tiết tới đâu |
|---|---|
| **Tiêu đề** | **Viết từng chữ** |
| **Mở** | Một hai câu, viết từng chữ |
| **Ruột** | **Dàn ý** — ý chính từng đoạn |
| **CTA** | **Viết từng chữ** |

Viết kỹ hai đầu vì hai đầu là hai cửa: **tiêu đề quyết định có mở hay không**, **CTA quyết định có đi tiếp hay không**. Ruột để dàn ý thì người viết triển khai bằng giọng mình, đọc tự nhiên hơn.

Cùng nguyên tắc đã dùng ở skill 4, chỉ khác là ở email cửa đầu tiên là tiêu đề chứ không phải mấy giây đầu video.

## Hai email vớt — hai hỏng khác nhau

Theo spec `KE-HOACH.md`: một cho người **chưa mở mail**, một cho người **mở mà chưa bấm**. Hai nhóm này hỏng vì hai lý do khác nhau nên **không được dùng chung nội dung**.

| Email vớt | Nhắm ai | Hỏng ở đâu | Phải sửa gì |
|---|---|---|---|
| **Vớt mở mail** | Chưa mở email nào | **Tiêu đề không bắt được** | Đổi hẳn góc tiêu đề — thử góc khác, không viết lại cùng một ý |
| **Vớt click** | Mở đọc nhưng chưa bấm gì | **CTA yếu, hoặc chưa thấy đủ lý do** | Đưa lý do cụ thể hơn, hạ rào cản của bước tiếp theo |

Thời điểm bắn **⑤ không chốt** — nó phụ thuộc nền tảng làm được gì, mà ⑥ mới chọn nền tảng. ⑤ viết chữ và ghi rõ **điều kiện bắn**, gắn nhãn:

```
[thời điểm — ⑥ chốt]
```

## CTA cuối chuỗi

Email 7 kết thúc khoá học, CTA phải đẩy sang **bước sau của phễu**.

⑥ chưa chốt nền tảng → viết theo **hành động**, không gọi tên nền tảng. Gắn `[nền tảng — ⑥ chốt]`, y như đã làm ở skill 4.

## Kiểm chéo

Trước khi viết, đối chiếu:
- **Bảng kiểm kê bước 2** — đủ chất liệu cho 7 email không
- **Lời hứa bước 3** — hứa bao nhiêu email, có khớp không

Không khớp thì hạ xuống theo cái thấp nhất và quay lại bước 3 sửa lời hứa. Không nâng kiểm kê cho vừa.

## Đầu ra

1. **Danh sách 7 email** — mỗi email một chủ đề, không nhồi hai
2. **Với mỗi email**: tiêu đề (từng chữ) · mở (từng chữ) · dàn ý ruột · CTA (từng chữ)
3. **2 email vớt** — đủ chữ, kèm điều kiện bắn và nhãn `[thời điểm — ⑥ chốt]`
4. **Mục bàn giao cho ⑥** — nói rõ ⑥ còn phải viết email 0 và lên lịch gửi

## Luật cấm

- **Không viết email 0.** Đó là việc của ⑥.
- **Không tự chốt thời điểm bắn email vớt.** Viết điều kiện, gắn nhãn.
- **Hai email vớt không được trùng nội dung.** Hai nhóm hỏng vì hai lý do khác nhau.
- **Không gọi tên nền tảng ⑥ chưa chốt** trong CTA.
- **Không hứa nhiều email hơn lời hứa ở bước 3.**
- **Ruột để dàn ý, không viết hết thành bài.**
- **Mỗi email một chủ đề.**

## Ví dụ

*Khoá học chốt sale*, tệp A — **giả sử bước 1 chọn series email cho tệp này**. Quà đặt tên ở bước 3.

### Bảy email

| # | Chủ đề |
|---|---|
| 1 | Vì sao bạn đứng hình khi khách chê đắt |
| 2 | Câu đầu tiên phải nói khi nghe "đắt quá" |
| 3 | Khi khách nói "để em suy nghĩ thêm" |
| 4 | Khách mang giá đối thủ ra so |
| 5 | Lúc nào nên thôi, không đuổi nữa |
| 6 | Bộ câu đáp rút gọn để dán lên bàn |
| 7 | Ghép lại thành quy trình của riêng bạn |

### Email 3 — chi tiết

**Tiêu đề:** *"Để em suy nghĩ thêm" — và bạn biết sẽ không có lần sau*

**Mở:**
> *Đây là câu khó nhất trong nghề. Khách không từ chối, cũng không đồng ý — nên bạn không có gì để xử lý.*

**Dàn ý ruột:**
- Vì sao câu này khó hơn cả "đắt quá" — không có điểm bám để phản hồi
- Nghe kỹ thì khách đang nói gì: thường là chưa đủ lý do để quyết ngay
- Ba cách hỏi lại để lộ ra lý do thật
- Một ca thật từ bản ghi: người bán hỏi đúng câu nào

**CTA:**
> *Mai là ca khó thứ hai: khách mang giá bên khác ra so. Để ý hộp thư sáng mai.*

### Hai email vớt

**Vớt mở mail** — chưa mở email nào
**Tiêu đề:** *Bộ câu đáp vẫn còn trong hộp thư của bạn*
**Điều kiện bắn:** chưa mở email nào trong chuỗi `[thời điểm — ⑥ chốt]`
Đổi hẳn góc tiêu đề: bỏ góc tình huống đau, chuyển sang góc "thứ bạn đã lấy mà chưa dùng".

**Vớt click** — mở đọc nhưng chưa bấm gì
**Tiêu đề:** *Bạn đọc hết rồi — còn một việc nữa thôi*
**Điều kiện bắn:** đã mở nhưng chưa bấm CTA nào `[thời điểm — ⑥ chốt]`
Người này đã đọc nên không cần thuyết phục lại giá trị. Hạ rào cản bước tiếp theo: nói rõ mất bao lâu, cần chuẩn bị gì.

### Bàn giao cho ⑥

⑥ còn phải viết **email 0** (gửi ngay sau khi điền form, giao quyền truy cập khoá học), lên **lịch gửi 7 ngày liên tiếp**, và chốt **thời điểm bắn hai email vớt**.
