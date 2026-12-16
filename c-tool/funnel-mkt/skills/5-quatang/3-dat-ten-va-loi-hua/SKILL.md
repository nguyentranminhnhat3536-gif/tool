---
name: dat-ten-va-loi-hua
description: Đặt tên quà bằng chữ khách nói, viết lời hứa không vượt quá tài nguyên, và nêu khan hiếm theo độ hợp. Bước 3 của Agent ⑤ /quatang.
---

# Đặt tên và lời hứa

## Mục tiêu

**Tên quà · lời hứa · lý do khan hiếm** cho từng tệp.

Đây là mặt tiền của quà — thứ khách thấy trước khi quyết định có đổi thông tin lấy nó không.

## Đầu vào

- Định dạng đã chọn ở bước 1
- **Bảng kiểm kê ở bước 2** — để lời hứa không vượt quá thứ giao được
- **`kho/ngon-ngu-khach.md`** — nguồn chữ để đặt tên
- Câu định vị và proof point từ ④

## Khan hiếm ở đây nghĩa là gì

**Không phải giới hạn số lượng.** Quà miễn phí tải bao nhiêu lần cũng được — viết *"chỉ còn 3 suất"* thì khách nhận ra ngay, và mất tin ngay từ bước đầu phễu.

> **Khan hiếm thật = quà chỉ hợp người đang đau đúng chỗ đó.**
> Ai không đau cái đó thì lấy về cũng không dùng được.

Cách này làm hai việc cùng lúc: nó **thật**, và nó **lọc tệp ngay từ khâu quà** — người sai tệp tự loại mình trước khi điền form, nên lead về sạch hơn.

Cùng cơ chế với **Sub tuyên bố loại trừ** mà ④ đã viết cho landing. Hai chỗ khác nhau của phễu, một nguyên lý.

## Cách đặt tên

1. Mở `kho/ngon-ngu-khach.md`, tìm **cụm từ khách dùng** quanh nỗi đau mà quà này giải
2. Lấy **nguyên cụm đó làm lõi tên**, không gọt cho mượt
3. Đọc tên phải biết mở ra có gì

**Kho rỗng** — ② chạy rồi mà anh/chị bỏ qua phần dán câu khách:
→ Dùng hàng *Biểu hiện thực tế* trong ma trận insight của ②. Đó là nỗi đau diễn đạt theo cách lộ ra ngoài, gần lời khách nhất trong số thứ đang có.
→ **Đánh dấu tên là tạm**, ghi rõ nên đặt lại khi kho có câu thật.

**Không lấy từ khoá của ① làm chữ khách.** Skill 5 của ② đã cấm: từ khoá là cụm tìm kiếm đã rút gọn, mất giọng nói.

## Cách viết lời hứa

Nói rõ khách nhận được gì — bao nhiêu, dạng gì, dùng vào lúc nào.

**Kiểm chéo với bảng kiểm kê bước 2.** Lời hứa không được vượt quá thứ tài nguyên cho phép giao.

> Hứa *"6 video mổ băng"* mà kiểm kê chỉ đủ 3 thì **sửa lời hứa xuống 3**, không sửa bảng kiểm kê lên 6.

Cùng một luật đã dùng ở bước 3 của ④: hạ lời hứa cho vừa bằng chứng, không nới bằng chứng cho vừa lời hứa.

## Cách viết câu loại trừ

Phải nêu **đích danh ai không nên lấy**. Đây là chỗ dễ viết nửa vời nhất.

### Phép thử

> Câu loại trừ phải khiến **một nhóm người cụ thể gật đầu "ừ, không phải mình"**.
> Không ai tự loại thì câu đó vô dụng.

| Viết hỏng | Vì sao hỏng |
|---|---|
| *"Dành cho người nghiêm túc"* | Ai đọc cũng thấy mình nghiêm túc. Không loại được ai |
| *"Chỉ dành cho người thật sự muốn thay đổi"* | Tương tự — rỗng, không có nhóm nào tự nhận là mình không muốn |
| *"Không dành cho người thích ăn xổi"* | Không ai tự nhận mình ăn xổi |

Câu loại trừ đúng phải chỉ vào một **đặc điểm quan sát được**: nghề gì, đang ở giai đoạn nào, đã làm việc gì chưa.

## Đầu ra

Với **mỗi tệp**:

| Mục | Nội dung |
|---|---|
| Tên quà | Kèm ghi rõ lấy cụm chữ nào trong kho, hoặc đánh dấu *tạm* nếu kho rỗng |
| Lời hứa | Kèm dòng kiểm chéo: bảng kiểm kê có đủ không |
| Câu loại trừ | Kèm ghi rõ **nhóm nào sẽ tự loại** khi đọc câu này |

## Luật cấm

- **Cấm khan hiếm giả.** Không giới hạn số suất, không hạn chót giả cho quà tải về được.
- **Cấm câu loại trừ rỗng.** Trượt phép thử thì viết lại.
- **Cấm gọt chữ khách cho mượt.** Giữ nguyên cụm lấy từ kho.
- **Cấm lấy từ khoá của ① làm chữ khách.**
- **Lời hứa không vượt quá bảng kiểm kê.** Thiếu thì hạ lời hứa, không nới kiểm kê.
- **Mỗi tệp một bộ riêng.** Hai tệp đau khác nhau thì tên và lời hứa khác nhau.

## Ví dụ

*Khoá học chốt sale*. Bước 1 chọn: tệp A → series video mổ băng, tệp B → tài liệu khung training.

### Tệp A — nhân viên sale tự đi gặp khách

**Tên:** *"Hết đứng hình khi khách chê đắt — 6 video mổ băng cuộc gọi thật"*
Lấy cụm **"đứng hình"** nguyên văn từ kho: *"e làm sale 2 năm r mà cứ khách chê đắt là e đứng hình luôn ạ"*. Không đổi thành *"mất bình tĩnh"* hay *"lúng túng"* — chữ khách mạnh hơn.

**Lời hứa:** Xem 6 ca thật, nghe người bán đáp lại từng câu, kèm bản chữ để đọc lại.
*Kiểm chéo:* bảng kiểm kê có 200+ bản ghi cuộc gọi — thừa sức cho 6 video. Lời hứa đứng được.

**Câu loại trừ:** *"Không dành cho người chưa từng ngồi trước mặt khách — cả 6 ca đều là tình huống đang đối thoại thật, không phải phần chuẩn bị trước khi gặp."*
*Nhóm tự loại:* người mới học bán hàng, chưa đi gặp khách bao giờ.

### Tệp B — trưởng nhóm quản lý đội sale

**Tên:** *"Viết ra cách anh/chị đang bán — khung training 4 tuần cho đội"*
Lấy cụm **"chưa ai viết ra cách anh/chị đang bán"** từ kho.

**Lời hứa:** Khung 4 tuần, mỗi tuần một buổi có sẵn nội dung, kèm mẫu bảng theo dõi đội.
*Kiểm chéo:* bảng kiểm kê có buổi training tháng 3 ở mức *phải sửa* — cắt còn phần khung là đủ. Đứng được.

**Câu loại trừ:** *"Không dành cho trưởng nhóm chưa tự chốt được đơn nào — khung này nhân bản cách bán của chính anh/chị, chưa có cách riêng thì chưa có gì để nhân."*
*Nhóm tự loại:* người được đưa lên quản lý từ vị trí khác, chưa trực tiếp bán.

---

Chú ý cả hai câu loại trừ đều chỉ vào **đặc điểm quan sát được** — *đã ngồi trước mặt khách chưa*, *đã tự chốt đơn chưa* — chứ không phải phẩm chất mơ hồ như *nghiêm túc* hay *cầu tiến*. Đó là khác biệt giữa câu loại được người và câu chỉ nghe cho oai.
