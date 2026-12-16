---
name: ngon-ngu-khach-that
description: Phân loại câu chữ khách nói thật do người dùng cung cấp, ghi nguyên văn vào kho để ④ và ⑥ copy dùng lại. Bước 5 và là bước cuối của Agent ② /insight, cũng là bước bơm kho.
---

# Ngôn ngữ khách thật

## Mục tiêu

Gom **câu chữ khách nói thật**, ghi nguyên văn, để ④ `/usp` và ⑥ `/phanphoi` copy dùng lại không phải nghĩ lại.

Đây là skill sinh ra tài sản quý nhất của Agent ② — `kho/ngon-ngu-khach.md` dày lên qua từng vòng, và nó là thứ khiến copy của vòng sau hay hơn vòng trước.

**Agent không tự đi tìm câu khách.** Câu thật nằm ở comment, inbox, group kín, trả lời form — máy không vào được. Skill này làm đúng một việc: **nhận dữ liệu thô anh/chị dán vào rồi phân loại cho sạch**.

## Đầu vào

- **Dữ liệu thô do anh/chị cung cấp** — đây là nguồn duy nhất
- `kho/ngon-ngu-khach.md` — đã có gì rồi thì biết mà không hỏi lại

## Cách làm

### 1. Đọc kho trước

Mở `kho/ngon-ngu-khach.md`, xem bốn mục đã có bao nhiêu câu, tệp nào đã dày, tệp nào còn mỏng. Nói rõ cho anh/chị biết đang thiếu ở đâu trước khi xin thêm.

### 2. Dừng lại xin dữ liệu thô

Nêu **đích danh** chỗ cần lấy, đừng nói chung chung kiểu "gửi em ít comment":

| Nguồn | Xin cái gì |
|---|---|
| Comment dưới bài của mình | Câu khách hỏi, khách than, khách phản đối |
| Comment dưới bài đối thủ | Câu khách chê, khách so sánh |
| Inbox · tin nhắn | Câu khách hỏi trước khi mua |
| Trả lời form · khảo sát | Câu trả lời tự luận, không phải ô chọn |
| Group Facebook trong ngách | Bài than, bài hỏi kinh nghiệm |
| Đánh giá · review | Cả khen lẫn chê |

Dán thô là được, không cần sắp xếp. Việc sắp xếp là của skill này.

**Anh/chị chưa có dữ liệu** → nói rõ kho ngôn ngữ khách vòng này để trống, phần suy đoán vẫn nằm trong `02-insight.md` nhưng **không bơm vào kho**. Đừng tự chế câu cho kho có vẻ đầy.

### 3. Phân loại vào bốn mục

| Mục | Nhận câu nào |
|---|---|
| **Nỗi đau** | Khách kể cái đang khổ, đang vướng |
| **Mong muốn** | Khách nói cái họ muốn đạt được |
| **Phản đối · nghi ngờ** | Khách chê, ngờ, nêu lý do chưa mua |
| **Từ ngữ thay thế** | Khách gọi tên thứ mình bán bằng chữ khác với chữ mình hay dùng |

Câu nào không rơi vào mục nào thì bỏ, đừng ép.

### 4. Gắn tệp cho từng câu

Dựa vào vai trò lộ ra trong câu. Không đoán được thuộc tệp nào thì ghi `chưa rõ tệp` — đừng gán bừa.

### 5. Nhóm câu cùng ý

Nhiều người nói cùng một ý là **tín hiệu mạnh**, nên không bỏ câu trùng. Thay vào đó gán **số nhóm ý** cho các câu cùng ý — nhìn vào là thấy ý nào được lặp nhiều nhất.

> `Nhóm ý 1` có 6 câu, `Nhóm ý 2` có 1 câu → ý 1 là thứ đáng đem đi làm thông điệp chính.

### 6. Chuẩn hoá tối thiểu — giữ nguyên văn

**Ghi nguyên văn.** Không sửa cho hay, không sửa lỗi chính tả của khách, không dịch sang lời marketing.

Chỉ được phép:
- Cắt phần không liên quan ở đầu hoặc cuối câu
- Bỏ tên riêng, số điện thoại, thông tin nhận dạng cá nhân

Câu vụng của khách đáng giá hơn câu mượt của mình. *"làm sao để khách không chê đắt nữa ạ"* dùng được ngay; sửa thành *"phương pháp xử lý phản đối về giá"* là vứt đi mất giọng.

### 7. Bơm kho

Ghi vào `kho/ngon-ngu-khach.md`, mỗi câu đủ: **câu nguyên văn · nhóm ý · tệp · nguồn · ngày**.

**Chỉ câu thật mới được vào kho.** Câu agent suy đoán giữ trong `02-insight.md`, không bơm.

Bơm xong báo lại đã ghi bao nhiêu câu vào mục nào, và mục nào còn mỏng.

## Đầu ra

- Bảng phân loại đầy đủ theo bốn mục, mỗi câu có nhóm ý và tệp
- **Xếp hạng nhóm ý** theo số câu — ý nào được nhắc nhiều nhất
- Dòng tổng kết: bao nhiêu câu mới, mục nào còn mỏng và mỏng vì thiếu nguồn nào

## Luật cấm

- **Không tự chế câu khách.** Không có dữ liệu thì báo thiếu.
- **Không tự đi tìm trên web rồi coi đó là câu khách của mình.** Nguồn duy nhất là dữ liệu anh/chị dán vào.
- **Không lấy từ khoá của ① làm câu khách.** Từ khoá là cụm tìm kiếm đã rút gọn, mất giọng nói — kho này chỉ chứa câu khách viết ra hoặc nói ra đầy đủ.
- **Không sửa câu cho hay.** Giữ nguyên văn, kể cả lỗi chính tả.
- **Không bỏ câu trùng ý.** Gán cùng số nhóm để giữ thông tin về tần suất.
- **Không bơm câu suy đoán vào kho.**
- **Không gán bừa tệp.** Không rõ thì ghi `chưa rõ tệp`.

## Ví dụ

*Khoá học chốt sale*. Anh/chị dán vào một mớ comment thô:

```
- "e làm sale 2 năm r mà cứ khách chê đắt là e đứng hình luôn ạ"
- "sao mọi người xử lý kiểu gì khi khách bảo để em suy nghĩ thêm"
- "mình gọi 10 cuộc thì 8 cuộc khách tắt máy, nản quá"
- "khoá này có dạy kiểu thực chiến ko hay lại lý thuyết suông"
- "em muốn tháng nào cũng đạt KPI mà ko phải xin xỏ khách"
- "bên mình gọi là 'chốt deal' chứ ít ai nói 'chốt sale'"
```

Phân loại ra:

| Câu nguyên văn | Mục | Nhóm ý | Tệp |
|---|---|---|---|
| e làm sale 2 năm r mà cứ khách chê đắt là e đứng hình luôn ạ | Nỗi đau | 1 | A |
| sao mọi người xử lý kiểu gì khi khách bảo để em suy nghĩ thêm | Nỗi đau | 1 | A |
| mình gọi 10 cuộc thì 8 cuộc khách tắt máy, nản quá | Nỗi đau | 2 | A |
| khoá này có dạy kiểu thực chiến ko hay lại lý thuyết suông | Phản đối | 3 | chưa rõ tệp |
| em muốn tháng nào cũng đạt KPI mà ko phải xin xỏ khách | Mong muốn | 4 | A |
| bên mình gọi là 'chốt deal' chứ ít ai nói 'chốt sale' | Từ ngữ thay thế | — | A |

**Xếp hạng nhóm ý:** nhóm 1 *(bí khi khách phản đối)* có 2 câu — nhiều nhất, đáng đem đi làm thông điệp chính.

**Chú ý ba chỗ:**

- Câu đầu giữ nguyên `"e"`, `"r"`, `"ạ"`. Sửa thành *"Tôi làm sale 2 năm nhưng khi khách phản đối về giá thì không biết xử lý"* là mất sạch giọng — mà chính cái giọng đó mới là thứ ⑥ cần để viết landing nghe giống người thật.
- Câu *"khoá này có dạy thực chiến ko"* không rõ người hỏi là nhân viên hay quản lý → ghi `chưa rõ tệp`, không đoán.
- Câu cuối vào mục **Từ ngữ thay thế**: khách nói *"chốt deal"*, mình hay nói *"chốt sale"*. Chi tiết nhỏ nhưng ⑦ viết quảng cáo mà dùng sai chữ là khách thấy ngay mình không phải người trong nghề.
