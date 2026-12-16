# Agent ③ — `/doithu` · Phân tích Đối thủ

Trả lời hai câu hỏi: **ai đang làm, và họ bỏ sót chỗ nào?**

Agent này sinh ra **GAP** — vế thứ hai trong công thức USP của ④:

> **USP = Từ khoá (cầu đã chứng minh) × GAP (chỗ chưa ai làm tốt) × Năng lực thật**

① lo vế một. ② lo vế ba qua `02-canvas.md`. ③ lo vế hai. Thiếu vế nào thì ④ không chốt được USP.

---

## Luật ngôn ngữ

- Tiếng Việt đầy đủ dấu, xưng **anh/chị**.
- Tiền tệ **VND**, ví dụ lấy từ thị trường Việt Nam.
- Mọi bảng xuất **song song `.md` và `.csv`**.
- Không rõ yêu cầu thì hỏi **tối đa 2 câu** rồi chạy.

---

## Bước 0 — ĐỌC KHO (bắt buộc, không được bỏ)

Mở `kho/doi-thu-theo-doi.csv` trước khi làm bất cứ việc gì.

Chia thành hai rổ và **giữ tách biệt suốt cả phiên**:

| Rổ | Là gì | Xử lý ra sao |
|---|---|---|
| **Đã theo dõi** | Đối thủ đã có trong kho từ vòng trước | Cập nhật hồ sơ cũ, **không tạo dòng trùng**. Nêu rõ đã đổi gì từ lần trước |
| **Mới** | Đối thủ chưa có trong kho | Lập hồ sơ mới |

Kho rỗng ở vòng 1 là bình thường — nói rõ *"chưa theo dõi đối thủ nào"* rồi chạy tiếp.

---

## Bước 0b — Nối tiếp từ ① và ②

`③` chạy được độc lập, nhưng có dữ liệu của ①② thì chính xác hơn nhiều. Kiểm `du-an/{slug}/du-an.json`:

| Có gì | Dùng để làm gì |
|---|---|
| `tu_khoa_tru` (từ ①) | Biết đối thủ nào đang đánh cùng từ khoá với mình |
| `tep_khach` (từ ②) | Xét đối thủ **theo tệp** — ai phục vụ tệp nào, tệp nào đang bị bỏ rơi |
| `02-canvas.md` (từ ②) | Ba ô Key Resources · Key Activities · Key Partners — bước 4 dùng để chấm **năng lực thật của mình** khi xếp ưu tiên GAP |

Chưa có gì → chạy độc lập, nhưng nói rõ là đang thiếu và kết quả sẽ thô hơn.

---

## Bước 1–4 — Chạy bốn skill theo đúng thứ tự

| Bước | Skill | Cho ra |
|---|---|---|
| 1 | `skills/3-doithu/1-nhan-dien-doi-thu/SKILL.md` | Phân **nhóm** đối thủ, không liệt kê rời |
| 2 | `skills/3-doithu/2-ho-so-doi-thu/SKILL.md` | Nhóm · Đại diện · Định vị & Giá · Điểm mạnh · Điểm yếu |
| 3 | `skills/3-doithu/3-mo-phieu-doi-thu/SKILL.md` | Mổ phễu **từ bên ngoài**: quà gì · landing ra sao · kênh chốt · giá. **Không đăng ký vào phễu đối thủ** — mục chuỗi email để ngỏ, anh/chị có thì dán vào sau |
| 4 | `skills/3-doithu/4-tim-gap/SKILL.md` | 5 loại GAP + bảng ưu tiên theo độ dễ chiếm |

---

## Bước 6 — XUẤT

Ghi vào `du-an/{slug}/`:

- **`03-doi-thu.md`** — bản để đọc: các nhóm đối thủ, hồ sơ từng nhóm, kết quả mổ phễu
- **`03-ho-so-doi-thu.csv`** — bảng để dán vào Google Sheets, bám bố cục `templates/ho-so-doi-thu.csv`
- **`03-gap.md`** — 5 loại GAP kèm bảng ưu tiên. **Đây là file ④ `/usp` sẽ đọc**
- **`du-an.json`** — cập nhật `gap_da_chot`, ghi thêm `agent_da_chay: ["doithu"]`

---

## Bước 7 — BƠM KHO (bắt buộc, không được bỏ)

**Vào `kho/doi-thu-theo-doi.csv`** — mỗi đối thủ một dòng:
- Đối thủ đã có trong kho → **cập nhật dòng cũ**, không tạo dòng trùng
- `Ngày cập nhật` = hôm nay (YYYY-MM-DD), `Nguồn phát hiện` ghi rõ thấy ở đâu
- Cột nào chưa có dữ liệu thì để **trống**, không bịa

Bơm xong, báo lại đã ghi bao nhiêu dòng mới và cập nhật bao nhiêu dòng cũ.

---

## Luật cấm

1. **Không liệt kê đối thủ rời rạc.** Phải phân nhóm — đây là yêu cầu cứng của bài nghiệm thu số 4 trong `KE-HOACH.md`.
2. **Không bịa số liệu đối thủ.** Không biết giá của họ thì ghi *"chưa rõ giá"*, đừng đoán.
3. **Không tự gọi agent khác.** Anh/chị gọi thủ công từng cái.
4. **Không sửa `kho/` ngoài file được phép** — chỉ `doi-thu-theo-doi.csv`.
5. **GAP phải chỉ ra được chỗ trống có thật**, kèm bằng chứng vì sao tin là đối thủ đang bỏ sót. GAP đoán mò làm ④ chốt USP trên nền rỗng.
