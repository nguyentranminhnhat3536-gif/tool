---
name: lam-ebook
description: Dựng ebook từ outline sang HTML rồi xuất PDF bằng scripts/html-to-pdf.js. Bước 6 của Agent ⑤ /quatang, chỉ chạy khi bước 1 chọn ebook.
---

# Làm ebook

## Mục tiêu

**Outline → HTML → PDF.** Chỉ chạy khi bước 1 chọn định dạng này.

## Ebook chỉ làm quà — khác series video

Skill 4 sản xuất một lần dùng hai chỗ: bản đầy đủ làm quà, bản cắt ngắn đăng công khai.

**Ebook không làm vậy.** Nó chỉ giao sau khi khách điền form. Nội dung công khai kéo traffic là việc của ⑦ `/traffic` bằng bài viết riêng.

Nên ebook chỉ có **một bản, một câu mở, một CTA** — không phải viết hai phiên bản như video.

## Đầu vào

- **Tên quà và lời hứa** từ bước 3
- **Bảng kiểm kê** từ bước 2 — quyết định được bao nhiêu chương
- **`templates/ebook.html`** — mẫu sẵn, đã canh sẵn phần in ấn
- `kho/ngon-ngu-khach.md`
- Câu định vị và proof point từ ④

## Số chương — theo chất liệu

Không đặt trần cứng. Đọc bảng kiểm kê: có bao nhiêu chất liệu thật thì bấy nhiêu chương.

Kiểm chéo **lời hứa bước 3**. Lệch thì hạ lời hứa, không nới kiểm kê — cùng luật đã dùng ở skill 4, 5 và 7.

Thà mỏng mà mỗi chương dùng được, còn hơn dày bằng lý thuyết độn vào.

## Dùng template có sẵn

`templates/ebook.html` đã canh sẵn phần **cơ chế in ấn**, không phải dựng lại:

| Đã có sẵn | Nghĩa là |
|---|---|
| Ngắt trang | Mỗi phần bắt đầu trang mới |
| Chống rớt dòng | Tiêu đề không rớt lại một mình cuối trang; đoạn văn không bỏ lại một dòng |
| Font hợp tiếng Việt | Đủ dấu, không vỡ chữ |
| Khối nhấn | Chỗ đặt ví dụ thật, số liệu, câu khách nói |
| Khối CTA | Cuối ebook |

Việc của skill này là **thay nội dung vào chỗ `{{...}}`**, nhân bản khối chương cho đủ số chương, không sửa phần CSS trừ khi có lý do thật.

## Mỗi chương viết gì

| Phần | Nội dung |
|---|---|
| Mở chương | Nói thẳng vào tình huống khách đang gặp, không vòng vo |
| Thân | Nội dung chính, chia tiểu mục |
| Khối ví dụ thật | Ca thật, số liệu, hoặc **câu khách nói nguyên văn** lấy từ kho |
| Chốt chương | Khách **làm được gì ngay** sau khi đọc xong |

Chương nào không viết nổi phần "làm được gì ngay" thì chương đó là lý thuyết — bỏ hoặc viết lại.

## CTA cuối ebook

Dẫn sang **bước sau của phễu**. ⑥ chưa chốt nền tảng → viết theo **hành động**, không gọi tên nền tảng, gắn nhãn:

```
[nền tảng — ⑥ chốt]
```

Cùng cơ chế đã dùng ở skill 4 và 5.

## Xuất PDF

```
node scripts/html-to-pdf.js du-an/{slug}/05-qua-tang/{tep}/{ten-file}.html
```

**Rồi mở PDF ra kiểm thật** — đúng số trang, chữ không vỡ, ngắt trang không rơi giữa chừng, khối ví dụ không bị cắt đôi.

`KE-HOACH.md` bài nghiệm thu số 7 đòi đúng điều này: *"`lam-ebook` sinh HTML, `node scripts/html-to-pdf.js` ra PDF mở được"*. Sinh ra file không có nghĩa là file dùng được.

## Đầu ra

1. **Outline** — danh sách chương kèm một dòng mỗi chương
2. **File HTML** dựng từ `templates/ebook.html`
3. **File PDF** đã chạy script và **đã mở kiểm**
4. Dòng tổng kết: bao nhiêu chương, chương nào dựng từ chất liệu sẵn, chương nào viết mới

## Luật cấm

- **Không viết hai bản.** Ebook chỉ làm quà, không cắt ra đăng công khai.
- **Không đặt trần số chương cứng** — theo chất liệu bước 2.
- **Không hứa dày hơn kiểm kê cho phép.** Hạ lời hứa, không nới kiểm kê.
- **Không sửa CSS của template** trừ khi có lý do thật; phần in ấn đã canh rồi.
- **Không gọi tên nền tảng ⑥ chưa chốt** trong CTA.
- **Chương nào không nói được "làm được gì ngay" thì bỏ.**
- **Không coi là xong khi mới sinh ra file.** Phải mở PDF kiểm.

## Ví dụ

*Khoá học chốt sale*, **giả sử bước 1 chọn ebook cho tệp B** — trưởng nhóm quản lý đội sale.

**Kiểm chéo trước khi viết:** bảng kiểm kê có buổi training tháng 3 (*phải sửa* — cắt còn phần khung) và 12 post cũ (*dùng ngay*). Đủ chất liệu cho **3 chương**. Lời hứa bước 3 nói khung 4 tuần — khớp, mỗi chương phủ một giai đoạn.

**Outline**

| Chương | Nội dung | Chất liệu |
|---|---|---|
| 1 | Vì sao đội không lên số dù anh/chị bán được | Post cũ, *dùng ngay* |
| 2 | Ghi lại cách bán của mình thành khung | Buổi training tháng 3, *phải sửa* |
| 3 | Bốn tuần đầu tiên áp vào đội | Buổi training + post cũ |

**Chương 2 — phần chốt chương:**
> *Sau chương này anh/chị có một bản nháp khung bán hàng của riêng mình, đủ để đưa cho người mới đọc mà không cần ngồi kèm.*

Đó là *"làm được gì ngay"*. Nếu chốt chương chỉ viết được *"hiểu tầm quan trọng của việc hệ thống hoá"* thì chương đó là lý thuyết, phải viết lại.

**CTA cuối:**
> *Muốn mang khung này ra soi cùng người đã làm rồi? Giữ chỗ buổi hỏi đáp trực tiếp.* `[nền tảng — ⑥ chốt]`

**Xuất file rồi mở kiểm:** 3 chương, cộng bìa và mục lục — PDF phải ra 5 trang, khối ví dụ ở chương 2 không bị cắt đôi qua hai trang.
