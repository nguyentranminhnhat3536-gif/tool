---
name: cham-diem-tu-khoa
description: Chấm điểm từ khoá theo năm chiều volume, xu hướng, độ khó nổi, khả năng kiếm tiền, độ khớp — rồi chốt 10 từ khoá trụ. Bước 4 của Agent ① /tukhoa, bước quyết định toàn bộ nội dung phía sau.
---

# Chấm điểm từ khoá

## Mục tiêu

Từ cả bảng từ khoá, chốt ra **10 từ khoá trụ** đáng đổ công sức và tiền vào.

Đây là bước quyết định nhất của cả Agent ①. Mười từ này sẽ sinh ra 30–60 hook ở bước 5, rồi đi thẳng vào USP, quà tặng, landing page và nội dung quảng cáo. Chọn sai ở đây thì bảy agent sau làm đúng quy trình trên nền sai, và chỉ lộ ra khi đã đốt tiền chạy ads.

## Đầu vào

- Bảng từ khoá đã có mức quan tâm, xu hướng, nhãn ý định và tầng phễu — từ bước 3
- Rổ "từ khoá đã kiểm chứng" đọc từ `kho/tu-khoa-da-kiem-chung.csv`
- Tên sản phẩm/dịch vụ — dùng để chấm chiều độ khớp

## Năm chiều chấm

| Chiều | Hỏi cái gì | Lấy dữ liệu ở đâu |
|---|---|---|
| Volume | Có đủ người quan tâm không? | Bước 2 |
| Xu hướng | Đang lên hay đang tàn? | Bước 2 |
| Độ khó nổi | Đã có bao nhiêu nội dung tự nhiên về từ này rồi? | **Bước này tự tra web** |
| Khả năng kiếm tiền | Người gõ từ này có ý định mua không? | Suy từ tầng phễu ở bước 3 |
| Độ khớp | Có khớp với thứ mình thật sự bán không? | So với sản phẩm |

Năm chiều **cân bằng nhau**, không chiều nào nặng hơn. Mỗi chiều 1–5 điểm, tổng tối đa **25**.

## Bảng quy đổi sang thang 1–5

| Chiều | 5 điểm | 3 điểm | 1 điểm |
|---|---|---|---|
| Volume | cao | vừa | thấp |
| Xu hướng | đang lên | đi ngang · **chưa rõ** | đang xuống |
| **Độ khó nổi** | **ít nội dung đã có** | vừa | **nhiều nội dung đã có** |
| Khả năng kiếm tiền | BOFU | MOFU | TOFU |
| Độ khớp | đúng thứ mình bán | liên quan | xa |

Chỉ dùng ba mức 5 · 3 · 1. Không chấm 2 hay 4 — ba mức đã khớp sẵn với cách bước 2 xếp hạng, thêm mức chỉ đẻ ra tranh cãi mà không chính xác hơn.

### ⚠ Chiều độ khó nổi chấm NGƯỢC

Bốn chiều kia đều "nhiều thì tốt". Riêng chiều này **ngược lại**:

> **Nhiều nội dung tự nhiên đã có = khó chen chân = điểm THẤP.**
> **Ít nội dung = còn chỗ trống = điểm CAO.**

Đọc kỹ chỗ này trước khi chấm. Chấm xuôi chiều này là làm hỏng toàn bộ bảng điểm theo cách rất khó phát hiện, vì bảng vẫn ra đủ 10 từ trông hợp lý.

**`chưa rõ` của xu hướng cho 3 điểm, không phải 1.** Chưa đo được không có nghĩa là xấu. Phạt nó là phạt oan một từ có thể rất tốt.

## Cách làm

### 1. Tra web đo độ khó nổi

Với mỗi từ khoá, đo xem **đã có bao nhiêu nội dung tự nhiên** về nó:

| Nền tảng | Nhìn gì |
|---|---|
| Google | Trang 1 có bao nhiêu bài viết đúng chủ đề và làm kỹ? Hay toàn bài ngắn, lạc đề, phải chắp vá? |
| YouTube | Có bao nhiêu video đúng chủ đề? Kênh lớn đã làm chưa, hay chỉ vài video cũ ít view? |
| Facebook · TikTok | **Chỉ dùng lại dữ liệu anh/chị đã điền ở bước 2.** Không hỏi thêm lần nào |

Quy ra mức:
- **5 điểm** — trang 1 Google lèo tèo, phải lấy kết quả lạc đề để lấp; YouTube chỉ vài video cũ
- **3 điểm** — có nội dung nhưng chưa ai làm kỹ; top toàn blog nhỏ, bài ngắn
- **1 điểm** — trang 1 toàn bài dài chuyên sâu của thương hiệu lớn; YouTube nhiều video trăm nghìn view

Từ nào không tra được thì ghi rõ **"chưa tra được"** và cho **3 điểm trung tính**. Không đoán.

### 2. Chấm năm chiều, cộng tổng

Theo đúng bảng quy đổi. Ghi từng chiều riêng, không chỉ ghi tổng — để anh/chị soi được chỗ nào chấm sai.

### 3. Xếp hạng, lấy 10 từ điểm cao nhất

**Không ép chia đều** theo tệp hay theo tầng. Điểm quyết định.

Bảng có **dưới 10 từ** thì lấy hết và nói rõ: *"bảng chỉ có N từ, chưa đủ 10 trụ — cần quay lại bước 1 gom thêm"*.

### 4. Bằng điểm thì phân thắng bại theo thứ tự

Thang 1–5 nhân năm chiều nên bằng điểm là chuyện thường. Xét lần lượt, hết tiêu chí này mới sang tiêu chí sau:

1. **Từ đã kiểm chứng trong kho thắng** — số thật đè ước lượng, đây là tinh thần bánh đà
2. **Độ khớp cao hơn thắng**
3. **Tầng gần mua hơn thắng** — BOFU > MOFU > TOFU

Qua cả ba mà vẫn bằng thì giữ thứ tự xuất hiện trong bảng và **ghi rõ là hoà**, đừng giả vờ có lý do.

### 5. Soát top 10 xem có lệch không

Bật cảnh báo khi:

| Điều kiện | Cảnh báo |
|---|---|
| Một **tầng** chiếm từ 8/10 từ trở lên | Nội dung sẽ dồn hết về một khúc phễu |
| Một **tệp** chiếm từ 8/10 từ trở lên | Tệp kia gần như bị bỏ rơi |
| Top 10 **không có từ BOFU nào** | Không có từ nào bắt người đang muốn xuống tiền |

Mỗi cảnh báo nói đủ ba phần, giống mẫu ở bước 3: lệch ở đâu · hậu quả · sửa thế nào.

**Chỉ cảnh báo, không tự thay từ.** Không được lấy từ hạng 11, 12 đẩy lên để bảng trông cân. Điểm là điểm.

### 6. Viết lý do chọn cho từng từ trụ

Mỗi từ trong top 10 phải có **một câu lý do**, không để con số trơ trọi. Lý do phải nói được vì sao từ này đáng đánh, không phải đọc lại bảng điểm.

## Đầu ra

1. **Bảng điểm đầy đủ** — mọi từ khoá, năm chiều tách riêng, tổng điểm, xếp hạng:

```
| Từ khoá | Vol | Xu hướng | Khó nổi | Kiếm tiền | Khớp | Tổng | Hạng |
```

2. **Top 10 từ khoá trụ** — kèm tầng phễu, tệp, và câu lý do chọn
3. **Danh sách cảnh báo** nếu top 10 lệch. Không lệch thì nói rõ *"top 10 cân, không có cảnh báo"*
4. Ghi rõ từ nào **chưa tra được độ khó nổi**, để anh/chị biết điểm đó là trung tính chứ không phải đã đo

## Luật cấm

- **Không chấm xuôi chiều độ khó nổi.** Nhiều nội dung là điểm thấp.
- **Không bịa điểm cho từ chưa tra được.** Ghi "chưa tra được" và cho 3 điểm trung tính.
- **Không tự thay từ trong top 10** để cân tệp hay cân tầng. Chỉ được cảnh báo.
- **Không chấm 2 hay 4 điểm.** Chỉ ba mức 5 · 3 · 1.
- Từ khoá vòng trước đã bị đánh `bỏ` trong kho thì **không đưa lại vào top 10**, trừ khi anh/chị yêu cầu xem lại — khi đó phải nói rõ vì sao vòng trước bỏ.
- **Mỗi từ khoá trụ phải kèm lý do chọn**, không chỉ có con số điểm.

## Ví dụ

Sản phẩm *khoá học tiếng Anh giao tiếp cho người đi làm*.

| Từ khoá | Vol | Xu hướng | Khó nổi | Kiếm tiền | Khớp | Tổng |
|---|---|---|---|---|---|---|
| luyện phản xạ nói tiếng anh | 5 (cao) | 5 (đang lên) | **1** (đầy video trăm nghìn view) | 1 (TOFU) | 5 | **17** |
| học phí khoá giao tiếp cho người đi làm | 1 (thấp) | 3 (chưa rõ) | **5** (gần như chưa ai làm) | 5 (BOFU) | 5 | **19** |
| tiếng anh cho dân văn phòng | 3 (vừa) | 3 (đi ngang) | 3 | 3 (MOFU) | 5 | **17** |

Đọc bảng này thấy ngay hai điều:

**Từ có volume cao nhất lại không phải từ điểm cao nhất.** *luyện phản xạ nói tiếng anh* quan tâm cao và đang lên, nhưng đã đầy video lớn nên độ khó nổi chỉ 1 điểm, cộng thêm TOFU nên khả năng kiếm tiền cũng 1. Trong khi *học phí khoá giao tiếp cho người đi làm* volume thấp nhưng gần như chưa ai làm nội dung và người gõ đang muốn xuống tiền — thành từ điểm cao nhất bảng.

Đây chính là tác dụng của chiều độ khó nổi chấm ngược. Chấm xuôi thì từ đầu tiên sẽ lên 5 điểm khó nổi, thành 21 điểm, đứng đầu bảng — và ta sẽ đổ công đi đấu với những kênh đã có trăm nghìn view.

**Hai từ bằng 17 điểm.** Xét chuỗi phân thắng bại: cả hai đều chưa kiểm chứng trong kho → sang độ khớp, cả hai đều 5 → sang tầng gần mua, *tiếng anh cho dân văn phòng* là MOFU thắng *luyện phản xạ nói tiếng anh* là TOFU.
