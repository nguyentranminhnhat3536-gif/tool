---
name: viet-copy-quang-cao
description: Nhân một bộ thông điệp ads của ④ thành nhiều mẫu copy để test, mỗi mẫu bám một proof point. Bước 4 của Agent ⑦ /traffic.
---

# Viết copy quảng cáo

## Mục tiêu

Từ **một bộ thông điệp ads** của ④ → **nhiều mẫu copy để test**, mỗi mẫu bám **một proof point**.

## Thừa kế từ ④ — ranh giới đã chốt sẵn

④ `he-thong-thong-diep` có hai câu luật, trích nguyên văn:

> *"Mỗi bộ đúng một phương án, không đẻ nhiều mẫu — việc sinh thêm mẫu để test là của ⑦ `/traffic`."* — `4-he-thong-thong-diep/SKILL.md:60`
> *"**Mỗi kênh đúng một phương án.** Đẻ thêm mẫu để test là việc của ⑦."* — `:92`

Nên: **④ giao một bộ, ⑦ nhân ra nhiều mẫu.** ⑦ **không viết lại lời hứa**, chỉ đổi cách nói.

## Vòng 1 chỉ viết ad offer

Bước 3 đã chốt vòng 1 không chạy ad tương tác. Bước này vì thế **chỉ viết copy ad offer**. Ad tương tác để vòng sau.

## Đầu vào

- **`04-thong-diep.csv`, bộ `ads` đúng tệp** — Headline · Sub · Body
- **3 proof point** ④ chốt ở bước 3 của nó — đây là **trục biến thiên**
- Cấu trúc ad set và **ngân sách/ad set/ngày** từ bước 3
- **`du-an.json → nguong_cpl_tran`** — để tính số mẫu
- Creative và content ID từ bước 2
- `kho/creative-thang/` và `kho/ngon-ngu-khach.md`

## Trục biến thiên là proof point, không phải góc

Mỗi mẫu bám **đúng một proof point** của ④.

**Vì sao không dùng ba góc của ①:** góc là trục của **bài free** — nó nằm ở cột `Góc` trong lịch bước 1 và bước 2 dùng nó. Quảng cáo trả tiền hỏi một câu khác: **bằng chứng nào khiến người ta tin đủ để bấm?** Nên ads test proof point.

Hai trục song song, không cái nào thừa: ⑧ sẽ đo được *proof point nào thắng ở ads* và *góc nào thắng ở bài free*, rồi bắn về ④ và ① tương ứng.

**Ghi rõ mẫu nào dùng proof point số mấy** — thiếu cái này ⑧ không truy được.

## Độ chi tiết — theo đúng luật chung của dự án

Luật đã dùng ở bước 2: **dán nguyên văn thì viết đủ chữ, người diễn thì để dàn ý.**

| Loại ad | Chữ |
|---|---|
| **Ad chữ / ad ảnh** | **Primary text · Headline · Description — viết đủ chữ.** Dán thẳng vào Ads Manager là chạy |
| **Ad video** | **Hook 3 giây và CTA viết từng chữ** · thoại **để dàn ý theo mốc giây** |

Ad chữ dán nguyên văn nên phải đủ. Thoại video do người quay tự nói — viết sẵn từng câu là nghe ra đọc bài, đúng cái ⑤ và bước 2 đã tránh.

**Headline bị cắt nếu dài.** Viết ngắn, kiểm độ dài trước khi xuất; đừng để nền tảng cắt mất vế quan trọng.

## Số mẫu — tính ra, không chọn bừa

Ad set mỏng mà thả nhiều mẫu thì mỗi mẫu chỉ được vài lượt hiển thị, không kết luận được gì. Tính:

```
Lead/ngày/ad set  = ngân sách/ad set/ngày  /  CPL trần
Lead trong cửa sổ = lead/ngày × số ngày cửa sổ đánh giá (bước 3 đã chốt)
Số mẫu đề xuất    = lead trong cửa sổ  /  10          ← 10 lead tối thiểu mỗi mẫu
```

Kẹp kết quả trong khoảng **2–5 mẫu**.

| Kết quả | Phải làm |
|---|---|
| **≥ 2** | Chạy số đó. Vẫn viết đủ 3 mẫu theo 3 proof point, nhưng **chạy trước số mẫu tính được**, giữ cái thắng rồi thay cái mới vào |
| **< 2** | **Cảnh báo.** Cùng ba phương án bước 3 đã nêu: gộp ad set · tăng ngân sách · kéo dài cửa sổ đánh giá |

Viết đủ ba mẫu là để sẵn sàng; **chạy bao nhiêu là do ngân sách quyết**.

## Creative — ưu tiên thứ đã có số

| Ưu tiên | Lấy gì |
|---|---|
| **1** | Bài free mà ⑧ đã đo là tương tác cao — **đẩy tiền vào chính bài đó**, đã có tín hiệu thật |
| **2** | Creative bước 2 của đúng tệp, đổi chữ đè và CTA cho hợp quảng cáo |
| **3** | Làm mới — chỉ khi hai mức trên không có gì dùng được |

**Vòng 1 chưa có số của ⑧** nên thường rơi về mức 2. Ghi rõ *"chưa có số, tái dùng theo phán đoán"* — đừng viết như thể đã kiểm chứng.

## Kiểm không hứa quá

Mỗi Headline soi lại: **proof point nào đỡ cho lời hứa này?** Không có thì **sửa Headline xuống cho vừa, không nới proof point ra cho vừa Headline**.

Cùng cơ chế kiểm ngược đã dùng ở ④ bước 4, ⑤ bước 3 và bước 2 của chính ⑦.

## Bảng đầu ra

```text
Tệp · Ad set · Mẫu số · Proof point bám theo · Loại ad
 ├─ Primary text      (đủ chữ)
 ├─ Headline          (ngắn, đã kiểm độ dài)
 ├─ Description
 ├─ Creative dùng     (content ID / nguồn / mức ưu tiên)
 └─ Truy nguồn        (dòng 04-thong-diep.csv · proof point số mấy của ④)
```

Xuất song song `.md` và `.csv`:

```text
Tệp,Ad set,Mẫu,Proof point,Loại ad,Primary text,Headline,Description,Creative,Nguồn,Trạng thái
```

`Trạng thái`: `chạy đợt 1` · `để dành` · `chờ duyệt`.

## Kiểm trước khi xuất

- Mỗi mẫu bám **đúng một proof point**, có ghi số
- Không mẫu nào hứa vượt proof point của ④
- Ad chữ **đủ chữ cả ba ô**; ad video có hook và CTA từng chữ, thoại là dàn ý
- Headline đã kiểm độ dài, không bị cắt mất vế chính
- **Số mẫu chạy khớp con số tính được**, hoặc đã có cảnh báo kèm phương án
- **Không có ad tương tác** nào
- Creative ghi rõ mức ưu tiên và đã kiểm chứng hay chưa

## Luật cấm

- **Không viết lại lời hứa của ④.** ⑦ đổi cách nói, không đổi thứ được hứa.
- **Không đẻ proof point mới.** Proof point thuộc ④ bước 3.
- **Vòng 1 không viết ad tương tác.**
- **Không viết thoại video thành từng câu.**
- **Không tự đặt ngưỡng CPL.** Số thuộc ⑧ bước 4.
- **Không tự gọi creative là "thắng".** Chỉ ⑧ được đổi trạng thái.
- **Không bịa số, kết quả hay lời chứng thực của người khác.**
- Không thả nhiều mẫu hơn số tính được rồi ghi "để nền tảng tự chọn".

## Ví dụ

*Khoá học chốt sale*, tệp **nhân viên sale**. Ba proof point ④ chốt (minh hoạ):

1. Đã mổ băng **hơn 200 cuộc gọi thật**, có cả ca trượt
2. Người dạy **đang trực tiếp đi bán**, không phải chỉ đi dạy
3. Mỗi ca có **bản ghi và bản gỡ băng** để đối chiếu

### Số mẫu chạy được

Lấy số từ bước 3: **300.000 VND/ad set/ngày**, CPL trần **322.833 VND**, cửa sổ đánh giá **7 ngày**.

```
300.000 / 322.833        = 0,93 lead/ngày
0,93 × 7                 = 6,5 lead trong cửa sổ
6,5 / 10                 = 0,65  →  kẹp lên tối thiểu 2
```

→ **Viết đủ 3 mẫu, nhưng chạy 2 mẫu trước.** Đúng cảnh báo ngân sách mỏng mà bước 3 đã nêu — ở đây nó hiện ra lần nữa, và lần này nó giới hạn số mẫu.

### Mẫu 1 — bám proof point 1

> **Primary text**
> Khách gật gù cả buổi rồi buông *"để anh suy nghĩ thêm"*.
> Mình từng nghĩ tại giá. Nghe lại băng mới biết khách nguội từ phút thứ 7 — lúc mình nói liền bốn phút mà không hỏi lại câu nào.
> Hơn 200 cuộc gọi thật đã được mổ băng, có cả ca chốt được lẫn ca trượt. Ca trượt hay lặp đúng ba kiểu.
>
> **Headline:** Nghe lại 200 cuộc gọi, thấy mình sai ở đâu
> **Description:** Có cả ca trượt, không chỉ ca đẹp

### Mẫu 2 — bám proof point 2

> **Primary text**
> Người dạy anh chốt sale lần gần nhất đi gặp khách là bao giờ?
> Tôi vẫn đang đi bán mỗi tuần. Băng ghi âm trong khoá là cuộc gọi của chính tôi — gồm cả những ca tôi trượt.
>
> **Headline:** Người dạy vẫn đang đi bán mỗi tuần
> **Description:** Băng ghi âm là cuộc gọi của chính tôi

### Mẫu 3 — để dành đợt sau, bám proof point 3

> **Headline:** Có bản ghi và bản gỡ băng để đối chiếu
> **Description:** Không phải nghe kể lại

### Truy nguồn

| Mẫu | Proof point | Dòng ④ | Creative | Mức ưu tiên |
|---|---|---|---|---|
| 1 | PP1 — 200 cuộc gọi | `Tệp A · ads` | `202609-W1-sale-01` | 2 — tái dùng bước 2, **chưa có số** |
| 2 | PP2 — người dạy đang bán | `Tệp A · ads` | `202609-W1-sale-01` | 2 — tái dùng bước 2, **chưa có số** |
| 3 | PP3 — bản ghi đối chiếu | `Tệp A · ads` | chưa gán | — |
