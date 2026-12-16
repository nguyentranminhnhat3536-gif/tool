---
name: viet-bai-tuong-tac
description: Viết nội dung và creative brief cho từng dòng lịch traffic miễn phí, theo ba định dạng bộ ảnh, ảnh đơn và video ngắn. Bước 2 của Agent ⑦ /traffic.
---

# Viết bài tương tác

## Mục tiêu

Biến từng dòng lịch của bước 1 thành **bài đăng được** và **creative brief giao việc được**.

Bước 1 đã chốt dòng nào nói với tệp nào, dùng hook nào, định dạng gì, CTA đi đâu. Bước này chỉ còn hai việc: viết chữ và mô tả hình.

## Đầu vào

- **`07-lich-traffic-free.csv`** — chỉ viết cho dòng có `Trạng thái = ý tưởng`
- **`04-thong-diep.csv`, bộ `ads` đúng tệp** — Headline · Sub · Body, đây là thông điệp gốc
- `02-ma-tran-insight.csv` — nỗi đau gốc rễ và biểu hiện thực tế của tệp
- `kho/ngon-ngu-khach.md` — câu khách nói nguyên văn
- **Từ trigger đã chốt ở ⑥** `kich-ban-messenger` — một từ chung cho mọi bài
- `kho/creative-thang/{slug}/` — creative cũ đúng dự án

## Dựng trên thông điệp ads của ④ — nhưng không được nghe như quảng cáo

| Lấy nguyên | Phải đổi |
|---|---|
| **Lời hứa** và **proof point** — cấm nới rộng | **Câu mở và giọng** |

Ads được phép chào hàng vì người xem biết đó là quảng cáo. Bài free thì không: mở bằng lời chào hàng là người ta lướt qua.

**Mở bằng tình huống hoặc câu khách nói**, nhặt từ `kho/ngon-ngu-khach.md`.

> Bài đọc lên nghe như quảng cáo thì **đổi câu mở, không đổi lời hứa.**

Đây là cùng cơ chế kiểm ngược ④ đã dùng ở bước 4: Headline vượt proof point thì sửa Headline chứ không nới proof point.

## Ba định dạng, ba mức chi tiết

Luật chung của dự án: **dán nguyên văn thì viết đủ chữ, người diễn thì để dàn ý.**

| Định dạng | Chữ | Creative brief |
|---|---|---|
| **Bộ ảnh** | Caption **đủ chữ** | Từng slide: chữ trên ảnh · ý · bố cục. Ghi rõ số slide |
| **Ảnh đơn** | Caption **đủ chữ** | Bố cục · chữ trên ảnh |
| **Video ngắn** | **Hook 3 giây** và **CTA** viết từng chữ · thân **dàn ý theo mốc giây** | Shot list theo mốc giây |

Thoại video để dàn ý vì người quay nói bằng giọng mình; viết hết thành thoại là nghe ra đọc bài ngay — cùng lý do đã ghi ở ⑤ bước 4. Caption thì ngược lại: dán thẳng vào ô đăng nên phải đủ chữ.

## Bộ tương tác cho mỗi bài

Reach của bài free đi theo comment. Bài không ai comment thì tắt sớm, và **từ trigger của ⑥ sống dưới comment** — hỏng khâu này là hỏng đường dẫn sang phễu.

| Phần | Yêu cầu |
|---|---|
| **Câu hỏi cuối bài** | Trả lời được bằng **một câu**. Hỏi về trải nghiệm của họ, không hỏi kiến thức |
| **2–3 comment mồi** | Thả ngay sau khi đăng, để người thật dám comment tiếp. Viết như người kể chuyện mình, không như bot khen |
| **Cách đáp comment** | Đáp bằng một câu hỏi tiếp để kéo thêm lượt · ghi rõ **khi nào nhắc từ trigger** |

**Từ trigger:** mọi CTA comment dùng **đúng một từ chung đã chốt ở ⑥**. Cấm tự đặt từ mới cho từng bài — ⑥ đã chốt inbox không rẽ nhánh, đẻ thêm từ trigger là phá hợp đồng đó.

**Không nhắc trigger trong comment mồi.** Comment mồi để mồi người thật; nhắc trigger ngay là lộ.

## Bảng đầu ra

Mỗi content ID một khối:

```text
Content ID · Tệp · Tầng phễu · Nền tảng · Định dạng
 ├─ Nội dung        (đủ chữ, hoặc hook + CTA + dàn ý — tuỳ định dạng)
 ├─ Creative brief
 ├─ Câu hỏi cuối bài
 ├─ Comment mồi     (2–3)
 ├─ Cách đáp comment
 └─ Truy nguồn      (dòng 04-thong-diep.csv đã dùng · hook gốc của ①)
```

**Truy nguồn là bắt buộc.** Lead về sai tệp thì ⑧ phải lần ngược được bài nào đã nói sai với ai.

Viết xong thì:

- Cập nhật `Trạng thái` ở `07-lich-traffic-free.csv`: `ý tưởng` → `đang làm` hoặc `chờ duyệt`
- Lưu creative brief vào `kho/creative-thang/{slug}/{YYYY-MM}/` kèm nguồn, tệp, hook, content ID và trạng thái `chưa kiểm chứng`

## Kiểm trước khi xuất

- Mọi content ID đều có trong lịch bước 1, không phát sinh bài ngoài lịch
- Lời hứa không vượt proof point của ④
- Câu mở không phải lời chào hàng
- Video có dàn ý theo mốc giây, không có thoại viết sẵn từng câu
- Bộ ảnh ghi đủ số slide và chữ trên từng slide
- Mọi CTA comment dùng đúng một từ trigger của ⑥
- Không bản nào dùng nguyên xi cho hai nền tảng

## Luật cấm

- **Không viết cho dòng không có trong lịch bước 1.** Muốn thêm bài thì quay lại bước 1.
- **Không nới lời hứa quá proof point của ④.**
- **Không tự đặt từ trigger mới.**
- **Không viết thoại video thành từng câu.**
- **Không dùng chung một bản cho nhiều nền tảng** — đổi nhịp, độ dài, khung hình.
- **Comment mồi không được giả làm khách đã mua**, không bịa kết quả, không bịa testimonial.
- **Không tự gọi creative là "thắng".** Chỉ ⑧ được đổi trạng thái sau khi có số thật.
- **Không bịa reach hay engagement.**

## Ví dụ

Lấy hai dòng từ lịch bước 1. Bộ ads của ④ cho tệp *nhân viên sale*:

> **Headline:** *"Học chốt sale bằng cách nghe lại hơn 200 cuộc gọi bán hàng thật"*
> **Sub:** *"Cả ca chốt được lẫn ca trượt"*

### Dòng 1 — `202609-W1-sale-01` · Facebook · Bộ ảnh · TOFU

**Caption — đủ chữ, dán là đăng**

> Khách gật gù cả buổi. Hỏi gì cũng ừ. Đến lúc chốt thì buông đúng một câu: *"để anh suy nghĩ thêm."*
>
> Mình từng nghĩ tại giá. Nghe lại băng ghi âm mới thấy không phải — khách đã nguội từ phút thứ 7, lúc mình mải kể về sản phẩm mà không hỏi lại câu nào.
>
> Trong hơn 200 cuộc gọi bán hàng đã nghe lại, ca trượt hay lặp đúng ba kiểu. Đây là ba kiểu đó 👇

*Câu mở là tình huống, không phải lời chào hàng. Lời hứa vẫn đúng bộ ads: nghe lại cuộc gọi thật, có cả ca trượt — không nới thêm chữ nào.*

**Creative brief — 6 slide**

| Slide | Chữ trên ảnh | Ý · bố cục |
|---|---|---|
| 1 | *"để anh suy nghĩ thêm"* | Chữ lớn giữa khung, nền tối. Không có mặt người |
| 2 | Khách nguội từ phút thứ 7 | Đường kẻ thời gian cuộc gọi, đánh dấu phút 7 |
| 3 | Kiểu 1 — Nói nhiều hơn hỏi | Số lớn bên trái, một dòng mô tả bên phải |
| 4 | Kiểu 2 — Trả lời chê đắt bằng giảm giá | Cùng bố cục slide 3 |
| 5 | Kiểu 3 — Chốt khi khách chưa hỏi giá | Cùng bố cục slide 3 |
| 6 | Gõ `CHOTDON` để nhận 5 ca mổ băng | CTA, nền sáng, chữ đậm |

**Câu hỏi cuối bài:** *"Anh/chị hay tắc ở phút thứ mấy của cuộc gọi?"*

**Comment mồi** *(thả ngay sau khi đăng, không nhắc trigger)*

> *"Kiểu 2 đúng em. Cứ nghe chê đắt là phản xạ giảm luôn, xong về tiếc."*
> *"Em chưa bao giờ nghe lại băng của mình. Nghe chắc xấu hổ lắm."*

**Cách đáp comment:** đáp bằng một câu hỏi tiếp — *"Lần gần nhất giảm giá xong khách có chốt không ạ?"*. **Chỉ nhắc `CHOTDON` khi người đó hỏi xin tài liệu**, không rải trigger vào mọi câu đáp.

**Truy nguồn:** `04-thong-diep.csv` dòng *Tệp A · ads* · hook ① *"Khách nói 'đắt' là bạn đứng hình?"*

### Dòng 2 — `202609-W1-sale-01` · YouTube Short 45 giây

Cùng content ID vì là **bản chuyển thể**, không tính thêm nội dung gốc.

**Hook 3 giây — từng chữ**

> *"Khách nói 'để anh suy nghĩ thêm' — lúc đó đã muộn 30 phút rồi."*

**Thân — dàn ý theo mốc giây**

| Mốc | Nói gì |
|---|---|
| 0:03–0:12 | Kể nhanh ca thật: khách gật cả buổi rồi tắt |
| 0:12–0:30 | Mở băng, chỉ phút thứ 7 — chỗ mình nói liền 4 phút không hỏi câu nào |
| 0:30–0:40 | Ba kiểu trượt hay lặp, mỗi kiểu một câu |

**CTA — từng chữ**

> *"Link trong phần mô tả, mình để 5 ca mổ băng đầy đủ ở đó."*

*YouTube đặt được link nên CTA đi link, không dùng từ trigger — đúng bảng CTA của bước 1.*

**Shot list**

| Mốc | Hình |
|---|---|
| 0:00–0:03 | Cận mặt, nói thẳng vào máy, không nhạc |
| 0:03–0:12 | Giữ cận mặt, phụ đề chạy |
| 0:12–0:30 | Quay màn hình phần mềm ghi âm, con trỏ dừng ở phút 7 |
| 0:30–0:45 | Về cận mặt, chèn ba dòng chữ đè cho ba kiểu |

Thân để dàn ý theo mốc, **không viết sẵn thoại** — người quay tự nói bằng giọng mình.
