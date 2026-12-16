# Nguồn gốc mô hình — Lưu vết thiết kế

> Hệ thống 8 agent không nghĩ ra từ đầu. Nó được rút ra từ một file Google Sheet đã vận hành thủ công thật — **"MASSIVE ACTION PLAN : BÁN HÀNG"**, phễu high-ticket cho một sản phẩm coaching.
>
> File này ghi lại: file gốc có gì, cấu trúc cột ra sao, và tab nào sinh ra agent nào. Đọc khi cần biết *"tại sao lại thiết kế như vậy"*.
>
> **Chỉ lấy cấu trúc và phương pháp.** Nội dung khách hàng thật không copy vào dự án.

---

## 1. Luồng phễu gốc

```
[Free Traffic (Page) + Paid Ads]
   → [Quà tặng: Khóa Coaching 1-1 qua Email 7 ngày]
   → [Thank-you Page]
   → [Nhóm Zalo kín]                    mục tiêu 65% số lead
   → [Zoom 1 — chốt 10-15%]
   → [Zoom 2 "Vớt" — chốt 10-15%]       chạy 0đ quảng cáo
   → [Email/Zalo Follow-up — chốt 3%]
```

**Ba điều đáng học từ luồng này:**

1. **Quà tặng không phải file PDF tải về rồi thôi** — nó là một khoá học qua email 7 ngày, có bài tập được sửa. Người nhận phải tương tác mỗi ngày, nên tới lúc mời mua đã đủ tin tưởng.
2. **Thank-you page không phải trang cảm ơn** — nó là trang đẩy người ta vào nhóm kín, có nhiệm vụ và chỉ tiêu riêng (65%).
3. **Phần lãi nhất không tốn tiền quảng cáo** — Zoom 2 và email follow-up mang về ~65% lợi nhuận gộp với 0đ ad spend, vì chạy trên tệp đã có sẵn.

---

## 2. Mười ba tab → tám Agent

| Tab gốc | Cấu trúc cột đã dùng | Agent kế thừa |
|---|---|---|
| **TỔNG QUAN** | Luồng phễu 1 dòng + mục lục các tab | — (thành `CLAUDE.md`) |
| **TỪ KHOÁ** | Nhóm theo tệp → `Từ khóa · Ước lượng volume/tháng · Ghi chú` | ① `/tukhoa` |
| **INSIGHT** | Ma trận, mỗi tệp một cột → `Nỗi đau/Insight gốc rễ · Biểu hiện thực tế · Desired Outcomes · Hướng thông điệp Ads/Content · Khóa Email tương ứng` | ② `/insight` |
| **NGHIÊN CỨU ĐỐI THỦ** | Hồ sơ theo nhóm → `Nhóm · Đại diện · Định vị & Giá · Điểm mạnh · Điểm yếu` | ③ `/doithu` |
| **TÀI LIỆU CẦN** | `Loại tài nguyên · Cụ thể · Chất lượng · Số lượng · Lý do cần · Output cuối · Link · Ghi chú` | ⑤ `/quatang` |
| **LẤY DỮ LIỆU** | `Bước · Việc cần làm · Công cụ/AI · Phụ trách · Output` | ⑤ `/quatang` |
| **LIST TO DO LÀM NỘI DUNG** | `Nhóm CV · Công việc · Mô tả · Ngân sách · Nội dung Mess · Nội dung Zalo` | ⑤ + ⑦ |
| **LIST TO DO LÀM FUNNEL** | Landing page 7 khối · Thank-you page · Chuỗi email 7 ngày + 2 email vớt | ⑥ `/phanphoi` |
| **QUY TRÌNH LÀM ZOOM** | `Timeline · Hạng mục CV · Mục tiêu CV · Note · HR đảm nhiệm` | ⑥ (ngoài phạm vi đợt này) |
| **DỰ TOÁN TÀI CHÍNH** / **BẢNG TC DỰ KIẾN** | Giả định → Data flow → 3 kịch bản CPL → ROAS → Kỷ luật số liệu | ⑧ `/doluong` |
| **TIMELINE CHO ROAD MAP** | `Tuần · Content · Media/AI · Ads` | ⑦ `/traffic` |
| **Master plan** | `Hạng mục công việc · Người phụ trách · Người hỗ trợ · Link tài liệu · STATUS · Timeline theo Ngày/Tuần/Tháng` | — (quản trị công việc, giữ thủ công theo yêu cầu) |

**Không có tab nào tương ứng với ④ `/usp`.** Đây là khoảng trống trong quy trình gốc: từ khoá, insight và đối thủ đã có, nhưng bước ghép chúng thành một điểm khác biệt duy nhất thì làm trong đầu, không viết ra. Agent ④ sinh ra để lấp chỗ đó — và được viết kỹ nhất trong cả hệ thống.

---

## 3. Bốn cấu trúc bảng được giữ nguyên

### 3.1. Ma trận Insight — mỗi tệp một cột

| Hạng mục | TỆP 1 | TỆP 2 |
|---|---|---|
| Nỗi đau / Insight gốc rễ | … | … |
| Biểu hiện thực tế | 4 gạch đầu dòng cụ thể, nhìn là nhận ra mình | … |
| Desired Outcomes | 6 điều khách mong muốn | … |
| Hướng thông điệp Ads/Content | Một câu đánh thẳng nỗi sợ | … |
| Quà tặng tương ứng | Tên quà riêng cho tệp này | … |

**Vì sao giữ:** ép phải nghĩ song song hai tệp. Không có cấu trúc này thì rất dễ viết một thông điệp chung chung cho cả hai, và không ai thấy là nói về mình.

### 3.2. Landing page — 7 khối, mỗi khối một mục đích lọc tệp

| Khối | Mục đích |
|---|---|
| 1. Headline | Gọi thẳng tên nghề → người ngoài ngành tự loại |
| 2. Sub-headline | Tuyên bố loại trừ công khai ("KHÔNG dành cho…") |
| 3. Đánh nỗi đau | 3–4 gạch đầu dòng lấy từ "Biểu hiện thực tế" ở ma trận insight |
| 4. Lộ trình | Liệt kê cụ thể nhận được gì từng ngày |
| 5. Uy tín | Thâm niên, kênh, kết quả học viên |
| 6. Form lọc | Ngoài tên/email/SĐT còn 2 câu hỏi phân loại |
| 7. CTA khan hiếm | Giới hạn số suất — phải là giới hạn thật |

**Vì sao giữ:** landing này không nhằm tối đa số người điền form, mà nhằm **lọc đúng người**. Mỗi khối đều có nhiệm vụ loại bớt người không phù hợp.

### 3.3. Chuỗi email — có cả phần vớt

| Email | Thời điểm | Nhiệm vụ |
|---|---|---|
| Email 0 | Ngay sau đăng ký | Xác nhận + đẩy vào nhóm kín |
| Email 1–6 | 8h sáng mỗi ngày | Bài học + bài tập yêu cầu reply |
| Email 7 | Sáng ngày 7 | Tổng kết + thư mời đích danh |
| **Vớt mở mail** | 19h cùng ngày, gửi người chưa mở | Kỹ thuật "đánh áy náy": người ta đã ngồi sửa bài, chỉ còn thiếu bài của anh/chị |
| **Vớt click** | Ngày kế tiếp | Giữ giúp thêm 24h + câu chuyện người cùng nghề |

**Vì sao giữ:** hai email vớt là chỗ nhiều người bỏ qua, nhưng lại vớt về một phần đáng kể số người sắp rơi khỏi phễu.

### 3.4. Kỷ luật số liệu — quy tắc thay vì cảm tính

| Quy tắc | Ngưỡng cụ thể |
|---|---|
| **Đèn vàng** | Chi phí/lead 120.000–150.000đ kéo dài 3 ngày → sửa nội dung quảng cáo |
| **Đèn đỏ** | >150.000đ ba ngày liên tục, **hoặc** <120.000đ nhưng vào nhóm <50% → dừng nhóm quảng cáo, sửa landing/thank-you |
| **Test nhỏ giọt** | Trích 15–20% ngân sách test 2 tệp trong 7–10 ngày |
| **Điều kiện scale** | Chi phí/lead ≤120.000đ **VÀ** vào nhóm ≥60% **VÀ** mở email ngày 1 ≥40% — phải thoả đồng thời cả ba |

**Vì sao giữ:** đây là phần giá trị nhất của file gốc. Nó biến câu hỏi cảm tính *"quảng cáo này ổn không?"* thành quy tắc máy chạy được. Agent ⑧ chuẩn hoá đúng bộ quy tắc này.

---

## 4. Bốn chỗ hệ thống mới làm thêm

| Chỗ thiếu trong file gốc | Hệ thống mới bổ sung |
|---|---|
| Không có bước chốt USP — ghép từ khoá với chỗ trống thị trường làm trong đầu | Agent ④ với công thức, 5 ứng viên, bảng chấm điểm, và cách test rẻ trước khi dồn tiền |
| Không có Business Model Canvas — insight có nhưng chưa gắn vào mô hình kinh doanh | Agent ② thêm 9 ô BMC + Value Proposition Canvas |
| Không đo tương tác bài free traffic — chỉ đo lead từ quảng cáo trả phí | Agent ⑧ thêm like/share/comment/save → engagement rate, lead trên 1000 reach, xếp hạng bài |
| **Số liệu không quay lại thành tài sản** — mỗi chiến dịch tính lại từ đầu | `kho/` — 8 file tích luỹ xuyên mọi chiến dịch. Đây là thay đổi lớn nhất |

Chỗ thứ tư là lý do hệ thống được thiết kế theo **bánh đà** chứ không phải dây chuyền. File gốc làm rất bài bản nhưng mỗi chiến dịch là một lần làm lại từ đầu — kinh nghiệm nằm trong đầu người, không nằm trong file. Kho là chỗ để kinh nghiệm đó ở lại.

---

## 5. Ba điểm cố ý không bê nguyên

| Không bê | Lý do |
|---|---|
| Cột `Người phụ trách · Người hỗ trợ · STATUS · Timeline` | Đây là quản trị công việc, giữ thủ công trên Sheet theo yêu cầu. Agent chỉ lo phần chuyên môn |
| Quy trình Zoom và kịch bản chốt sale | Nằm sau bước thu lead, ngoài phạm vi 8 bước của đợt này. Để chỗ nối, build sau nếu cần |
| Nội dung, tên người, số liệu khách hàng thật | Chỉ lấy cấu trúc cột và phương pháp. Ví dụ minh hoạ trong các skill được viết mới hoàn toàn |

---

*Ghi nhận ngày 11/09/2026, khi thiết kế Đợt 0.*
