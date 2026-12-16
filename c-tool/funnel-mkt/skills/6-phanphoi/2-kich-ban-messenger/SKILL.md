---
name: kich-ban-messenger
description: Dựng kịch bản inbox từ từ khoá comment-trigger tới lúc gửi link landing. Bước 2 của Agent ⑥ /phanphoi.
---

# Kịch bản messenger

## Mục tiêu

**Từ khoá comment-trigger → chuỗi inbox → gửi link landing.**

Inbox **không giao quà** và **không lọc tệp**. Nó có đúng một việc: đưa người từ ô comment sang landing, để form ở đó thu email.

### Vì sao không giao quà thẳng trong inbox

Giao thẳng thì nhanh hơn thật, nhưng **không lấy được email**. Mà ⑤ đã viết cả chuỗi 7 email — không có email thì chuỗi đó nằm không, và ⑧ cũng không đổ lead về Sheet được.

Chịu mất một ít người ở khâu bấm link, đổi lấy email. Đó là đánh đổi đã chốt.

## Đầu vào

- **Nền tảng chatbot** đã chốt ở bước 1
- **`01-tu-khoa.csv`** và `du-an.json → tu_khoa_tru` — 10 từ khoá trụ của ①, để rút từ trigger
- **Tên quà và lời hứa** từ ⑤ bước 3 — inbox nói quà là gì thì phải nói đúng lời hứa đó
- **`kho/ngon-ngu-khach.md`** — viết bằng chữ khách
- **`templates/kich-ban-messenger.md`** — khung điền sẵn

## Một từ trigger chung, không rẽ nhánh

Lọc tệp đã chốt là **chỉ hỏi ở form**. Inbox không hỏi lại, nên nó cũng không rẽ — gửi **một link landing chung** cho mọi người.

Kéo theo: **một từ trigger dùng cho mọi bài**, không phải mỗi tệp một từ.

### Luật rút từ trigger

Lấy **từ khoá trụ điểm cao nhất** của ①, rồi:

1. Bỏ dấu tiếng Việt
2. Bỏ hư từ — *cách · khi · làm sao · cho · để*
3. Còn **1–2 âm tiết**
4. **VIẾT HOA**

> *"cách chốt sale khi khách chê đắt"* → bỏ dấu, bỏ hư từ → *chot sale* → **`CHOTDON`**

### Ba phép kiểm trước khi chốt

| Kiểm | Hỏi gì |
|---|---|
| Gõ nhanh được không | Dài quá hoặc khó gõ là khách bỏ |
| Khách có hiểu không | Từ phải gợi đúng thứ họ sắp nhận |
| Có trùng từ thông dụng không | Trùng thì bot bắt nhầm mọi comment vu vơ |

**Đề xuất 3 phương án**, mỗi cái ghi rõ rút từ từ khoá trụ nào, để anh/chị chọn.

## Bốn tin nhắn — không hơn

| # | Tin | Việc của nó |
|---|---|---|
| 1 | **Chào + xác nhận** | Nói đã thấy comment, gọi đúng nỗi đau bằng chữ khách |
| 2 | **Quà + link landing** | Nói quà là gì, nhắc lời hứa của ⑤, gửi link, **nói rõ vì sao phải điền form** |
| 3 | **Nhắc lần 1** | Bắn khi chưa bấm link sau một khoảng thời gian |
| 4 | **Nhắc lần 2** | Lần cuối, kèm khan hiếm thật |

Mỗi tin **2–3 dòng**. Đây là inbox, không phải bài viết.

**Tin số 2 là tin quan trọng nhất.** Nó phải giải thích được **vì sao không gửi thẳng mà bắt qua form** — không giải thích thì khách thấy vòng vèo và bỏ. Lý do thật: quà gửi vào email để giữ được, và còn phần tiếp theo gửi sau.

## Câu trả lời ngoài kịch bản

Viết sẵn ít nhất **3 câu hay gặp** kèm câu đáp:

| Khách hỏi | Vì sao phải có sẵn |
|---|---|
| *"Gửi luôn đây được không?"* | **Câu nguy hiểm nhất.** Không có đáp án sẵn là hỏng cả luồng |
| *"Có mất phí không?"* | Trả lời hụt là mất niềm tin ngay |
| *"Tôi không có email"* | Phải có đường xử lý, không bỏ lửng |

## Điền vào `04-thong-diep.csv`

④ đã để trống kênh **tin nhắn** kèm nhãn chờ ⑥. Điền vào đây.

> **Lưu ý ngược về ④:** ④ có luật *"mỗi tệp một bộ riêng"*. Nhưng inbox không rẽ theo tệp, nên kênh tin nhắn chỉ có **một bộ dùng chung**. Ghi rõ lý do đó vào cột `Nguồn`, để vòng sau đọc lại không tưởng là làm thiếu.

## Cách làm

1. Đọc 10 từ khoá trụ, lấy từ điểm cao nhất
2. Rút **3 phương án từ trigger**, chạy ba phép kiểm, trình anh/chị chọn
3. Đọc tên quà và lời hứa ở ⑤ bước 3
4. Mở `kho/ngon-ngu-khach.md`, nhặt chữ khách cho tin 1 và tin 2
5. Viết **4 tin nhắn** theo `templates/kich-ban-messenger.md`
6. Viết bảng **câu hỏi ngoài kịch bản**
7. Điền dòng *tin nhắn* vào `04-thong-diep.csv`, ghi lý do một bộ chung
8. Viết hướng dẫn dựng trên nền tảng đã chốt ở bước 1, theo đúng mức kỹ thuật đã khai

## Đầu ra

1. **Từ trigger đã chốt** + 2 phương án còn lại và lý do loại
2. **4 tin nhắn đủ chữ** — dán vào nền tảng là chạy
3. **Bảng câu hỏi ngoài kịch bản** kèm câu đáp
4. **Dòng `tin nhắn`** điền vào `04-thong-diep.csv`
5. **Hướng dẫn dựng** trên nền tảng đã chốt

## Luật cấm

- **Không giao quà trong inbox.** Quà giao sau khi qua form.
- **Không lọc tệp trong inbox.** Đã chốt lọc ở form — hỏi hai lần là khách khó chịu rồi bỏ.
- **Không quá 4 tin nhắn.**
- **Tin số 2 phải nói rõ vì sao bắt qua form.** Thiếu câu đó là mất người ở đúng chỗ đó.
- **Không hứa quá lời hứa ⑤ đã chốt ở bước 3.**
- Viết bằng **chữ khách**, không dùng giọng máy trả lời tự động.
- **Không tự sửa `04-thong-diep.csv` của ④ ở chỗ khác** ngoài dòng kênh tin nhắn.

## Ví dụ

*Khoá học chốt sale.* Từ khoá trụ điểm cao nhất của ①: **"cách chốt sale khi khách chê đắt"**. Quà của ⑤: series video *"Mổ băng 200 cuộc gọi"*.

### Ba phương án từ trigger

| Phương án | Rút từ | Kiểm |
|---|---|---|
| **`CHOTDON`** | *cách chốt sale khi khách chê đắt* | Gõ nhanh · gợi đúng · không trùng từ thông dụng → **chọn** |
| `CHESDAT` | *khách chê đắt* | Khó gõ, dễ sai chính tả → loại |
| `SALE` | *chốt sale* | Trùng từ thông dụng, bot bắt nhầm mọi comment có chữ "sale" → loại |

### Bốn tin nhắn

> **Tin 1** — Chào anh/chị 👋 Em thấy anh/chị gõ CHOTDON dưới bài.
> Đúng cái cảnh khách gật gù cả buổi rồi buông một câu *"để anh suy nghĩ thêm"* đúng không ạ?

> **Tin 2** — Em gửi anh/chị bộ **"Mổ băng 200 cuộc gọi"** — 5 video, mỗi video một ca thật, có cả ca chốt được lẫn ca trượt.
> Anh/chị điền giúp em vào đây nhé: {{link landing}}
> Em xin email để **gửi vào hòm thư cho anh/chị giữ lại xem dần**, chứ gửi ở đây vài hôm là trôi mất. Sau bộ video còn phần tiếp theo em gửi sau.

> **Tin 3** — Anh/chị ơi, link em gửi hôm qua chưa thấy anh/chị mở.
> Em để lại đây phòng khi trôi mất ạ: {{link landing}}

> **Tin 4** — Em nhắc anh/chị lần cuối thôi ạ.
> Bộ này em làm cho người **đang trực tiếp đi gặp khách** — nếu anh/chị đang ở vai đó thì xem sẽ vào việc ngay: {{link landing}}

Tin 4 dùng **khan hiếm theo độ hợp** đúng luật ⑤ bước 3: không doạ hết suất, mà nói rõ quà này dành cho ai — người sai vai tự thấy không phải của mình.

### Câu hỏi ngoài kịch bản

| Khách hỏi | Đáp |
|---|---|
| *"Gửi luôn đây được không?"* | *"Dạ em gửi qua email để anh/chị giữ lại xem dần ạ — ở đây vài hôm là tin trôi mất. Anh/chị điền nhanh lắm, đúng 2 ô thôi: {{link landing}}"* |
| *"Có mất phí không?"* | *"Dạ miễn phí hoàn toàn ạ. Em không xin số điện thoại, chỉ xin email để gửi bộ video thôi."* |
| *"Tôi không có email"* | *"Dạ vậy anh/chị cho em xin Zalo, em gửi tay từng video cho anh/chị ạ."* — rồi chuyển sang người thật, đừng để bot xử |

### Dòng điền vào `04-thong-diep.csv`

| Tệp | Kênh | Headline | Sub | Body | Nguồn |
|---|---|---|---|---|---|
| **Dùng chung** | Tin nhắn | *"Khách chê đắt thì đáp sao?"* | *"5 ca thật, có cả ca trượt"* | 4 tin ở trên | Viết mới ở ⑥ bước 2. **Một bộ chung** vì inbox không rẽ theo tệp — lọc tệp đã chốt là chỉ hỏi ở form |
