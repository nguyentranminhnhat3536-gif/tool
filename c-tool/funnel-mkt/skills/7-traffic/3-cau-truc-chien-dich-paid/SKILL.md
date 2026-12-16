---
name: cau-truc-chien-dich-paid
description: Dựng Campaign → Ad set → Creative, tệp target, ngân sách/ngày VND và quy tắc kill tầng ad set. Bước 3 của Agent ⑦ /traffic.
---

# Cấu trúc chiến dịch paid

## Mục tiêu

**Campaign → Ad set → Creative**, kèm tệp target, **ngân sách/ngày tính bằng VND**, và **quy tắc kill của tầng ad set**.

Skill này **chỉ dựng cấu trúc trên giấy**. Không bật quảng cáo.

## Chốt chặn — kiểm trước khi làm gì khác

Đọc `du-an.json → nguong_cpl_tran`.

| Có ngưỡng chưa | Làm gì |
|---|---|
| **Có** | Chạy đầy đủ, chốt được ngân sách thật |
| **Chưa** | Vẫn dựng được cấu trúc, nhưng **đánh dấu toàn bộ là `draft`**, cấm chốt ngân sách và cấm bật quảng cáo. Báo cần chạy ⑧ `du-toan-tai-chinh` trước |

## Đầu vào

- **`du-an.json → nguong_cpl_tran`, `kich_ban_cpl`** — từ ⑧ bước 1
- `07-lich-traffic-free.csv` và nội dung bước 2 — creative lấy từ đó
- `02-ma-tran-insight.csv` — tệp target
- `06-phan-phoi/` — landing đích và schema lead
- `kho/benchmark-cua-minh.csv` — có CPL thật vòng trước thì **dùng số thật**

## Checklist — hỏi một lần rồi thôi

| Cần biết | Vì sao cần |
|---|---|
| **Nền tảng chạy paid** | Mặc định đề xuất **Facebook Ads**, vì từ trigger của ⑥ và kịch bản inbox đều sống trên Facebook. Dự án khác thì đổi |
| **Tổng ngân sách cả đợt (VND)** | Chia ra ngân sách/ngày |
| **Số ngày chạy** | Mẫu số để chia |
| **Đã gắn pixel / chuyển đổi chưa** | Chưa gắn thì không đo được, và ⑧ không có số để chạy |

## Vòng 1 chỉ chạy ad offer

Vòng 1 **không tạo ad tương tác**. Chỉ chạy ad offer để lấy lead và có số thật bơm vào kho.

**Cái đánh đổi, nói rõ để không quên:** ad tương tác tạo ra tệp ấm để retarget rẻ ở vòng sau. Bỏ nó nghĩa là vòng 1 không có tệp ấm — chấp nhận, và **ghi vào mục "vòng sau làm gì"** để ⑧ bước 7 nhắc lại.

Vì vậy bước 4 `viet-copy-quang-cao` ở vòng 1 **chỉ viết copy ad offer**.

## Ba tầng

| Tầng | Tách theo | Ghi chú |
|---|---|---|
| **Campaign** | Một campaign mục tiêu chuyển đổi | Vòng 1 chỉ một campaign |
| **Ad set** | **Mỗi tệp một ad set** | Không gộp hai tệp — nỗi đau và ngôn ngữ khác nhau |
| **Creative** | Lấy từ bước 2 và bước 4 | Gắn đúng `content_id` |

**Tên đặt tạm**, mẫu `{slug}-{YYYYMM}-offer-{tệp}`. **Bước 5 `quy-uoc-utm` chuẩn hoá một lần** — đúng cơ chế đã dùng cho `content_id` ở bước 1, không chuẩn hoá rải rác nhiều chỗ.

## Ngân sách

```
Ngân sách/ngày       = tổng ngân sách đợt / số ngày chạy
Ngân sách/ad set/ngày = ngân sách/ngày / số ad set
```

**Test nhỏ giọt trước khi dồn tiền** — luật có sẵn của dự án: trích **15–20% tổng ngân sách** test **2 tệp** trong **7–10 ngày**. Thắng mới dồn phần còn lại.

### Phép kiểm đủ dữ liệu — bắt buộc

Luật kill nhìn **3 ngày**. Ngân sách mỏng quá thì 3 ngày không đủ lead để kết luận, và luật kill thành vô nghĩa.

```
Lead/ngày/ad set = ngân sách/ad set/ngày / CPL trần
```

| Kết quả | Phải làm |
|---|---|
| **≥ 3 lead/ngày/ad set** | Chạy được, 3 ngày cho ~9 lead trở lên |
| **< 3 lead/ngày/ad set** | **Cảnh báo.** Đề xuất một trong ba: gộp về một ad set · tăng ngân sách · kéo cửa sổ đánh giá từ 3 ngày lên 7 ngày |

Không im lặng cho chạy một cấu trúc mà luật kill không áp được.

## Quy tắc kill — ⑦ quyết tầng ad set, ⑧ quyết cả phễu

Ranh giới gói trong một câu: **⑦ chỉ được tắt thứ chính mình bật. Còn lại là ⑧.**

| Tín hiệu | Ai quyết | Làm gì |
|---|---|---|
| **Cờ ⚠️** trên ad set — CPL **≥ 1,25 × trần** | **⑦ — ở đây** | Tắt **ad set đó**, giữ campaign |
| **Cờ ⚠️** trên ad set — CPL trong khoảng **trần → 1,25 × trần** | **⑦ — ở đây** | Đổi creative/copy, **giữ ad set** |
| **Cờ ⚠️ đói dữ liệu** — tiêu quá 3 × trần mà chưa đủ 10 lead | **⑦ — ở đây** | Gộp ad set · tăng ngân sách · hoặc dừng |
| CPL đạt nhưng **vào nhóm < 50%** | **⑧** | Không phải lỗi quảng cáo. ⑧ dừng và bắn về ⑥ sửa landing/thank-you |
| **Cả campaign** vượt trần | **⑧** | Dừng cả phễu, xem lại dự toán ở ⑧ bước 1 |

**Con số ngưỡng thuộc ⑧ bước 4.** ⑦ tham chiếu, **không tự đặt ngưỡng riêng** — hai chỗ ghi số là sớm muộn lệch nhau.

**Đèn chỉ có ở toàn phễu, thuộc ⑧.** Cấp ad set là **cờ cảnh báo**, và cờ chỉ bật khi ad set đó **đủ 10 lead** — dưới mức đó ghi `chưa đủ mẫu`, không tắt gì cả.

## Bảng đầu ra

```text
Campaign · Mục tiêu · Ngân sách/ngày · Số ngày · Trạng thái
 └─ Ad set · Tệp target · Ngân sách/ngày · Lead/ngày dự kiến · CPL trần áp dụng · Luật kill
     └─ Creative · Content ID · Đích đến
```

Xuất song song `.md` và `.csv`, đúng các cột:

```text
Cấp,Tên tạm,Tệp khách,Mục tiêu,Ngân sách/ngày (VND),CPL trần (VND),Lead/ngày dự kiến,Quy tắc kill,Trạng thái
```

`Trạng thái`: `draft` khi chưa có ngưỡng từ ⑧ · `chờ duyệt` · `sẵn sàng bật`.

Ghi `campaign_id_tam` vào `du-an.json` để bước 5 chuẩn hoá.

## Kiểm trước khi xuất

- Có `nguong_cpl_tran`; không có thì **mọi dòng phải mang `draft`**
- Mỗi ad set đúng **một tệp**
- Tổng ngân sách/ngày × số ngày **không vượt** tổng ngân sách đợt
- Mỗi ad set đạt **≥ 3 lead/ngày**, hoặc đã có cảnh báo và phương án xử lý
- Tên còn là **tên tạm** — chưa chuẩn hoá, để bước 5 làm
- **Không có ad tương tác** nào ở vòng 1
- Không có ngưỡng CPL nào do ⑦ tự đặt

## Luật cấm

- **Không bật quảng cáo.** Skill chỉ dựng cấu trúc trên giấy.
- **Thiếu `nguong_cpl_tran` thì toàn bộ là `draft`**, cấm chốt ngân sách thật.
- **Không tự đặt ngưỡng CPL.** Số thuộc ⑧ bước 4.
- **Không kill vượt tầng.** Vào nhóm thấp là việc của ⑧, ⑦ không được tự dừng campaign vì lý do đó.
- **Không gộp hai tệp vào một ad set.**
- **Không chuẩn hoá tên ở bước này** — giữ tên tạm cho bước 5.
- **Vòng 1 không tạo ad tương tác.**
- Không bịa CPL, reach hay dự báo lead ngoài phép tính từ ngưỡng.

## Ví dụ

Tổng ngân sách đợt **30.000.000 VND**, chạy **10 ngày**, 2 tệp. CPL trần từ ⑧: **322.833 VND**. Nền tảng: Facebook Ads.

### Test nhỏ giọt trước

Trích **20%** = **6.000.000 VND** cho 10 ngày test 2 tệp → **600.000 VND/ngày** → **300.000 VND/ad set/ngày**.

**Phép kiểm đủ dữ liệu:**

```
300.000 / 322.833 = 0,93 lead/ngày/ad set
```

→ **Dưới 3. Cảnh báo.** Ba ngày chỉ được ~3 lead mỗi ad set — không đủ để kết luận gì, luật kill 3 ngày thành vô nghĩa.

Đề xuất: **gộp về một ad set** cho giai đoạn test (600.000/ngày → 1,9 lead/ngày), **hoặc** kéo cửa sổ đánh giá lên **7 ngày** (~6,5 lead/ad set), **hoặc** nâng ngân sách test.

Giả sử anh/chị chọn **kéo cửa sổ lên 7 ngày**, giữ 2 ad set để vẫn so được hai tệp.

### Cấu trúc

| Cấp | Tên tạm | Tệp | Ngân sách/ngày | Lead/ngày | Luật kill |
|---|---|---|---|---|---|
| Campaign | `chotsale-202609-offer` | — | 600.000 VND | 1,9 | ⑧ quyết nếu cả campaign vượt trần |
| ├ Ad set | `chotsale-202609-offer-sale` | Nhân viên sale | 300.000 VND | 0,93 | ⑦ tắt nếu CPL > 322.833 trong **7 ngày** |
| └ Ad set | `chotsale-202609-offer-truongnhom` | Trưởng nhóm | 300.000 VND | 0,93 | ⑦ tắt nếu CPL > 322.833 trong **7 ngày** |

Creative lấy từ bước 2: `202609-W1-sale-01` và `202609-W1-manager-02`.

Tên còn là tạm — bước 5 chuẩn hoá và gắn UTM.

### Nếu vào nhóm thấp thì sao

CPL cả hai ad set về **280.000 VND** (dưới trần) nhưng vào nhóm chỉ **42%**.

→ **⑦ không được tắt gì cả.** Quảng cáo đang làm đúng việc của nó: lead rẻ hơn trần. Lỗi nằm sau cú bấm — đây là nhánh thứ hai của đèn đỏ, thuộc ⑧, và ⑧ sẽ bắn về ⑥ sửa landing/thank-you.
