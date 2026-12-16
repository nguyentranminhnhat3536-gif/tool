---
name: tong-hop-usp
description: Ghép Từ khoá × GAP × Năng lực thật thành 5 ứng viên USP, lấy GAP làm gốc. Bước 1 của Agent ④ /usp.
---

# Tổng hợp USP

## Mục tiêu

Ghép ba vế thành **5 ứng viên USP** để bước 2 chấm điểm và chốt một.

> **USP = Từ khoá (cầu đã chứng minh) × GAP (chỗ chưa ai làm tốt) × Năng lực thật**

## Đầu vào

- **Từ khoá trụ** — `01-tu-khoa.csv`, `du-an.json → tu_khoa_tru`
- **Ba GAP đã chốt** — `03-gap.md`
- **Năng lực thật** — `02-canvas.md`, ba ô Key Resources · Activities · Partners
- **`kho/ngon-ngu-khach.md`** — câu chữ khách nói thật
- **`kho/usp-da-kiem-chung.md`** — USP đã loại ở vòng trước

## Luật ghép: GAP làm gốc

Không tổ hợp mù. 10 từ khoá trụ × 3 GAP là 30 tổ hợp — phần lớn vô nghĩa.

**Bắt đầu từ GAP**, vì ba GAP đó **đã bị lọc kỹ nhất**: chúng đi qua ma trận 2×2 của ③, tức là đã sàng theo cả *độ trống* lẫn *năng lực thật của mình*. Nghĩa là chúng mang sẵn một phần vế ba. Trong khi 10 từ khoá trụ mới chỉ lọc theo cầu.

Bắt đầu từ thứ đã lọc kỹ nhất thì ít việc thừa nhất.

### Ba GAP ra năm ứng viên bằng cách nào

Mỗi GAP sinh được **nhiều hơn một** ứng viên, vì cùng một chỗ trống vẫn chiếm được bằng vài đường khác nhau:

| Cách rẽ nhánh | Nghĩa là |
|---|---|
| Ghép **từ khoá khác** | Cùng GAP, nhưng nói với người đang gõ một từ khác |
| Ghép **năng lực khác** | Cùng GAP, nhưng chiếm bằng một thế mạnh khác của mình |
| Ghép **tệp khác** | Cùng GAP, nhưng nhắm vào tệp còn lại |

Gom hết nhánh rồi lấy **5 cái mạnh nhất**. Không đủ 5 thì **báo thiếu, không độn cho đủ số**.

### GAP không sinh được ứng viên nào

Có GAP tìm mãi không ra từ khoá nào nói tới nó, hoặc mình không có năng lực nào chiếm được. **Báo ra** — đó là phát hiện có ích cho vòng sau, không phải lỗi phải giấu.

## Cách làm

### 1. Đọc ba GAP đã chốt

Mỗi GAP mang theo: loại · độ trống · năng lực nào ③ đã chỉ ra · bằng chứng.

### 2. Với mỗi GAP, tìm từ khoá trụ nói đúng vấn đề đó

Từ khoá phải **nói về chính vấn đề mà GAP đó bỏ trống**, không phải từ khoá cùng ngách chung chung.

Không tìm được từ khoá nào khớp → ghi lại, GAP đó tạm không sinh ứng viên.

### 3. Xác nhận năng lực với canvas

③ đã chỉ ra năng lực khi chấm ma trận. Mở `02-canvas.md` **kiểm lại**, và xem còn năng lực nào khác cũng chiếm được GAP đó không — mỗi năng lực khác là một nhánh ứng viên mới.

**Chỉ dùng năng lực có thật trong canvas.** Không tự thêm.

### 4. Viết mệnh đề bằng chữ của khách

Mở `kho/ngon-ngu-khach.md`, dùng **chữ khách nói thật** ngay từ bước này. Mệnh đề viết bằng ngôn ngữ khách sẽ lộ ngay nó có tự nhiên hay không — và bước 2 chấm chiều *"độ tin khi mình nói"* cũng sát hơn.

Kho rỗng thì viết bằng chữ thường dùng trong ngách, đánh dấu là chưa có câu khách thật.

### 5. Gắn dẫn chứng

Mỗi ứng viên kèm **một hai câu khách nói thật** chứng minh hướng đó có người cần.

### 6. Gom, lấy 5, loại trùng kho

Đối chiếu `kho/usp-da-kiem-chung.md`: ứng viên nào trùng với USP **đã bị loại** vòng trước thì bỏ, trừ khi nói rõ được vòng trước trượt vì sao và lần này khác chỗ nào.

## Hình dạng một ứng viên

Mệnh đề ngắn, kèm **trích dẫn đích danh ba vế**. Chưa cần gọt thành câu định vị hoàn chỉnh — đó là việc của bước 3, và gọt chữ cho 4 ứng viên sắp bị loại là phí công.

```
Ứng viên A
Mệnh đề: "Dạy chốt sale từ băng ghi âm cuộc gọi thật, không dạy lý thuyết"

├── Từ khoá : "khách chê đắt không biết đáp sao" — cầu cao, tầng MOFU
├── GAP     : GAP nỗi đau — trống hẳn, đối thủ mạnh nhất nhóm không bài nào đụng tới
├── Năng lực: Key Resources — 200+ bản ghi cuộc gọi thật, gần như không ai khác có
└── Khách nói: "e làm sale 2 năm r mà cứ khách chê đắt là e đứng hình luôn ạ"
```

## Đầu ra

1. **5 ứng viên** theo đúng khuôn trên
2. **Bảng nguồn gốc** — ứng viên nào mọc từ GAP nào, để bước 2 thấy được nếu cả 5 dồn vào một GAP
3. **GAP không sinh được ứng viên** — nêu rõ thiếu từ khoá hay thiếu năng lực
4. **Ứng viên bị loại vì trùng kho** — nếu có

## Luật cấm

- **Mỗi ứng viên phải trích dẫn đích danh** từ khoá nào, GAP nào, năng lực nào. Không nói chung chung.
- **Không ghép với năng lực không có trong canvas.** Vế ba lấy từ ②, không tự thêm.
- **Không độn cho đủ 5.** Thiếu thì báo thiếu.
- **Không đề xuất lại USP đã bị loại trong kho** mà không giải thích.
- **Không tổ hợp mù** rồi để bước 2 lọc hộ. Lọc ngay từ đây.
- Từ khoá phải nói **đúng vấn đề GAP bỏ trống**, không phải từ khoá cùng ngách chung chung.

## Ví dụ

*Khoá học chốt sale*. Ba GAP từ ③, kho ngôn ngữ khách đã có dữ liệu.

**Ứng viên A** — mọc từ GAP nỗi đau
Mệnh đề: *"Dạy chốt sale từ băng ghi âm cuộc gọi thật, không dạy lý thuyết"*
Từ khoá *"khách chê đắt không biết đáp sao"* · GAP nỗi đau, trống hẳn · Key Resources: 200+ bản ghi cuộc gọi thật
Khách nói: *"e làm sale 2 năm r mà cứ khách chê đắt là e đứng hình luôn ạ"*

**Ứng viên B** — cùng GAP nỗi đau, **rẽ nhánh sang từ khoá khác**
Mệnh đề: *"Kịch bản theo đuổi khách sau lần gặp đầu, rút từ ca thật"*
Từ khoá *"cách theo đuổi khách sau lần gặp đầu"* · cùng GAP · cùng bản ghi cuộc gọi
Khách nói: *"sao mọi người xử lý kiểu gì khi khách bảo để em suy nghĩ thêm"*

**Ứng viên C** — mọc từ GAP cách làm
Mệnh đề: *"Học bằng video mổ băng, xem người thật chốt thật"*
Từ khoá *"khách chê đắt không biết đáp sao"* · GAP cách làm: không ai làm video, ai cũng PDF · Key Activities: nghề mổ băng ghi âm

**Ứng viên D** — mọc từ GAP tệp
Mệnh đề: *"Khung nhân bản cách bán của trưởng nhóm ra cả đội"*
Từ khoá *"cách training đội sale mới"* · GAP tệp: tệp trưởng nhóm chỉ 2 bên phục vụ · Key Partners: 2 trưởng phòng cho mượn đội làm case study
Khách nói: *"em muốn tháng nào cũng đạt KPI mà ko phải xin xỏ khách"*

**Ứng viên E** — GAP cách làm, **rẽ nhánh sang tệp còn lại**
Mệnh đề: *"Buổi mổ băng trực tiếp cho cả đội sale, không phải khoá quay sẵn"*
Từ khoá *"cách training đội sale mới"* · cùng GAP cách làm · Key Activities: mổ băng + Key Partners: đội thật để làm mẫu

**Bảng nguồn gốc:** GAP nỗi đau → A, B · GAP cách làm → C, E · GAP tệp → D.
Ba GAP đều sinh được ứng viên, không GAP nào bị bỏ trống. Không ứng viên nào trùng với USP đã loại trong kho.
