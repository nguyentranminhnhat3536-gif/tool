---
name: thu-thap-tu-khoa
description: Gom danh sách từ khoá thô cho một sản phẩm, đi theo từng nỗi đau của từng tệp khách và không gộp chung. Bước 1 của Agent ① /tukhoa, chạy trước khi ước lượng volume.
---

# Thu thập từ khoá

## Mục tiêu

Gom từ khoá thô cho **từng nỗi đau của từng tệp khách**, giữ tách biệt hoàn toàn.

Đơn vị gom là **nỗi đau**, không phải tệp. Một tệp có ba nỗi đau thì đó là ba mạch gom riêng, không phải một. Gộp lại là mất đúng thứ làm cho bảng này có giá trị: khách đang đau chuyện gì thì gõ chữ gì.

## Đầu vào

- Sản phẩm/dịch vụ
- Tệp khách **và nỗi đau của mỗi tệp** — đã chốt ở Bước 0b của `agents/tukhoa.md`
- Rổ "từ khoá đã kiểm chứng" đọc từ `kho/tu-khoa-da-kiem-chung.csv`

## Cách làm

Việc này chia hai chặng vì một lý do thực tế: agent tra được Google và YouTube, nhưng **không vào được** Facebook group, comment dưới bài đối thủ, Facebook Ad Library và TikTok — những chỗ đó chặn hoặc đòi đăng nhập. Chặng 1 agent tự làm. Chặng 2 giao lại cho anh/chị. Không chặng nào được lấp bằng từ khoá tự nghĩ ra.

### Chặng 1 — Agent tự quét

**1. Lập danh sách mạch gom.**

Mỗi cặp (tệp × nỗi đau) là một mạch. Lấy **hết** nỗi đau tìm được, không đặt trần. Ví dụ 2 tệp, tệp đầu 3 nỗi đau, tệp sau 2 nỗi đau → 5 mạch.

**2. Với mỗi mạch, đi qua 5 lớp seed theo đúng thứ tự.**

| Lớp | Gõ gì | Lấy được gì |
|---|---|---|
| 1 | Tên ngách | Từ khoá bao trùm, người mới tìm hiểu hay gõ |
| 2 | Tên sản phẩm | Từ khoá đúng thứ mình bán |
| 3 | Nỗi đau, **diễn đạt như khách nói** chứ không phải như mình nói | Từ khoá cảm xúc, sát ngôn ngữ thật |
| 4 | Từ khoá khách gõ **khi đang đau** | Câu hỏi dài, tình huống cụ thể |
| 5 | Tên đối thủ | Khám phá xem khách hỏi gì quanh đối thủ |

Lớp 5 chỉ để **khám phá**. Từ khoá có chứa tên thương hiệu đối thủ không vào bảng chính — xem bước 8.

**3. Quét bằng `WebSearch`.**

Với mỗi lớp, tra Google và YouTube. Chỉ ghi lại từ khoá **thật sự thấy được** trong kết quả: gợi ý tìm kiếm, "mọi người cũng hỏi", tiêu đề và mô tả video, câu hỏi lặp lại trong kết quả.

Mỗi từ khoá ghi kèm **lớp seed** nào sinh ra nó và **nguồn** nào thấy nó.

**4. Biết khi nào dừng.**

Dừng khi quét thêm mà không ra từ mới đáng giá. Sàn tối thiểu **10 từ mỗi mạch**. Chưa đủ 10 thì chuyển sang Chặng 2 để bù — tuyệt đối không tự nghĩ thêm từ cho đủ số.

### Chặng 2 — Bảng phân công cho nguồn bị chặn

**5. In bảng phân công.**

Sau khi quét xong phần làm được, in ra bảng việc cần anh/chị làm tay:

| Nguồn | Tệp · Nỗi đau | Tìm gì cụ thể | Còn thiếu |
|---|---|---|---|
| Group Facebook về {ngách} | Tệp A · {nỗi đau} | Câu hỏi lặp lại của thành viên quanh nỗi đau này | ~4 từ |
| Comment dưới bài đối thủ {tên} | Tệp A · {nỗi đau} | Câu khách than, khách hỏi giá, khách so sánh | ~3 từ |
| Facebook Ad Library | Tệp B · {nỗi đau} | Ad đang chạy lâu, lấy chữ trong tiêu đề | ~5 từ |
| TikTok | Tệp B · {nỗi đau} | Gợi ý tìm kiếm, comment dưới video cùng chủ đề | ~3 từ |

Bảng phải **nêu đích danh nỗi đau nào và còn thiếu bao nhiêu từ**, không ghi chung chung kiểu "tìm thêm trên Facebook".

**6. Dừng lại chờ.**

Nói rõ với anh/chị: đã quét xong phần máy làm được, giờ cần anh/chị dán kết quả vào. Không tự chạy tiếp sang bước 2 của agent.

Anh/chị dán vào thì gộp tiếp, đánh dấu nguồn cho từng từ. Anh/chị bảo bỏ qua thì ghi rõ mạch nào còn mỏng và mỏng vì thiếu nguồn nào.

### Lọc và gắn tệp — áp dụng cho cả hai chặng

**7. Loại hẳn** từ khoá chứa "miễn phí" hoặc "tuyển dụng". Người gõ những từ này không phải người mua.

**8. Từ khoá chứa tên thương hiệu đối thủ** không vào bảng chính. Gom riêng vào mục *"Từ khoá thương hiệu đối thủ — chuyển cho ③"* ở cuối đầu ra. Công đã tìm thì không vứt, nhưng để ③ `/doithu` dùng.

**9. Gắn tệp theo nỗi đau.** Từ khoá sinh ra từ nỗi đau nào thì thuộc tệp của nỗi đau đó. Đây là mặc định, không phải đoán lại từ đầu.

**10. Rà lại bằng vai trò người gõ.** Đọc từng từ khoá, hỏi: người gõ câu này đang **tự làm** hay đang **quản người khác làm**? Lệch với tệp đã gắn ở bước 9 thì chuyển tệp và ghi lý do.

> Ví dụ: "cách training đội sale mới" sinh ra từ mạch của tệp nhân viên sale, nhưng người gõ rõ ràng là người quản lý → chuyển sang tệp quản lý.

**11. Từ khoá hợp cả hai tệp** thì chọn **một** tệp khớp hơn, ghi lý do vào cột Ghi chú. Không nhân đôi sang cả hai cột.

**12. Đối chiếu rổ đã kiểm chứng.** Từ khoá đã có trong `kho/tu-khoa-da-kiem-chung.csv`:
- Đánh dấu là **đã kiểm chứng**, mang theo số thật của kho
- Cột `Trạng thái` là `bỏ` → không đưa vào danh sách, trừ khi anh/chị yêu cầu xem lại

## Đầu ra

Danh sách thô, cấu trúc ba tầng:

```
Tệp A — {tên tệp}
├── Nỗi đau 1: {mô tả}
│   ├── {từ khoá}   · lớp 3 · Google gợi ý
│   ├── {từ khoá}   · lớp 4 · YouTube
│   └── {từ khoá}   · lớp 4 · anh/chị dán từ group FB
└── Nỗi đau 2: {mô tả}
    └── ...

Tệp B — {tên tệp}
└── ...

Từ khoá thương hiệu đối thủ — chuyển cho ③
└── ...
```

Kèm một dòng tổng kết: bao nhiêu mạch, mỗi mạch bao nhiêu từ, mạch nào chưa đạt sàn 10 từ và thiếu vì nguồn nào.

## Luật cấm

- **Không bịa từ khoá để lấp cho đủ sàn 10 từ.** Thiếu thì báo thiếu và nói rõ thiếu ở nguồn nào. Đây là lỗi nặng nhất của bước này — bảng từ khoá bịa sẽ kéo cả bảy agent sau đi sai mà không ai biết cho tới lúc đốt tiền ads.
- **Không gộp từ khoá của hai nỗi đau, cũng không gộp hai tệp.** Một mạch một danh sách.
- **Không đưa từ khoá thương hiệu đối thủ vào bảng chính.**
- **Không tự chạy tiếp sang bước 2** khi chưa in bảng phân công và chưa hỏi anh/chị.

## Ví dụ

Sản phẩm: *khoá học tiếng Anh giao tiếp cho người đi làm*.

**Tệp A** — nhân viên văn phòng, cần tiếng Anh để thăng tiến.
**Nỗi đau A1** — nghe hiểu được nhưng mở miệng là bí.

Đi qua 5 lớp:

| Lớp | Gõ | Nhặt được |
|---|---|---|
| 1 | `tiếng Anh giao tiếp` | tiếng anh giao tiếp cơ bản |
| 2 | `khoá học tiếng Anh cho người đi làm` | khoá học tiếng anh giao tiếp online cho người bận rộn |
| 3 | `học mãi không nói được tiếng Anh` | tại sao học tiếng anh mãi không nói được |
| 4 | `sợ nói tiếng Anh với sếp` | cách hết ngại khi nói tiếng anh, luyện phản xạ nói tiếng anh |
| 5 | `{tên trung tâm đối thủ}` | → đẩy sang mục của ③ |

Loại: "học tiếng anh miễn phí" (chứa *miễn phí*), "tuyển giáo viên tiếng anh" (chứa *tuyển dụng*).

Rà vai trò: "cách xây lộ trình tiếng Anh cho nhân viên" nhặt được ở mạch này, nhưng người gõ là quản lý → chuyển sang Tệp B.
