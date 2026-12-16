---
name: bang-theo-doi-lead
description: Bảng theo dõi lead theo ngày và kênh, tính CPL và opt-in rate bằng công thức sống. Bước 2 của Agent ⑧ /doluong.
---

# Bảng theo dõi lead

## Mục tiêu

Lead theo **ngày × kênh** · **CPL** · **opt-in rate** — CSV **có công thức sống**, mở trong Google Sheets là tự tính.

Đây là bảng số thật đầu tiên của cả hệ thống. Bước 3, 4, 5 đều đọc từ đây.

## Ba nguồn số, ba đường vào

Sheet của ⑥ **không có chi phí và không có lượt xem**. Nó chỉ chứa người đã điền form. Nên bảng này phải ghép ba nguồn:

| Số | Lấy từ | Cách vào |
|---|---|---|
| **Lead** | Google Sheet của ⑥ `thu-lead-ve-sheet` | Đếm theo ngày và theo `utm_source` |
| **Chi phí · Lượt bấm** | Trình quản lý quảng cáo | **Xuất báo cáo CSV rồi dán**, không chép tay |
| **Mốc để so** | ⑧ bước 1 `du-toan-tai-chinh` | `nguong_cpl_tran` trong `du-an.json` |

### Dán báo cáo — cần đúng những cột này

Yêu cầu anh/chị xuất báo cáo ở **tầng ad set**, theo ngày, và chỉ cần bốn cột: **Ngày · Tên ad set · Chi phí · Lượt bấm liên kết**.

Tên cột mỗi nền tảng một kiểu và hay đổi. **Không đoán tên cột** — mở file dán vào rồi đối chiếu, lệch thì hỏi lại anh/chị cột nào là cột nào.

## Lọc trước khi đếm — luật của ⑥, không được bỏ

⑥ đã chốt hai cờ trong schema, và ⑧ là bên phải xử lý chúng:

| Cờ | Phải làm |
|---|---|
| `is_test = true` | **Trừ khỏi số báo cáo.** Đây là ba ca kiểm thử ⑥ chạy khi dựng form |
| `is_duplicate = true` | **Trừ khỏi số báo cáo**, nhưng **không xoá dòng gốc** |

```
Lead thật = Lead thô − lead test − lead trùng
```

**Cấm xoá dòng khỏi Sheet phản hồi gốc.** ⑥ đã đặt luật append-only; ⑧ chỉ trừ ở lớp tính toán.

## Một bảng, hai cách nhìn

Bảng chi tiết có **cả cột `Kênh` lẫn cột `Ad set`**, nên không cần giữ hai bảng song song:

| Cách nhìn | Gộp thế nào | Dùng để |
|---|---|---|
| **Bảng chính** | `Ngày × Kênh` | Nhìn tổng, so organic với paid |
| **Bảng phụ** | Lọc `Loại = paid`, gộp `Ngày × Ad set` | **Nuôi luật kill tầng ad set của ⑦ bước 3** |

Bảng phụ **bắt buộc phải có**. ⑦ bước 3 quyết tắt ad set dựa trên **CPL của từng ad set**; gộp hết vào một dòng `facebook` thì luật kill đó thành vô hiệu.

Hai cách nhìn rút từ **cùng một nguồn dòng** nên không thể lệch nhau.

## CPL chỉ tính trên dòng paid

Dòng organic có chi phí bằng 0. Trộn chúng vào tổng thì CPL bị kéo xuống giả tạo — 600.000 VND cho 10 lead trông như CPL 60.000, trong khi thật ra 7 lead đó đến miễn phí và chỉ 3 lead là mua bằng tiền.

```
CPL = tổng chi phí dòng paid / tổng lead thật dòng paid
```

Dòng organic để **trống ô CPL**, không ghi 0. Ghi 0 là nói rằng lead đó không tốn gì — nó tốn công sản xuất, chỉ là không tốn tiền quảng cáo.

## Opt-in rate — mẫu số là lượt bấm

```
Opt-in rate = Lead thật / Lượt bấm
```

> **Giới hạn đã biết, ghi ra chứ không giấu:** traffic free **không đo được lượt bấm** ở phần lớn nền tảng. Nên opt-in rate của dòng organic là **số yếu**, và **không so được trực tiếp** với opt-in rate của dòng paid.
>
> Khi báo cáo, **so paid với paid**, đừng xếp hai loại cạnh nhau rồi kết luận landing tốt hay xấu.

Muốn opt-in rate đúng nghĩa cho cả hai nguồn thì phải có lượt xem landing — ghi vào mục *"cần gì để vòng sau chính xác hơn"* để anh/chị cân nhắc bật đo lượt xem ở vòng 2.

## Công thức sống

Dựng từ **`templates/scorecard.csv`**, giữ nguyên các ô `=`. Mở trong Google Sheets sửa một ô nhập liệu là mọi ô tính nhảy theo.

**Không dán giá trị đã tính sẵn.** Dán số chết thì vòng sau sửa một dòng phải tính lại bằng tay cả bảng.

## Đầu ra

1. **`08-do-luong/scorecard.csv`** dựng từ template, công thức còn sống
2. **Bảng chính** `Ngày × Kênh`
3. **Bảng phụ** `Ngày × Ad set`, chỉ dòng paid
4. **CPL paid so với `nguong_cpl_tran`** của bước 1 — ghi rõ dưới trần hay vượt
5. Mục **"cần gì để vòng sau chính xác hơn"**

Chưa chạy thật thì **để trống và nói rõ thiếu gì**, không điền số cho bảng có vẻ đầy.

## Kiểm trước khi xuất

- Lead test và lead trùng **đã trừ**, và **chưa xoá dòng nào** khỏi Sheet gốc
- Dòng organic **để trống ô CPL**, không ghi 0
- CPL tổng **chỉ tính trên dòng paid**
- **Có bảng phụ theo ad set**, nếu không thì luật kill của ⑦ không chạy được
- Opt-in rate của organic có ghi kèm cảnh báo là số yếu
- File mở ra còn thấy `=` ở ô công thức
- Mọi con số đều truy được về Sheet của ⑥ hoặc báo cáo đã dán

## Luật cấm

- **Không bịa số.** Chưa chạy thật thì để trống.
- **Không xoá dòng khỏi Sheet phản hồi gốc của ⑥.** Chỉ trừ ở lớp tính.
- **Không tính CPL cho dòng organic.**
- **Không so opt-in rate organic với paid** rồi kết luận.
- **Không dán giá trị đã tính sẵn** thay cho công thức.
- **Không bỏ bảng phụ theo ad set.**
- **Không tự đặt ngưỡng.** Ngưỡng thuộc bước 1 và bước 4.
- Không đoán tên cột báo cáo của nền tảng; lệch thì hỏi.

## Ví dụ

Ngày 16/09/2026. Ngân sách 300.000 VND mỗi ad set, đúng cấu trúc bước 3. CPL trần từ bước 1: **322.833 VND**.

### Bảng chi tiết

| Ngày | Kênh | Ad set | Loại | Chi phí | Lượt bấm | Lead thô | Test | Trùng | Lead thật | CPL | Opt-in |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 16/09 | facebook | — | organic | 0 | 120 | 8 | 1 | 0 | **7** | *(trống)* | 5,8% |
| 16/09 | facebook | `adset-sale` | paid | 300.000 | 40 | 2 | 0 | 0 | **2** | 150.000 | 5,0% |
| 16/09 | facebook | `adset-truongnhom` | paid | 300.000 | 35 | 1 | 0 | 0 | **1** | 300.000 | 2,9% |

### Bảng chính — Ngày × Kênh

| Ngày | Kênh | Lead thật | Chi phí | CPL (chỉ paid) |
|---|---|---|---|---|
| 16/09 | facebook | 10 | 600.000 | **200.000** |

CPL **200.000**, không phải 60.000 — vì 7 lead organic không mua bằng tiền quảng cáo.

**So với trần 322.833:** tỷ lệ 0,62 → **dưới trần**.

### Bảng phụ — Ngày × Ad set

| Ad set | Lead thật | Chi phí | CPL | So trần |
|---|---|---|---|---|
| `adset-sale` | 2 | 300.000 | 150.000 | Dưới trần |
| `adset-truongnhom` | 1 | 300.000 | **300.000** | **Sát trần** |

Nhìn bảng chính thì thấy "dưới trần, ổn". Nhìn bảng phụ mới thấy **`adset-truongnhom` đang sát trần** — đây đúng là thứ ⑦ bước 3 cần để quyết tắt ad set. Mất bảng phụ là mất luôn tín hiệu này.

**Chưa kết luận vội:** một ngày với 1 lead là mẫu quá nhỏ. Luật kill của ⑦ đòi **3 ngày liên tục**, và bước 3 đã tính cửa sổ đánh giá riêng cho ngân sách mỏng.

### Cần gì để vòng sau chính xác hơn

- **Lượt xem landing** — chưa có, nên opt-in rate của organic là số yếu và không so được với paid
