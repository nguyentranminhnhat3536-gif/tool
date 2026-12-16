---
name: roadmap-thuc-thi
description: Ghép ba làn Content, Media/AI và Ads thành lịch thực thi theo tuần, chốt ngày đăng cho 2–3 tuần đầu. Bước 6 và là bước cuối của Agent ⑦ /traffic.
---

# Roadmap thực thi

## Mục tiêu

Ghép ba làn **Content · Media/AI · Ads** thành **một lịch thực thi theo tuần**, chốt **ngày đăng thật**.

Bước 1 xếp **ngày dự kiến** theo nội dung — luật của chính nó, dòng 72: *"Ngày ở bước này là ngày dự kiến; roadmap bước 6 mới chốt phụ thuộc sản xuất."* Bước 6 là chỗ chốt.

## Đầu vào

- **`07-lich-traffic-free.csv`** — lịch 4 tuần của bước 1
- Nội dung và creative brief của bước 2
- Cấu trúc campaign, ad set, ngân sách của bước 3
- Mẫu copy chạy đợt 1 của bước 4
- **Link đã kiểm thử** của bước 5

## Phạm vi — chỉ chốt 2–3 tuần đầu

Lịch nội dung dài **4 tuần**, nhưng `KE-HOACH.md:111` ghi **vòng 1 kéo dài 2–3 tuần**. Hai con số này không đá nhau: vòng 1 đóng khi **có lô số thật đầu tiên**, chứ không phải khi hết nội dung.

→ Roadmap **chỉ chốt ngày cho 2–3 tuần đầu**. Các dòng tuần 4 giữ nguyên `Trạng thái = ý tưởng`.

**Cái mất, nói rõ để không ai tưởng là sót:** người làm media không thấy trước toàn cảnh tuần 4 để chuẩn bị. Bù bằng mục **"Tuần 4 — chờ số"** liệt kê content ID đang treo, đủ để họ biết có gì sắp tới mà không phải cam kết ngày.

### Ranh giới với ⑧

| Ai | Lo gì |
|---|---|
| **⑦ bước 6 — ở đây** | Lập kế hoạch **trước khi có số**, cho 2–3 tuần đầu |
| **⑧ `bao-cao-tuan`** | Từ tuần 4 trở đi, **việc tuần tới quyết theo số thật** |

⑦ không lên kế hoạch xa hơn thứ mình biết. Có số rồi thì ⑧ cầm.

## Ba làn

| Làn | Chứa gì | Lấy từ |
|---|---|---|
| **Content** | Bài đăng theo ngày, kèm content ID | Bước 1 + bước 2 |
| **Media/AI** | Ảnh, bộ ảnh, video cần có trước ngày đăng | Creative brief bước 2 |
| **Ads** | Bật/tắt campaign và ad set, mẫu copy chạy đợt nào | Bước 3 + bước 4 + link bước 5 |

## Quảng cáo bật sau khi bài free có tín hiệu

Tuần 1–2 chạy free. Cuối tuần 2 nhìn bài nào tương tác tốt, **đẩy tiền vào chính bài đó** ở tuần 3.

Khớp đúng thứ tự ưu tiên creative mà bước 4 đã chốt: ưu tiên 1 là bài đã có tín hiệu thật.

**Cái mất:** lô số thật về muộn hơn khoảng một tuần. Đổi lại tiền đổ vào thứ đã có bằng chứng thay vì phán đoán.

> **Vòng 1 chưa có số của ⑧.** "Tín hiệu" ở đây là **quan sát thô** — comment, share, lượt lưu. Ghi rõ là **chưa kiểm chứng**. Không được gọi bài nào là "thắng"; chỉ ⑧ mới được dùng chữ đó.

## Không gài mốc đo của ⑧

Roadmap **chỉ lo sản xuất**: Content · Media/AI · Ads, đúng như tab gốc.

Mốc kiểm đèn vàng, đèn đỏ, chốt test nhỏ giọt, cửa sổ đánh giá — tất cả thuộc **⑧ bước 4 và bước 5**. Roadmap không đặt mốc, không đặt ngưỡng.

**Nhưng phải nói cho người vận hành biết cái giá của việc đó.** Ghi **một dòng nhắc ở đầu file**:

> *Roadmap này không có mốc kiểm số. Người chạy ads xem ⑧ `/doluong` để biết khi nào phải dừng lại nhìn số.*

Một dòng nhắc, **không kèm ngày cụ thể**. Ghi ngày cụ thể là lấn sân ⑧.

## Không lùi ngày theo thời gian sản xuất

Roadmap chỉ xếp **ngày đăng**.

Đây **không phải lỗ hổng**: bước 1 đã chặn quá tải bằng **năng lực mỗi tuần**, và đã gán `Người viết` với `Người làm media` cho từng dòng. Bước 6 không lặp lại việc đó.

**Giới hạn đã biết, ghi ra chứ không giấu:** roadmap không nói hôm nào bắt đầu làm. Cột `Trạng thái` của bước 1 — `ý tưởng → đang làm → chờ duyệt → đã lên lịch → đã đăng` — vẫn là chỗ theo dõi tiến độ.

## Bảng đầu ra

Xuất **`07-roadmap.md`**, mỗi tuần một bảng:

```text
Ngày · Content (content ID) · Media/AI · Ads
```

Kèm:

1. **Dòng nhắc** về mốc đo ở đầu file
2. **Mục "Tuần 4 — chờ số"** liệt kê content ID đang treo
3. **Mốc chuyển giao cho ⑧** — cuối tuần mấy thì ⑧ cầm

Cập nhật `Trạng thái` ở `07-lich-traffic-free.csv`: các dòng đã chốt ngày chuyển sang `đã lên lịch`.

## Kiểm trước khi xuất

- **Chỉ chốt ngày cho 2–3 tuần**, không quá
- Mọi content ID đều có trong lịch bước 1, không phát sinh mới
- Ads **chỉ xuất hiện sau khi free có tín hiệu**
- **Không có mốc đo nào của ⑧** trong ba làn
- Tuần 4 còn `ý tưởng` và đã được liệt kê ở mục chờ
- Link ở làn Ads là link **đã kiểm thử ở bước 5**
- Không chỗ nào gọi bài là "thắng"

## Luật cấm

- **Không chốt ngày quá 3 tuần.** Xa hơn thì chưa biết, để ⑧ quyết.
- **Không đặt ngưỡng hay mốc kiểm số.** Thuộc ⑧.
- **Không thêm nội dung ngoài lịch bước 1.**
- **Không bật ads trước khi free có tín hiệu**, trừ khi anh/chị yêu cầu rõ.
- **Không gọi bài nào là "thắng"** khi chưa có số của ⑧ — ghi *"quan sát thô, chưa kiểm chứng"*.
- **Không đưa link chưa qua kiểm thử bước 5** vào làn Ads.
- Không tự bịa thời gian sản xuất rồi xếp ngày theo nó.

## Ví dụ

*Khoá học chốt sale.* Năng lực 2 nội dung gốc/tuần, Facebook và YouTube. Ngân sách test 6.000.000 VND.

> *Roadmap này không có mốc kiểm số. Người chạy ads xem ⑧ `/doluong` để biết khi nào phải dừng lại nhìn số.*

### Tuần 1 — chỉ free

| Ngày | Content | Media/AI | Ads |
|---|---|---|---|
| T2 | `202609-W1-sale-01` — bộ ảnh Facebook | 6 slide theo brief bước 2 | — |
| T4 | `202609-W1-sale-01` — Short YouTube | Cắt dọc 45 giây | — |
| T6 | `202609-W1-manager-02` — ảnh đơn Facebook | 1 ảnh + chữ đè | — |

### Tuần 2 — free, bắt đầu quan sát

| Ngày | Content | Media/AI | Ads |
|---|---|---|---|
| T2 | `202609-W2-sale-03` — bộ ảnh | 5 slide | — |
| T5 | `202609-W2-manager-04` — video ngắn | Quay theo shot list | — |
| **CN** | — | — | **Nhìn tương tác 5 bài, chọn bài đẩy tiền** *(quan sát thô, chưa kiểm chứng)* |

### Tuần 3 — bật paid vào bài có tín hiệu

| Ngày | Content | Media/AI | Ads |
|---|---|---|---|
| T2 | `202609-W3-sale-05` — bộ ảnh | 6 slide | **Bật** `chotsale-202609-paid-sale`, 2 ad set, 300.000 VND/ad set/ngày |
| T2 | — | — | Chạy **2 mẫu copy** đợt 1 (bước 4), creative lấy từ bài có tín hiệu tuần 1–2 |
| T5 | `202609-W3-manager-06` — ảnh đơn | 1 ảnh | — |

**Cuối tuần 3 — chuyển giao cho ⑧.** Đã có lô số thật đầu tiên, vòng 1 đóng ở đây.

### Tuần 4 — chờ số

Ba content ID đang treo, giữ `Trạng thái = ý tưởng`, chưa chốt ngày:

`202609-W4-sale-07` · `202609-W4-manager-08` · `202609-W4-sale-09`

⑧ `bao-cao-tuan` sẽ quyết tuần 4 chạy gì, sau khi nhìn số của ba tuần đầu.
