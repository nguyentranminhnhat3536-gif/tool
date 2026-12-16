---
name: he-thong-thong-diep
description: Viết Headline, Sub, Body cho ads và landing từ câu định vị đã chốt, mỗi tệp một bộ. Bước 4 của Agent ④ /usp, cũng là bước gỡ nhãn mẫu gợi ý của ②.
---

# Hệ thống thông điệp

## Mục tiêu

Từ một câu định vị, sinh **Headline · Sub · Body** cho **hai kênh: ads và landing**, **mỗi tệp một bộ riêng**.

Đây cũng là skill gỡ nhãn `[mẫu gợi ý — ④/⑤ có quyền thay]` mà ② đã rải trong ma trận insight.

## Đầu vào

- **Câu định vị và 3 proof point** từ bước 3
- **Ma trận insight của ②** — hàng *Hướng thông điệp*, mỗi tệp một cột
- **`kho/ngon-ngu-khach.md`** — để viết bằng chữ khách nói thật

## Chỉ viết cho hai kênh — và vì sao

| Kênh | Ai sở hữu |
|---|---|
| **Ads** | **④ — ở đây** |
| **Landing** (thông điệp lõi) | **④ — ở đây.** ⑥ `landing-optin` sẽ dựng 7 khối quanh nó |
| Tin nhắn · inbox | ⑥ `kich-ban-messenger` |
| Email | ⑥ `chuoi-email-giao-qua` |
| Zalo | ⑥ `chon-nen-tang` — Zalo OA mới chỉ là **một lựa chọn** trong ma trận nền tảng |

Lúc ④ chạy thì **⑥ chưa chọn nền tảng**. Viết thông điệp Zalo khi cuối cùng có thể dùng Messenger là viết thừa.

**Ba kênh hoãn phải được ghi ra**, không im lặng bỏ qua — nếu không thì người đọc tưởng là sót. Ghi một mục:

> **Chờ ⑥ chốt nền tảng:** tin nhắn · Zalo · email. Ba kênh này thuộc ⑥ `/phanphoi`, và chưa biết dùng nền tảng nào nên chưa viết.

## Bước đối chiếu mẫu của ② — làm trước khi viết mới

② đã viết sẵn mẫu thông điệp cho từng tệp, gắn nhãn `[mẫu gợi ý — ④/⑤ có quyền thay]`. **Đối chiếu từng cái với USP đã chốt** trước khi động bút:

| Mẫu của ② | Khớp hay lệch với USP | Giữ hay thay — vì sao |
|---|---|---|

- **Khớp → giữ nguyên văn.** Không sửa chữ cho "hay hơn". ② viết mẫu đó dựa trên nỗi đau gốc rễ và ngôn ngữ khách thật; gọt cho mượt là dễ làm mất đúng cái giọng khiến nó ăn.
- **Lệch → thay**, và ghi rõ lệch chỗ nào. Ý cốt lõi trong mẫu cũ vẫn dùng lại được ở phần Body nếu còn giá trị.

## Chuẩn độ dài — theo thói quen từng nền tảng

| | **Ads** | **Landing** |
|---|---|---|
| **Headline** | Ngắn, đọc lướt trên feed vẫn hiểu. **Không được dựa vào Sub mới hiểu nổi** | Gọi tên đúng người đọc. Dài hơn ads được, vì người ta đã chủ động bấm vào |
| **Sub** | Một câu đỡ cho Headline | **Tuyên bố loại trừ** — nói rõ không dành cho ai |
| **Body** | Ngắn, dẫn thẳng tới hành động | Đủ dài để đỡ lời hứa bằng proof point |

## Cách làm

### 1. Đối chiếu mẫu của ②, lập bảng giữ/thay

### 2. Với mỗi tệp × mỗi kênh, viết một bộ Headline · Sub · Body

Hai tệp × hai kênh = **4 bộ**. Mỗi bộ đúng một phương án, không đẻ nhiều mẫu — việc sinh thêm mẫu để test là của ⑦ `/traffic`.

### 3. Viết bằng chữ của khách

Mở `kho/ngon-ngu-khach.md`. Headline landing đặc biệt nên dùng câu khách nói gần như nguyên văn — đó là thứ khiến người đọc thấy *"đúng là mình"*.

### 4. Kiểm không hứa quá

Mỗi Headline soi lại: **proof point nào ở bước 3 đỡ cho lời hứa này?** Không có thì sửa Headline xuống cho vừa, **không** nới proof point ra cho vừa Headline.

Đây là cùng một cơ chế kiểm ngược đã dùng ở bước 3.

### 5. Ghi mục bàn giao cho ⑥

Nói rõ: Headline · Sub · Body của landing là **thông điệp lõi**, ⑥ `landing-optin` sẽ dựng copy 7 khối quanh nó chứ không viết lại từ đầu.

## Đầu ra

1. **Bảng đối chiếu mẫu của ②** — giữ hay thay, kèm lý do từng cái
2. **4 bộ thông điệp** — 2 tệp × 2 kênh, mỗi bộ đủ Headline · Sub · Body
3. **Mục "Chờ ⑥ chốt nền tảng"** — ba kênh hoãn và lý do
4. **Mục bàn giao cho ⑥** — landing lõi để dựng 7 khối
5. Xuất `04-thong-diep.csv`: `Tệp · Kênh · Headline · Sub · Body · Nguồn (giữ từ ② / viết mới)`

## Luật cấm

- **Không viết cho kênh ⑥ chưa chốt nền tảng.** Tin nhắn, Zalo, email để ⑥ làm.
- **Không im lặng bỏ ba kênh hoãn.** Phải ghi mục chờ, kèm lý do.
- **Không viết thông điệp hứa thứ USP không có.** Headline vượt quá proof point thì sửa Headline, không nới proof point.
- **Mẫu của ② khớp thì giữ nguyên văn.** Không gọt chữ cho mượt.
- **Phải nói rõ đã giữ hay thay từng mẫu của ②.** Viết đè lên mà không nói là xoá dấu vết.
- **Mỗi tệp một bộ riêng.** Không dùng chung một bộ cho hai tệp.
- **Mỗi kênh đúng một phương án.** Đẻ thêm mẫu để test là việc của ⑦.

## Ví dụ

*Khoá học chốt sale*. Câu định vị chốt ở bước 3: **"Học chốt sale bằng cách nghe lại hơn 200 cuộc gọi bán hàng thật — cả ca chốt được lẫn ca trượt."**

### Đối chiếu mẫu của ②

| Mẫu của ② | Khớp hay lệch | Giữ hay thay |
|---|---|---|
| **Tệp A:** *"Khách chê đắt không phải vì giá — mà vì họ chưa thấy cái mình mất khi không mua."* | **Lệch.** Đây là insight về tâm lý giá, hay nhưng không mang USP — nó không nói gì tới việc học từ băng ghi âm thật | **Thay.** Ý này vẫn dùng lại ở Body vì vẫn đúng |
| **Tệp B:** *"Đội không lên số không phải vì thiếu động lực — vì chưa ai viết ra cách anh/chị đang bán."* | **Khớp.** *"Chưa ai viết ra cách anh/chị đang bán"* chính là thứ bộ băng ghi âm giải quyết | **Giữ nguyên văn** |

### Tệp A — nhân viên sale tự đi gặp khách

**Ads**
- **Headline:** Nghe lại 200 cuộc gọi chốt sale thật — cả ca thắng lẫn ca trượt
- **Sub:** Không phải lý thuyết. Băng ghi âm thật, mổ từng câu.
- **Body:** Xem thử một ca khách chê đắt được xử lý thế nào.

**Landing**
- **Headline:** Làm sale 2 năm rồi mà khách chê đắt là vẫn đứng hình? *(gần nguyên văn câu khách trong kho)*
- **Sub:** Khoá này không dành cho người tìm mẹo chốt nhanh.
- **Body:** Khách chê đắt không phải vì giá — mà vì chưa thấy cái họ mất khi không mua. Nhưng biết vậy không đủ; phải nghe người khác đáp thật thì mới bật ra được. Hơn 200 bản ghi cuộc gọi, cả ca chốt được lẫn ca trượt.

### Tệp B — trưởng nhóm quản lý đội sale

**Ads**
- **Headline:** Đội không lên số vì chưa ai viết ra cách anh/chị đang bán *(giữ nguyên mẫu của ②)*
- **Sub:** Nghe lại băng ghi âm, viết thành khung cho cả đội dùng.
- **Body:** Đội sale 8 người của một công ty đã đi từ 12% lên 21% trong 6 tuần.

**Landing**
- **Headline:** Anh/chị bán được, nhưng đội thì không — vì cách bán ấy chưa ai ghi lại
- **Sub:** Không dành cho nhóm đang tìm phần mềm quản lý hay công cụ chấm KPI.
- **Body:** Cách bán của người giỏi nhất đội thường nằm trong đầu người đó. Nghe lại băng ghi âm cuộc gọi thật rồi viết thành khung là cách nhân bản nó. Đội 8 người: 12% → 21% sau 6 tuần.

### Chờ ⑥ chốt nền tảng

**Tin nhắn · Zalo · email** — chưa viết. Ba kênh này thuộc ⑥ `/phanphoi` (`kich-ban-messenger`, `chuoi-email-giao-qua`), và `chon-nen-tang` chưa chạy nên chưa biết dùng Messenger hay Zalo OA.

### Bàn giao cho ⑥

Headline · Sub · Body của **landing** ở trên là **thông điệp lõi**. ⑥ `landing-optin` dựng copy 7 khối quanh nó — Headline gọi tên nghề và Sub tuyên bố loại trừ đã có sẵn ở đây, ⑥ bổ sung năm khối còn lại.
