---
name: cap-nhat-kho
description: Bơm số thật vào kho theo hai pha đề xuất rồi duyệt, mỗi đích xử theo cột khoá riêng của nó. Bước 6 của Agent ⑧ /doluong.
---

# Cập nhật kho

## Mục tiêu

Bơm số thật vào **kho** — bước khiến vòng sau rẻ hơn vòng trước.

Hai bài nghiệm thu dựa vào bước này:

> **#11** (`KE-HOACH.md:336`) — *"Nhập số thật giả lập vào `08-do-luong/` → chạy `cap-nhat-kho` → `tu-khoa-da-kiem-chung.csv` và `hook-thang.csv` phải được cập nhật."*
>
> **#12** (`KE-HOACH.md:337`) — chạy `/tukhoa` lần hai phải nói được *"từ khoá X đã kiểm chứng: CPL … VND"*. Vẫn ước lượng như lần đầu nghĩa là **bánh đà chưa quay**.

## ⑧ bơm vào 7 đích, không phải 8

`kho/` có 8 mục, nhưng **`qua-tang/` thuộc ⑤** — ⑧ không đụng vào.

| # | Đích | Vòng 1 |
|---|---|---|
| 1 | `tu-khoa-da-kiem-chung.csv` | ✅ |
| 2 | `hook-thang.csv` | ✅ |
| 3 | `benchmark-cua-minh.csv` | ✅ |
| 4 | `creative-thang/` | ✅ |
| 5 | `doi-thu-theo-doi.csv` | ✅ khi có đối thủ gặp lúc chạy ads |
| 6 | `ngon-ngu-khach.md` | ⏸️ **bỏ ở vòng 1** |
| 7 | `usp-da-kiem-chung.md` | ⏸️ **bỏ ở vòng 1** |

Hai đích cuối là dạng **chữ**, mà bước 2–5 chỉ sinh ra **số**. Bỏ ở vòng 1 **không làm trống kho**: bản đồ kho trong `CLAUDE.md` ghi rõ `ngon-ngu-khach.md` do **② ⑧** bơm và `usp-da-kiem-chung.md` do **④ ⑧** bơm — chạy hết vòng 1 thì ② và ④ đã lấp chúng.

Ghi rõ trong báo cáo là **hai đích này chưa bơm và vì sao**, để vòng sau biết mà mở rộng.

## Hai pha, trong cùng một lần chạy

| Pha | Làm gì |
|---|---|
| **1 — Đề xuất** | Lập bảng *sẽ ghi gì, vào file nào, bao nhiêu dòng*. Xuất ra `08-do-luong/de-xuat-bom-kho.md` |
| **2 — Ghi** | Trình bảng cho anh/chị. **Gật thì ghi ngay trong lần chạy này.** |

Kho là tài sản quý nhất của dự án nên không ghi mù. Nhưng **duyệt nằm trong lần chạy**, không phải một bước rời — nên chạy `cap-nhat-kho` xong thì kho đã đổi, **bài nghiệm thu #11 vẫn đạt**.

Anh/chị bảo sửa dòng nào thì sửa rồi ghi; bảo dừng thì **giữ nguyên bản đề xuất** để chạy lại sau, không xoá.

## Cổng 10 lead

Chỉ số dưới **10 lead** thì **không bơm**, ghi `chưa đủ mẫu` vào bản đề xuất.

Cùng cổng với bước 3 và bước 4 — không đẻ ra con số thứ ba trong một agent. Bước 5 chặt hơn (30 lead) vì bắn nhầm mũi tên đắt hơn hẳn.

Số xấu lọt vào kho thì **vòng 2 ăn theo số đó** — và bài nghiệm thu #12 đo đúng chuyện ấy.

## Thêm dòng hay điền dòng — tuỳ đích, xem cột khoá của file

Không có một luật chung. **Nhìn cột khoá của từng file** rồi xử đúng kiểu:

| Đích | Cột khoá | ⑧ làm gì |
|---|---|---|
| `tu-khoa-da-kiem-chung.csv` | **`Vòng`** | ① tạo dòng đầu vòng → ⑧ **điền cột số** vào đúng dòng vòng đó |
| `benchmark-cua-minh.csv` | **`Vòng`** | ⑧ là người ghi duy nhất → **thêm dòng mới mỗi vòng** |
| `hook-thang.csv` | `Tháng` + `Dự án` | ①/⑦ tạo dòng → ⑧ **điền cột số**, **không đẻ dòng** |
| `creative-thang/` | thư mục | Đổi **trạng thái**, không đụng dòng nào |
| `doi-thu-theo-doi.csv` | *(không có `Vòng`)* | **Cập nhật hồ sơ cũ**, đúng luật ③ đã đặt |

Chỉ file **có cột `Vòng`** mới giữ lịch sử theo vòng — đó là nơi cần thấy một chỉ số tốt lên hay xấu đi qua các vòng.

`doi-thu-theo-doi.csv` **không có cột `Vòng`**: nó là **sổ hồ sơ**, không phải nhật ký đo. `agents/doithu.md` đã chốt *"đối thủ đã có trong kho → cập nhật dòng cũ, không tạo dòng trùng"* — ⑧ theo đúng luật đó, không đẻ hồ sơ trùng mỗi vòng.

Tinh thần chung vẫn là *"kho chỉ dày lên, không bao giờ xoá"* — nhưng dày lên theo đúng cách từng file được thiết kế.

> **Ripple sang ①, đã sửa kèm.** `agents/tukhoa.md` trước đây bắt ① *"cập nhật dòng cũ, không tạo dòng trùng"*. Hai agent ghi cùng một file bằng hai quy ước ngược nhau thì dòng của ① sẽ vĩnh viễn rỗng số, còn dòng của ⑧ thiếu `Volume ước lượng`.
>
> Nay thống nhất: **① tạo dòng đầu vòng** (điền từ khoá, tệp, tầng phễu, volume ước lượng, để trống cột số) — **⑧ điền cột số vào đúng dòng của vòng đó** cuối vòng. Sang vòng mới, cả hai cùng tạo dòng mới.

Nói cách khác ⑧ **không** đẻ dòng trùng trong cùng một vòng — nó hoàn thiện dòng ① đã tạo. Chỉ khi ① chưa tạo dòng nào cho vòng đó thì ⑧ mới thêm dòng đầy đủ.

## Ghi vào từng đích

**`tu-khoa-da-kiem-chung.csv`** — điền `Lead thật`, `Chi phí (VND)`, `CPL (VND)` vào dòng đúng vòng. Đặt `Trạng thái`: `giữ` · `bỏ` · `nhân`. ① đọc cột này ở vòng sau để loại từ khoá đắt.

**`hook-thang.csv`** — điền `Reach`, `Engagement rate`, `Lead`, `Lead/1000 reach`, `Xếp hạng` từ bước 3. Lọc đúng `Dự án`.

**`benchmark-cua-minh.csv`** — mỗi chỉ số một dòng: CPL, opt-in rate, vào nhóm %. Bắt buộc có `Cỡ mẫu`, `Vòng`, `Ngày cập nhật`. Đây là chỗ **số của mình thay dần benchmark ngành**.

**`creative-thang/`** — đổi trạng thái từ `chưa kiểm chứng` sang có số thật. **⑧ là agent duy nhất được gọi creative là "thắng"**, và chỉ khi qua cổng 10 lead.

**`doi-thu-theo-doi.csv`** — đối thủ gặp khi chạy ads, kèm `Ngày cập nhật` và `Nguồn phát hiện`.

## Đầu ra

1. **`08-do-luong/de-xuat-bom-kho.md`** — bảng sẽ ghi gì vào đâu, bao nhiêu dòng
2. **Danh sách bị chặn** vì chưa đủ 10 lead
3. **Hai đích chữ chưa bơm**, kèm lý do
4. Sau khi duyệt: **báo đã ghi bao nhiêu dòng vào file nào**

## Kiểm trước khi xuất

- Đúng **7 đích**, không nhắc `qua-tang/`
- Mỗi đích xử **đúng theo cột khoá của nó** — file có `Vòng` thì giữ lịch sử, `doi-thu-theo-doi.csv` thì cập nhật hồ sơ cũ
- Chỉ số dưới 10 lead **không có trong bản ghi**
- `benchmark-cua-minh.csv` có đủ `Cỡ mẫu` · `Vòng` · `Ngày cập nhật`
- Creative chỉ gọi là "thắng" khi qua cổng
- Duyệt xong **kho đã thật sự đổi** — nếu không thì #11 trượt
- Báo cáo có số dòng đã ghi vào từng file

## Luật cấm

- **Không ghi mù.** Phải qua bản đề xuất và được gật.
- **Không đè dòng của vòng trước** ở file có cột `Vòng`. Kho chỉ dày lên.
- **Không đẻ dòng trùng trong cùng một vòng.** Hoàn thiện dòng ①/⑦ đã tạo.
- **Không đẻ hồ sơ đối thủ trùng.** `doi-thu-theo-doi.csv` không có cột `Vòng` — cập nhật dòng cũ theo luật ③.
- **Không bơm khi chưa đủ 10 lead.**
- **Không đụng `qua-tang/`** — của ⑤.
- **Không xoá dữ liệu cũ trong kho.**
- **Không bịa `Cỡ mẫu`.**
- Bơm xong **bắt buộc báo** đã ghi bao nhiêu dòng vào file nào.

## Ví dụ

Vòng 1 kết thúc: **40 lead thật**, CPL paid **200.000 VND**, vào nhóm **45%**, xếp hạng hook từ bước 3.

### Bản đề xuất

| Đích | Ghi gì | Số dòng | Cổng 10 lead |
|---|---|---|---|
| `tu-khoa-da-kiem-chung.csv` | Lead thật · chi phí · CPL cho 3 từ khoá có lead | 3 | ✅ Qua |
| `hook-thang.csv` | Reach · ER · lead/1000 · xếp hạng cho 3 bài | 3 | ✅ Qua |
| `benchmark-cua-minh.csv` | CPL 200.000 · vào nhóm 45% | 2 | ✅ Qua |
| `creative-thang/` | Đổi trạng thái 1 creative | 1 | ✅ Qua |
| `doi-thu-theo-doi.csv` | 0 — không gặp đối thủ nào khi chạy ads | 0 | — |

**Bị chặn:** 2 từ khoá chỉ có 1–2 lead → `chưa đủ mẫu`, không bơm.

**Chưa bơm:** `ngon-ngu-khach.md` và `usp-da-kiem-chung.md` — dạng chữ, vòng này ⑧ không sinh ra. ② và ④ đã lấp trong vòng.

### Dòng ghi vào `benchmark-cua-minh.csv`

| Chỉ số | Tệp khách | Nền tảng | Giá trị của mình | Đơn vị | Vòng | Cỡ mẫu |
|---|---|---|---|---|---|---|
| CPL | Dùng chung | facebook | 200.000 | VND | 1 | 40 lead |
| Vào nhóm | Dùng chung | — | 45 | % | 1 | 40 lead |

Vòng 2 chạy lại, hai dòng **mới** với `Vòng` = 2 được thêm vào — hai dòng này vẫn nằm nguyên để so.

### Sau khi duyệt

> Đã ghi **9 dòng**: 3 vào `tu-khoa-da-kiem-chung.csv` · 3 vào `hook-thang.csv` · 2 vào `benchmark-cua-minh.csv` · 1 trạng thái trong `creative-thang/`.
> Chặn 2 từ khoá vì chưa đủ 10 lead. Chưa bơm 2 đích dạng chữ.

Giờ chạy `/tukhoa` lần hai sẽ đọc được *"từ khoá X đã kiểm chứng: CPL 200.000 VND"* thay vì đưa lại ước lượng — **bánh đà đã quay**.
