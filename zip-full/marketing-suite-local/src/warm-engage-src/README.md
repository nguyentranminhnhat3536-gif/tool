# warm-engage — script Like + Comment nuôi tương tác cho acc Facebook

Chạy trong các nhóm acc đã là thành viên: quét feed, **Like** một số bài và
**Comment** theo kho mẫu người dùng soạn sẵn — mục đích giữ acc "sống", có lịch
sử tương tác tự nhiên trước/sau các lượt cào.

## Nguyên tắc an toàn (đã khoá cứng trong code)

1. **2 pha tách bạch**: `--plan` chỉ quét + lập kế hoạch, KHÔNG bấm gì.
   `--run` chỉ chạy đúng kế hoạch đó khi truyền đúng **mã duyệt** in ra ở pha plan.
   Kế hoạch quá 24h tự hết hạn.
2. **Comment chỉ lấy từ `comments.txt`** do người dùng soạn (hỗ trợ spintax
   `{a|b|c}`, tool tự xoay vòng mẫu ít dùng nhất). Tool không tự bịa nội dung,
   không giả khách hàng, không chèn chào bán.
3. **Trần cứng**: `--max-actions` (mặc định 20 hành động/lượt), `--per-group`
   (mặc định 5 bài/nhóm), giãn cách ngẫu nhiên `--gap-min/--gap-max`
   (mặc định 120–300s), chỉ chạy **08:00–21:30 ICT**.
4. **Dừng toàn bộ ngay** khi gặp checkpoint / bị giới hạn / văng đăng nhập —
   quét an toàn trước lượt, giữa lượt và ngay trước mỗi comment.
5. **Bỏ qua tự động**: bài đã thích, bài Được tài trợ (quảng cáo), bài không có
   chữ, bài của chính acc (`--self-name`), bài đã tương tác ở lượt trước
   (ghi sổ `work/seen.json`).
6. Mọi hành động có **ảnh minh chứng** (`work/shots/`) + `work/status.json`;
   hành động nào không xác nhận được kết quả sẽ đánh dấu `khong_chac` và
   **không bao giờ bấm lại**.

## Cách dùng

```bash
# 1) Lập kế hoạch (không tương tác thật)
warm-engage --plan --profile <thư-mục-profile-acc> \
  --groups groups.txt --comments comments.txt --work warm-work \
  --per-group 5 --max-actions 20 --comment-ratio 60 \
  --self-name "Tên hiển thị của acc" --proxy http://user:pass@host:port

# → in ra danh sách bài + comment sẽ dùng + MÃ DUYỆT

# 2) Xem lại plan.json, rồi chạy thật bằng mã duyệt
warm-engage --run warm-work/plan.json --work warm-work --confirm <mã-duyệt>

# Chạy thử giao diện (mở ô comment nhưng KHÔNG like/không gửi):
warm-engage --run warm-work/plan.json --work warm-work --confirm <mã-duyệt> --dry-run
```

- `--comment-ratio 60`: ~60% số bài được chọn sẽ comment, còn lại chỉ Like.
- `--proxy`: hỗ trợ proxy `http://user:pass@host:port` (tool tự bật relay nội
  bộ chèn thông tin đăng nhập, giống fb-group-crawler).
- Profile phải là profile Chrome đã đăng nhập sẵn Facebook (cùng định dạng
  `fb-profile-*` của Marketing Suite). **Không chạy 2 tool trên cùng 1 profile
  cùng lúc** (khoá SingletonLock).

## Biên dịch

```bash
cd warm-engage
cargo build --release   # binary: target/release/warm-engage
```

## Giới hạn đã biết

- Chọn bài theo feed mặc định của nhóm; bài bị trôi khỏi feed giữa plan và run
  sẽ bị bỏ qua an toàn (ghi `bo_qua`), không cuộn tìm vô hạn.
- Lần đầu nên chạy `--dry-run` trên 1 nhóm nhỏ để kiểm chứng giao diện FB hiện
  tại khớp các nút Like/Bình luận trước khi chạy thật.
