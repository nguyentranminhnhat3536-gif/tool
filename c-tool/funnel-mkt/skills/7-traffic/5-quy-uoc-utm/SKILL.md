---
name: quy-uoc-utm
description: Khoá content ID, chốt tên chiến dịch và sinh link có UTM cho mọi đường phân phối. Bước 5 của Agent ⑦ /traffic.
---

# Quy ước UTM

## Mục tiêu

**Khoá content ID · chốt tên chiến dịch · sinh link có UTM cho mọi đường phân phối** — để ⑧ đo được tới từng bài và từng ad.

Đây là **nơi trả nợ**. Bước 1 và bước 3 đều cố ý hoãn việc sang đây để làm **một lần**, không chuẩn hoá rải rác.

## Hợp đồng đã đóng băng ở ⑥ — khớp vào, không sửa ngược

⑥ `thu-lead-ve-sheet` **đã hoàn chỉnh và đã chạy**. Nó quyết định schema, ⑦ phải vừa vào đó.

| Trường | ⑥ bắt buộc? | ⑥ định nghĩa |
|---|---|---|
| `utm_source` | **Có** | Ví dụ `facebook`, `youtube`, `email` |
| `utm_medium` | **Có** | Ví dụ `paid_social`, `organic`, `email` |
| `utm_campaign` | **Có** | Tên chiến dịch ổn định |
| `utm_content` | Không | Hook/creative/bài cụ thể |
| `utm_term` | Không | Từ khoá hoặc trigger |

Ba luật kèm theo, lấy nguyên từ ⑥:

- **`landing_version` là trường riêng, không phải UTM.** Đừng nhét vào đây
- **Link không có UTM phải ghi rõ** `utm_source=direct`, `utm_medium=none`, `utm_campaign=untracked` — cấm để trống
- **Cấm để khách tự chọn hoặc nhập tay UTM**

> ⑦ **siết chặt hơn ⑥**, không nới lỏng: `utm_content` và `utm_term` tuy ⑥ để tuỳ chọn nhưng mọi link do ⑦ phát hành đều phải có. Siết chặt thì ⑥ vẫn chạy bình thường; nới lỏng mới làm hỏng.

## Nợ nhận từ bước 1 và bước 3

| Nơi hoãn | Hoãn cái gì | Trả thế nào |
|---|---|---|
| Bước 1 dòng 60, 91 | `content_id` và luật *"giữ ổn định để bước 5 làm một lần"* | **Kiểm hợp lệ, khoá lại, KHÔNG đổi tên** |
| Bước 1 dòng 56 | *"link landing có content ID, bước 5 gắn UTM"* | Sinh link đầy đủ ở đây |
| Bước 3 dòng 56, 111 | `campaign_id_tam` | Chốt tên thật theo quy ước đã đặt |

**`content_id` không được đổi tên.** Bước 2 đã dùng nó để đặt tên khối nội dung, và `kho/creative-thang/` đã lưu theo nó. Đổi tên ở đây là phá mọi tham chiếu đã có.

## Chốt quy ước tên chiến dịch — hỏi anh/chị, kèm hai phép kiểm

Hỏi anh/chị muốn đặt tên theo mẫu nào. **Mẫu nào cũng được, miễn qua hai phép kiểm:**

| Phép kiểm | Vì sao bắt buộc |
|---|---|
| **Tách được đợt / tháng** | Vòng sau trùng tên là ⑧ cộng nhầm số hai đợt vào một |
| **Tách được organic với paid** | ⑧ phải so được hai nguồn; lẫn vào nhau là mất nửa việc của ⑦ |

Trượt phép kiểm nào thì nói rõ trượt chỗ nào và đề xuất sửa, **không tự đổi mẫu của anh/chị**.

Mẫu gợi ý nếu anh/chị chưa có ý: `{slug}-{YYYYMM}-{organic|paid}-{tệp}`.

Chốt xong thì **áp nhất quán cho mọi link**, ghi vào `du-an.json`.

## Năm trường điền gì

| Trường | Điền gì |
|---|---|
| `utm_source` | **Nền tảng**: `facebook` · `youtube` · `tiktok` · `email` |
| `utm_medium` | **Kiểu đường đi**: `organic` · `paid_social` · `messenger` · `email` |
| `utm_campaign` | Tên theo quy ước vừa chốt |
| `utm_content` | **`content_id` giữ nguyên** từ bước 1 |
| `utm_term` | Từ trigger hoặc từ khoá trụ |

`utm_source` mang nền tảng, nên bản Facebook và bản YouTube của **cùng một** `content_id` vẫn tách được — không phải đổi tên `content_id`.

### Ngoại lệ hẹp — cùng nền tảng, khác định dạng

Có một trường hợp `utm_source` không cứu được: **một `content_id` ra nhiều bản trên cùng một nền tảng** (ví dụ bộ ảnh và video ngắn cùng đăng Facebook). Lúc đó cả ba trường đều giống nhau và ⑧ không tách được.

**Chỉ trong đúng trường hợp đó**, thêm hậu tố định dạng vào `utm_content`: `202609-W1-sale-01-boanh` và `202609-W1-sale-01-video`.

Ngoài trường hợp này thì **không thêm hậu tố**. Hậu tố rải bừa làm `utm_content` lệch khỏi `content_id` gốc, và bước 2 với `kho/creative-thang/` không đối chiếu được nữa.

## Ba đường phân phối

| Đường | `source` | `medium` | `content` | `term` |
|---|---|---|---|---|
| Bài free, bấm link thẳng | Nền tảng | `organic` | `content_id` | Từ khoá trụ |
| Quảng cáo | Nền tảng | `paid_social` | `content_id` của creative | Từ khoá trụ |
| **Comment → inbox → landing** | `facebook` | **`messenger`** | `content_id` của **bài đã kéo người tới** | **Từ trigger — bắt buộc** |

### Vì sao đường inbox bắt buộc có `utm_term`

`utm_medium=messenger` đã đủ tách đường inbox khỏi `organic`. Nhưng `utm_term` ghi từ trigger cho hai cái lợi:

1. **Đúng định nghĩa ⑥ đặt** cho trường đó — *"từ khoá hoặc trigger"*
2. **Dự phòng**: `medium` rơi mất vì cấu hình sai thì vẫn còn dấu vết đường inbox

Muốn giữ được `content_id` của bài gốc qua đường này thì **ManyChat phải truyền tham số sang link landing**. Ghi rõ cách cấu hình vào đầu ra; không làm được thì ghi `utm_content=unknown`, **cấm để trống**.

## Bảng đầu ra

Xuất `07-utm.csv`, đúng các cột:

```text
Đường,Content ID,Nền tảng,Định dạng,utm_source,utm_medium,utm_campaign,utm_content,utm_term,Link đầy đủ,Đã kiểm thử
```

Kèm:

1. **Quy ước tên chiến dịch đã chốt** và kết quả hai phép kiểm
2. **Bảng tra nhanh** đường nào điền trường nào
3. **Cách cấu hình truyền tham số qua ManyChat** cho đường inbox
4. Ghi vào `du-an.json`: kênh, `content_id` đã khoá, `campaign_id` đã chốt

## Kiểm thử trước khi phát hành

**Không phát hành link chưa mở thử.** Mỗi đường ít nhất một link:

| Ca thử | Phải thấy |
|---|---|
| Link bài free | Landing mở được, `utm_medium=organic` vào đúng Sheet |
| Link quảng cáo | `utm_medium=paid_social` vào đúng Sheet |
| Link qua inbox | `utm_medium=messenger` và `utm_term` có từ trigger |

Đối chiếu với ba ca kiểm thử ⑥ đã chạy — **không làm lại việc của ⑥**, chỉ kiểm phần UTM tới được Sheet.

## Kiểm trước khi xuất

- Mọi link có đủ **ba trường ⑥ bắt buộc**
- `utm_content` **trùng đúng `content_id`** của bước 1, trừ ngoại lệ cùng nền tảng khác định dạng
- Đường inbox có `utm_term`
- Tên chiến dịch qua **cả hai phép kiểm**
- Không link nào để trống UTM — không track được thì ghi `direct/none/untracked`
- Mỗi đường đã mở thử ít nhất một link

## Luật cấm

- **Không đổi tên `content_id`.** Kiểm và khoá, không đặt lại.
- **Không sửa schema của ⑥.** ⑥ đã chạy xong, ⑦ khớp vào.
- **Không nới lỏng trường ⑥ bắt buộc.** Siết chặt thì được.
- **Không thêm hậu tố định dạng** ngoài đúng trường hợp cùng nền tảng nhiều bản.
- **Không để trống UTM** rồi mong ⑧ đoán nguồn.
- **Không phát hành link chưa mở thử.**
- Không tự đổi mẫu tên anh/chị đã chọn; trượt phép kiểm thì báo, không tự sửa.

## Ví dụ

*Khoá học chốt sale.* Anh/chị chọn mẫu `{slug}-{YYYYMM}-{organic|paid}-{tệp}`.

**Hai phép kiểm:** có `202609` → tách được đợt ✓ · có `organic|paid` → tách được hai nguồn ✓

### Bảng link

| Đường | Content ID | source | medium | campaign | content | term |
|---|---|---|---|---|---|---|
| Bài free Facebook | `202609-W1-sale-01` | `facebook` | `organic` | `chotsale-202609-organic-sale` | `202609-W1-sale-01` | `chot-sale-khach-che-dat` |
| Bản YouTube cùng bài | `202609-W1-sale-01` | `youtube` | `organic` | `chotsale-202609-organic-sale` | `202609-W1-sale-01` | `chot-sale-khach-che-dat` |
| Quảng cáo mẫu 1 | `202609-W1-sale-01` | `facebook` | `paid_social` | `chotsale-202609-paid-sale` | `202609-W1-sale-01` | `chot-sale-khach-che-dat` |
| **Qua inbox** | `202609-W1-sale-01` | `facebook` | `messenger` | `chotsale-202609-organic-sale` | `202609-W1-sale-01` | **`CHOTDON`** |

Hai dòng đầu **cùng `content_id`, khác `utm_source`** — đúng ý đồ bước 1: vẫn tính là một nội dung gốc, mà ⑧ vẫn tách được Facebook với YouTube.

Dòng cuối cùng `content_id` với dòng đầu nhưng `medium=messenger` — ⑧ biết người này đi qua kịch bản inbox của ⑥, và `utm_term=CHOTDON` xác nhận lại.

### Link đầy đủ

```
https://{ten-mien}/sale?utm_source=facebook&utm_medium=messenger
  &utm_campaign=chotsale-202609-organic-sale
  &utm_content=202609-W1-sale-01&utm_term=CHOTDON
```

### Khi nào thêm hậu tố định dạng

Tuần 2 bài `202609-W2-sale-03` ra **hai bản cùng đăng Facebook**: một bộ ảnh, một video ngắn. Ba trường giống hệt nhau → rơi vào ngoại lệ:

| Bản | utm_content |
|---|---|
| Bộ ảnh | `202609-W2-sale-03-boanh` |
| Video ngắn | `202609-W2-sale-03-video` |

Các bài khác **giữ nguyên không hậu tố**.
