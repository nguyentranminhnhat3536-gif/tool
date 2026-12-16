---
name: kiem-ke-tai-nguyen
description: Rà tài nguyên sẵn có bằng checklist hỏi đáp, trước khi sản xuất quà mới. Bước 2 của Agent ⑤ /quatang.
---

# Kiểm kê tài nguyên

## Mục tiêu

Rà hết tài nguyên sẵn có **trước khi sản xuất bất cứ thứ gì mới**. `CLAUDE.md` ghi đây là nguyên tắc thiết kế của cả hệ thống: **làm lại thứ đã có là phí công nhất**.

Bảy cột theo `KE-HOACH.md`: **Loại tài nguyên · Cụ thể · Chất lượng · Số lượng · Lý do cần · Output cuối · Link** — bám bố cục `templates/tai-lieu-can.csv`.

## Đầu vào

- **Định dạng đã chọn ở bước 1** — kiểm kê để phục vụ định dạng đó
- **`kho/qua-tang/`** — quà vòng trước, tái dùng được thì tái dùng

## Agent hỏi, anh/chị điền

Agent không nhìn thấy Google Drive, YouTube riêng hay thư mục bản ghi Zoom của anh/chị. Nhưng **không vì thế mà bảo anh/chị tự liệt kê**.

Lý do: hỏi *"anh/chị có tài nguyên gì không"* thì câu trả lời gần như luôn là *"chắc chẳng có gì"*. Hỏi *"mười hai tháng qua anh/chị có buổi Zoom nào ghi lại không"* thì người ta nhớ ra ngay. **Người ta quên mình có gì cho tới khi bị hỏi đúng chỗ.**

Nên skill này **dẫn dắt bằng checklist có cấu trúc**, không hỏi chung chung.

## Checklist — bốn nhóm

### 1. Video và bản ghi
- Mười hai tháng qua có buổi Zoom hoặc Meet nào đã ghi lại không?
- Có livestream nào đã làm không?
- Có video nào đã quay mà chưa đăng không?
- Có buổi dạy hoặc training nội bộ nào đã ghi không?

### 2. Âm thanh
- Có bản ghi cuộc gọi bán hàng hoặc buổi tư vấn không?
- Có podcast hoặc buổi phỏng vấn nào không?
- Có ghi âm buổi họp chia sẻ kinh nghiệm không?

### 3. Văn bản
- Post cũ nào nhiều tương tác không?
- Có bài blog hoặc bài trên website không?
- Có giáo trình, slide, quy trình nội bộ không?
- Có tin nhắn hoặc email tư vấn nào đã viết kỹ cho khách không?

### 4. Bằng chứng
- Có kết quả học viên hoặc khách hàng kèm số không?
- Có ảnh chụp màn hình dashboard, báo cáo không?
- Có lời chứng thực, đánh giá không?

> Nhóm 4 **trùng một phần với proof point của ④**. Cái nào ④ đã dùng thì ghi rõ để khỏi kiểm kê hai lần.

## Bảy cột

| Cột | Điền gì |
|---|---|
| **Loại tài nguyên** | Một trong bốn nhóm trên |
| **Cụ thể** | Tên hoặc mô tả nhận ra được — *"buổi training đội sale tháng 3"* chứ không phải *"vài buổi Zoom"* |
| **Chất lượng** | Ba mức, xem dưới |
| **Số lượng** | Bao nhiêu cái, bao nhiêu phút, bao nhiêu trang |
| **Lý do cần** | Phục vụ định dạng đã chọn ở bước 1 thế nào |
| **Output cuối** | Tài nguyên này thành cái gì trong quà |
| **Link** | Chỗ tìm lại được |

## Ba mức chất lượng

| Mức | Nghĩa là |
|---|---|
| **Dùng ngay** | Đưa cho khách được luôn, không phải làm gì thêm |
| **Phải sửa** | Còn việc phải làm — **bắt buộc ghi rõ phải làm gì**: cắt gọn, lồng tiếng, thêm phần hình, viết lại phần đầu |
| **Không dùng được** | Vẫn **ghi vào bảng** để vòng sau khỏi rà lại, nhưng không tính vào tài nguyên khả dụng |

*Phải sửa* mà không ghi rõ phải làm gì thì cột **Output cuối** không điền nổi — hai cột này dính nhau.

## Cột "Lý do cần" — và thứ để dành

Tài nguyên không phục vụ định dạng đã chọn thì **vẫn ghi**, để trống cột *Lý do cần* và đánh dấu **"để dành vòng sau"**.

Kho tài nguyên dày lên là tài sản. Vòng sau đổi định dạng thì thứ hôm nay bỏ qua có thể thành thứ chính.

## Vòng hồi tiếp về bước 1

Cộng tài nguyên **dùng ngay** + **phải sửa** rồi so với thứ định dạng đã chọn đòi hỏi.

**Phần lớn phải làm mới** thì đó không còn là tận dụng tài nguyên nữa. **Báo và quay lại bước 1** xem định dạng khác có rẻ hơn không.

Đây là vòng hồi tiếp bình thường, không phải lỗi. Bước 1 đã khai báo sẵn đường quay về này.

## Đầu ra

1. **Bảng kiểm kê bảy cột**, sắp theo bốn nhóm — xuất song song `.md` để đọc và `.csv` bám `templates/tai-lieu-can.csv` để dán vào Google Sheets
2. **Tổng kết tài nguyên khả dụng** — bao nhiêu *dùng ngay*, bao nhiêu *phải sửa* và còn bao nhiêu việc
3. **Mục "để dành vòng sau"** — thứ chưa dùng tới
4. **Kết luận**: tài nguyên đủ cho định dạng đã chọn, hay phải quay lại bước 1

## Luật cấm

- **Không tự đoán anh/chị có gì.** Chưa trả lời checklist thì chưa điền bảng.
- **Không ghi tài nguyên chưa kiểm chứng là đã có.** Anh/chị bảo *"hình như có"* thì ghi là *"cần kiểm lại"*, không ghi thành *dùng ngay*.
- **Không bỏ qua tài nguyên không dùng được.** Vẫn ghi, để vòng sau khỏi rà lại từ đầu.
- **`Phải sửa` bắt buộc ghi rõ phải làm gì.** Không ghi chung chung là *"cần chỉnh sửa"*.
- **Thiếu thì báo và quay lại bước 1**, không cố làm cho xong bằng cách hạ chuẩn.

## Ví dụ

*Khoá học chốt sale*. Bước 1 đã chọn: **tệp A → series video mổ băng**, **tệp B → tài liệu chuyên môn**.

| Loại | Cụ thể | Chất lượng | Số lượng | Lý do cần | Output cuối | Link |
|---|---|---|---|---|---|---|
| Âm thanh | Bản ghi cuộc gọi bán hàng 2 năm gần đây | **Phải sửa** — chỉ có tiếng, cần thêm phần hình và cắt bỏ đoạn lạc đề | 200+ file | Ruột chính của series video tệp A | 6 video mổ băng, mỗi video một tình huống | Drive nội bộ |
| Video | Buổi training đội sale tháng 3 | **Phải sửa** — cắt còn phần khung 4 tuần, bỏ hỏi đáp | 1 buổi, 2 tiếng | Khung training cho tệp B | Phần lõi của tài liệu tệp B | Zoom cloud |
| Văn bản | Post cũ về xử lý phản đối giá | **Dùng ngay** | 12 post | Chất liệu viết phần chữ cho cả hai quà | Phần dẫn và chú thích | Trang cá nhân |
| Bằng chứng | Case study đội công ty X, 12% → 21% | **Dùng ngay** | 1 case | Đỡ lời hứa trong cả hai quà | Trang mở đầu | *④ đã dùng làm proof point* |
| Video | Livestream năm ngoái về công cụ CRM | **Không dùng được** — công cụ đã đổi giao diện, nội dung lỗi thời | 3 buổi | — | — | Trang cá nhân |

**Tổng kết:** 2 mục *dùng ngay*, 2 mục *phải sửa* (việc chính là thêm phần hình cho bản ghi âm và cắt buổi training), 1 mục *không dùng được*.

**Để dành vòng sau:** chưa có.

**Kết luận:** đủ tài nguyên cho cả hai định dạng đã chọn. Không phải quay lại bước 1.

Chú ý mục cuối vẫn được ghi dù không dùng được — vòng sau khỏi mất công mở lại ba buổi livestream đó để rồi loại lần nữa.
