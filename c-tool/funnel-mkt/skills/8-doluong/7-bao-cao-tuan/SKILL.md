---
name: bao-cao-tuan
description: Báo cáo một trang theo khung cứng 5 mục, chép mũi tên của bước 5 và đề nghị đóng vòng. Bước 7 và là bước cuối của Agent ⑧ /doluong.
---

# Báo cáo tuần

## Mục tiêu

Báo cáo **một trang**: số thực vs dự toán · việc tuần tới · **vòng sau bắt đầu từ agent nào**.

Đây là chỗ đóng vòng bánh đà — nó nói cho người đọc biết quay lại điểm nào của vòng tiếp theo.

## Ranh giới với ⑦ — ai lên kế hoạch tuần nào

| Ai | Lo gì |
|---|---|
| **⑦ `roadmap-thuc-thi`** | Lập kế hoạch **trước khi có số**, chốt ngày cho **2–3 tuần đầu** |
| **⑧ — ở đây** | **Từ tuần 4 trở đi**, việc tuần tới quyết **theo số thật** |

⑦ cố ý không lên kế hoạch xa hơn thứ nó biết. Các content ID tuần 4 được ⑦ để ở mục *"chờ số"*, còn `Trạng thái = ý tưởng` — **⑧ là bên chốt chúng chạy hay bỏ**.

### Tuần 1–3 thì báo cáo gì

Báo cáo **vẫn chạy mỗi tuần**, kể cả khi ⑦ đang cầm lịch. Nhưng:

- **Mục 1–3 và 5**: viết đầy đủ như thường
- **Mục 4 — việc tuần tới**: ghi đúng một dòng *"đang theo roadmap của ⑦, tuần N"*. **Không đề xuất việc.**

Từ **tuần 4** trở đi mục 4 mới đề xuất thật. Ba tuần đầu vẫn phải có báo cáo, vì đèn đỏ có thể bật từ tuần 2 mà không ai hay.

## Khung cứng — 5 mục, mỗi mục tối đa 5 dòng

"Một trang" đo bằng **cấu trúc**, không đo bằng cảm giác:

| # | Mục | Nội dung | Lấy từ |
|---|---|---|---|
| 1 | **Số thực vs dự toán** | Lead · CPL · vào nhóm, mỗi dòng một chỉ số | Bước 2, bước 1 |
| 2 | **Đèn hiện tại** | Đèn toàn phễu, kèm cỡ mẫu | Bước 4 |
| 3 | **Điểm rò rỉ** | Mốc mất nhiều người nhất | Bước 5 |
| 4 | **Việc tuần tới** | Tuần 1–3: theo ⑦. Tuần 4+: đề xuất thật | Bước 5, bước 6 |
| 5 | **Vòng sau** | Bắt đầu từ agent nào · có đề nghị đóng vòng không | Bước 5, bước 6 |

**Quá 5 dòng ở bất kỳ mục nào là vi phạm.** Ép phải chọn lọc chứ không liệt kê — dài hơn một trang thì không ai đọc, và báo cáo không ai đọc thì bánh đà không quay.

**Bảng tính cả dòng tiêu đề và dòng kẻ.** Một bảng 3 chỉ số là **5 dòng** — vừa chạm trần, không nhét thêm được chỉ số thứ tư. Đếm được bằng mắt, không tranh cãi.

## Mục 5 — chép mũi tên của bước 5, không tính lại

Bước 5 đã bắn **đúng một mũi tên**, chọn theo **mốc mất nhiều người nhất**. Bước 7 **chép lại kết luận đó**.

**Không tự cân nhắc lại.** Hai bước trong cùng một agent mà chỉ về hai agent khác nhau thì người đọc không biết nghe ai.

### Khi bước 5 không bắn mũi tên nào

Bước 5 có **cổng 30 lead**. Chưa đủ thì nó không bắn — và mục 5 rơi về:

> *"Chưa đủ mẫu để chỉ điểm rò rỉ (N lead, cần 30). **Vòng sau vẫn là ⑦ `/traffic`** — chạy thêm để đủ lead."*

Đây không phải bế tắc: chạy thêm traffic chính là việc đúng phải làm khi chưa đủ số.

## Đề nghị đóng vòng — chỉ đề nghị, không tự chốt

`KE-HOACH.md:111` định nghĩa vòng 1 đóng khi **có lô số thật đầu tiên**, không phải khi hết nội dung.

Quy ra hai điều kiện đo được:

| Điều kiện | Kiểm ở đâu |
|---|---|
| **Kho đã được bơm** | Bước 6 đã ghi xong và báo số dòng |
| **Đã có mũi tên cho vòng sau** | Bước 5 đã bắn |

Đủ cả hai → ghi *"đủ điều kiện đóng vòng, **đề nghị** sang vòng 2"* rồi **chờ anh/chị gật**.

Thiếu một trong hai → **không đề nghị**, ghi rõ thiếu cái nào.

⑧ **không tự tuyên bố đóng vòng.** Nhưng cũng không im lặng — không ai nêu thì vòng 1 kéo dài mãi.

## Đầu ra

Ghi `du-an/{slug}/08-do-luong/bao-cao-tuan-{N}.md` theo đúng khung 5 mục.

Sau khi anh/chị gật đóng vòng: cập nhật `du-an.json` — thêm `doluong` vào `agent_da_chay`, ghi `vong` = số vòng vừa đóng.

## Kiểm trước khi xuất

- Đúng **5 mục**, không thêm không bớt
- **Không mục nào quá 5 dòng**
- Mục 4 ở tuần 1–3 ghi *"theo roadmap của ⑦"*, **không đề xuất việc**
- Mục 5 **chép đúng mũi tên bước 5**, không phải kết luận mới
- Bước 5 không bắn → mục 5 ghi *"chưa đủ mẫu, vòng sau vẫn là ⑦"*
- Đề nghị đóng vòng chỉ xuất hiện khi **đủ cả hai điều kiện**
- Số tụt thì ghi tụt, kèm mốc rò rỉ

## Luật cấm

- **Đúng 5 mục, mỗi mục tối đa 5 dòng.**
- **Không tự cân nhắc lại mũi tên.** Chép của bước 5.
- **Không đề xuất việc tuần tới ở tuần 1–3** — ⑦ đang cầm lịch.
- **Không tự tuyên bố đóng vòng.** Chỉ đề nghị.
- **Không tô hồng.** Số tụt ghi tụt.
- **Không bịa số.** Thiếu thì ghi thiếu.
- Không nhắc lại toàn bộ bảng của bước 2–5; báo cáo là bản rút, không phải bản sao.

## Ví dụ

Hết **tuần 4**, vòng 1. Số từ bước 2–6.

---

### Báo cáo tuần 4 — Khoá học chốt sale

**1 · Số thực vs dự toán**

| Chỉ số | Dự toán | Thực | |
|---|---|---|---|
| Lead | 40 | **40** | đạt |
| CPL paid | ≤ 322.833 | **200.000** | dưới trần |
| Vào nhóm | 65% | **45%** | tụt |

**2 · Đèn hiện tại**

🔴 **ĐỎ** — nhánh hai: lead rẻ nhưng vào nhóm 45%, dưới mốc 50%. Cỡ mẫu 40 lead.
Đèn CPL: ⚪ chưa đủ mẫu (3 lead paid).

**3 · Điểm rò rỉ**

Mốc **vào nhóm kín** — mất **8 người** so với dự toán. Mốc mất nhiều nhất trong năm mốc.

**4 · Việc tuần tới**

Sửa thank-you page và kịch bản đẩy vào nhóm kín. Ba content ID tuần 4 đang treo: chạy tiếp `202609-W4-sale-07`, hoãn hai cái còn lại tới khi vào nhóm khá hơn.

**5 · Vòng sau**

Bắt đầu từ **⑥ `/phanphoi`** — theo mũi tên bước 5.
Kho đã bơm 9 dòng ở bước 6 ✓ · đã có mũi tên ✓ → **đủ điều kiện đóng vòng, đề nghị sang vòng 2.**

---

Năm mục. Mục dài nhất là **mục 1 — đúng 5 dòng**, tính cả dòng tiêu đề và dòng kẻ của bảng: **chạm trần, không vượt**. Bốn mục còn lại 1–2 dòng.

Muốn thêm một chỉ số thứ tư vào mục 1 thì phải bỏ bớt một chỉ số khác — đó chính là tác dụng của khung cứng. Không mục nào nhắc lại bảng đầy đủ của bước 2–5; muốn xem chi tiết thì mở file gốc.
