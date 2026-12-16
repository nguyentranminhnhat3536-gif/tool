---
name: nguong-den-vang-den-do
description: Chuẩn hoá kỷ luật số liệu thành quy tắc máy chạy được, gồm đèn toàn phễu, cờ cảnh báo ad set và điều kiện scale. Bước 4 của Agent ⑧ /doluong.
---

# Ngưỡng đèn vàng đèn đỏ

## Mục tiêu

Biến câu hỏi cảm tính *"quảng cáo này ổn không?"* thành **quy tắc máy chạy được**.

## Ngưỡng suy từ trần của bước 1, không bê số cứng

Mô hình gốc ghi **CPL 120.000–150.000 VND**. Nhưng con số đó chỉ đúng với offer khoảng 14,9tr — sản phẩm 2tr mà dùng ngưỡng ấy thì lỗ nặng trong khi đèn vẫn xanh.

Bước 1 đã **tính ra `nguong_cpl_tran` riêng cho dự án**. Lấy nó làm gốc, giữ nguyên **tỷ lệ** của bản gốc:

| Đèn | Công thức | Vì sao tỷ lệ đó |
|---|---|---|
| 🟢 **Xanh** | CPL < trần | Trần chính là mốc `≤ 120k` của điều kiện scale gốc |
| 🟡 **Vàng** | trần ≤ CPL < **1,25 × trần** | 150/120 = 1,25 — đúng tỷ lệ bản gốc |
| 🔴 **Đỏ** | CPL ≥ **1,25 × trần** | Tương ứng mốc `> 150k` |

**Một nguồn sự thật duy nhất.** Ngưỡng tự co giãn theo giá offer; không có hai bộ số để lệch nhau.

> **Con số sẽ nghe ngược trực giác, phải nói trước.** Dự án có offer lớn thì trần cao hơn 120k nhiều — một CPL 150.000 vốn là "đèn vàng" ở mô hình gốc có thể **xanh** ở đây. Đúng về kinh tế: lead đắt hơn nhưng mỗi đơn đáng giá hơn hẳn.

### Bản gốc — giữ lại để truy nguồn

Từ `docs/mo-hinh-goc.md` mục 3.4, đầy đủ hơn dòng tóm tắt ở `KE-HOACH.md`:

| Quy tắc | Ngưỡng gốc |
|---|---|
| Đèn vàng | CPL 120.000–150.000 VND kéo dài 3 ngày → sửa nội dung quảng cáo |
| Đèn đỏ | CPL > 150.000 VND, **HOẶC** CPL < 120.000 VND nhưng vào nhóm < 50% |
| Test nhỏ giọt | Trích 15–20% ngân sách test 2 tệp trong 7–10 ngày |
| Điều kiện scale | CPL ≤ 120.000 **VÀ** vào nhóm ≥ 60% **VÀ** mở email ngày 1 ≥ 40% |

Nhánh thứ hai của đèn đỏ là chỗ quan trọng nhất: **lead rẻ mà không vào nhóm cũng là đèn đỏ** — lỗi nằm ở landing/thank-you chứ không ở quảng cáo.

## Đèn ở toàn phễu. Ad set chỉ có cờ cảnh báo

| Cấp | Gọi là gì | Ai dùng |
|---|---|---|
| **Toàn phễu** | **Đèn** 🟢🟡🔴 — quyết định chính thức | ⑧ quyết dừng cả phễu |
| **Từng ad set** | **Cờ cảnh báo** ⚠️ — không phải đèn | ⑦ đọc để tắt ad set |

Đèn là chuyện của cả phễu: nó trả lời *"phễu này còn đáng tiêu tiền không?"*. Một ad set kém không làm cả phễu đỏ.

Nhưng ⑦ vẫn cần tín hiệu ở tầng ad set để tắt đúng chỗ — nên ad set có **cờ**, dựng trên cùng bộ ngưỡng. Bảng phụ `ngày × ad set` ở bước 2 chính là nguồn cho cờ này.

## Ranh giới với ⑦ — ai tắt cái gì

**⑧ sở hữu mọi con số ngưỡng. ⑦ chỉ tham chiếu, không được tự đặt ngưỡng riêng.**

| Tín hiệu | Ai quyết | Làm gì |
|---|---|---|
| **Cờ ⚠️** trên một ad set | **⑦** `cau-truc-chien-dich-paid` | Tắt ad set đó, hoặc đổi creative |
| **Đèn 🔴** toàn phễu do CPL | **⑧ — ở đây** | Dừng cả phễu, xem lại dự toán bước 1 |
| **Đèn 🔴** do vào nhóm < 50% | **⑧ — ở đây** | Lỗi ngoài quảng cáo. Bắn về ⑥ sửa landing/thank-you |

Gói trong một câu: **⑦ chỉ được tắt thứ chính mình bật. Còn lại là ⑧.**

## Số cần có

| Số | Lấy từ | Có sẵn chưa |
|---|---|---|
| CPL paid | Bước 2 | ✅ Có |
| CPL từng ad set | Bảng phụ bước 2 | ✅ Có |
| **Vào nhóm %** | **Đếm tay mỗi tuần** | ⚠️ Phải nhập |
| Mở email ngày 1 % | — | ❌ **Không đo ở vòng này** |

**Vào nhóm %** = số thành viên nhóm kín mới / số lead thật cùng kỳ. Đếm thủ công, một số mỗi tuần.

## Điều kiện scale — hiện chỉ có hai chân trên ba

Bản gốc đòi **thoả đồng thời cả ba**: CPL ≤ trần **VÀ** vào nhóm ≥ 60% **VÀ** mở email ngày 1 ≥ 40%.

Vòng này **không đo tỷ lệ mở email**. Nên khi hai chân còn lại đều đạt, **cấm kết luận "scale được"**. Phải ghi nguyên văn:

> **Scale thiếu một chân** — đạt CPL và vào nhóm, nhưng chưa đo được tỷ lệ mở email ngày 1. Chưa đủ căn cứ theo luật gốc.

Không âm thầm đổi luật "cả ba" thành "cả hai". Muốn đủ ba chân thì bật đo tỷ lệ mở ở công cụ email — ghi vào mục *"cần gì để vòng sau chính xác hơn"*.

## Đủ dữ liệu mới được bật đèn

Đèn và cờ chỉ bật khi **đủ 10 lead thật** ở cấp đang xét. Dưới mức đó ghi `chưa đủ mẫu`, **không bật đèn nào**.

Hai cấp đếm riêng:

- **Đèn CPL toàn phễu** đếm **lead paid** — vì CPL chỉ tính trên dòng paid
- **Đèn vào nhóm** đếm **toàn bộ lead thật** — vì ai cũng phải qua landing
- **Cờ ad set** đếm lead paid của **riêng ad set đó**

Hai cấp có thể lệch nhau: đèn vào nhóm đủ mẫu trong khi đèn CPL chưa. Đó là bình thường, không phải lỗi.

### Chốt chặn ad set đói dữ liệu

Đếm theo lead có một lỗ: **ad set tệ có thể chạy mãi mà không bao giờ đủ 10 lead để bị tắt.**

→ Ad set tiêu quá **3 × trần** mà vẫn chưa đủ 10 lead thì bật cờ **⚠️ đói dữ liệu**, kèm ba đề xuất quen thuộc: gộp ad set · tăng ngân sách · dừng hẳn.

Cờ này không nói ad set tốt hay xấu — nó nói **ngân sách quá mỏng để biết được điều đó**.

## Đầu ra

Ghi vào `du-an/{slug}/08-do-luong/`:

1. **Ba ngưỡng đã tính** từ trần bước 1, kèm phép tính ra chúng
2. **Đèn toàn phễu** — CPL và vào nhóm, mỗi cái một đèn
3. **Bảng cờ từng ad set**, kèm cờ đói dữ liệu nếu có
4. **Kết luận scale** — đạt, chưa đạt, hay *thiếu một chân*
5. Mục **"cần gì để vòng sau chính xác hơn"**

## Kiểm trước khi xuất

- Ngưỡng **tính từ `nguong_cpl_tran`**, không phải số cứng 120k/150k
- Đèn vàng ở 100% trần, đèn đỏ ở 125% trần
- **Đèn chỉ ở toàn phễu**; ad set dùng chữ **cờ**, không gọi là đèn
- Chưa đủ 10 lead thì **không bật đèn nào**
- Ad set tiêu quá 3× trần mà thiếu lead → có cờ đói dữ liệu
- Kết luận scale ghi rõ **thiếu một chân**, không nói gọn là "scale được"
- Nhánh hai đèn đỏ (vào nhóm < 50%) có được đánh giá

## Luật cấm

- **Không bê ngưỡng 120k/150k sang dự án có giá offer khác.**
- **Không tự đặt ngưỡng ngoài phép quy đổi từ trần.**
- **Không gọi tín hiệu cấp ad set là "đèn".** Đó là cờ.
- **Điều kiện scale phải thoả đồng thời cả ba.** Thiếu chân nào phải nói rõ chân đó.
- **Không bật đèn khi chưa đủ 10 lead.**
- **Không bỏ qua nhánh hai của đèn đỏ.** Lead rẻ mà không vào nhóm vẫn là đỏ.
- Không bịa tỷ lệ vào nhóm; chưa đếm thì để trống và nói rõ chưa đếm.

## Ví dụ

Trần từ bước 1: **322.833 VND**. Số lấy từ bước 2.

### Ba ngưỡng của dự án

```
🟢 Xanh : CPL < 322.833
🟡 Vàng : 322.833 ≤ CPL < 403.541      (322.833 × 1,25)
🔴 Đỏ   : CPL ≥ 403.541
```

Lưu ý ngay: CPL **150.000** ở dự án này là **xanh**, dù mô hình gốc xếp nó vào vùng vàng. Offer 14,9tr chịu được lead đắt hơn nhiều so với ngưỡng gốc.

### Đèn toàn phễu

| Chỉ số | Số thật | Cỡ mẫu | Kết quả |
|---|---|---|---|
| CPL paid | 200.000 | **3 lead paid** | ⚪ **Chưa đủ mẫu** — cần 10 |
| Vào nhóm | 4/10 = **40%** | 10 lead thật | 🔴 **ĐỎ** — nhánh hai |

Hai đèn lệch nhau và **đó là bình thường**: CPL mới có 3 lead paid nên chưa kết luận được, còn vào nhóm đã đủ 10 lead để nói.

**Đèn đỏ nhánh hai đang bật.** Lead không hề đắt — 200.000 vẫn dưới trần — nhưng **chỉ 40% vào nhóm**, dưới mốc 50%. Lỗi không nằm ở quảng cáo.

→ **⑧ bắn về ⑥**: sửa thank-you page. `KE-HOACH.md` mục 2 đặt mục tiêu vào nhóm **65%**; 40% nghĩa là mất gần hai phần ba số người vừa để lại email.

⑦ **không được tắt gì** vì lý do này — đúng luật *"⑦ chỉ tắt thứ chính mình bật"*.

### Cờ từng ad set

| Ad set | CPL | Lead paid | Cờ |
|---|---|---|---|
| `adset-sale` | 150.000 | 2 | ⚪ Chưa đủ mẫu |
| `adset-truongnhom` | 300.000 | 1 | ⚪ Chưa đủ mẫu |

Cả hai chưa đủ 10 lead nên **không có cờ nào bật**. `adset-truongnhom` ở 300.000 nhìn cao nhưng vẫn dưới trần — và quan trọng hơn, **một lead thì chưa nói được gì**.

**Kiểm chốt chặn đói dữ liệu:** `adset-truongnhom` mới tiêu 300.000, ngưỡng là 3 × 322.833 = **968.499**. Chưa chạm, chưa bật cờ đói.

### Kết luận scale

> **Chưa scale được.** Vào nhóm 40% thấp hơn mốc 60%, và CPL chưa đủ mẫu để xét. Ngoài ra vòng này **thiếu một chân**: chưa đo tỷ lệ mở email ngày 1.

### Cần gì để vòng sau chính xác hơn

- **Bật đo tỷ lệ mở email** ở công cụ email để có đủ ba chân điều kiện scale
- **Chạy đủ lead paid tới mốc 10** thì đèn CPL mới có nghĩa
