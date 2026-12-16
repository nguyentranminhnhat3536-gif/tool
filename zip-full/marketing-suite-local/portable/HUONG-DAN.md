# Marketing Suite có giao diện

## Mở trên Windows

1. Giải nén toàn bộ ZIP vào một thư mục có quyền ghi. Cài Python 3.10 trở lên nếu máy chưa có.
2. Mở `MO-MARKETING-SUITE.bat`. Lần đầu cần Internet để cài thư viện SEO. Giao diện tự mở trong trình duyệt và cửa sổ terminal hiển thị địa chỉ cục bộ.
3. Giữ cửa sổ terminal mở khi dùng. Nhấn `Ctrl+C` trong terminal để dừng công cụ.

Trên macOS hoặc Linux, mở terminal tại thư mục đã giải nén, rồi chạy:

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r marketing-suite/requirements.txt
.venv/bin/python -X utf8 dashboard.py
```

## Dùng các mục trong giao diện

- **Báo cáo HeyBay.** Đặt bản sao dữ liệu báo cáo cần xử lý vào `marketing-suite/data`. Xem số liệu theo kỳ, tải JSON ngày hoặc CSV tuần. Gói mới mở với thư mục dữ liệu trống.
- **So sánh SEO.** Điền website chính và tối đa bốn URL đối chiếu. Công cụ xuất báo cáo HTML và CSV.
- **Soạn bình luận.** Cài và đăng nhập Claude Code để tạo bản nháp từ nội dung bạn dán. Có thể chép bản nháp và mở bài Facebook từ giao diện.
- **Kiểm tra bình luận.** Chọn tệp bằng chứng JSON có trường `comments` chứa các mục `author` và `text`. Điền tác giả và nội dung dự kiến để đối chiếu.
- **Fanpage.** Nhập Page ID và Page Access Token của trang bạn quản lý. Token lưu trong SQLite ở thư mục `fanpage/data` trên máy đích. Bạn có thể kiểm tra kết nối, lưu bản nháp hoặc đặt lịch. Khi mở lại công cụ, bấm **Bật lịch Fanpage** nếu muốn xử lý các bài đến hạn.

Các lệnh Python và API độc lập có trong `HUONG-DAN-CLI.md`. Mã kiểm tra SHA-256 của từng tệp nằm trong `SHA256SUMS.txt`.

## Phạm vi gói

Đây là bản cài chạy riêng có giao diện mới. Dashboard gốc, dữ liệu vận hành, thông tin đăng nhập, cookie, cấu hình proxy và các tác vụ dùng dàn tài khoản để tự động tương tác hàng loạt nằm ngoài gói.
