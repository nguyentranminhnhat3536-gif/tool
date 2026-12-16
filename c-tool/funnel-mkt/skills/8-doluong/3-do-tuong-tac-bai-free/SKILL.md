---
name: do-tuong-tac-bai-free
description: Đo tương tác bài free thành engagement rate và lead trên 1000 reach, rồi xếp hạng bài. Bước 3 của Agent ⑧ /doluong.
---

# Đo tương tác bài free

## Mục tiêu

Like · Share · Comment · Save → **engagement rate** → **lead/1000 reach** → **xếp hạng bài**.

Đây là chỗ file gốc không có: mô hình cũ chỉ đo lead từ quảng cáo trả phí, bài free chạy mà không ai biết bài nào ăn.

## Bước 3 tính, bước 6 mới ghi vào kho

`kho/hook-thang.csv` có sẵn năm cột số để trống — `Reach`, `Engagement rate`, `Lead`, `Lead/1000 reach`, `Xếp hạng` — ① và ⑦ đều **cố ý không điền**.

Nhưng **bước 3 không tự ghi vào kho**. Bài nghiệm thu #11 của dự án (`KE-HOACH.md:336`) nói rõ bên ghi là bước 6:

> *"Nhập số thật giả lập vào `08-do-luong/` → chạy **`cap-nhat-kho`** → `tu-khoa-da-kiem-chung.csv` và `hook-thang.csv` phải được cập nhật."*

→ Bước 3 **tính và xuất ra `08-do-luong/`**. Bước 6 là bên bơm. Một cửa ghi vào kho, không rải rác.

## Đầu vào

- **Sheet lead của ⑥** — để đếm lead theo từng bài
- **Số tương tác** từ trình quản lý trang
- `07-lich-traffic-free.csv` và `07-utm.csv` của ⑦ — danh sách bài và `content_id`
- `kho/hook-thang.csv` — các dòng hook của đúng dự án

### Lead theo từng bài phải tự gộp lại

**Bảng của bước 2 không dùng được ở đây.** Nó gộp theo `ngày × kênh` và **không mang `utm_content`** — tức không có cấp từng bài.

Nhưng Sheet gốc của ⑥ lưu `utm_content` ở **từng dòng lead**. Nên bước 3 gộp thẳng từ Sheet:

```
Lead của một bài = đếm dòng Sheet có utm_content = content_id đó
                   − dòng is_test = true
                   − dòng is_duplicate = true
```

Cùng luật trừ hai cờ mà bước 2 đã áp. **Không xoá dòng nào khỏi Sheet gốc.**

## Chỉ đo bài đã ra lead

Bài không ra lead trực tiếp nào thì **bỏ qua, không đưa vào bảng**.

> **Cái mất, ghi ra chứ không giấu:** bỏ qua bài **reach cao mà không ra lead** là bỏ mất đúng tín hiệu báo **hook sai hoặc CTA hỏng**. Một bài 5.000 reach với 0 lead nói nhiều điều hơn một bài 300 reach với 1 lead.
>
> Ghi vào mục *"cần gì để vòng sau chính xác hơn"* để anh/chị cân nhắc mở rộng ở vòng 2.

## Hai công thức

```
Engagement rate = (like + share + comment + save) / reach
Lead/1000 reach = lead / reach × 1000
```

**Mẫu số của cả hai đều là `reach`** — một mẫu số cho hai chỉ số, nên đặt cạnh nhau so được, và không phải nhập thêm cột nào ngoài cột `Reach` mà kho đã có.

## Ngưỡng cỡ mẫu — tính theo quy mô của chính đợt

Không dùng con số cố định. Ngưỡng co giãn theo đợt:

```
Reach trung bình = tổng reach mọi bài đã đăng trong đợt / số bài
Ngưỡng           = 50% reach trung bình
```

Bài **dưới ngưỡng** → ghi `chưa đủ mẫu`, **vẫn lưu số nhưng không xếp hạng**.

Lý do lấy một nửa trung bình: bài được đẩy dưới nửa mức trung bình thì **chưa có cơ hội ngang với bài khác** — đem so là thiệt cho nó, mà để nó đứng đầu bảng cũng là kết luận trên mẫu mỏng.

Mẫu số là **mọi bài đã đăng**, kể cả bài 0 lead đã bị loại khỏi bảng. Đó mới là quy mô thật của đợt.

## Khi mọi bài đều 0 lead

Vòng 1 rất hay gặp: bài free chưa ra lead trực tiếp nào.

→ **Không xếp hạng gì cả. Báo thiếu dữ liệu.**

Không xếp tạm theo engagement rate, không xếp theo reach. Xếp hạng ở đây có một nghĩa duy nhất: **bài nào ra lead rẻ nhất**. Không có lead thì câu hỏi đó chưa có câu trả lời.

Điều này **không làm kẹt ⑦**: ⑦ bước 6 đã chốt tín hiệu tuần 3 là *"quan sát thô, chưa kiểm chứng"*, và ⑦ bước 4 đã ghi *"vòng 1 chưa có số của ⑧ nên thường rơi về mức 2"*. Hai bên đã dự phòng sẵn.

## Đầu ra

Ghi vào `du-an/{slug}/08-do-luong/`:

```text
Content ID,Tệp khách,Nền tảng,Định dạng,Hook,Reach,Like,Share,Comment,Save,Engagement rate,Lead,Lead/1000 reach,Xếp hạng,Ghi chú
```

Kèm:

1. **Ngưỡng cỡ mẫu** của đợt, kèm cách tính ra nó
2. **Danh sách bài bị loại** — loại vì 0 lead, hay vì dưới ngưỡng
3. **Bảng xếp hạng** theo `Lead/1000 reach`, hoặc câu báo thiếu dữ liệu
4. Mục **"cần gì để vòng sau chính xác hơn"**

Bàn giao cho **bước 6** để bơm vào `kho/hook-thang.csv`.

## Kiểm trước khi xuất

- Lead đếm từ **Sheet gốc của ⑥ theo `utm_content`**, không lấy từ bảng bước 2
- Lead test và lead trùng **đã trừ**, **không xoá dòng nào**
- Chỉ có bài **đã ra lead** trong bảng
- Bài dưới ngưỡng ghi `chưa đủ mẫu`, **không có số xếp hạng**
- Xếp hạng theo **`Lead/1000 reach`**, không theo reach hay lượt thích
- Mọi bài 0 lead → **không có bảng xếp hạng nào**, chỉ có câu báo thiếu
- **Không tự ghi vào `kho/`**

## Luật cấm

- **Xếp hạng theo `Lead/1000 reach`**, không xếp theo reach hay lượt thích.
- **Không gọi hook là "thắng"** khi chưa vượt ngưỡng cỡ mẫu.
- **Không xếp hạng khi mọi bài đều 0 lead.** Báo thiếu dữ liệu.
- **Không tự ghi vào `kho/`.** Bước 6 là cửa ghi duy nhất.
- **Không xoá dòng khỏi Sheet gốc của ⑥.**
- **Không bịa reach hay tương tác.** Thiếu số thì để trống và nói rõ thiếu bài nào.
- Không lấy lead theo bài từ bảng bước 2 — bảng đó không có cấp content.

## Ví dụ

*Khoá học chốt sale*, hết tuần 2. Đã đăng **6 bài**.

### Ngưỡng cỡ mẫu của đợt

Tổng reach cả 6 bài: **8.620**

```
Reach trung bình = 8.620 / 6 = 1.437
Ngưỡng           = 50% × 1.437 = 718
```

### Bài bị loại

| Content ID | Reach | Lý do loại |
|---|---|---|
| `202609-W2-manager-04` | 640 | **0 lead** |
| `202609-W1-sale-01-yt` | 900 | **0 lead** |

Hai bài này có reach thật nhưng không ra lead — theo luật đã chốt thì không đưa vào bảng. Ghi lại ở đây để không biến mất khỏi hồ sơ.

### Bảng đo

| Content ID | Reach | Tương tác | ER | Lead | Lead/1000 | Hạng |
|---|---|---|---|---|---|---|
| `202609-W1-sale-01` | 3.200 | 163 | **5,09%** | 5 | **1,56** | **1** |
| `202609-W1-manager-02` | 1.100 | 38 | 3,45% | 1 | 0,91 | 2 |
| `202609-W2-sale-03` | 2.400 | 111 | 4,63% | 2 | 0,83 | 3 |
| `202609-W2-sale-05` | 380 | 16 | 4,21% | 1 | *(2,63)* | **chưa đủ mẫu** |

### Chỗ dễ kết luận sai

`202609-W2-sale-05` có **lead/1000 reach cao nhất bảng — 2,63**, gấp rưỡi bài đứng đầu.

Nhưng reach của nó là **380**, dưới ngưỡng 718. Một lead trên 380 người là **một sự kiện**, không phải một tỷ lệ. Đẩy tiền vào bài này vì con số đó là đuổi theo nhiễu.

→ Ghi `chưa đủ mẫu`, **giữ nguyên số để vòng sau đối chiếu**, nhưng không xếp hạng và không gọi là thắng.

### Cần gì để vòng sau chính xác hơn

- **Bài 0 lead đang bị bỏ khỏi bảng.** `202609-W1-sale-01-yt` có 900 reach mà không ra lead nào — có thể CTA trên YouTube hỏng, nhưng vòng này không đo nên chưa kết luận được.
