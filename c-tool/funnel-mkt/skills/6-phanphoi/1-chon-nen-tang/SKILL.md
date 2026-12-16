---
name: chon-nen-tang
description: Chọn nền tảng cho từng khâu của phễu kèm chi phí VND và giới hạn. Bước 1 của Agent ⑥ /phanphoi, chạy trước mọi bước khác.
---

# Chọn nền tảng

## Mục tiêu

Chốt nền tảng cho **năm khâu**, kèm **chi phí thật theo VND** và **giới hạn gói miễn phí**.

Ra **một bộ đề xuất hoàn chỉnh** để anh/chị gật hoặc đổi từng món — không bắt anh/chị đọc bảng năm cột rồi tự ghép.

**Đây là bước chặn.** Năm skill sau không biết viết cho đâu nếu chưa chốt xong.

## Đầu vào

- **`05-qua-tang/`** — định dạng quà từng tệp ⑤ đã chọn. Quà dạng email thì bắt buộc phải có công cụ email
- **`kho/benchmark-cua-minh.csv`** — vòng trước đã dùng nền tảng nào, opt-in được bao nhiêu. **Có số thật thì dùng số thật**, cấm ước lượng lại

## Năm khâu phải chốt

| Khâu | Ứng viên | Cách chốt |
|---|---|---|
| Chatbot / inbox tự động | ManyChat · Chatfuel · Zalo OA | Chấm điểm |
| Email | MailerLite · Brevo · GetResponse | Chấm điểm |
| **Chỗ đặt landing** | **Vercel** | **Chốt cứng, không chấm** |
| Form + chỗ lưu lead | Google Form + Google Sheet · form nhúng sẵn của công cụ email | Chấm điểm |
| Nhóm kín | Nhóm Zalo · Group Facebook | Chấm điểm |

### Vì sao landing chốt cứng Vercel

Đầu ra của bước 3 là **file HTML**. Vercel nhận HTML thô, đăng miễn phí, và có đường đăng **không cần biết code**.

Công cụ kéo thả kiểu Ladipage không nhận HTML thô — chọn nó là vứt cả file HTML đi và phải làm lại từ đầu bằng giao diện kéo thả. Nên khâu này không đem ra chấm.

## Bảng checklist — hỏi một lần rồi thôi

Hỏi **bằng một bảng, một lần**. Không hỏi rời từng câu bắt anh/chị trả lời bốn lượt.

| Cần biết | Vì sao cần |
|---|---|
| **Mức kỹ thuật của người vận hành** — tự làm hay có người kỹ thuật? | Quyết định đường đăng landing, và nâng trọng số *dễ dùng* |
| **Đang dùng / đang trả tiền cho nền tảng nào?** (kể cả tài khoản miễn phí) | **Ưu tiên cái sẵn có.** Đang trả tiền ManyChat rồi thì đừng đề xuất Chatfuel cho đẹp ma trận |
| **Trần chi phí mỗi tháng, tính bằng VND** | Để loại thẳng ứng viên vượt ngân sách |
| **Số lead dự kiến tháng đầu** | Gói miễn phí giới hạn **theo số liên hệ**. Không có số này thì không thể kết luận gói free có đủ hay không |

Câu cuối hay bị bỏ qua nhất, mà nó lại là câu quyết định.

## Rẽ nhánh theo mức kỹ thuật

| Mức | Đường đăng landing | Trọng số khi chấm |
|---|---|---|
| **Không rành kỹ thuật** | `vercel.com/drop` — kéo thẳng thư mục hoặc file `.zip` vào trình duyệt, ra link chạy thật. Không cần git, không cần cài gì | *Dễ dùng* chấm gắt hơn: công cụ nào đòi thao tác kỹ thuật thì cho 1 |
| **Có người kỹ thuật** | Nối git + Vercel CLI. Sửa file là tự đăng lại | *Dễ dùng* chấm bình thường |

Viết hướng dẫn theo đúng nhánh đã chọn. Người không rành kỹ thuật thì ghi **từng bước bấm**, không ghi câu lệnh.

## Chấm điểm 5 · 3 · 1

Bốn tiêu chí cân bằng nhau, tối đa **20** — cùng quy ước đã dùng ở ① ④ ⑤.

| Tiêu chí | Hỏi gì |
|---|---|
| **Chi phí VND** | Gói miễn phí đủ tới bao nhiêu lead? Vượt rồi trả bao nhiêu mỗi tháng? |
| **Dễ dùng** | Hợp mức kỹ thuật đã khai ở checklist chưa? |
| **Hợp định dạng quà** | ⑤ chọn email thì bắt buộc có công cụ email; chọn video thì cần chỗ đặt video |
| **Ghép được với nhau** | Nối sang Google Sheet được không? Các công cụ nối được với nhau không? |

Bằng điểm thì chọn theo **chi phí VND**, vì đó là thứ anh/chị phải trả thật hàng tháng.

## Tra giá lúc chạy

Danh sách ứng viên ở trên là cố định. **Giá và giới hạn gói miễn phí thì phải tra lúc chạy** bằng WebSearch — giá nền tảng đổi liên tục, ghi cứng vào đây là vài tháng sau sai hết.

Câu truy vấn mẫu:

```
ManyChat pricing free plan contact limit
MailerLite gia goi mien phi so subscriber
Brevo free plan daily email limit
Zalo OA bảng giá gói dịch vụ
```

**Bắt buộc ghi ngày tra vào đầu ra.** Không có ngày thì vòng sau không biết số đó còn dùng được không.

## Cách làm

1. Đọc `05-qua-tang/` xem mỗi tệp nhận quà định dạng gì
2. Đọc `kho/benchmark-cua-minh.csv` — vòng trước dùng gì, kết quả ra sao
3. Đưa **bảng checklist** cho anh/chị điền một lần
4. Tra giá và giới hạn gói miễn phí bằng WebSearch, ghi lại ngày tra
5. Loại thẳng ứng viên vượt trần chi phí
6. Chấm **5 · 3 · 1** cho từng khâu — **trừ landing**
7. Ghép **một bộ đề xuất**, cộng tổng chi phí VND mỗi tháng
8. Lập **bảng ngưỡng nâng cấp** — bao nhiêu lead thì gói miễn phí hết chỗ
9. Lập **bảng gỡ nhãn** — điền nền tảng vừa chốt vào từng nhãn `[nền tảng — ⑥ chốt]` mà ④ ⑤ để lại
10. Trình bộ đề xuất, chờ anh/chị gật hoặc đổi từng món

## Đầu ra

1. **Bảng checklist đã điền**
2. **Ma trận chấm điểm từng khâu** — trừ landing
3. **Một bộ đề xuất**, kèm tổng chi phí VND mỗi tháng và **ngày tra giá**
4. **Bảng giới hạn gói miễn phí và ngưỡng lead phải nâng cấp**
5. **Bảng gỡ nhãn** — nền tảng đã chốt ứng với nhãn nào

Đầu ra 5 là chỗ nối ngược về ④ và ⑤. Thiếu nó thì nhãn nằm đấy mãi.

## Luật cấm

- **Landing không đem ra chấm điểm.** Chốt cứng Vercel.
- **Cấm dùng lại giá trong phần Ví dụ bên dưới.** Đó là số minh hoạ. Phải tra lại và ghi ngày tra.
- **Phải hỏi số lead dự kiến trước khi kết luận gói miễn phí có đủ.** Không có số đó thì không được kết luận.
- **Ưu tiên nền tảng anh/chị đang dùng sẵn.** Chỉ đề xuất đổi khi nêu được lý do cụ thể.
- **Ghi chi phí thật theo VND**, không nói chung chung là "rẻ" hay "miễn phí".
- **Không tự sửa file của ④ ⑤ khi gỡ nhãn.** Ghi bảng gỡ nhãn ra `06-phan-phoi/` rồi báo anh/chị.
- Không chọn nền tảng không phục vụ được định dạng quà ⑤ đã chốt.

## Ví dụ

*Khoá học chốt sale.* Tệp A nhận **series video**, tệp B nhận **tài liệu chuyên môn** (⑤ đã chốt).

> ⚠️ **Mọi con số giá bên dưới là minh hoạ để thấy cách trình bày.** Chạy thật phải tra lại.

### 1. Checklist đã điền

| Mục | Trả lời |
|---|---|
| Mức kỹ thuật | Tự làm, **không rành kỹ thuật** |
| Đang dùng sẵn | Fanpage Facebook, Zalo cá nhân. **Chưa trả tiền công cụ nào** |
| Trần chi phí | **500.000 VND/tháng** |
| Lead dự kiến tháng đầu | **300 lead** |

### 2. Ma trận chấm điểm

**Khâu chatbot** *(giá tra ngày 16/09/2026)*

| Ứng viên | Chi phí | Dễ dùng | Hợp định dạng quà | Ghép được | Tổng |
|---|---|---|---|---|---|
| **ManyChat** | 5 — free tới 1.000 liên hệ | 5 — kéo thả, không cần code | 5 — gửi được link video | 5 — nối Google Sheet sẵn | **20** |
| Chatfuel | 3 | 3 | 5 | 3 | 14 |
| Zalo OA | 3 — phí theo gói | 3 — duyệt nội dung phiền | 5 | 1 — nối Sheet phải qua trung gian | 12 |

**Khâu email** *(giá tra ngày 16/09/2026)*

| Ứng viên | Chi phí | Dễ dùng | Hợp định dạng quà | Ghép được | Tổng |
|---|---|---|---|---|---|
| **MailerLite** | 5 — free tới 1.000 người | 5 — giao diện gọn | 5 | 5 | **20** |
| Brevo | 5 — free nhưng chặn 300 email/ngày | 3 | 5 | 5 | 18 |
| GetResponse | 1 — hết hạn dùng thử là phải trả | 3 | 5 | 5 | 14 |

**Khâu form + lưu lead**

| Ứng viên | Chi phí | Dễ dùng | Hợp định dạng quà | Ghép được | Tổng |
|---|---|---|---|---|---|
| **Google Form + Sheet** | 5 — miễn phí | 5 — ai cũng biết dùng | 5 | 5 — ⑧ đọc thẳng từ Sheet | **20** |
| Form nhúng của MailerLite | 5 | 3 | 5 | 3 — phải xuất ra mới đổ về Sheet | 16 |

**Khâu nhóm kín**

| Ứng viên | Chi phí | Dễ dùng | Hợp định dạng quà | Ghép được | Tổng |
|---|---|---|---|---|---|
| **Nhóm Zalo** | 5 | 5 — dân sale dùng Zalo cả ngày | 5 — gửi video vào nhóm được | 3 | **18** |
| Group Facebook | 5 | 3 — nhiều người ngại lộ mặt | 5 | 3 | 16 |

### 3. Bộ đề xuất

| Khâu | Chốt | Phí/tháng |
|---|---|---|
| Chatbot | ManyChat, gói miễn phí | 0 VND |
| Email | MailerLite, gói miễn phí | 0 VND |
| Landing | **Vercel** — đăng bằng `vercel.com/drop` | 0 VND |
| Form + lead | Google Form + Google Sheet | 0 VND |
| Nhóm kín | Nhóm Zalo | 0 VND |
| | **Tổng** | **0 VND/tháng** |

*Giá tra ngày 16/09/2026.*

Với 300 lead tháng đầu, **cả bộ chạy miễn phí**.

### 4. Ngưỡng phải nâng cấp

| Khâu | Gói free hết chỗ ở | Tháng thứ mấy | Nâng lên tốn |
|---|---|---|---|
| ManyChat | 1.000 liên hệ | ~tháng 4 | ~380.000 VND/tháng |
| MailerLite | 1.000 người | ~tháng 4 | ~250.000 VND/tháng |
| Google Sheet | Rất xa, không lo | — | — |

→ Tới tháng 4 tổng phí khoảng **630.000 VND/tháng**, **vượt trần 500.000**. Báo trước để anh/chị tính: hoặc nâng trần, hoặc lúc đó dọn bớt liên hệ chết.

### 5. Bảng gỡ nhãn

| Nhãn ở đâu | Chữ cũ | Chốt thành |
|---|---|---|
| ⑤ skill 4 — CTA bản quà video | *"Vào nhóm kín"* `[nền tảng — ⑥ chốt]` | *"Vào nhóm Zalo kín"* |
| ⑤ skill 4 — CTA cuối video | *"giữ chỗ buổi hỏi đáp"* `[nền tảng — ⑥ chốt]` | *"nhắn tin cho page để giữ chỗ"* (ManyChat) |
| ⑤ skill 5 — CTA cuối chuỗi email | `[nền tảng — ⑥ chốt]` | *"bấm vào đây giữ chỗ"* — link ManyChat |
| ⑤ skill 6 — CTA giữa và cuối ebook | `[nền tảng — ⑥ chốt]` | *"nhắn tin cho page"* (ManyChat) |
| `templates/ebook.html` — ô `{{CTA}}` | `[nền tảng — ⑥ chốt]` | Điền cùng câu trên |

Nhãn `[thời điểm — ⑥ chốt]` trên hai email vớt **chưa gỡ ở đây** — để bước 5 `chuoi-email-giao-qua` chốt, vì phải biết MailerLite bắn được theo điều kiện nào.

**Không tự sửa file của ⑤.** Đưa bảng này cho anh/chị đối chiếu rồi mới sửa.
