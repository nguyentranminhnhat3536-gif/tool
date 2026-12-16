---
name: nhan-dien-doi-thu
description: Nhận diện đối thủ trong ngách và phân nhóm theo tệp khách họ phục vụ, không liệt kê rời rạc. Bước 1 của Agent ③ /doithu.
---

# Nhận diện đối thủ

## Mục tiêu

Phân **nhóm** đối thủ theo **tệp khách mà họ phục vụ**. Danh sách rời rạc là chưa làm việc — bài nghiệm thu số 4 của `KE-HOACH.md` đòi hồ sơ phân nhóm.

Cách chia theo tệp có một cái lợi lớn: **nhóm rỗng chính là phát hiện**. Tệp nào không có đối thủ nào phục vụ tử tế thì đó là GAP lộ ra ngay từ bước 1, không phải đợi tới bước 4.

## Đầu vào

- Sản phẩm/dịch vụ
- **`tep_khach` trong `du-an.json`** — trục để phân nhóm
- Rổ "đã theo dõi" từ `kho/doi-thu-theo-doi.csv`
- `tu_khoa_tru` từ ①, nếu có — biết đối thủ nào đang đánh cùng từ khoá

## Ai được tính là "đối thủ"

**Hiểu hẹp: chỉ những bên bán sản phẩm tương đương.**

Không tính giải pháp thay thế miễn phí (khách tự học YouTube, tự mò mẫm) và không tính "khách không làm gì cả". Những thứ đó có thật và có giữ tiền khách lại, nhưng chúng không có phễu để mổ, không có giá để so, không có điểm yếu để chiếm — nên đưa vào đây chỉ làm loãng bảng.

## Cách làm

### 1. Lấy trục phân nhóm

| Tình huống | Xử lý |
|---|---|
| ② **đã chạy**, `du-an.json` có `tep_khach` | Dùng làm trục phân nhóm |
| ② **chưa chạy** | ③ tự đề xuất tệp tạm dựa trên sản phẩm, gắn nhãn **`[tệp tạm — ② chốt]`**, và nói rõ sẽ phải rà lại sau khi ② chạy |

Chạy ③ trước ② là hợp lệ, nhưng phải trung thực rằng trục đang là tạm.

### 2. Chặng 1 — Agent tự quét

Tìm đối thủ trên **Google** và **YouTube**: ai đang xếp hạng cho từ khoá trụ của ①, ai làm nội dung đều về chủ đề này, ai có landing page bán khoá tương đương.

Mỗi đối thủ tìm được ghi kèm **nguồn phát hiện** — thấy ở đâu.

### 3. Chặng 2 — Bảng phân công cho nguồn bị chặn

Agent không vào được **Facebook Ad Library**, **group Facebook** và **TikTok**. In bảng việc cho anh/chị:

| Nguồn | Tìm gì |
|---|---|
| Facebook Ad Library | Bên nào đang chạy ad cho ngách này — bên chỉ chạy ads mà không làm SEO sẽ không lộ ra ở chặng 1 |
| Group Facebook trong ngách | Tên ai được nhắc đi nhắc lại khi thành viên hỏi nên học ở đâu |
| TikTok | Kênh nào đang làm nội dung cùng chủ đề và kéo được tương tác |

Dừng chờ anh/chị dán vào, rồi gộp. **Bỏ qua thì ghi rõ danh sách còn thiếu bên nào chỉ chạy ads** — đó là điểm mù đã biết, không phải chỗ để đoán bù.

### 4. Xếp từng đối thủ vào tệp họ phục vụ

Nhìn cách họ nói và bán: nội dung nhắm vào ai, giá nhắm vào ai, lời hứa nhắm vào ai.

- Đối thủ phục vụ **nhiều tệp** → xếp vào tệp họ phục vụ **mạnh nhất**, ghi chú các tệp còn lại
- Không xác định được → ghi `chưa rõ tệp`, đừng gán bừa

### 5. Số nhóm và đại diện

**Số nhóm tùy ngách** — có mấy tệp thì có bấy nhiêu nhóm, cộng thêm nhóm `chưa rõ tệp` nếu có.

Mỗi nhóm chọn **một đại diện tiêu biểu** để bước 3 mổ phễu. Tiêu chí chọn: bên **làm bài bản nhất** hoặc **chạy lâu nhất** trong nhóm đó — mổ phễu của bên làm tốt nhất mới học được gì; mổ bên làm ẩu chỉ tốn công.

### 6. Đánh dấu nhóm rỗng

Tệp nào **không có đối thủ nào phục vụ tử tế** thì đánh dấu rõ và **chuyển thẳng cho bước 4** như một ứng viên GAP.

Cẩn thận phân biệt hai thứ:
- **Không ai phục vụ** → có thể là GAP thật
- **Mình chưa tìm ra ai** → chưa phải GAP. Ghi rõ đã tìm ở đâu, và nếu chặng 2 bị bỏ qua thì nói thẳng là chưa đủ cơ sở kết luận

## Đầu ra

Danh sách nhóm, mỗi nhóm gồm:

| Mục | Nội dung |
|---|---|
| Tệp khách | Nhóm này phục vụ tệp nào |
| Đối thủ trong nhóm | Tên, kèm nguồn phát hiện |
| Đại diện tiêu biểu | Chọn ai để bước 3 mổ phễu, và vì sao chọn |

Cộng thêm:
- **Danh sách nhóm rỗng** — tệp chưa có ai phục vụ, chuyển cho bước 4
- **Điểm mù đã biết** — nếu chặng 2 bị bỏ qua, nói rõ đang thiếu nhóm đối thủ chỉ chạy ads

## Luật cấm

- **Không liệt kê rời rạc.** Phải phân nhóm theo tệp.
- **Không bịa tên đối thủ.** Không tìm được thì báo thiếu và nói rõ đã tìm ở đâu.
- **Không kết luận "không ai làm" khi chỉ là mình chưa tìm ra.** Hai thứ khác nhau.
- **Không tính giải pháp thay thế miễn phí** vào danh sách đối thủ.
- **Không gán bừa tệp.** Không rõ thì ghi `chưa rõ tệp`.
- **Không tự chạy tiếp sang bước 2** khi chưa in bảng phân công và chưa hỏi anh/chị.

## Ví dụ

*Khoá học chốt sale*. ② đã chạy, `du-an.json` có hai tệp: **A — nhân viên sale tự đi gặp khách**, **B — trưởng nhóm quản lý đội sale**.

**Nhóm 1 — phục vụ Tệp A**
- Các khoá online bán cho cá nhân, giá 1–3 triệu
- Tìm được 6 bên: 4 qua Google, 2 qua YouTube
- **Đại diện tiêu biểu:** bên làm nội dung đều nhất 2 năm qua, có landing page và chuỗi email rõ ràng — mổ phễu bên này học được nhiều nhất

**Nhóm 2 — phục vụ Tệp B**
- Các bên làm training cho doanh nghiệp, báo giá theo gói
- Tìm được 2 bên, cả hai đều qua Google
- **Đại diện tiêu biểu:** bên có case study công khai kèm số liệu

**Nhóm rỗng:** không có. Nhưng nhóm 2 chỉ có 2 bên so với nhóm 1 có 6 — **tệp B đang ít người phục vụ hơn hẳn**. Chuyển cho bước 4 xem có phải GAP không.

**Điểm mù đã biết:** anh/chị bỏ qua bảng phân công nên chưa quét Ad Library. Những bên **chỉ chạy ads mà không làm SEO hay YouTube** sẽ không có trong danh sách này — chưa đủ cơ sở để kết luận tệp B thật sự thiếu người phục vụ.
