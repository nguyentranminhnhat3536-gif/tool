---
name: phan-tang-phieu
description: Quy nhãn ý định của bước 2 thành tầng phễu TOFU/MOFU/BOFU, rà lại theo loại nội dung phải làm, rồi soát tỷ lệ ba tầng. Bước 3 của Agent ① /tukhoa, có một lần dừng hỏi khi cần.
---

# Phân tầng phễu

## Mục tiêu

Ba việc, việc 2 và 3 mới là việc thật:

1. **Quy nhãn ý định thành tầng phễu** — cơ học, nhanh
2. **Rà lại xem tầng có khớp loại nội dung phải làm không** — bắt các ca skill 2 gán lệch
3. **Soát tỷ lệ ba tầng và cảnh báo khi phễu hụt tầng**

Việc 3 quan trọng vì đây là lỗi nhìn bảng không thấy. Bảng toàn TOFU thì kéo được người lạ nhưng không ai mua. Bảng toàn BOFU thì bán được cho người sẵn sàng, nhưng không ai mới vào phễu, cạn nguồn sau vài tuần. Cả hai trường hợp bảng đều trông đẹp nếu chỉ nhìn từng dòng.

## Đầu vào

- Bảng từ khoá đã có nhãn ý định, từ bước 2

## Cách làm

### 1. Quy nhãn thành tầng — ánh xạ một-một

| Nhãn ý định (bước 2) | Tầng | Nội dung phải làm cho người gõ từ này |
|---|---|---|
| `đang tìm hiểu` | **TOFU** | Bài chia sẻ kiến thức, kéo người lạ vào |
| `đang so sánh` | **MOFU** | Bài so sánh, case study, review |
| `muốn mua ngay` | **BOFU** | Bài bán hàng, ưu đãi, bảng giá |

Ba tầng định nghĩa theo **loại nội dung phải làm**, không theo mức nhận thức hay khoảng cách thời gian tới lúc mua. Giữ đúng định nghĩa này vì ⑦ `/traffic` sẽ dùng nó để lên lịch nội dung — tầng nào thì viết kiểu bài nấy.

### 2. Rà lại theo loại nội dung

Bước 2 gán nhãn bằng **dấu hiệu chữ trong từ khoá**. Bước này định nghĩa tầng bằng **loại nội dung phải làm**. Hai cách nhìn khác nhau nên sẽ có lúc lệch — và đây là chỗ bắt chúng.

Với mỗi từ khoá, hỏi đúng một câu:

> **Phải làm loại nội dung nào cho người gõ từ này?**

Câu trả lời khớp với tầng vừa quy ở mục 1 thì thôi. Lệch thì đưa vào **danh sách đề nghị đổi tầng**, ghi rõ lý do.

Ví dụ điển hình: *"có nên học tiếng anh online hay offline"*. Chữ "có nên" khớp bảng dấu hiệu của bước 2 nên được gán `đang tìm hiểu` → TOFU. Nhưng nội dung phải làm cho người này rõ ràng là **bài so sánh hai lựa chọn** → đáng lẽ MOFU.

**Không tự đổi.** Chỉ lập danh sách, chờ duyệt ở mục 5.

Rà cho cẩn thận nhưng đừng bắt lỗi bừa — chỉ nêu khi thật sự lệch, không nêu mọi từ chỉ để trông chăm chỉ. Danh sách dài vô lý sẽ khiến anh/chị duyệt cho xong thay vì đọc kỹ.

### 3. Đếm số từ mỗi tầng — ba mức

| Mức | Dùng để |
|---|---|
| **Cả bảng** | Nhìn tổng thể phễu |
| **Từng tệp khách** | Cả bảng đủ ba tầng nhưng một tệp chỉ có TOFU thì tệp đó vẫn là phễu hỏng |
| **Từng nỗi đau** | Chỉ để anh/chị nhìn. **Không cảnh báo ở mức này** |

Lý do mức nỗi đau không cảnh báo: một nỗi đau đơn lẻ hiếm khi trải đủ cả ba ý định. Bật cảnh báo ở đó sẽ nổ hàng loạt cảnh báo vụn, làm chìm mất những cảnh báo thật ở mức tệp.

### 4. Bật cảnh báo — chỉ ở mức cả bảng và tệp

Xét theo thứ tự, gặp điều kiện nào trước thì dừng ở đó:

| Điều kiện | Cảnh báo |
|---|---|
| Có **dưới 10 từ** | *"quá mỏng để đánh giá tỷ lệ"* — **không xét %**, vì mẫu quá nhỏ thì tỷ lệ vô nghĩa. Vấn đề thật là thiếu từ, không phải lệch tầng |
| Một tầng có **0 từ** | Phễu đứt hẳn một khúc |
| Một tầng chiếm **trên 70%** (chỉ xét khi có từ 10 từ trở lên) | Phễu dồn cục một chỗ |

Mỗi cảnh báo phải nói đủ ba thứ, không được nói chung chung:

> **Thiếu BOFU ở tệp A.** Tệp này có 14 từ TOFU, 5 từ MOFU, 0 từ BOFU.
> Hậu quả: kéo được người đọc nhưng không có từ khoá nào bắt được người đang muốn xuống tiền.
> Sửa: quay lại bước 1, gom thêm ở nỗi đau *{tên nỗi đau}* với các lớp seed hướng giá cả, địa điểm, đăng ký.

**Không ép tỷ lệ chuẩn nào.** Không có con số vàng kiểu 50/30/20. Chỉ báo khi lệch hẳn, lệch nhẹ là bình thường — mỗi ngách một khác.

### 5. Một lần dừng, và chỉ khi có việc

Gom hết những thứ cần anh/chị quyết vào **đúng một lần hỏi**:

- Danh sách đề nghị đổi tầng từ mục 2
- Danh sách cảnh báo thiếu tầng từ mục 4, kèm câu hỏi có muốn quay lại bước 1 gom thêm không

**Không có đề nghị nào và không có cảnh báo nào** thì **chạy thẳng sang bước 4**, chỉ nói một câu *"ba tầng cân, không có gì cần hỏi"*. Không bịa ra việc để hỏi.

Cả vòng `/tukhoa` đã dừng ở bước 1 và bước 2 rồi. Bước này dừng nhiều nhất một lần nữa, và chỉ khi thật sự có việc.

### 6. Đổi tầng sau khi được duyệt

Anh/chị duyệt cái nào thì đổi cái đó. **Giữ nguyên nhãn ý định gốc của bước 2**, nối thêm dấu vết vào cột `Ghi chú`:

```
… · ý định: đang tìm hiểu → đổi tầng sang MOFU vì đây là bài so sánh
```

Giữ nhãn gốc để vòng sau còn biết bảng dấu hiệu chữ của bước 2 hay gán sai ở chỗ nào. Xoá nhãn gốc đi là mất luôn manh mối đó.

## Đầu ra

1. Bảng từ khoá của bước 2, thêm cột tầng phễu cho mỗi từ
2. **Bảng đếm ba mức:**

```
Cả bảng:            TOFU 18 (45%) · MOFU 14 (35%) · BOFU 8 (20%)

Tệp A:              TOFU 14 (74%) · MOFU  5 (26%) · BOFU 0 (0%)   ← cảnh báo
  · nỗi đau A1:     TOFU  8        · MOFU  2       · BOFU 0
  · nỗi đau A2:     TOFU  6        · MOFU  3       · BOFU 0

Tệp B:              TOFU  4 (19%) · MOFU  9 (43%) · BOFU 8 (38%)
  · nỗi đau B1:     TOFU  4        · MOFU  9       · BOFU 8
```

Mức nỗi đau chỉ hiện số, không hiện phần trăm và không có cảnh báo.

3. **Danh sách đề nghị đổi tầng**, mỗi dòng: từ khoá · tầng hiện tại → tầng đề nghị · lý do
4. **Danh sách cảnh báo**, mỗi cảnh báo đủ ba phần: lệch ở đâu · hậu quả · sửa thế nào

## Luật cấm

- **Không tự đổi tầng khi chưa được duyệt.** Chỉ lập danh sách đề nghị.
- **Không cảnh báo và không hỏi ở mức nỗi đau.** Mức đó chỉ hiển số.
- **Không xoá nhãn ý định gốc** khi đổi tầng. Giữ nhãn, nối dấu vết vào sau.
- **Không bịa thêm từ khoá để lấp tầng đang thiếu.** Báo thiếu và chỉ rõ quay lại bước 1 gom ở nỗi đau nào. Tự độn từ vào cho bảng đẹp là phá luôn cả bước 1 lẫn bước 4.
- **Một từ khoá chỉ thuộc một tầng.** Không gắn hai nhãn.
- **Không ép tỷ lệ chuẩn.** Chỉ cảnh báo ba trường hợp đã nêu ở mục 4.
- **Không dừng hỏi khi không có việc.** Bảng sạch thì chạy thẳng.

## Ví dụ

Sản phẩm *khoá học tiếng Anh giao tiếp cho người đi làm*, bảng 40 từ.

**Rà lại ở mục 2:**

| Từ khoá | Nhãn bước 2 | Tầng quy ra | Nội dung phải làm | Kết luận |
|---|---|---|---|---|
| tại sao học tiếng anh mãi không nói được | đang tìm hiểu | TOFU | Bài chia sẻ kiến thức | Khớp |
| học phí khoá giao tiếp cho người đi làm | muốn mua ngay | BOFU | Bảng giá, ưu đãi | Khớp |
| **có nên học tiếng anh online hay offline** | đang tìm hiểu | TOFU | **Bài so sánh hai lựa chọn** | **Lệch → đề nghị MOFU** |

Từ thứ ba vào danh sách đề nghị. Chữ "có nên" khiến bước 2 xếp nó vào `đang tìm hiểu`, nhưng người gõ câu này đang cân nhắc giữa hai phương án — nội dung phải làm cho họ là bài so sánh.

**Gộp vào một lần hỏi:**

> Có 1 từ đề nghị đổi tầng và 1 cảnh báo thiếu tầng, anh/chị xem giúp:
>
> **Đổi tầng:** *có nên học tiếng anh online hay offline* — TOFU → MOFU, vì nội dung phải làm là bài so sánh chứ không phải bài chia sẻ kiến thức.
>
> **Thiếu BOFU ở tệp A** (14 TOFU · 5 MOFU · 0 BOFU). Hậu quả: không có từ nào bắt được người đang muốn xuống tiền. Anh/chị có muốn quay lại bước 1 gom thêm ở nỗi đau *sợ nói sai trước mặt sếp* không?

Duyệt xong, `Ghi chú` của từ đó thành:

```
Google: vừa · YouTube: thấp · FB: chưa có · TikTok: chưa có · xu hướng: đi ngang · ý định: đang tìm hiểu → đổi tầng sang MOFU vì đây là bài so sánh
```
