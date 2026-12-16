---
name: tu-khoa-sang-hook
description: Biến mỗi từ khoá trụ thành ba góc nội dung hook, viết riêng cho những nền tảng từ khoá đó mạnh, để giao cho Agent ⑦ /traffic. Bước 5 và là bước cuối của Agent ① /tukhoa.
---

# Từ khoá sang hook

## Mục tiêu

10 từ khoá trụ → **30–60 hook**, đủ dùng ngay cho ⑦ `/traffic`.

Con số không cố định vì mỗi từ khoá viết cho những nền tảng nó thực sự mạnh. Từ mạnh cả Google lẫn YouTube thì được 6 hook (3 góc × 2 nền tảng); từ chỉ mạnh một nơi thì 3 hook.

## Đầu vào

- **10 từ khoá trụ** từ bước 4, kèm tệp khách, tầng phễu, và mức quan tâm từng nền tảng đo ở bước 2
- **`kho/hook-thang.csv`** — hook vòng trước và kết quả thật của chúng

## Ba góc — khác nhau ở phần sau câu hỏi

Cả ba góc đều **mở bằng một câu hỏi khoét thẳng vào nỗi đau**. Nhưng thứ đi sau câu hỏi khác hẳn nhau — đó mới là chỗ phân biệt:

| Góc | Sau câu hỏi là gì |
|---|---|
| **Nỗi đau** | **Dừng ở đó.** Gọi tên cái đau cho thật đúng, không đưa lối thoát. Để người đọc thấy "đúng là mình" |
| **Giải pháp** | Chỉ ngay **cách làm** — phương pháp, lối ra, thứ phải đổi |
| **Bằng chứng** | Đưa **con số hoặc kết quả người thật việc thật** |

**Phép thử bắt buộc trước khi xuất:** che câu hỏi mở đầu của cả ba hook đi. Phần còn lại phải khác hẳn nhau. Nếu che đi mà ba cái na ná nhau thì đó là ba cách nói lại một ý — viết lại.

## Cách làm

### 1. Đọc kho trước (vòng 2 trở đi)

Mở `kho/hook-thang.csv`, xếp hạng hook vòng trước theo **lead/1000 reach**:

| Nhóm | Xử lý |
|---|---|
| **Một phần ba dưới** | Hook kém — **không lặp lại nguyên mẫu**, cũng không dùng lại công thức của nó |
| Hook tốt, từ khoá gốc **vẫn nằm trong top 10 vòng này** | **Giữ nguyên**, không viết lại. Ghi rõ *"giữ từ vòng trước, lead/1000 = …"* |
| Hook tốt nhưng từ khoá gốc đã rớt khỏi top 10 | Bỏ qua, không mang sang từ khoá khác |

Hook đã chứng minh hiệu quả thì đừng động vào. Viết lại một hook đang chạy tốt là tự phá tài sản của chính mình.

Kho rỗng ở vòng 1 là bình thường — nói rõ *"chưa có hook vòng trước"* rồi viết mới toàn bộ.

### 2. Chọn nền tảng cho từng từ trụ

Lấy mức quan tâm từng nền tảng đã đo ở bước 2:

- Nền tảng nào `cao` → **viết hook cho nền tảng đó**
- Nền tảng ghi **`chưa có`** (anh/chị bỏ qua ở bước 2) → **không tính là mạnh, không sinh hook**. Không có dữ liệu thì không đoán
- Từ khoá **không nền tảng nào `cao`** → vẫn viết **tối thiểu 1 hook**, cho nền tảng có mức cao nhất. Hoà nhau thì lấy Google

### 3. Viết ba góc cho từng cặp (từ khoá × nền tảng)

Cùng một góc nhưng khác nền tảng thì **cách viết khác nhau**:

| Nền tảng | Định dạng | Cách viết |
|---|---|---|
| Google | bài viết | Câu hỏi rõ ràng, đủ chữ để người tìm kiếm nhận ra đúng vấn đề của mình |
| YouTube | tiêu đề video | Ngắn, gọn, đọc lướt trên thumbnail vẫn hiểu |
| Facebook | bài viết · bộ ảnh | Được dài hơn, có chỗ kể chuyện trước khi vào ý chính |
| TikTok | video ngắn | Cực ngắn, đánh trúng trong 3 giây đầu, giọng nói thẳng |

### 4. Ghi tệp khách cho từng hook

Hai tệp nói khác nhau. Hook viết theo ngôn ngữ của tệp nào thì ghi rõ tệp đó — cùng một từ khoá nhưng hook cho tệp nhân viên khác hẳn hook cho tệp quản lý.

### 5. Tự kiểm trước khi xuất

Chạy phép thử che câu hỏi ở mục trên cho **từng bộ ba góc**. Bộ nào trượt thì viết lại bộ đó.

## Đầu ra

Bảng hook khớp đúng các cột của `kho/hook-thang.csv`, để bước 7 của agent bơm thẳng vào kho không phải sửa:

```
| Dự án | Hook | Từ khoá gốc | Tệp khách | Nền tảng | Định dạng | Góc |
```

Các cột số — `Reach`, `Engagement rate`, `Lead`, `Lead/1000 reach`, `Xếp hạng` — để **trống**. Đó là phần của ⑦ và ⑧, ① không được điền.

Cột `Dự án` luôn ghi slug hiện tại để ⑦ không trộn hook giữa nhiều phễu.

Kèm dòng tổng kết: bao nhiêu hook viết mới, bao nhiêu hook giữ từ vòng trước, từ khoá nào chỉ được 1 hook vì không nền tảng nào mạnh.

## Luật cấm

- **Không sinh hook cho nền tảng ghi `chưa có` ở bước 2.** Không có dữ liệu thì không đoán.
- **Không viết lại hook đã chứng minh hiệu quả** ở vòng trước. Giữ nguyên.
- **Không lặp lại hook kém** của vòng trước, kể cả diễn đạt lại.
- **Ba góc phải khác nhau thật sự.** Che câu hỏi mở đi mà giống nhau là vi phạm.
- **Không điền hộ cột số** của ⑦ và ⑧.
- Hook viết theo ngôn ngữ tệp nào thì **ghi rõ tệp đó**.

## Ví dụ

Từ khoá trụ *luyện phản xạ nói tiếng anh* — Tệp A (nhân viên văn phòng), nỗi đau *nghe hiểu được nhưng mở miệng là bí*.

Bước 2 đã đo: `Google: cao · YouTube: cao · FB: chưa có · TikTok: chưa có`
→ Hai nền tảng mạnh, hai nền tảng không có dữ liệu → **3 góc × 2 nền tảng = 6 hook**.

Ba góc cho nền tảng **Google** (định dạng bài viết):

| Góc | Hook |
|---|---|
| **Nỗi đau** | Học 5 năm, nghe hiểu hết, mà sếp hỏi một câu là đứng hình? Không phải bạn dốt — bạn chỉ chưa bao giờ phải bật ra câu trả lời trong 2 giây. |
| **Giải pháp** | Học 5 năm vẫn không nói được? Vấn đề không nằm ở từ vựng. Nằm ở chỗ bạn học để hiểu chứ chưa bao giờ luyện để phản xạ. |
| **Bằng chứng** | Học 5 năm vẫn không nói được? 37 người đi làm đổi cách luyện trong 6 tuần — 29 người nói trọn câu trong cuộc họp đầu tiên sau đó. |

**Chạy phép thử — che câu hỏi mở đi:**

- Góc 1 còn lại: *"Không phải bạn dốt — bạn chỉ chưa bao giờ phải bật ra câu trả lời trong 2 giây."* → gọi tên cái đau
- Góc 2 còn lại: *"Vấn đề không nằm ở từ vựng. Nằm ở chỗ bạn học để hiểu chứ chưa bao giờ luyện để phản xạ."* → chỉ lối ra
- Góc 3 còn lại: *"37 người đi làm đổi cách luyện trong 6 tuần — 29 người nói trọn câu trong cuộc họp đầu tiên sau đó."* → con số

Ba phần khác hẳn nhau → đạt.

Cùng ba góc đó viết cho **YouTube** thì rút ngắn thành tiêu đề, ví dụ góc bằng chứng: *"Học 5 năm không nói được — 6 tuần sau nói trong họp. 37 người đã thử."*

**Không viết hook cho Facebook và TikTok**, vì bước 2 ghi `chưa có` — chưa đo thì không đoán.
