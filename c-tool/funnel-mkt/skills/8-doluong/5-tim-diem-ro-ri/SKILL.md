---
name: tim-diem-ro-ri
description: So từng bước phễu với dự toán, chỉ ra bước đang tụt và bắn về đích danh agent phải sửa. Bước 5 của Agent ⑧ /doluong.
---

# Tìm điểm rò rỉ

## Mục tiêu

So **từng mốc phễu** với dự toán bước 1 → chỉ ra mốc đang tụt → **bắn về đích danh agent phải sửa**.

Bài nghiệm thu #13 của dự án (`KE-HOACH.md:338`): khi opt-in thấp phải chỉ đích danh *"sửa ở ⑥ `/phanphoi`"* — **không được nói chung chung**.

## Cổng 30 lead — chặt hơn mọi bước khác

Bước 3 và bước 4 dùng cổng **10 lead**. Bước 5 đòi **30 lead** ở mốc đang xét.

Lý do: bật nhầm một cái đèn thì sửa một dòng. **Bắn nhầm mũi tên thì kéo cả một agent đi làm lại** — ⑥ dựng lại landing, ⑤ làm lại quà. Sai ở đây đắt hơn hẳn.

Với tỷ lệ vào nhóm 65%, 30 lead cho khoảng 20 người vào nhóm — đủ để một lệch 20% không phải do một hai người.

Chưa đủ 30 lead → ghi `chưa đủ mẫu`, **vẫn lập bảng so để anh/chị nhìn**, nhưng **không bắn mũi tên nào**.

## Năm mốc phễu — ba mốc phải nhập tay

| Mốc | Dự toán từ | Số thật lấy đâu |
|---|---|---|
| Lead | Bước 1 | ✅ Bước 2 |
| Vào nhóm kín | Bước 1 · mặc định 65% | ✅ Bước 4 (đếm tay) |
| **Chốt Zoom 1** | Bước 1 · mặc định 10–15% | ⚠️ **Nhập tay** |
| **Chốt Zoom 2 vớt** | Bước 1 · mặc định 10–15% | ⚠️ **Nhập tay** |
| **Follow-up** | Bước 1 · mặc định 3% | ⚠️ **Nhập tay** |

> **Ba mốc cuối là mở rộng có chủ ý.** `docs/mo-hinh-goc.md` mục 5 đặt ranh giới ở Đợt 0: *"quy trình Zoom và kịch bản chốt sale nằm sau bước thu lead, ngoài phạm vi 8 bước của đợt này."*
>
> Ở đây ta **cố ý vượt ranh đó** — không phải quên. Không có ba mốc này thì dự toán bước 1 có năm tầng mà đo chỉ được hai, và ROAS thật không bao giờ đối chiếu được.
>
> ⑧ **không** dựng quy trình Zoom. Nó chỉ **nhận ba con số** anh/chị đếm được và đem so.

Hỏi ba số bằng **một bảng, một lần**: số đơn chốt ở Zoom 1 · ở Zoom 2 vớt · qua follow-up, cùng kỳ với lô lead đang xét.

Chưa có số nào thì để trống và ghi rõ **mốc đó không đánh giá được**, không điền 0. Số 0 nghĩa là *đã chạy mà không ai chốt*; để trống nghĩa là *chưa chạy hoặc chưa đếm*. Hai chuyện khác hẳn nhau.

## Hai cách xếp, một cách quyết

Mỗi mốc tính **hai con số**, và chúng thường chỉ về hai hướng khác nhau:

| Con số | Công thức | Dùng để |
|---|---|---|
| **% lệch** | (thật − dự toán) / dự toán | **Để nhìn.** In ra cho anh/chị thấy mốc nào lệch xa |
| **Mất người** | dự toán − thật, tính bằng người | **Để quyết.** Đây là tiêu chí chốt mũi tên |

**Xếp bảng theo % lệch. Chốt mũi tên theo mất người.**

Vì sao tách vai: % lệch nhạy với mốc cuối phễu — một mốc dự toán 0,6 đơn mà thật 0 đơn thì lệch **−100%**, nghe như thảm hoạ, nhưng thực tế chỉ mất **0,6 người**. Trong khi mốc vào nhóm lệch −30% có thể mất **8 người**. Sửa chỗ mất 8 người mới đáng.

> **Mặt yếu phải biết:** mốc đầu phễu có số tuyệt đối lớn nên hay thắng theo tiêu chí này. Vì vậy **luôn in cả cột % lệch** — để anh/chị tự thấy khi một mốc cuối đang hỏng nặng về tỷ lệ, dù chưa đáng bắn.

**Không đặt ngưỡng "bao nhiêu % thì gọi là rò rỉ".** Dự toán vòng 1 vốn là ước lượng theo mô hình gốc; lấy nó làm chuẩn nhị phân là giả vờ nó chính xác. Chỉ xếp hạng và báo mốc đứng đầu.

## Bắn về đích danh

Dùng đúng bảng mũi tên trong `agents/doluong.md`, không tự chế địa chỉ mới:

| Thấy gì | Bắn về | Sửa gì |
|---|---|---|
| CPL cao theo từ khoá | ① | Bỏ từ khoá đắt, nhân từ khoá rẻ |
| Comment · inbox · trả lời form | ② | Nỗi đau mới, ngôn ngữ khách thật |
| Đối thủ xuất hiện khi chạy ads | ③ | Cập nhật hồ sơ, tìm gap mới |
| Lead về sai người (trượt tệp) | ④ | Siết USP và câu lọc tệp |
| Tỷ lệ tiêu thụ quà thấp | ⑤ | Đổi định dạng, rút ngắn quà |
| **Opt-in thấp · vào nhóm < 60%** | **⑥** | **Sửa landing, thank-you, kịch bản inbox** |
| CPL vượt trần · engagement tụt | ⑦ | Kill ad set, đổi hook, đổi creative |

Mỗi mũi tên phải có đủ ba phần: **agent nào · sửa cái gì · dựa trên số nào**.

**Chỉ bắn một mũi tên mỗi vòng.** Bắn ba cái cùng lúc thì ba agent cùng sửa, và vòng sau không biết cái nào có tác dụng.

## Đầu ra

Ghi vào `du-an/{slug}/08-do-luong/`:

1. **Bảng so năm mốc** — dự toán · thật · % lệch · mất người, xếp theo % lệch
2. **Cỡ mẫu** ở mốc đang xét, và đã qua cổng 30 lead chưa
3. **Một mũi tên** — agent · việc phải sửa · số làm căn cứ. Hoặc câu `chưa đủ mẫu, chưa bắn`
4. **Mốc không đánh giá được** — liệt kê rõ, phân biệt *để trống* với *bằng 0*

## Kiểm trước khi xuất

- Bảng có đủ **cả hai cột** % lệch và mất người
- Mũi tên chốt theo **mất người**, không theo % lệch
- **Đúng một mũi tên**, có đủ agent · việc · số căn cứ
- Chưa đủ 30 lead thì **không có mũi tên nào**
- Mốc chưa đếm để **trống**, không điền 0
- Agent được bắn nằm trong bảng mũi tên, không phải địa chỉ tự chế

## Luật cấm

- **Cấm kết luận chung chung.** Mọi phát hiện chỉ đích danh agent và việc phải sửa.
- **Chỉ một mũi tên mỗi vòng**, chọn theo mất người.
- **Không bắn khi chưa đủ 30 lead.**
- **Không đổ lỗi cho quảng cáo khi số cho thấy lỗi ở landing.**
- **Không điền 0 cho mốc chưa đếm.**
- **Không đặt ngưỡng % để phân loại rò rỉ.** Chỉ xếp hạng.
- ⑧ **không dựng quy trình Zoom**, chỉ nhận số đã đếm.
- Không tự sửa file của agent bị bắn; ghi phát hiện rồi báo.

## Ví dụ

Dự toán bước 1, tỷ lệ mặc định: vào nhóm **65%** · Zoom 1 **10%** · Zoom 2 vớt **10%** · follow-up **3%**.

### Tình huống 1 — vòng 1, mới 10 lead

| Mốc | Dự toán | Thật | % lệch | Mất người |
|---|---|---|---|---|
| Vào nhóm | 6,5 | **4** | −38,5% | **2,50** |
| Chốt Zoom 1 | 0,65 | 0 | −100% | 0,65 |
| Chốt Zoom 2 vớt | 0,59 | 0 | −100% | 0,59 |
| Follow-up | 0,16 | 0 | −100% | 0,16 |

Xếp theo % lệch thì ba mốc cuối cùng đứng đầu ở −100%. Nhưng cả ba cộng lại mới mất **1,4 người**, trong khi mốc vào nhóm mất **2,5 người**.

→ **Chưa bắn mũi tên nào.** Mới **10 lead**, chưa qua cổng 30.

Ghi: *"Vào nhóm 40% đang là mốc mất nhiều người nhất, nhưng cỡ mẫu 10 lead chưa đủ để bắn. Chạy thêm tới 30 lead rồi xét lại."*

### Tình huống 2 — đủ 40 lead

| Mốc | Dự toán | Thật | % lệch | Mất người |
|---|---|---|---|---|
| Vào nhóm | 26,0 | **18** | −30,8% | **8,00** |
| Chốt Zoom 1 | 2,60 | 2 | −23,1% | 0,60 |
| Chốt Zoom 2 vớt | 2,34 | 1 | −57,3% | 1,34 |
| Follow-up | 0,63 | 0 | −100% | 0,63 |

Bảng xếp theo % lệch đưa **follow-up** lên đầu (−100%). Nhưng follow-up chỉ mất **0,63 người**.

→ **Chốt theo mất người: mốc vào nhóm, mất 8 người.**

### Mũi tên

> **Bắn về ⑥ `/phanphoi`.**
> **Sửa:** thank-you page và kịch bản đẩy vào nhóm kín.
> **Căn cứ:** vào nhóm **45%** (18/40), dự toán 65%, mất **8 người** — mốc mất nhiều nhất trong năm mốc. Cỡ mẫu 40 lead, đã qua cổng 30.

Đúng bài nghiệm thu #13: chỉ đích danh ⑥, không nói *"cần tối ưu phễu"*.

**Không bắn kèm mũi tên thứ hai** dù follow-up lệch −100% — để vòng sau còn biết việc sửa ⑥ có tác dụng hay không.
