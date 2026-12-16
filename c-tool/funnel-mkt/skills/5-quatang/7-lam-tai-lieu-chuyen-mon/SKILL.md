---
name: lam-tai-lieu-chuyen-mon
description: Làm checklist, template, swipe file hoặc bộ kịch bản — mỗi tệp một dạng, xuất PDF qua scripts/html-to-pdf.js. Bước 7 của Agent ⑤ /quatang.
---

# Làm tài liệu chuyên môn

## Mục tiêu

Thứ khách **mở ra là dùng được ngay**, không phải học xong mới dùng.

Chỉ chạy khi bước 1 chọn định dạng này.

## Đầu vào

- **Tên quà và lời hứa** từ bước 3
- **Bảng kiểm kê** từ bước 2 — quyết định làm được dày tới đâu
- **Nỗi đau gốc rễ** của tệp, từ ma trận insight của ②
- `kho/ngon-ngu-khach.md`

## Bốn dạng — chọn đúng một, theo nỗi đau

**Mỗi tệp một dạng.** Không ghép bộ, không làm cả bốn — khách tải về một đống rồi không mở cái nào.

Chọn theo **nỗi đau gốc rễ**, không chọn theo cái nào dễ làm:

| Dạng | Chọn khi nỗi đau là |
|---|---|
| **Checklist** | Quên bước, làm sót — biết phải làm gì nhưng hay rơi mất một khâu |
| **Template** | Mỗi lần làm lại bắt đầu từ trang trắng, không biết bố cục thế nào |
| **Swipe file** | Không biết diễn đạt ra sao, cần mẫu có sẵn để nhái theo |
| **Bộ kịch bản** | Không biết nói gì trong một tình huống cụ thể |

Chọn xong ghi rõ **vì sao dạng này khớp nỗi đau đó** — một câu là đủ, nhưng phải có.

## Độ dài — theo chất liệu, không theo trần

Không đặt số trang cố định. Đọc **bảng kiểm kê bước 2**: có bao nhiêu chất liệu thật thì làm bấy nhiêu.

Kiểm chéo với **lời hứa bước 3**. Lệch thì hạ lời hứa, không nới kiểm kê — cùng luật đã dùng ở skill 4 và 5.

Thà mỏng mà mỗi trang dùng được, còn hơn dày bằng lý thuyết độn vào.

## Giao dưới dạng PDF

Dùng lại **`scripts/html-to-pdf.js`** — đúng công cụ đã dựng cho skill 6. Viết HTML rồi chạy:

```
node scripts/html-to-pdf.js <file.html>
```

### Dạng khách phải điền thì thiết kế để in ra viết tay

**Checklist** và **template** là hai dạng khách phải điền vào. PDF không điền được trên máy — nên phải thiết kế để **in ra rồi viết tay**:

- Ô vuông để tích, đủ to để đánh dấu bằng bút
- Dòng kẻ hoặc khung trống để viết, chừa đủ chỗ
- Không nhồi chữ kín trang rồi bảo khách điền vào đâu đó

Làm PDF đặc chữ cho hai dạng này là giao một thứ không dùng được.

## Cách làm

1. Đọc **nỗi đau gốc rễ** của tệp trong ma trận của ②
2. Chọn **một** dạng khớp nỗi đau đó, ghi rõ lý do
3. Đọc bảng kiểm kê, xác định làm được dày tới đâu
4. Kiểm chéo lời hứa bước 3 — lệch thì hạ lời hứa
5. Viết nội dung: **mỗi mục phải dùng được ngay**
6. Dựng HTML, chạy `scripts/html-to-pdf.js`
7. **Mở PDF ra kiểm thật** — đúng số trang, không vỡ chữ, ô điền đủ chỗ

Bước 7 không được bỏ. Sinh ra file không có nghĩa là file dùng được.

## Đầu ra

Với mỗi tệp:

| Mục | Nội dung |
|---|---|
| Dạng đã chọn | Một trong bốn, kèm lý do khớp nỗi đau |
| Nội dung | Viết đầy đủ, mỗi mục dùng được ngay |
| File HTML | Bản dựng |
| File PDF | Đã chạy script và **đã mở kiểm** |
| Ghi chú in ấn | Nếu là checklist hay template: đã chừa chỗ viết chưa |

## Luật cấm

- **Mỗi tệp đúng một dạng.** Không ghép bộ.
- **Chọn dạng theo nỗi đau, không theo cái dễ làm.**
- **Không nhồi lý thuyết để trông cho dày.** Thà mỏng mà dùng được.
- **Không đặt trần độ dài cứng** — theo chất liệu bước 2.
- **Không hứa dày hơn kiểm kê cho phép.** Hạ lời hứa, không nới kiểm kê.
- **Checklist và template phải chừa chỗ viết tay.**
- **Không coi là xong khi mới sinh ra file.** Phải mở PDF kiểm.

## Ví dụ

*Khoá học chốt sale*, **tệp B — trưởng nhóm quản lý đội sale**. Bước 1 chọn tài liệu chuyên môn, bước 3 đặt tên *"Viết ra cách anh/chị đang bán — khung training 4 tuần cho đội"*.

**Nỗi đau gốc rễ** (từ ma trận ②): *sợ bị cấp trên nhìn nhận là quản lý không nhân bản được kết quả của chính mình*.

**Dạng chọn: Template.**
Lý do: đau không phải vì quên bước, cũng không phải vì không biết nói gì — mà vì **mỗi lần training lại bắt đầu từ trang trắng**, không có khung để rót cách bán của mình vào. Template đúng chỗ đó.

**Độ dài:** bảng kiểm kê có buổi training tháng 3 ở mức *phải sửa* — cắt còn phần khung là đủ dựng 4 tuần. Lời hứa bước 3 nói khung 4 tuần kèm mẫu bảng theo dõi. **Khớp.**

**Bố cục:** mỗi tuần một trang, mỗi trang gồm
- Mục tiêu tuần đó — in sẵn
- Ba ô trống để trưởng nhóm điền tình huống thật của đội mình
- Bảng theo dõi cuối trang, kẻ dòng sẵn để ghi tay

**Kiểm in ấn:** ba ô trống mỗi trang chừa đủ bốn dòng viết tay. Bảng theo dõi kẻ sẵn 8 dòng cho đội tối đa 8 người.

**Xuất file:**
```
node scripts/html-to-pdf.js du-an/{slug}/05-qua-tang/tep-b/khung-training.html
```
Mở PDF kiểm: 4 trang, chữ không vỡ, ô điền đủ chỗ.

---

Chú ý vì sao không chọn **bộ kịch bản** cho tệp này dù nghề bán hàng nghe rất hợp với kịch bản: kịch bản giải nỗi đau *"không biết nói gì"* — đó là nỗi đau của **tệp A**, người trực tiếp đi gặp khách. Tệp B không thiếu lời để nói, họ thiếu **khung để truyền lại**. Chọn dạng theo nỗi đau chứ không theo ngành nghề.
