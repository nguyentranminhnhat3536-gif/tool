---
name: thu-lead-ve-sheet
description: Thiết kế schema lead, một câu phân tệp và một câu nỗi đau ưu tiên, rồi đổ form về Google Sheet. Bước 6 và là bước cuối của Agent ⑥ /phanphoi.
---

# Thu lead về sheet

## Mục tiêu

**Trường dữ liệu + 2 câu hỏi định tuyến** → form đổ về Google Sheet.

- Câu 1 xác định **tệp theo vai trò**, lấy nguyên văn từ ②.
- Câu 2 xác định **nỗi đau ưu tiên**, lấy các lựa chọn từ ma trận insight của ②.

Đây là chỗ ⑧ `/doluong` lấy số thật, nên trường dữ liệu đặt sai thì ⑧ không đo được.

## Đầu vào

- **Câu trắc nghiệm lọc tệp** mà ② skill 1 đã viết — dùng nguyên văn, không viết lại
- `02-ma-tran-insight.csv` — lấy nỗi đau/biểu hiện làm lựa chọn cho câu 2
- Nền tảng form đã chốt ở bước 1
- Landing HTML từ bước 3 và URL thank-you từ bước 4

## Cách làm

### 1. Chốt đúng hai câu định tuyến

| Câu | Nội dung | Nguồn | Cách lưu |
|---|---|---|---|
| 1 — vai trò | Dùng **nguyên văn** câu trắc nghiệm của ②, mỗi đáp án ứng một tệp | ② skill 1 | `tep_khach` |
| 2 — nỗi đau ưu tiên | *"Lúc này điều nào làm anh/chị muốn xử lý trước nhất?"*; các đáp án lấy từ hàng Nỗi đau/Biểu hiện thực tế | `02-ma-tran-insight.csv` | `noi_dau_uu_tien` |

Câu 2 chỉ được rút gọn cho vừa ô chọn, không đổi nghĩa. Thêm lựa chọn **"Khác"** chỉ khi có ô nhập chữ đi kèm; câu khách tự nhập là dữ liệu để ②/⑧ bơm vào kho sau này.

### 2. Dùng schema cố định

| Cột | Lấy ở đâu | Bắt buộc | Ghi chú |
|---|---|---|---|
| `submitted_at` | Hệ thống | Có | ISO 8601 hoặc thời gian có múi giờ rõ |
| `lead_id` | Hệ thống | Có | ID duy nhất, không dùng số thứ tự dòng |
| `name` | Khách nhập | Có | Chỉ tên gọi, không cần họ tên pháp lý |
| `email` | Khách nhập | Có | Chuẩn hoá chữ thường, bỏ khoảng trắng |
| `tep_khach` | Câu 1 | Có | Lưu tên tệp ổn định, không chỉ lưu A/B |
| `noi_dau_uu_tien` | Câu 2 | Có | Giữ đúng nhãn lựa chọn |
| `noi_dau_khac` | Khách nhập | Không | Chỉ hiện khi chọn "Khác" |
| `utm_source` | URL landing | Có | Ví dụ `facebook`, `youtube`, `email` |
| `utm_medium` | URL landing | Có | Ví dụ `paid_social`, `organic`, `email` |
| `utm_campaign` | URL landing | Có | Tên chiến dịch ổn định |
| `utm_content` | URL landing | Không | Hook/creative/bài cụ thể |
| `utm_term` | URL landing | Không | Từ khoá hoặc trigger |
| `landing_version` | Hidden field | Có | Ví dụ `sale-v1`; để so opt-in |
| `consent` | Checkbox | Có | Chỉ nhận `yes/true` khi khách tự tick |
| `consent_at` | Hệ thống | Có | Thời điểm đồng ý |
| `delivery_status` | Email automation | Có | `pending/sent/failed` |
| `is_test` | Hệ thống/người vận hành | Có | `true` cho ba ca thử; ⑧ loại khỏi báo cáo thật |
| `is_duplicate` | Lớp xử lý | Có | Gắn cờ, không xoá dòng gốc |

Không hỏi khách các trường UTM, version, timestamp hoặc trạng thái giao quà; đây là trường ẩn/hệ thống.

### 3. Nối theo nền tảng đã chốt

**Nếu dùng form của công cụ email:** tạo custom field tương ứng schema, dán đúng mã embed chính thức vào landing, đặt success URL sang `thank-you.html`, rồi đồng bộ/xuất sang Google Sheet. Không tự đoán tên field của nền tảng.

**Nếu dùng Google Form + Sheet:** tạo form bằng đúng bốn ô khách nhìn thấy (tên, email, câu 1, câu 2), liên kết Responses với một Sheet, rồi ánh xạ `entry.*` thật vào form trên landing. Muốn chuyển tự động sang thank-you page thì dùng endpoint/automation đã thử; Google Form mặc định chỉ hiện trang xác nhận, không giả vờ rằng nó tự redirect.

Các trường UTM và `landing_version` phải đi cùng lần submit. Nếu nền tảng không nhận hidden field, ghi chúng vào Sheet qua Apps Script/automation. Link không có UTM phải lưu rõ `utm_source=direct`, `utm_medium=none`, `utm_campaign=untracked`; không để trống rồi hy vọng ⑧ đoán được nguồn.

### 4. Chống trùng và giữ dữ liệu gốc

1. Giữ sheet phản hồi gốc ở chế độ **append-only**; không sửa/xoá dòng khách gửi.
2. Tạo sheet/view xử lý riêng, chuẩn hoá email thành chữ thường và gắn cờ trùng theo email + chiến dịch.
3. Lead gửi lại form vẫn giữ cả hai lần submit; `lead_id` khác nhau, chỉ gắn `is_duplicate = true` ở lớp xử lý.
4. Chỉ chia sẻ Sheet cho người cần dùng; không bật link công khai.

### 5. Kiểm thử đầu-cuối

Gửi ít nhất ba lead thử:

| Ca thử | Mục đích |
|---|---|
| Tệp A + nguồn organic | Kiểm ánh xạ đáp án A và UTM |
| Tệp B + nguồn paid | Kiểm ánh xạ đáp án B và campaign/content |
| Email cũ gửi lại | Kiểm chống trùng nhưng không mất bản ghi |

Mỗi ca phải đi đủ: landing → Sheet có đúng cột → Email 0 được gửi → thank-you mở được. Gắn `is_test=true` và loại khỏi báo cáo; **không xoá khỏi sheet phản hồi gốc**.

## Đầu ra

1. Data dictionary theo schema cố định, kèm field ID thật của nền tảng
2. Hai câu định tuyến và bảng đáp án → tệp/nỗi đau
3. URL/form action đã nối, success URL và bảng ánh xạ cột Google Sheet
4. Quy tắc chống trùng, quyền truy cập và lưu dữ liệu gốc
5. Biên bản ba ca kiểm thử đầu-cuối

## Luật cấm

- **Dùng nguyên văn câu lọc tệp của ②**, không tự viết câu khác.
- **Không xin thông tin không dùng tới.** Mỗi trường thêm vào là một lý do nữa để khách bỏ ngang.
- Trường dữ liệu phải đủ để ⑧ đo được lead theo tệp và theo kênh.
- Không hỏi số điện thoại, địa chỉ hoặc ngày sinh nếu luồng hiện tại không dùng.
- Không để UTM/source do khách tự chọn hoặc nhập tay.
- Không sửa/xoá dữ liệu phản hồi gốc để làm sạch; làm ở sheet/view riêng.
- Không coi submit thành công nếu chưa có dòng đúng cột trong Sheet và Email 0 chưa chạy thử.
- Không ghi API key, token hoặc thông tin đăng nhập vào HTML, Sheet hay file dự án.

## Ví dụ

*Khoá học chốt sale có hai tệp: người trực tiếp bán và trưởng nhóm.*

**Câu 1 — dùng nguyên văn từ ②:**

> Phần lớn thời gian làm việc của anh/chị dành cho:
> - Trực tiếp gặp và chốt khách → `nhan-vien-sale`
> - Dẫn dắt và kèm đội bán hàng → `truong-nhom-sale`

**Câu 2 — lấy từ ma trận insight:**

> Lúc này điều nào làm anh/chị muốn xử lý trước nhất?
> - Đứng hình khi khách chê đắt
> - Khách nói “để suy nghĩ thêm” rồi mất liên lạc
> - Không biết mổ cuộc gọi để kèm đội
> - Khác: ______

**Hai dòng kiểm thử rút gọn:**

| lead_id | email | tep_khach | noi_dau_uu_tien | utm_source | utm_campaign | landing_version |
|---|---|---|---|---|---|---|
| `test-001` | `sale@example.com` | `nhan-vien-sale` | Đứng hình khi khách chê đắt | `facebook` | `chot-sale-organic` | `sale-v1` |
| `test-002` | `lead@example.com` | `truong-nhom-sale` | Không biết mổ cuộc gọi để kèm đội | `facebook` | `chot-sale-paid-01` | `manager-v1` |

Nếu dòng Sheet chỉ có `A` hoặc `B` ở cột tệp, phải sửa mapping thành tên tệp ổn định trước khi bàn giao cho ⑧.
