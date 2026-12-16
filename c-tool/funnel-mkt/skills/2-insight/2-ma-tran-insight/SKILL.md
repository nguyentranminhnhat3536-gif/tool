---
name: ma-tran-insight
description: Dựng ma trận insight 5 hàng cho từng tệp khách, đào nỗi đau gốc rễ bằng kỹ thuật ba lớp. Bước 2 của Agent ② /insight, là thứ ④ /usp và ⑥ /phanphoi sẽ đọc.
---

# Ma trận insight

## Mục tiêu

Mỗi tệp một cột, đủ **5 hàng**:

| Hàng | Trả lời |
|---|---|
| **Nỗi đau gốc rễ** | Cái đau thật nằm dưới, không phải cái khách kêu ra |
| **Biểu hiện thực tế** | Cái đau đó lộ ra ngoài đời trông như thế nào |
| **Desired Outcomes** | Khách muốn đời mình khác đi ra sao |
| **Hướng thông điệp** | Nói gì với tệp này |
| **Quà tương ứng** | Tặng gì thì tệp này chịu để lại thông tin |

Đây là trái tim của Agent ②. ④ `/usp` đọc ma trận này để chốt USP, ⑥ `/phanphoi` đọc để viết landing. Sai ở đây thì hai agent đó sai theo mà không tự biết.

## Đầu vào

- Các tệp khách đã chốt ở bước 1
- **`noi_dau` mà ① đã ghi trong `du-an/{slug}/du-an.json`** — đây là nguyên liệu cho hàng *Biểu hiện thực tế*
- Rổ "câu khách nói thật" từ `kho/ngon-ngu-khach.md`

## Kỹ thuật đào ba lớp

Phần quan trọng nhất của skill này. Chép lại lời khách than rồi gọi đó là nỗi đau gốc rễ là **chưa làm việc**.

| Lớp | Hỏi gì | Ví dụ |
|---|---|---|
| **1 — Kêu gì** | Câu khách nói ra miệng | *"học mãi không nói được tiếng Anh"* |
| **2 — Sợ gì** | Nỗi sợ thật đằng sau câu đó | sợ bị đánh giá là kém trong cuộc họp |
| **3 — Muốn ai nhìn mình thế nào** | Hình ảnh họ muốn người khác thấy | muốn được xem là người chuyên nghiệp, ngang hàng với đồng nghiệp |

**Gốc rễ gần như luôn nằm ở lớp 2 hoặc lớp 3.** Lớp 1 là triệu chứng, không phải bệnh.

Cách kiểm nhanh: nếu giải quyết xong cái đang ghi ở ô gốc rễ mà khách vẫn còn khó chịu, thì đó chưa phải gốc rễ.

## Cách làm

### 1. Lấy nỗi đau của ① làm hàng "Biểu hiện thực tế"

Đọc `du-an.json`, lấy `noi_dau` của từng tệp, điền thẳng vào hàng **Biểu hiện thực tế**.

① đề xuất nhanh những nỗi đau này để có cái mà gom từ khoá — chúng là thứ **lộ ra ngoài**, đúng bản chất của hàng này. Không phủ định ①, cũng không đem chúng lên hàng gốc rễ.

① chưa chạy → tự liệt kê biểu hiện từ hiểu biết về tệp, đánh dấu là suy đoán.

### 2. Đào ba lớp cho từng tệp

Từ các biểu hiện ở bước 1, đi xuống lớp 2 rồi lớp 3.

### 3. Chốt MỘT gốc rễ duy nhất mỗi tệp

Nhiều biểu hiện khác nhau thường chỉ mọc từ một gốc. Ép chốt một để thông điệp không loãng.

**Đào không ra một gốc chung** cho các biểu hiện của một tệp → đó là tín hiệu **có thể đây là hai tệp**. Báo rõ và đề nghị quay lại skill 1, đừng cố nhét vào một ô.

### 4. Desired Outcomes — lật ngược gốc rễ

Gốc rễ là cái họ sợ; Desired Outcome là cái họ muốn thay vào đó. Viết bằng ngôn ngữ đời sống của khách, không phải ngôn ngữ tính năng sản phẩm.

### 5. Hướng thông điệp — hướng kèm mẫu cụ thể

Ghi hướng nói, rồi viết luôn **một hai câu mẫu**.

Mọi câu mẫu phải gắn nhãn:

```
[mẫu gợi ý — ④/⑤ có quyền thay]
```

### 6. Quà tương ứng — hướng kèm tên quà cụ thể

Tương tự: ghi loại quà hợp tệp này, kèm **tên quà cụ thể**, cũng gắn nhãn tạm.

> **Vì sao phải có nhãn tạm.** ④ `he-thong-thong-diep` và ⑤ `chon-dinh-dang-qua` mới là hai skill chịu trách nhiệm về thông điệp và quà. Phần ② viết ra ở đây là **nguyên liệu để hai agent đó dùng**, không phải quyết định đã chốt. Không có nhãn thì ④ và ⑤ hoặc phải cãi lại ②, hoặc chỉ đóng dấu cho qua — cả hai đều hỏng.

### 7. Xuất theo template

`02-ma-tran-insight.csv` bám đúng bố cục `templates/ma-tran-insight.csv`: cột đầu là tên hàng, mỗi tệp một cột.

## Đầu ra

- Ma trận đầy đủ, **mỗi tệp một cột, đủ 5 hàng**
- Với mỗi tệp, kèm **vết đào ba lớp** để anh/chị soi được vì sao ra gốc rễ đó
- Đánh dấu rõ câu nào lấy nguyên văn từ kho, câu nào là suy đoán
- Nếu có tệp nào đào không ra một gốc chung: nêu rõ và đề nghị quay lại skill 1

## Luật cấm

- **Không dừng ở lớp 1 rồi gọi đó là gốc rễ.** Chép lại lời than là chưa làm việc.
- **Không ghi nhiều gốc rễ cho một tệp.** Đào không ra một gốc chung thì báo có thể là hai tệp.
- **Mẫu thông điệp và tên quà phải gắn nhãn tạm.** Không được viết như đã chốt.
- **Mỗi tệp một cột, không gộp.** Luật xuyên suốt cả hệ thống.
- **Câu lấy từ kho thì ghi rõ là câu thật; câu tự suy thì đánh dấu suy đoán.** Không trộn lẫn.
- **Desired Outcomes viết bằng ngôn ngữ khách**, không phải danh sách tính năng.

## Ví dụ

Sản phẩm *khoá học chốt sale cho người bán hàng*, hai tệp đã chốt ở bước 1.

### Tệp A — Nhân viên sale tự đi gặp khách

**Vết đào ba lớp:**

| Lớp | Nội dung |
|---|---|
| 1 — Kêu gì | *"khách chê đắt không biết đáp sao"* · *"gọi mãi khách không nghe máy"* |
| 2 — Sợ gì | Sợ phải hạ giá mới bán được, mà hạ giá là tự thừa nhận hàng mình không đáng tiền |
| 3 — Muốn ai nhìn mình thế nào | Muốn khách xem mình là người tư vấn đáng tin, không phải người đi chào hàng |

| Hàng | Nội dung |
|---|---|
| **Nỗi đau gốc rễ** | Sợ bị nhìn như người đi năn nỉ bán hàng, chứ không phải người tư vấn có giá trị |
| **Biểu hiện thực tế** | Khách chê đắt không biết đáp sao · Gọi mãi khách không nghe máy *(lấy từ `noi_dau` của ①)* |
| **Desired Outcomes** | Khách chủ động hỏi mua, mình không phải hạ giá để chốt được đơn |
| **Hướng thông điệp** | Nói bằng ngôn ngữ tình huống cụ thể, tránh lý thuyết bán hàng. Mẫu: *"Khách chê đắt không phải vì giá — mà vì chưa thấy cái họ mất khi không mua."* `[mẫu gợi ý — ④/⑤ có quyền thay]` |
| **Quà tương ứng** | Bộ kịch bản dùng ngay, không phải khoá học dài. Tên: *"10 câu đáp khi khách chê đắt"* `[mẫu gợi ý — ④/⑤ có quyền thay]` |

### Tệp B — Trưởng nhóm quản lý đội sale

| Hàng | Nội dung |
|---|---|
| **Nỗi đau gốc rễ** | Sợ bị cấp trên nhìn nhận là quản lý không nhân bản được kết quả của chính mình |
| **Biểu hiện thực tế** | Đội không lên số · Training mãi không vào *(lấy từ `noi_dau` của ①)* |
| **Desired Outcomes** | Đội tự chạy được, mình không phải đi chốt hộ từng đơn |
| **Hướng thông điệp** | Ngôn ngữ hệ thống và con số, không phải mẹo bán hàng lẻ. Mẫu: *"Đội không lên số không phải vì thiếu động lực — vì chưa ai viết ra cách anh/chị đang bán."* `[mẫu gợi ý — ④/⑤ có quyền thay]` |
| **Quà tương ứng** | Khung có thể áp dụng cho cả đội. Tên: *"Khung training 4 tuần cho đội sale mới"* `[mẫu gợi ý — ④/⑤ có quyền thay]` |

**Chú ý hai gốc rễ này khác nhau ở đâu:** cả hai đều là nỗi sợ về hình ảnh bản thân, nhưng tệp A sợ trong mắt **khách hàng**, tệp B sợ trong mắt **cấp trên**. Khác người nhìn thì khác thông điệp, khác quà — đó là lý do chúng phải là hai cột riêng.
