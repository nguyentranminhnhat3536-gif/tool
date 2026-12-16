---
name: mo-phieu-doi-thu
description: Mổ phễu của đối thủ từ bên ngoài — quà tặng, landing, kênh chốt, giá — không đăng ký vào phễu họ. Bước 3 của Agent ③ /doithu.
---

# Mổ phễu đối thủ

## Mục tiêu

Dựng lại phễu của đối thủ **từ những gì quan sát được bên ngoài**: quà gì · landing ra sao · kênh chốt · giá.

**Không đăng ký vào phễu đối thủ.** Đây là luật cứng của skill này. Đổi lại phải trung thực về chỗ nào từ ngoài không nhìn thấy được, thay vì đoán cho đầy bảng.

## Đầu vào

- Nhóm đối thủ và **đại diện tiêu biểu** của mỗi nhóm, từ bước 1
- Hồ sơ và bảng điểm yếu, từ bước 2
- **Hàng đợi `[chờ bước 3]`** mà bước 2 đã đánh dấu

## Năm mục — từ ngoài thấy được tới đâu

| Mục | Từ ngoài quan sát được không |
|---|---|
| **Quà tặng** | **Thấy được.** Landing luôn quảng cáo quà là gì để dụ người ta để lại thông tin |
| **Landing** | **Thấy hết.** Đọc trực tiếp: cấu trúc, lời hứa, form xin gì, nút kêu gọi |
| **Chuỗi email** | **Không thấy được.** Cần đăng ký mới nhận được — để ngỏ, xem mục dưới |
| **Kênh chốt** | **Thấy một phần.** Landing và thank-you page thường lộ ra: vào nhóm Zalo, đặt lịch tư vấn, gọi điện |
| **Giá** | **Thấy một phần.** Công khai thì đọc được, không công khai thì ghi *"chưa rõ giá"* |

## Cách làm

### 1. Với mỗi đại diện tiêu biểu, đi từ ngoài vào

Bắt đầu từ chỗ khách gặp họ đầu tiên — bài viết, video, ad — rồi lần theo đường dẫn tới landing.

Ghi lại từng chặng: khách thấy gì trước, bấm vào đâu, tới trang nào.

### 2. Mổ landing

Đọc kỹ và ghi:
- **Lời hứa chính** — họ hứa gì ở tiêu đề lớn
- **Quà tặng** — tặng gì, định dạng gì, có khan hiếm không
- **Form xin gì** — chỉ email, hay cả số điện thoại, hay có câu hỏi lọc tệp
- **Nút kêu gọi** — chữ gì, dẫn đi đâu
- **Bước ngay sau khi điền form** — thank-you page nói gì, có đẩy vào nhóm kín không

Mục cuối quan trọng: nó lộ ra **kênh chốt** của họ mà không cần đăng ký.

### 3. Xử lý hàng đợi `[chờ bước 3]`

Bước 2 đã đánh dấu những chỗ chưa đủ dữ liệu. Với mỗi mục:

| Tình huống | Xử lý |
|---|---|
| Từ ngoài giải quyết được | Cập nhật hồ sơ, **gỡ nhãn** |
| Từ ngoài **không** giải quyết được | Đổi nhãn thành **`[không xác định từ ngoài]`** |

Nhãn thứ hai nghĩa là **điểm mù cố định**, không phải việc chưa làm. Phải nói rõ ra — nếu không, một mục bị bỏ lửng sẽ bị đọc nhầm thành "đã kiểm tra và không có gì".

### 4. Mục chuỗi email — để ngỏ

Không đăng ký thì không có dữ liệu. Ghi thẳng: **"chưa có — không đăng ký vào phễu đối thủ"**.

**Đường bổ sung, không bắt buộc:** anh/chị tình cờ có email của đối thủ — đã từng đăng ký trước đây, hoặc được ai chuyển cho — thì dán vào rồi gọi lại `/doithu`. Agent nhận ra đây là **bổ sung chứ không phải chạy mới**: chỉ cập nhật mục chuỗi email trong `03-doi-thu.md`, và chạy lại bước 4 nếu GAP có đổi.

Không có thì thôi, không phải chờ. **Bước 4 không đợi email.**

### 5. So ngang giữa các nhóm

Đặt phễu của các nhóm cạnh nhau, tìm chỗ khác nhau: ai tặng quà nặng tay hơn, ai xin nhiều thông tin hơn, ai chốt nhanh hơn.

Chỗ **tất cả đều làm giống nhau** cũng là một phát hiện — đó có thể là chỗ trống để làm khác đi. Chuyển cho bước 4.

## Đầu ra

Với mỗi đại diện:

1. **Sơ đồ phễu** — từ chỗ khách gặp đầu tiên tới bước chốt, ghi rõ chặng nào quan sát được
2. **Bảng năm mục** — quà · landing · chuỗi email · kênh chốt · giá
3. **Mục `[không xác định từ ngoài]`** — điểm mù cố định, nêu rõ từng cái
4. **So ngang giữa các nhóm** — chỗ khác nhau và chỗ ai cũng giống ai

## Luật cấm

- **Không đăng ký vào phễu đối thủ.** Mổ từ ngoài.
- **Không bịa nội dung chuỗi email.** Không có thì ghi *"chưa có — không đăng ký vào phễu đối thủ"*.
- **Không bịa giá.** Chưa rõ thì ghi *"chưa rõ giá"*.
- **Không bỏ lửng mục trong hàng đợi `[chờ bước 3]`.** Giải được thì gỡ nhãn, không giải được thì đổi thành `[không xác định từ ngoài]` — im lặng bỏ qua là để người đọc hiểu nhầm.
- **Không suy diễn bước sau từ bước trước.** Thấy landing xin số điện thoại không có nghĩa là họ chốt qua điện thoại — ghi cái thấy, đừng ghi cái đoán.

## Ví dụ

*Khoá học chốt sale*. Đại diện nhóm 1 — bên X.

**Sơ đồ phễu quan sát được**

```
Video YouTube "3 câu khiến khách chốt ngay"
   → mô tả video có link
   → landing "Nhận bộ 20 câu chốt sale"
   → form xin tên + email + số điện thoại
   → thank-you page: nút vào nhóm Zalo kín
   → [từ đây không thấy được nữa]
```

**Bảng năm mục**

| Mục | Nội dung |
|---|---|
| Quà tặng | Bộ 20 câu chốt sale dạng PDF. Không thấy có khan hiếm hay giới hạn thời gian |
| Landing | Lời hứa chính: *"Chốt đơn mà không cần giảm giá"*. Form xin cả số điện thoại — nặng tay hơn mức chỉ xin email |
| Chuỗi email | **chưa có — không đăng ký vào phễu đối thủ** |
| Kênh chốt | Nhóm Zalo kín, thấy qua thank-you page |
| Giá | chưa rõ giá — landing không công khai, phải vào nhóm mới biết |

**`[không xác định từ ngoài]`**
- *Cách theo đuổi khách sau lần gặp đầu* — bước 2 đánh dấu `[chờ bước 3]`, nhưng nội dung này nằm trong chuỗi email và trong nhóm Zalo. Từ ngoài không kiểm được. **Đây là điểm mù cố định**, không phải chưa làm.

**So ngang:** cả hai nhóm đều tặng quà dạng PDF tải về và đều đẩy vào nhóm kín. **Không nhóm nào làm quà dạng video hay buổi trực tiếp** — chỗ ai cũng giống ai này chuyển cho bước 4 xem có phải GAP không.
