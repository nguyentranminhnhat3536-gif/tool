---
name: ke-hoach-traffic-free
description: Lập lịch nội dung traffic miễn phí 4 tuần từ hook của ①, theo năng lực sản xuất và định dạng riêng từng nền tảng. Bước 1 của Agent ⑦ /traffic.
---

# Kế hoạch traffic miễn phí

## Mục tiêu

Biến hook của ① thành **lịch xuất bản 4 tuần có thể giao việc**, kéo đúng tệp vào landing đã hoàn chỉnh ở ⑥.

Lịch không chỉ ghi “đăng Facebook thứ Hai”. Mỗi dòng phải biết: nói với tệp nào, dùng hook nào, định dạng gì, CTA đi đâu và ai làm.

## Đầu vào

- Hook trong `01-tu-khoa.md` và các dòng đúng `Dự án` trong `kho/hook-thang.csv`
- Tầng phễu/từ khoá trụ ở `01-tu-khoa.csv`
- Tệp và nỗi đau ở `02-ma-tran-insight.csv`
- `04-thong-diep.csv`, quà của ⑤ và đường phân phối của ⑥
- Creative đúng dự án trong `kho/creative-thang/`

## Hỏi năng lực một lần

Nếu `du-an.json` chưa ghi, hỏi chung trong một bảng:

| Cần biết | Vì sao |
|---|---|
| Kênh đang có tài khoản và có thể đăng | Không lập lịch cho kênh không vận hành |
| Số nội dung gốc làm được mỗi tuần | Lịch phải vừa sức, không tự đặt 7 bài/ngày |
| Ai viết, ai làm ảnh/video, ai đăng | Để mỗi dòng có người chịu trách nhiệm |
| Có nội dung/footage cũ nào tái dùng | Ưu tiên tài sản sẵn có |

## Chọn hook

Chia hook đúng dự án thành ba rổ:

| Rổ | Cách dùng |
|---|---|
| Có số thật, nhóm trên theo `Lead/1000 reach` | Giữ nguyên hook và ưu tiên lịch đầu |
| Có số thật, một phần ba dưới | Không dùng lại nguyên hook/công thức |
| Chưa có số | Đánh dấu `test mới`; phân bổ đủ cơ hội để có số |

Nếu kho chưa có số, không gọi hook nào là tốt nhất. Xếp lịch theo điểm từ khoá của ① và ghi rõ đây là ưu tiên **ước lượng**.

## Lập lịch 4 tuần

1. Lọc các nền tảng **đang vận hành** và hook mà ① đã cho phép ở nền tảng đó. Nền tảng ghi `chưa có` không được tự thêm.
2. Tính tổng nội dung gốc = năng lực mỗi tuần × 4. Một nội dung gốc có thể chuyển thể, nhưng mỗi bản nền tảng là một dòng riêng.
3. Phân bổ theo tệp. Không để một tệp biến mất cả tuần; số lượng nghiêng theo lượng hook/từ khoá trụ nhưng mỗi tệp tối thiểu một nội dung/tuần nếu năng lực cho phép.
4. Phủ TOFU/MOFU/BOFU theo dữ liệu từ khoá. Mỗi tuần có ít nhất một điểm chạm dẫn đến quà; không ép tỷ lệ cứng khi dữ liệu không ủng hộ.
5. Gắn CTA theo đường thật:

| Kênh/định dạng | CTA hợp lệ |
|---|---|
| Facebook có chatbot | Comment từ trigger đã chốt ở ⑥ |
| Bài blog/YouTube có chỗ đặt link | Link landing có content ID, bước 5 gắn UTM |
| TikTok/Instagram không đặt link trong caption | Dẫn đúng về link bio hoặc từ trigger đang vận hành; không viết “bấm link” nếu không có link |

6. Với mỗi nội dung gốc, viết cách chuyển thể theo nền tảng. Giữ ý/hook, đổi nhịp, độ dài, khung hình và CTA; không copy nguyên văn.
7. Gán `content_id` theo mẫu `YYYYMM-W{tuần}-{tệp}-{số}`. Bước 5 **kiểm và khoá lại, không đổi tên**, rồi gắn UTM.

## Bảng đầu ra

Xuất song song `07-lich-traffic-free.md` và `.csv`, đúng các cột:

```text
Tuần,Ngày dự kiến,Content ID,Tệp khách,Tầng phễu,Nền tảng,Định dạng,Hook,Từ khoá gốc,Góc,CTA,Đích đến,Nguồn hook,Người viết,Người làm media,Trạng thái
```

- `Nguồn hook`: `đã kiểm chứng`, `test mới`, hoặc `ước lượng từ ①`.
- `Trạng thái`: `ý tưởng`, `đang làm`, `chờ duyệt`, `đã lên lịch`, `đã đăng`.
- Ngày ở bước này là ngày dự kiến; roadmap bước 6 mới chốt phụ thuộc sản xuất.

Kèm bản tổng kết theo tuần: số nội dung gốc, số bản chuyển thể, số bài mỗi tệp/nền tảng/tầng phễu và chỗ nào thiếu do năng lực.

## Kiểm trước khi xuất

- Mọi hook thuộc đúng dự án và đúng nền tảng ① đã cho phép.
- Mỗi dòng có tệp, content ID, CTA và đích đến.
- Tổng nội dung gốc không vượt năng lực đã khai.
- CTA khớp khả năng thật của nền tảng.
- Không còn dòng “đăng bài” chung chung hoặc người phụ trách để trống.

## Luật cấm

- Không lấy hook dự án khác dù cùng ngành.
- Không gọi hook chưa có số là hook thắng.
- Không lập lịch vượt năng lực sản xuất rồi ghi “cố gắng”.
- Không nhân một bài thành nhiều dòng để giả rằng có nhiều nội dung gốc.
- Không bịa tính năng hoặc giới hạn nền tảng; khi chạy phải kiểm trên tài liệu chính thức hiện hành.
- Không gắn UTM hoàn chỉnh ở bước này; giữ content ID ổn định để bước 5 làm một lần.

## Ví dụ

Năng lực: 2 nội dung gốc/tuần. Kênh đang vận hành: Facebook và YouTube. Hook chưa có số thật.

| Tuần | Content ID | Tệp | Tầng | Nền tảng | Định dạng | Hook rút gọn | CTA | Nguồn |
|---|---|---|---|---|---|---|---|---|
| 1 | `202609-W1-sale-01` | Nhân viên sale | TOFU | Facebook | Bộ ảnh | Khách nói “đắt” là bạn đứng hình? | Comment `CHOTDON` | Ước lượng từ ① |
| 1 | `202609-W1-sale-01` | Nhân viên sale | TOFU | YouTube | Short 45 giây | Khách nói “đắt” — câu đầu tiên đừng vội giảm giá | Link landing trong mô tả | Bản chuyển thể |
| 1 | `202609-W1-manager-02` | Trưởng nhóm | MOFU | Facebook | Ảnh đơn + bài | Đội sale trượt cùng một câu mà bạn không biết kèm từ đâu? | Comment `CHOTDON` | Test mới |

Ba dòng nhưng chỉ có **hai content ID**, nên tính là hai nội dung gốc — đúng năng lực. Bản YouTube chuyển thể cùng ý, không được tính thêm để làm đẹp số.
