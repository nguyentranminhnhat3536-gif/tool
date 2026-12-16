---
name: ho-so-doi-thu
description: Lập hồ sơ từng nhóm đối thủ và đo điểm yếu bằng cách đối chiếu từ khoá vấn đề của khách với thứ đối thủ thật sự giải quyết. Bước 2 của Agent ③ /doithu.
---

# Hồ sơ đối thủ

## Mục tiêu

Mỗi nhóm đối thủ một hồ sơ: **Nhóm · Đại diện · Định vị & Giá · Điểm mạnh · Điểm yếu**.

Phần khó nhất là **điểm yếu**. Đây là chỗ dễ trượt nhất của cả Agent ③: rất dễ viết ra thứ nghe hả dạ mà không quan sát được — *"nội dung chán"*, *"làm không chuyên nghiệp"* — rồi ④ dựng USP lên trên một điểm yếu tưởng tượng.

Nên skill này đo điểm yếu bằng một cách **có bằng chứng**: đối chiếu **từ khoá nói về vấn đề của khách** với **thứ đối thủ thật sự giải quyết**.

## Đầu vào

- Các nhóm đối thủ và đại diện tiêu biểu, từ bước 1
- **Danh sách vấn đề của khách** — nguồn theo thứ tự ưu tiên ở mục dưới
- Rổ "đã theo dõi" từ `kho/doi-thu-theo-doi.csv`

### Danh sách vấn đề lấy ở đâu

| Thứ tự ưu tiên | Nguồn | Độ mạnh |
|---|---|---|
| 1 | **Từ khoá của ①** (`du-an.json` → `tu_khoa_tru`, `01-tu-khoa.csv`) | Mạnh nhất — có số liệu chứng minh cầu thật |
| 2 | Ma trận insight của ② | Khá — có nỗi đau nhưng chưa có số cầu |
| 3 | ③ tự liệt kê | Yếu — **phải đánh dấu `[suy đoán — chưa có bằng chứng cầu]`** |

Dùng nguồn 3 thì nói thẳng với anh/chị rằng điểm yếu tìm ra sẽ yếu theo, và chạy ① sẽ làm nó chắc hơn.

## Hai loại điểm yếu

Phân biệt rõ, vì hai loại có **độ dễ chiếm khác hẳn nhau** — bước 4 sẽ dùng để xếp ưu tiên GAP.

| Loại | Nghĩa là | Độ dễ chiếm |
|---|---|---|
| **Bỏ trống** | Từ khoá chứng minh vấn đề có cầu thật, nhưng đối thủ **không nói gì** về nó | **Dễ hơn** — chưa ai đứng ở chỗ đó |
| **Đụng hời hợt** | Đối thủ **có** bài, video chứa từ khoá đó, thậm chí đang xếp hạng cho nó — nhưng nội dung nông, khách xem xong vẫn tắc | **Khó hơn** — họ đã có vị trí, mình phải làm tốt hơn hẳn mới chiếm được |

Ghi rõ loại cho từng điểm yếu, không gộp chung.

## Bốn nguồn bằng chứng

| Nguồn | Ai làm | Dùng cho loại nào |
|---|---|---|
| **Nội dung công khai** — landing, mục lục khoá, bài viết, video | Agent tự đọc | Cả hai |
| **Sự vắng mặt** — đọc hết mà không thấy nhắc tới | Agent tự đọc | Bỏ trống |
| **Comment khách chê** dưới bài của họ | Anh/chị dán vào | Đụng hời hợt |
| **Đi hết phễu họ** — đăng ký nhận quà, đọc chuỗi email | **Bước 3 làm** | Cả hai |

Nguồn thứ tư **không làm ở bước này**. Thấy cần thì ghi `[chờ bước 3]` rồi để bước 3 `mo-phieu-doi-thu` xác nhận — làm ở đây là trùng việc.

## Cách làm

### 1. Lập danh sách vấn đề

Theo thứ tự ưu tiên ở trên. Mỗi vấn đề ghi kèm nguồn và, nếu có, số liệu cầu từ ①.

### 2. Với mỗi nhóm, soi đại diện tiêu biểu

Bước 1 đã chọn sẵn một đại diện cho mỗi nhóm. Đọc nội dung công khai của đại diện đó: landing page, mục lục khoá học, tiêu đề bài viết và video, lời hứa họ đưa ra.

### 3. Đối chiếu từng vấn đề

Với mỗi vấn đề trong danh sách, hỏi: **đối thủ này có giải quyết nó không?**

| Kết quả | Ghi là |
|---|---|
| Có nói và giải quyết ra hồn | Không phải điểm yếu — ghi vào **Điểm mạnh** |
| **Không nói gì** | Điểm yếu loại **bỏ trống** |
| Có nói nhưng nông | Điểm yếu loại **đụng hời hợt** |
| Không đủ dữ liệu để kết luận | `[chờ bước 3]` |

### 4. Ghi bằng chứng cho từng điểm yếu

Mỗi điểm yếu **bắt buộc** kèm bằng chứng cụ thể — đọc ở đâu, thấy gì, hoặc không thấy gì.

> *"Mục lục khoá 12 bài, không bài nào nhắc tới xử lý phản đối về giá"* là bằng chứng.
> *"Khoá này chắc không dạy sâu"* không phải bằng chứng.

### 5. Điền năm mục hồ sơ

**Định vị & Giá:** giá không công khai thì ghi **"chưa rõ giá"**. Không đoán, không suy từ đối thủ khác.

**Điểm mạnh:** ghi thật. Đối thủ mạnh chỗ nào thì đó là chỗ mình không nên đâm đầu vào.

## Đầu ra

1. **Hồ sơ từng nhóm** — đủ năm mục
2. **Bảng điểm yếu** — mỗi dòng: vấn đề · loại điểm yếu · bằng chứng · nguồn của vấn đề
3. **Mục `[chờ bước 3]`** — những chỗ chưa đủ dữ liệu, chuyển sang bước mổ phễu
4. Xuất `03-ho-so-doi-thu.csv` bám bố cục `templates/ho-so-doi-thu.csv`

## Luật cấm

- **Mọi điểm yếu phải kèm bằng chứng và loại.** Không có bằng chứng thì không được gọi là điểm yếu.
- **Không viết điểm yếu cảm tính** kiểu *"nội dung chán"*, *"làm không chuyên nghiệp"*, *"giá chát"*. Đó là ý kiến, không phải quan sát.
- **Không bịa giá.** Chưa rõ thì ghi *"chưa rõ giá"*.
- **Không tự đi hết phễu đối thủ ở bước này.** Ghi `[chờ bước 3]`.
- **Vấn đề do ③ tự liệt kê phải đánh dấu `[suy đoán — chưa có bằng chứng cầu]`.**
- **Không kết luận "đối thủ bỏ trống" khi chưa đọc hết** nội dung công khai của họ. Chưa đọc hết khác với họ không có.

## Ví dụ

*Khoá học chốt sale*. Nhóm 1 phục vụ Tệp A, đại diện tiêu biểu là bên X.

**Danh sách vấn đề** (nguồn: từ khoá của ①)
- *khách chê đắt không biết đáp sao* — cầu cao
- *gọi mãi khách không nghe máy* — cầu vừa
- *cách theo đuổi khách sau lần gặp đầu* — cầu vừa

**Hồ sơ nhóm 1**

| Mục | Nội dung |
|---|---|
| Nhóm | Khoá online bán cho cá nhân, phục vụ Tệp A |
| Đại diện | Bên X |
| Định vị & Giá | Dạy quy trình bán hàng bài bản cho người mới · 1.990.000đ |
| Điểm mạnh | Mục lục rõ ràng, có lộ trình 12 bài; nhiều review học viên công khai |

**Bảng điểm yếu**

| Vấn đề | Loại | Bằng chứng |
|---|---|---|
| Khách chê đắt không biết đáp sao | **Bỏ trống** | Mục lục 12 bài công khai, không bài nào nhắc tới xử lý phản đối về giá. Landing cũng không đề cập |
| Gọi mãi khách không nghe máy | **Đụng hời hợt** | Có bài blog tiêu đề *"5 mẹo gọi điện cho khách"*, nội dung là mẹo chung chung kiểu gọi đúng giờ, không có kịch bản câu chữ |
| Cách theo đuổi khách sau lần gặp đầu | `[chờ bước 3]` | Landing có nhắc "chăm sóc sau bán" nhưng không rõ nội dung — phải vào phễu mới biết |

**Đọc bảng này ra gì:** vấn đề đầu là chỗ **dễ chiếm nhất** — cầu cao mà đối thủ mạnh nhất nhóm không đụng tới. Vấn đề thứ hai khó hơn vì họ đã có bài xếp hạng, muốn chiếm phải làm hẳn bộ kịch bản câu chữ chứ không thể viết mẹo chung chung như họ.
