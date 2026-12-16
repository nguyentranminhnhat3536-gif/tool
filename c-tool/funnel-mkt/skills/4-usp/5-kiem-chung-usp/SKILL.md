---
name: kiem-chung-usp
description: Thiết kế phép test rẻ để kiểm USP trước khi dồn tiền, dùng ngưỡng không dính tiền. Bước 5 và là bước cuối của Agent ④ /usp.
---

# Kiểm chứng USP

## Mục tiêu

Thiết kế **phép test rẻ** để biết USP có đứng được không, **trước khi** dồn tiền chạy ads.

Theo `KE-HOACH.md`: **1 bài tương tác + 3 mẫu ads**, kèm ngưỡng đạt / không đạt rõ ràng.

Không có ngưỡng thì test xong vẫn không biết đạt hay trượt — và người ta sẽ tự thuyết phục mình rằng nó đạt.

**Skill này thiết kế test, không chạy test.** Anh/chị chạy thật rồi mang số về.

## Ngưỡng ở đây không đụng tới tiền

`KE-HOACH.md` mục 9 ghi rõ *"dự toán tài chính nằm trong ⑧ vì nó sinh ra ngưỡng CPL"*. Nên ④ **không** đặt ngưỡng CPL hay bất kỳ chỉ số chi phí nào.

Điều này hợp lý cả về logic: **CPL đo hiệu quả chi phí, còn kiểm chứng USP là đo độ cộng hưởng và độ chính xác** — thông điệp có bắt đúng người và có khiến họ tin không. Hai thứ khác nhau, và thứ hai phải đạt trước thì đo thứ nhất mới có nghĩa.

## Đầu vào

- **USP đã chốt · câu định vị · 3 proof point · hệ thống thông điệp** từ các bước trước
- **`kho/benchmark-cua-minh.csv`** — số thật của chính mình, nếu đã có
- **`kho/usp-da-kiem-chung.md`** — USP vòng trước trượt ở ngưỡng nào

## Thiết kế test

| Thành phần | Nội dung |
|---|---|
| **1 bài tương tác** | Đăng tự nhiên, dùng câu định vị làm gốc. Không chạy tiền |
| **3 mẫu ads** | Mỗi mẫu một bộ thông điệp từ bước 4 — thường là mẫu tệp A, mẫu tệp B, và một biến thể của tệp mạnh hơn |

## Bốn chỉ số — không cái nào dính tiền

| Chỉ số | Đo cái gì | Cách đọc |
|---|---|---|
| **Engagement · save · share** | Người ta có dừng lại không | **Save và share mạnh hơn like** — chúng là tín hiệu *"cái này dành cho tôi"*, còn like chỉ là lịch sự |
| **Tỷ lệ đúng tệp** | USP có kéo đúng người không | Trong số người comment và inbox, bao nhiêu đúng nghề mình nhắm |
| **CTR của 3 mẫu ads** | Thông điệp nào hợp hơn | Đo **độ hợp**, không đo chi phí |
| **Ngôn ngữ lan** | USP đã dính chưa | **Đếm comment dùng lại cụm từ trong câu định vị.** Khách nhắc lại chữ của mình là dấu hiệu mạnh nhất |

## Ngưỡng — đặt theo vòng

### Vòng 1: so tương đối

Kho còn rỗng nên **mọi ngưỡng tuyệt đối đều là số bịa**. Thay vào đó so những thứ có thật trong tay:

- **Ba mẫu ads với nhau** — mẫu nào CTR cao hơn hẳn thì thông điệp đó cộng hưởng hơn
- **Bài USP với bài thường của chính mình** — nếu trang đã có lịch sử đăng bài

Chưa có gì để so thì **nói thẳng**: *"chỉ so được nội bộ ba mẫu, chưa biết so với thị trường thế nào"*. Đừng mượn số ngành để giả vờ có chuẩn.

### Vòng 2 trở đi: ngưỡng tuyệt đối

Khi `kho/benchmark-cua-minh.csv` đã có số thật của chính mình thì dùng nó làm chuẩn. Đúng tinh thần bánh đà — vòng sau đo chắc hơn vòng trước.

## Trượt thì bắn về đâu

Không nói *"làm lại"*. Mỗi triệu chứng chỉ **đích danh một bước**:

| Triệu chứng | Nghĩa là | Bắn về |
|---|---|---|
| Cả 3 mẫu đều ít tương tác | Thông điệp không bắt được ai | **Bước 4** — sửa Headline · Sub · Body |
| Đông nhưng **sai tệp** | USP kéo nhầm người | **Bước 2** — chọn lại USP. Cả 5 ứng viên đều lệch tệp thì về **bước 1** |
| Có tương tác nhưng người ta hỏi *"thật không"* | Proof point chưa đủ chắc | **Bước 3** — tìm bằng chứng cứng hơn |
| CTR ads thấp nhưng bài tự nhiên lại tốt | Riêng thông điệp ads sai | **Bước 4**, chỉ phần ads |
| Không ai nhắc lại chữ trong USP | USP chưa dính | **Bước 2** — cân nhắc ứng viên hạng nhì |

## Ngân sách và quy mô mẫu

**Ngân sách là địa phận của ⑧.** ④ chỉ đề xuất tạm, gắn nhãn:

```
[nháp — ⑧ chốt]
```

Thứ ④ **được** nói mà không giẫm chân ai: **quy mô mẫu tối thiểu** — cần bao nhiêu lượt tiếp cận thì kết quả mới đáng tin. Mẫu quá nhỏ thì chênh lệch CTR giữa ba mẫu chỉ là nhiễu, đọc ra kết luận là tự lừa mình.

## Đầu ra

1. **Bản thiết kế test** — 1 bài tương tác + 3 mẫu ads, mỗi mẫu dùng bộ thông điệp nào
2. **Bốn chỉ số cần thu** — ghi rõ đo bằng cách nào
3. **Ngưỡng** — vòng 1 ghi rõ là so tương đối và so với cái gì; vòng 2+ ghi ngưỡng tuyệt đối lấy từ kho
4. **Bảng bắn về theo triệu chứng**
5. **Quy mô mẫu tối thiểu**, và ngân sách đề xuất kèm nhãn `[nháp — ⑧ chốt]`

## Luật cấm

- **Không đặt ngưỡng CPL hay bất kỳ chỉ số dính tiền nào** làm ngưỡng đạt/trượt. CPL thuộc ⑧.
- **Không đặt ngưỡng sau khi đã thấy kết quả.** Ngưỡng phải viết ra trước khi chạy — nếu không thì kết quả nào cũng sẽ được coi là đạt.
- **Không đặt ngưỡng tuyệt đối ở vòng 1** khi kho còn rỗng. Số đó là số bịa.
- **Không mượn benchmark ngành** để giả vờ có chuẩn.
- **Trượt thì phải chỉ đích danh bước nào.** Cấm nói *"làm lại"* hay *"cần cải thiện"*.
- **Không kết luận từ mẫu quá nhỏ.** Chênh lệch trên mẫu nhỏ là nhiễu.

## Ví dụ

*Khoá học chốt sale*. USP đã chốt: **"Học chốt sale bằng cách nghe lại hơn 200 cuộc gọi bán hàng thật."** Vòng 1, kho rỗng.

### Thiết kế test

| Thành phần | Dùng bộ thông điệp nào |
|---|---|
| Bài tương tác | Câu định vị + proof point bản ghi cuộc gọi |
| Mẫu ads 1 | Bộ tệp A — *"Nghe lại 200 cuộc gọi chốt sale thật"* |
| Mẫu ads 2 | Bộ tệp B — *"Đội không lên số vì chưa ai viết ra cách anh/chị đang bán"* |
| Mẫu ads 3 | Biến thể tệp A, đổi Headline sang câu hỏi khoét đau |

**Ngưỡng vòng 1:** so ba mẫu với nhau; so bài USP với bài thường của trang.
**Quy mô mẫu tối thiểu:** mỗi mẫu ads cần đủ lượt tiếp cận để chênh lệch CTR không còn là nhiễu.
**Ngân sách:** `[nháp — ⑧ chốt]`

### Số mang về

| Chỉ số | Kết quả |
|---|---|
| Bài tương tác | Engagement 6,2% · 14 save · 3 share — cao hơn hẳn bài thường của trang |
| CTR ads | Mẫu 1: 1,8% · Mẫu 2: 0,9% · **Mẫu 3: 2,4%** |
| Đúng tệp | 11/18 người comment đúng nghề sale — 61% |
| Ngôn ngữ lan | 4 comment dùng lại cụm *"nghe lại cuộc gọi thật"* |

### Đọc kết quả

**USP đứng được với tệp A.** Mẫu 3 thắng rõ, save và share cao hơn bài thường, và có người nhắc lại chính chữ trong câu định vị — dấu hiệu USP đã dính.

**Tệp B trượt.** CTR 0,9% chỉ bằng non nửa mẫu 1, dù cùng một USP. Triệu chứng là *"CTR ads thấp"* chứ không phải *"sai tệp"* — nên **bắn về bước 4**, sửa riêng bộ thông điệp của tệp B, chưa cần đổi USP.

**Lưu ý cách đọc:** không có câu nào ở đây nói *"đạt vì CTR trên 2%"*. Vòng 1 chưa có chuẩn nào để nói thế. Tất cả kết luận đều là **so tương đối** — mẫu 3 hơn mẫu 1, bài USP hơn bài thường, tệp A hơn tệp B.
