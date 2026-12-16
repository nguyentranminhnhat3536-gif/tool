---
name: uoc-luong-volume
description: Đo mức quan tâm tự nhiên của từng từ khoá trên Google, YouTube, Facebook, TikTok, kèm hướng xu hướng và tín hiệu ý định thô. Bước 2 của Agent ① /tukhoa, chạy sau khi đã thu thập từ khoá thô.
---

# Ước lượng mức quan tâm

## Mục tiêu

Mỗi từ khoá phải trả lời được bốn câu: **bao nhiêu người quan tâm**, **quan tâm ở nền tảng nào**, **đang lên hay đang xuống**, và **người gõ đang ở trạng thái nào**.

Chỉ đo **quan tâm tự nhiên**. Không tính lượng do quảng cáo đẩy lên. Một từ khoá trông đông chỉ vì đang có người đổ tiền chạy ads vào đó là đông giả — đổ tiền theo là mua lại đúng chỗ đắt nhất.

Bước này **không** chia tầng phễu. Nó chỉ ghi tín hiệu thô, skill 3 mới quy ra TOFU · MOFU · BOFU.

## Đầu vào

- Danh sách từ khoá thô theo `tệp × nỗi đau`, từ bước 1
- Rổ "từ khoá đã kiểm chứng" đọc từ `kho/tu-khoa-da-kiem-chung.csv`

## Cách làm

Chia hai chặng vì cùng lý do như bước 1: agent tra được Google và YouTube, **không vào được** Facebook và TikTok.

### Chặng 1 — Agent tự đo Google và YouTube

**1. Không đi tìm con số tuyệt đối.**

Xếp hạng **tương đối trong chính bảng này**, không so với ngách khác. Mỗi ngách một mức nền khác nhau, con số tuyệt đối không nói lên gì nếu không có gì để so.

| Mức | Nghĩa là |
|---|---|
| **cao** | Nằm khoảng một phần ba trên của bảng |
| **vừa** | Khoảng giữa |
| **thấp** | Một phần ba dưới |

**2. Đo trên Google.** Tra Google Trends và `WebSearch`. Dấu hiệu để xếp mức:
- Từ khoá có xuất hiện trong gợi ý tìm kiếm không, xuất hiện sớm hay muộn trong danh sách
- Có mục "mọi người cũng hỏi" quanh nó không
- Kết quả trả về là nội dung chuyên sâu hay chỉ vài bài lạc đề

**3. Đo trên YouTube.** Dấu hiệu:
- Có bao nhiêu video làm đúng chủ đề đó
- Lượt xem của video top so với các từ khoá khác trong bảng
- Video mới ra gần đây có kéo được view không, hay toàn video cũ

**4. Ghi hướng xu hướng:** `đang lên` · `đi ngang` · `đang xuống`. Lấy từ Google Trends. Không tra được thì ghi `chưa rõ`, không đoán.

**5. Ghi rõ dựa vào đâu mà xếp mức đó.** Một câu ngắn là đủ. Không có dòng này thì vòng sau không biết mức đó đáng tin tới đâu.

### Chặng 2 — Bảng phân công Facebook và TikTok

**6. In bảng phân công** cho hai nền tảng agent không vào được:

| Từ khoá | Tệp · Nỗi đau | Cần anh/chị cho biết |
|---|---|---|
| {từ khoá} | Tệp A · {nỗi đau} | Mức quan tâm trên Facebook và TikTok: cao / vừa / thấp |

Gợi ý cách anh/chị tự đo nhanh: gõ từ khoá vào ô tìm kiếm của Facebook và TikTok, xem gợi ý có nhảy ra không, xem bài và video về chủ đề đó có nhiều tương tác không.

**7. Dừng lại chờ.** Không tự chạy tiếp sang bước 3.

Anh/chị bảo bỏ qua thì để trống hai nền tảng đó và ghi `chưa có` — **không đoán thay**.

### Gắn tín hiệu ý định

**8. Mỗi từ khoá gắn đúng một nhãn:**

| Nhãn | Người gõ đang | Dấu hiệu trong từ khoá |
|---|---|---|
| `đang tìm hiểu` | Mới nhận ra vấn đề, chưa nghĩ tới mua | "là gì", "tại sao", "cách", "có nên" |
| `đang so sánh` | Biết có giải pháp, đang cân nhắc chọn cái nào | "so sánh", "review", "tốt nhất", "nên chọn", "khác gì" |
| `muốn mua ngay` | Đã quyết, đang tìm chỗ xuống tiền | "giá", "học phí", "đăng ký", "ở đâu", "uy tín", tên địa danh |

**9. Không quy ra TOFU · MOFU · BOFU ở bước này.** Đó là việc của skill 3. Bước này chỉ ghi tín hiệu thô để skill 3 có cái mà quy.

### Giữ số thật

**10. Từ khoá thuộc rổ *đã kiểm chứng*** thì mang nguyên số thật của kho sang, **không ước lượng đè lên**. Ghi theo mẫu:

> từ khoá *cách chốt sale* **đã kiểm chứng**: 87.000đ/lead, 34 lead ở vòng 1

## Đầu ra

Bảng từ khoá, giữ nguyên cấu trúc `tệp → nỗi đau → từ khoá` của bước 1, mỗi từ khoá thêm:

- Mức chung (gộp các nền tảng đã đo được) → sẽ vào cột `Volume/tháng` của `01-tu-khoa.csv`
- Chi tiết từng nền tảng, xu hướng, ý định → sẽ vào cột `Ghi chú`

**Thứ tự viết cột `Ghi chú`**, giữ cố định để đọc máy được:

```
Google: vừa · YouTube: cao · FB: chưa có · TikTok: chưa có · xu hướng: đang lên · ý định: đang so sánh
```

Từ khoá đã kiểm chứng thì chuỗi `đã kiểm chứng: …` đứng **trước** tất cả. Ghi chú của bước 1 (lý do chọn tệp) giữ nguyên, nối vào cuối.

Kèm dòng tổng kết: bao nhiêu từ đã đo đủ 4 nền tảng, bao nhiêu từ còn thiếu và thiếu nền tảng nào.

## Luật cấm

- **Không tính lượng quan tâm do quảng cáo đẩy lên.** Đang có nhiều người chạy ads cho từ đó không làm nó thành từ khoá tốt.
- **Không bịa mức quan tâm cho nền tảng chưa có dữ liệu.** Để trống và ghi `chưa có`. Đây là lỗi nặng nhất của bước này.
- **Không đưa con số tuyệt đối** kiểu "khoảng 1.200 lượt/tháng" nếu không có nguồn thật. Xếp mức tương đối là đủ và trung thực hơn.
- **Không chấm cạnh tranh, không đếm số nhà quảng cáo, không đánh giá độ khó chen top.** Chuyện đối thủ để ③ `/doithu` lo.
- **Không quy ra tầng phễu.** Để skill 3 làm.
- **Không ước lượng đè lên số thật** của từ khoá đã kiểm chứng.

## Ví dụ

Bảng có 24 từ khoá. Từ khoá *luyện phản xạ nói tiếng anh*:

- **Google: cao** — nhảy ra ở vị trí thứ 2 trong gợi ý tìm kiếm, có mục "mọi người cũng hỏi" với 4 câu liên quan
- **YouTube: cao** — nhiều video đúng chủ đề, video top vài trăm nghìn view, có video mới trong tháng vẫn kéo view
- **FB: chưa có · TikTok: chưa có** — chờ anh/chị bổ sung
- **Xu hướng: đang lên** — Trends đi lên đều 12 tháng qua
- **Ý định: đang tìm hiểu** — chứa chữ "luyện", người gõ mới đang tìm cách, chưa tính chuyện đăng ký

Ghi chú xuất ra:

```
Google: cao · YouTube: cao · FB: chưa có · TikTok: chưa có · xu hướng: đang lên · ý định: đang tìm hiểu
```

Ngược lại, *học phí trung tâm tiếng anh quận 1* xếp **Google: thấp** vì gần như không có gợi ý tìm kiếm — nhưng đó là từ `muốn mua ngay`. Thấp không có nghĩa là bỏ; skill 4 mới là chỗ quyết định giữ hay bỏ.
