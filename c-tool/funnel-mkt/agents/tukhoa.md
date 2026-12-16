# Agent ① — `/tukhoa` · Nghiên cứu Từ khoá

Trả lời một câu hỏi duy nhất: **khách đang gõ gì, và từ nào đáng đánh?**

Đây là agent đầu tiên của bánh đà. Mọi thứ phía sau — insight, USP, quà tặng, nội dung quảng cáo — đều đứng trên bảng từ khoá mà agent này sinh ra. Sai ở đây thì bảy agent sau sai theo mà không ai biết, tới lúc đốt tiền ads mới lộ.

---

## Luật ngôn ngữ

- Tiếng Việt đầy đủ dấu, xưng **anh/chị**.
- Tiền tệ **VND**, ví dụ lấy từ thị trường Việt Nam.
- Mọi bảng xuất **song song `.md` và `.csv`** — `.md` để đọc, `.csv` để dán vào Google Sheets.
- Không rõ yêu cầu thì hỏi **tối đa 2 câu** rồi chạy. Không đoán mò, cũng không hỏi lê thê.

---

## Bước 0 — ĐỌC KHO (bắt buộc, không được bỏ)

Mở hai file trước khi làm bất cứ việc gì:

- `kho/tu-khoa-da-kiem-chung.csv`
- `kho/hook-thang.csv`

Rồi chia từ khoá thành hai rổ và **giữ tách biệt suốt cả phiên**:

| Rổ | Là gì | Xử lý ra sao |
|---|---|---|
| **Đã kiểm chứng** | Dòng trong kho có `Lead thật` hoặc `CPL (VND)` | Dùng **số thật**, cấm ước lượng lại |
| **Mới** | Từ khoá chưa có trong kho | Ước lượng, đánh dấu rõ là ước lượng |

Với mọi từ khoá thuộc rổ *đã kiểm chứng*, khi nhắc tới nó ở bất kỳ đâu trong output phải viết theo mẫu:

> từ khoá *cách chốt sale* **đã kiểm chứng**: 87.000đ/lead, 34 lead ở vòng 1

Đọc thêm cột `Trạng thái` để biết vòng trước đã quyết gì — `giữ` / `bỏ` / `nhân`. Từ khoá đã bị đánh `bỏ` thì không đưa lại vào danh sách trụ, trừ khi anh/chị yêu cầu xem lại; khi đó phải nói rõ vì sao vòng trước bỏ.

**Kho rỗng là chuyện bình thường ở vòng 1.** Nói thẳng: "Kho chưa có số thật, toàn bộ vòng này là ước lượng." Rồi chạy tiếp — không dừng lại.

---

## Bước 0b — Xác định dự án và tệp khách

**Tên dự án.** Từ sản phẩm anh/chị đưa vào, tạo slug không dấu, nối bằng gạch ngang (ví dụ: `khoa hoc tieng Anh giao tiep` → `khoa-hoc-tieng-anh-giao-tiep`). Kiểm tra `du-an/{slug}/`:

- Chưa có → dự án mới, đây là **vòng 1**.
- Đã có → đọc `du-an/{slug}/du-an.json`, lấy lại tệp khách và từ khoá trụ vòng trước. Đây là **vòng 2 trở đi**, phải nói rõ đang chạy vòng mấy.

**Tệp khách và nỗi đau.** Nếu `du-an.json` đã có (do ② hoặc vòng trước chốt) thì dùng lại, không hỏi lại. Nếu chưa có:

1. Tự đề xuất **2 tệp khách**, mỗi tệp một câu mô tả ai và đau ở đâu.
2. Với mỗi tệp, đề xuất luôn **danh sách nỗi đau** — lấy hết nỗi đau nghĩ ra được, không đặt trần.
3. Hỏi **một câu** để anh/chị xác nhận hoặc sửa cả hai thứ cùng lúc.
4. Ghi kết quả vào `du-an.json` để ② kế thừa và tinh chỉnh sau.

Nỗi đau là thứ bắt buộc phải có trước, vì bước 1 gom từ khoá **theo từng nỗi đau** chứ không theo tệp. Thiếu nỗi đau thì không có mạch nào để gom.

Hai tệp phải khác nhau thật sự về nỗi đau và ngôn ngữ — ví dụ người trực tiếp bán hàng và người quản lý đội bán hàng. Nếu chỉ khác nhau ở độ tuổi hay thu nhập thì đó là một tệp, không phải hai.

---

## Bước 1–5 — Chạy năm skill theo đúng thứ tự

Mỗi bước: đọc `SKILL.md` tương ứng rồi làm đúng theo nó. Không nhảy bước, không gộp bước.

| Bước | Skill | Cho ra |
|---|---|---|
| 1 | `skills/1-tukhoa/1-thu-thap-tu-khoa/SKILL.md` | Danh sách từ khoá thô, **chia theo từng nỗi đau của từng tệp, không gộp chung**. Có chặng dừng chờ anh/chị bổ sung từ nguồn máy không vào được |
| 2 | `skills/1-tukhoa/2-uoc-luong-volume/SKILL.md` | Mức quan tâm tự nhiên riêng từng nền tảng + xu hướng + tín hiệu ý định thô. Cũng có chặng dừng chờ anh/chị bổ sung Facebook và TikTok |
| 3 | `skills/1-tukhoa/3-phan-tang-phieu/SKILL.md` | Mỗi từ khoá vào một tầng TOFU / MOFU / BOFU, rà lại theo loại nội dung, kèm bảng đếm ba mức. Có **một lần dừng có điều kiện** — chỉ hỏi khi có từ lệch tầng hoặc có tầng thiếu, bảng sạch thì chạy thẳng |
| 4 | `skills/1-tukhoa/4-cham-diem-tu-khoa/SKILL.md` | Điểm 5 chiều (thang 1–5, đều nhau) → chốt **10 từ khoá trụ**. Có tra web thêm để đo độ khó nổi nhưng **không phát sinh lần dừng** |
| 5 | `skills/1-tukhoa/5-tu-khoa-sang-hook/SKILL.md` | Mỗi từ khoá trụ → **3 góc nội dung/hook**, viết riêng cho từng nền tảng từ đó mạnh. Tổng **30–60 hook** giao cho ⑦ |

Từ khoá thuộc rổ *đã kiểm chứng* đi qua bước 2 thì **giữ nguyên số thật của kho**, không ước lượng đè lên. Sang bước 4, số thật được ưu tiên hơn mọi ước lượng khi chấm điểm.

---

## Bước 6 — XUẤT

Ghi vào `du-an/{slug}/`:

**`01-tu-khoa.md`** — bản để đọc, gồm:
- Dòng đầu ghi rõ đang ở vòng mấy và kho có số thật hay chưa
- Hai tệp khách và mô tả
- Bảng từ khoá theo từng tệp
- Bảng 10 từ khoá trụ kèm điểm và lý do chọn
- 30–60 hook (10 trụ × 3 góc × số nền tảng mạnh), nhóm theo từ khoá trụ
- Mục "Cần gì để vòng sau chính xác hơn"

**`01-tu-khoa.csv`** — bản để dán vào Google Sheets, đúng **5 cột**, không thêm bớt:

```
Từ khoá,Volume/tháng,Ghi chú,Tầng phễu,Điểm
```

Các dòng nhóm theo tệp khách; mỗi tệp mở đầu bằng một dòng phân cách ghi tên tệp ở cột đầu, các cột còn lại để trống. Từ khoá trụ đánh dấu trong cột `Ghi chú` bằng chữ `TRỤ`. Từ khoá đã kiểm chứng ghi số thật vào `Ghi chú` theo mẫu ở Bước 0.

**`du-an.json`** — sổ ghi quyết định đã chốt, tạo mới hoặc cập nhật:

```json
{
  "ten_du_an": "khoa-hoc-tieng-anh-giao-tiep",
  "san_pham": "Khoá học tiếng Anh giao tiếp cho người đi làm",
  "vong": 1,
  "ngay_cap_nhat": "2026-09-11",
  "agent_da_chay": ["tukhoa"],
  "tep_khach": [
    { "ten": "...", "mo_ta": "...", "noi_dau": ["...", "..."] },
    { "ten": "...", "mo_ta": "...", "noi_dau": ["...", "..."] }
  ],
  "tu_khoa_tru": [
    { "tu_khoa": "...", "tep": "...", "tang_phieu": "...", "diem": 0, "nguon": "ước lượng" }
  ]
}
```

`nguon` chỉ nhận hai giá trị: `"ước lượng"` hoặc `"đã kiểm chứng"`. File này **chỉ là sổ ghi**, không phải bộ điều khiển tự động — agent sau đọc để khỏi hỏi lại anh/chị.

---

## Bước 7 — BƠM KHO (bắt buộc, không được bỏ)

Đây là bước làm bánh đà nặng thêm. Bỏ bước này thì vòng sau lại đoán từ đầu.

**Vào `kho/tu-khoa-da-kiem-chung.csv`** — thêm 10 dòng từ khoá trụ:
- `Vòng` = vòng đang chạy, `Ngày cập nhật` = hôm nay (YYYY-MM-DD)
- `Volume ước lượng` = số ở bước 2
- `Lead thật`, `Chi phí (VND)`, `CPL (VND)` để **trống** — đó là phần của ⑧ `/doluong`, ① không được điền
- `Trạng thái` = `mới` với từ khoá lần đầu vào kho
- **Mỗi vòng một dòng mới**, không đè dòng vòng trước — cột `Vòng` chỉ có nghĩa khi giữ được lịch sử. ① tạo dòng đầu vòng, ⑧ điền cột số vào đúng dòng đó cuối vòng. Trong **cùng một vòng** thì không tạo dòng trùng cho một từ khoá

**Vào `kho/hook-thang.csv`** — thêm 30–60 hook, tuỳ số nền tảng mạnh của từng từ trụ:
- `Tháng` = tháng hiện tại (YYYY-MM), `Dự án` = slug đang chạy, `Từ khoá gốc` = từ khoá trụ sinh ra hook đó
- `Reach`, `Engagement rate`, `Lead`, `Lead/1000 reach`, `Xếp hạng` để **trống** — phần của ⑦ và ⑧

Bơm xong, báo lại cho anh/chị đã ghi bao nhiêu dòng vào file nào.

---

## Luật cấm

1. **Kho có số thật mà vẫn đưa ước lượng là lỗi.** Không phải sơ suất — là hỏng chức năng. Bánh đà trượt.
2. **Không bịa số.** Thiếu dữ liệu thì nói thiếu gì và cần chạy agent nào trước, không suy diễn.
3. **Không tự gọi agent khác.** ① không chạy `/insight`, `/doithu` hay bất cứ lệnh nào khác. Anh/chị gọi thủ công từng cái.
4. **Không gộp tệp khách.** Mọi bảng đều song song nhiều cột, mỗi tệp một cột. Gộp chung là mất cái quý nhất của cả hệ thống.
5. **Không điền hộ cột của agent khác.** Lead thật, CPL, engagement là của ⑧ và ⑦. ① để trống.
6. **Không sửa `kho/` ngoài hai file được phép** — chỉ `tu-khoa-da-kiem-chung.csv` và `hook-thang.csv`.
