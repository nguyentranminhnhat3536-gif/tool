---
name: du-toan-tai-chinh
description: Từ giả định ra data flow, doanh thu, ROAS theo 3 kịch bản CPL và ngưỡng CPL trần. Bước 1 của Agent ⑧ /doluong, chạy TRƯỚC khi tiêu tiền.
---

# Dự toán tài chính

## Mục tiêu

Giả định → data flow → doanh thu → **ROAS 3 kịch bản CPL** → **ngưỡng CPL trần**.

Chạy **trước khi tiêu đồng nào**. Đây cũng là chốt chặn của ⑦: không có ngưỡng CPL trần thì ⑦ bị luật cấm số 1 chặn, không được bật quảng cáo.

## Đầu vào

- **Giá offer** — thiếu cái này thì dừng, không tính được doanh thu
- `06-phan-phoi/` — tỷ lệ vào nhóm thật nếu đã chạy vòng trước
- **`kho/benchmark-cua-minh.csv`** — có tỷ lệ thật của mình thì **dùng số thật**, cấm quay lại ước lượng
- **`templates/du-toan-tai-chinh.csv`** — khung có sẵn công thức sống

## Checklist — hỏi một lần rồi thôi

Hỏi bằng **một bảng, một lần**. Không hỏi rời từng câu.

| Cần biết | Vì sao cần |
|---|---|
| **Giá offer (VND)** | Không có thì không tính được doanh thu — dừng luôn |
| **Tổng lead dự kiến** | Mẫu số của mọi phép tính |
| **ROAS tối thiểu chấp nhận được** | Dùng để **tính ngược** ra CPL trần |
| **Ba mức CPL muốn thử** | Ba kịch bản. Anh/chị tự nhập, không để agent đoán hộ |
| Tỷ lệ vào nhóm · chốt Zoom 1 · chốt Zoom 2 · follow-up | Chưa biết thì dùng mặc định mô hình gốc và **ghi rõ là mặc định** |

Tỷ lệ mặc định lấy từ `docs/mo-hinh-goc.md`: vào nhóm **65%**, Zoom 1 chốt **10–15%**, Zoom 2 vớt **10–15%**, follow-up **3%**.

## Hai bảng, và bảng nào sinh ra ngưỡng

| Bảng | Tính tới đâu | Dùng làm gì |
|---|---|---|
| **Bảng lõi** | Lead → nhóm kín → **Zoom 1**. Hết | **Sinh ra ngưỡng CPL trần** |
| **Bảng có vớt** | Cộng thêm Zoom 2 vớt và follow-up | Cho thấy lợi nhuận thật của mô hình |

**Ngưỡng CPL trần luôn tính từ bảng lõi.** Zoom 2 và follow-up chạy 0đ quảng cáo và mang về phần lãi lớn, nhưng chúng là phần **chưa chắc xảy ra** — lấy chúng để nới ngưỡng là tự cho phép mình tiêu quá tay ngay ở vòng 1.

Bảng có vớt vẫn phải in ra, nếu không thì giấu mất phần lãi nhất của mô hình.

## Đường tính — chốt trên người vào nhóm

```
Tiền quảng cáo  = tổng lead × CPL
Vào nhóm kín    = tổng lead × % vào nhóm
Đơn Zoom 1      = vào nhóm × % chốt          ← KHÔNG nhân vào lead thô
Doanh thu lõi   = đơn × giá offer
ROAS lõi        = doanh thu lõi / tiền quảng cáo
```

### Phép thử bắt buộc

Bài nghiệm thu #9 của dự án: offer **14.900.000 VND** · **1.000 lead** · **CPL 100.000 VND** · chốt **10%** phải ra **ROAS ~9,7x**.

```
1.000 × 65%        = 650 người vào nhóm
650 × 10%          = 65 đơn
65 × 14.900.000    = 968.500.000 VND
1.000 × 100.000    = 100.000.000 VND
ROAS               = 9,69 ≈ 9,7x  ✓
```

Nhân 10% thẳng vào 1.000 lead sẽ ra **14,9x** — sai. Nếu chạy ra 14,9x nghĩa là công thức đã đặt nhầm chỗ.

## Ngưỡng CPL trần — tính ngược, kèm mốc đối chiếu

```
CPL trần = doanh thu lõi / (ROAS tối thiểu × tổng lead)
```

**Luôn in kèm mốc của mô hình gốc** để so: đèn vàng **120.000–150.000 VND**, đèn đỏ **> 150.000 VND**.

Mốc gốc chỉ đúng với offer khoảng 14,9tr. Sản phẩm 2tr mà bê nguyên ngưỡng đó là lỗ nặng — nên **tính ngược mới là số dùng thật**, mốc gốc chỉ để cảnh tỉnh.

> **Cảnh báo khi lệch xa.** CPL trần tính ra chênh mốc gốc quá 2 lần theo bất kỳ chiều nào thì báo anh/chị xem lại giả định trước khi dùng — thường là ROAS tối thiểu đặt quá dễ, hoặc tỷ lệ chốt đặt quá lạc quan.

## Ba kịch bản CPL

Anh/chị nhập **ba mức CPL**. Với mỗi mức tính lại ROAS lõi.

**Phải kiểm và báo:** nếu **cả ba mức đều cao hơn CPL trần** thì nói thẳng là chưa kịch bản nào có lãi tới ngưỡng yêu cầu, và hỏi anh/chị muốn hạ ROAS tối thiểu hay đổi giả định. Không im lặng in ba dòng lỗ.

## Đầu ra

1. **Bảng giả định đã điền**, ghi rõ tỷ lệ nào là số thật, tỷ lệ nào là mặc định mô hình gốc
2. **Bảng lõi** — tới Zoom 1
3. **Bảng có vớt** — cộng Zoom 2 và follow-up
4. **Ngưỡng CPL trần** kèm mốc mô hình gốc và cảnh báo nếu lệch xa
5. **Ba kịch bản CPL** với ROAS từng mức
6. **`du-toan-tai-chinh.csv`** dựng từ `templates/du-toan-tai-chinh.csv`, **giữ nguyên công thức sống** để mở trong Google Sheets sửa giả định là mọi ô tự nhảy

Ghi `nguong_cpl_tran` và `kich_ban_cpl` vào `du-an.json` — ⑦ đọc từ đó.

## Kiểm trước khi xuất

- Giữ nguyên giả định mặc định thì **ROAS lõi ra ~9,7x**
- Tỷ lệ chốt nhân vào **người vào nhóm**, không nhân vào lead thô
- CPL trần tính từ **bảng lõi**, không phải bảng có vớt
- CSV mở ra còn thấy `=` ở ô công thức, không phải số đã dán cứng
- Mọi tỷ lệ mặc định đều được ghi rõ là mặc định, không trình bày như số thật

## Luật cấm

- **Tỷ lệ chốt tính trên người vào nhóm kín**, không phải lead thô.
- **CPL trần cấm tính từ bảng có vớt.**
- **Không chạy skill này khi thiếu giá offer.**
- **Không bê ngưỡng 120k/150k sang dự án có giá offer khác** — phải tính ngược.
- **Không dán giá trị đã tính sẵn vào CSV.** Công thức phải sống.
- **Kho có tỷ lệ thật thì dùng tỷ lệ thật**, cấm quay lại mặc định mô hình gốc.
- Không tự chọn hộ ba mức CPL.

## Ví dụ

Giữ nguyên giả định mặc định, ROAS tối thiểu đặt **3 lần**.

### Bảng lõi

| Mục | Giá trị |
|---|---|
| Tiền quảng cáo | 100.000.000 VND |
| Người vào nhóm kín | 650 |
| Đơn chốt Zoom 1 | 65 |
| Doanh thu lõi | 968.500.000 VND |
| **ROAS lõi** | **9,7x** ✓ |

### Bảng có vớt

| Mục | Giá trị |
|---|---|
| Còn lại sau Zoom 1 | 585 |
| Đơn chốt Zoom 2 vớt | 58,5 |
| Đơn chốt follow-up | 15,8 |
| **Tổng đơn** | **139,3** |
| Doanh thu có vớt | 2.075.495.500 VND |
| **ROAS có vớt** | **20,8x** |

Số đơn ra lẻ vì đây là **dự toán**, không phải số đã chốt — cứ để lẻ, đừng làm tròn rồi cộng lại, sai số dồn lên ROAS.

Chênh lệch giữa 9,7x và 20,8x chính là phần mô hình gốc nói: hai khâu vớt mang về phần lãi lớn mà không tốn thêm đồng quảng cáo nào.

### Ngưỡng CPL trần

```
968.500.000 / (3 × 1.000) = 322.833 VND
```

**Mốc mô hình gốc: 120.000 VND.** Lệch **2,7 lần** → vượt ngưỡng cảnh báo.

Báo anh/chị: *"ROAS tối thiểu 3 lần là khá dễ so với mô hình gốc — ngưỡng gốc 120.000 VND tương đương đòi ROAS khoảng 8 lần. Anh/chị muốn giữ mức 3 lần, hay siết lại?"*

### Ba kịch bản CPL

| Kịch bản | CPL | ROAS lõi | So với trần 322.833 |
|---|---|---|---|
| 1 | 100.000 VND | 9,7x | Dưới trần ✓ |
| 2 | 150.000 VND | 6,5x | Dưới trần ✓ |
| 3 | 350.000 VND | 2,8x | **Vượt trần** ✗ |
