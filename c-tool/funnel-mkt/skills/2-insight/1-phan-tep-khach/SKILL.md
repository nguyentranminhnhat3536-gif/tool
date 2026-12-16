---
name: phan-tep-khach
description: Chia khách thành các tệp riêng biệt theo vai trò, gắn mức độ sẵn sàng cho từng tệp, và viết câu trắc nghiệm lọc tệp dùng trong form thu lead. Bước 1 của Agent ② /insight.
---

# Phân tệp khách

## Mục tiêu

Chia khách thành các tệp **thật sự khác nhau**, kèm một **câu trắc nghiệm lọc tệp** để ⑥ dán thẳng vào form và ⑧ lọc lead theo đó.

Đây là bước nền của cả Agent ②. Bốn skill sau đều làm việc "mỗi tệp một cột" — chia tệp sai thì bốn bảng sau sai theo, và ④ `/usp` sẽ chốt USP cho một nhóm người không có thật.

## Đầu vào

- Sản phẩm/dịch vụ
- `tep_khach` do ① đề xuất trong `du-an/{slug}/du-an.json`, nếu ① đã chạy
- Rổ "câu khách nói thật" từ `kho/ngon-ngu-khach.md`

## Trục chia tệp: VAI TRÒ

Tệp phân biệt nhau bằng **vai trò** — người **tự làm** việc đó, hay người **quản người khác làm**.

> Ví dụ: nhân viên sale tự đi gặp khách · trưởng nhóm dẫn dắt đội sale.
> Hai người này đau khác nhau, nói khác nhau, và cần thông điệp khác hẳn nhau.

**Không chia tệp theo mức độ sẵn sàng.** Sẵn sàng là **lớp phụ** mô tả từng tệp, không phải tiêu chí tách tệp — xem mục 4. Lý do: nếu chia tệp theo sẵn sàng thì nó trùng việc với tầng phễu TOFU/MOFU/BOFU mà ① đã làm, và ma trận insight sẽ ra hai cột gần giống nhau.

Phân biệt hai thứ dễ lẫn:

| | Đo cái gì |
|---|---|
| **Tầng phễu** (của ①) | Trạng thái của **một lần tìm kiếm**. Cùng một người, lúc gõ "là gì" là TOFU, lúc gõ "giá bao nhiêu" là BOFU |
| **Mức độ sẵn sàng** (lớp phụ ở đây) | Đặc điểm chung của **cả nhóm người**. Phần lớn tệp này mới biết mình có vấn đề, hay đã đi tìm giải pháp lâu rồi |

## Cách làm

### 1. Đọc `du-an.json` trước

| Tình huống | Xử lý |
|---|---|
| ① **đã chạy**, `du-an.json` có `tep_khach` | **Lấy làm gốc, tinh chỉnh.** Ghi rõ sửa gì và vì sao |
| ① **chưa chạy** | Tự chia từ đầu. Đây là trường hợp anh/chị chạy ② trước ①, hoàn toàn hợp lệ |

Khi tinh chỉnh, **chỉ sửa trong cùng trục vai trò**. Không đổi sang trục khác — cả bảng từ khoá của ① đã gán theo tệp cũ, đổi trục là phải gán lại toàn bộ.

### 2. Chia tệp theo vai trò

Với mỗi tệp, trả lời: **người này tự làm, hay quản người khác làm?**

### 3. Phép thử phân biệt — bắt buộc chạy

Hai tệp chỉ là hai tệp thật khi **đau khác nhau VÀ nói khác nhau**.

Chỉ khác tuổi, khác thu nhập, khác vùng miền → đó là **một** tệp, không phải hai. Báo rõ và gộp lại.

Phép thử nhanh: viết thử một câu headline cho tệp A. Nếu đem nguyên câu đó dùng cho tệp B mà vẫn hợp thì hai tệp chưa tách được.

### 4. Quyết số tệp theo ngách

**Tối thiểu 2, không đặt mặc định cứng.** Ngách nào đúng ba tệp thì chia ba, đúng hai thì chia hai.

Phải kèm **một câu giải thích vì sao ngách này đúng chừng đó tệp**. Không giải thích được thì số tệp đó là đoán.

Chia vụn quá làm loãng thông điệp và chia nhỏ ngân sách — mỗi tệp thêm vào là thêm một cột phải nuôi ở cả bốn skill sau.

### 5. Gắn lớp sẵn sàng cho từng tệp

Mỗi tệp gắn một mô tả: phần lớn người trong tệp này đang ở đâu?

- **Vừa nhận ra vấn đề** — mới thấy có chuyện, chưa đi tìm cách giải quyết
- **Đã đi tìm giải pháp lâu rồi** — đã xem nhiều, thử nhiều, vẫn chưa xong

Đây là **mô tả**, không phải tiêu chí tách tệp. Hai tệp có thể cùng mức sẵn sàng mà vẫn là hai tệp, vì chúng khác nhau ở vai trò.

Thông tin này để ④ và ⑦ biết nên nói kiểu gì: tệp vừa nhận ra vấn đề cần được gọi tên cái đau trước; tệp đã tìm lâu rồi thì chán nghe kể khổ, cần bằng chứng và lối ra.

### 6. Viết câu trắc nghiệm lọc tệp

**Một câu hỏi, mỗi đáp án ứng đúng một tệp.** Dùng nguyên văn được trong form của ⑥.

Yêu cầu:
- Câu hỏi phải **ép chọn một** — đừng để người vừa làm cả hai vai trò mắc kẹt. Hỏi *"phần lớn thời gian dành cho việc gì"* thay vì *"anh/chị có làm X không"*
- Đáp án dùng **chữ của khách**, không dùng từ nội bộ của mình
- Không có đáp án nào mơ hồ thuộc hai tệp
- Người thật sự làm cả hai vai trò → xếp vào tệp có nỗi đau lớn hơn, và ghi rõ luật này để ⑥ biết đường xử lý

## Đầu ra

Với **mỗi tệp**:

| Mục | Nội dung |
|---|---|
| Tên tệp | Gọi bằng vai trò, ngắn gọn |
| Mô tả vai trò | Người này làm gì hằng ngày |
| Mức độ sẵn sàng | Vừa nhận ra vấn đề / Đã đi tìm giải pháp lâu rồi |
| Lý do tách riêng | Đau khác gì, nói khác gì so với tệp kia |

Cộng thêm:
- **Câu trắc nghiệm lọc tệp** kèm đáp án, ghi rõ đáp án nào ứng tệp nào
- **Một câu giải thích vì sao ngách này đúng chừng đó tệp**
- Nếu kế thừa từ ①: mục **"Đã sửa gì so với đề xuất của ①"**, nêu từng thay đổi và lý do

## Luật cấm

- **Không chia tệp theo mức độ sẵn sàng.** Đó là lớp phụ, và trùng việc của tầng phễu.
- **Không đổi trục chia tệp của ① sang trục khác.** Chỉ sửa trong cùng trục vai trò.
- **Hai tệp chỉ khác tuổi hay thu nhập là một tệp.** Phải khác ở nỗi đau và cách nói.
- **Không bịa tệp cho đủ số.** Ngách chỉ có một tệp thật thì nói rõ là một.
- **Câu trắc nghiệm không được dùng từ nội bộ.** Khách phải đọc là tự nhận ra mình ngay.

## Ví dụ

Sản phẩm: *khoá học chốt sale cho người bán hàng*. ① đã chạy, `du-an.json` có sẵn hai tệp.

**Tệp A — Nhân viên sale tự đi gặp khách**
- Vai trò: trực tiếp gặp, tư vấn, chốt đơn. Chịu KPI doanh số cá nhân
- Mức độ sẵn sàng: **đã đi tìm giải pháp lâu rồi** — xem cả chục video chốt sale, đọc nhiều bài, vẫn tắc ở khâu khách chê đắt
- Lý do tách riêng: đau vì *không chốt được đơn của chính mình*. Nói bằng ngôn ngữ tình huống — "khách chê đắt thì đáp sao"

**Tệp B — Trưởng nhóm quản lý đội sale**
- Vai trò: giao chỉ tiêu, kèm cặp, chịu trách nhiệm số của cả đội
- Mức độ sẵn sàng: **vừa nhận ra vấn đề** — mới lên quản lý, chưa biết training đội thế nào cho ra số
- Lý do tách riêng: đau vì *đội không lên số, mà mình không nhân bản được cách bán của chính mình*. Nói bằng ngôn ngữ hệ thống — "làm sao để cả đội chốt được như mình"

**Vì sao ngách này đúng hai tệp:** sản phẩm dạy kỹ năng chốt sale, mà người mua chỉ rơi vào hai vai trò — tự bán hoặc dẫn người bán. Không có vai trò thứ ba đủ khác để tách thêm.

**Câu trắc nghiệm lọc tệp:**

> Phần lớn thời gian làm việc của anh/chị dành cho:
> - **A.** Trực tiếp gặp và chốt khách → *Tệp A*
> - **B.** Dẫn dắt và kèm đội bán hàng → *Tệp B*

Hỏi "phần lớn thời gian" thay vì "anh/chị có quản lý đội không" để ép chọn một — trưởng nhóm vẫn đi gặp khách sẽ không bị mắc kẹt giữa hai đáp án. Người thật sự làm cả hai ngang nhau thì xếp theo nỗi đau lớn hơn.

**Đã sửa gì so với đề xuất của ①:** ① đặt tên tệp B là *"quản lý"* chung chung. Sửa thành *"trưởng nhóm quản lý đội sale"* vì giám đốc kinh doanh đau khác hẳn trưởng nhóm — họ lo chiến lược và ngân sách, không lo kèm từng người. Vẫn giữ nguyên trục vai trò nên bảng từ khoá của ① không phải gán lại.
