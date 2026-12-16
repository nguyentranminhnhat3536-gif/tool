# Spec cải thiện Marketing Suite

## Brief triển khai từ chị Tiền

| Đầu việc | Kết quả cần có | Điều kiện thực hiện |
| --- | --- | --- |
| HeyBay seeding | Bảng gửi chị gồm kênh, cách dùng PC, người phụ trách, chi phí và mốc kiểm tra. Đo độ phủ và mục tiêu booking đã chốt tăng 10% trên 2–3 tuyến pilot. | 7 ngày đầu dùng nguồn lực sẵn có, 0 đ tiền mặt phát sinh. Sale xác nhận booking 28 ngày trước khi chốt mục tiêu bằng số. |
| Website HeyBay | Sửa từng mục trong checklist, kiểm tra bản xem trước và chuyển chị Tiền để gửi anh Robert duyệt trước khi đưa lên. | Cần checklist cụ thể và nguồn website để thực hiện. |
| HEYSOFT tin nhắn | Lượt chạy tiếp theo với ngân sách 200.000 đ và báo cáo số cuộc trò chuyện, chi phí trên cuộc trò chuyện, số khách phù hợp. | Giữ báo cáo riêng. Cần xác định đúng chiến dịch và truy cập tài khoản quảng cáo. |

Kế hoạch gửi chị Tiền dùng Google Sheets. Bản nhập nằm tại `outputs/heybay-seeding-pilot/Ke-hoach-seeding-HeyBay.xlsx`. Tab **Quy trình seeding** có 5 bước, người phụ trách, đầu ra và mốc duyệt. Trước ngày chạy, Marketing rà nhóm và thử ghi nguồn từ click hoặc inbox đến booking. Sale chốt booking mốc theo tuyến. Các bước đăng công khai, cập nhật website và chi tiền cần điều kiện tương ứng trong bảng.

### Thiết lập tháng 12

- Mốc đề xuất gồm 28 ngày từ 02 đến 29/12/2026, so với 04/11–01/12 trên cùng tuyến. Theo dõi số booking lũy kế tại các ngày 08, 15, 22 và 29/12. Chốt báo cáo trước 31/12.
- Giữ ba mã gốc `HB-NHOM-HANHLY`, `HB-NHOM-QUACANH`, `HB-PAGE-GIOBAY`. Kho nội dung tháng 12 có thêm bản nháp nhóm, Fanpage và kịch bản video ngắn. Mỗi nội dung có UTM riêng. Phiên bản TikTok dùng mã thêm hậu tố `-TT`.
- Sale chốt 2–3 tuyến và nhập tổng booking duy nhất đã thanh toán hoặc xuất vé trong kỳ 04/11–01/12, sau khi loại đơn huỷ. Bảng tính chỉ tiêu bằng cách làm tròn lên số booking mốc × 1,10. Nếu mốc thiếu hoặc bằng 0, dùng số tuyệt đối. Báo riêng số đơn có nguồn seeding và số booking tổng trên cùng tuyến.

### Lịch vận hành pilot B2C

| Giai đoạn | Nội dung theo lịch dự kiến | Việc cần làm |
| --- | --- | --- |
| 02–08/12 | 02/12 hành lý, 04/12 quá cảnh, 05/12 video so giá, 06/12 Fanpage hỏi đáp giờ bay, 07/12 video về hành lý nối chuyến | Marketing rà 12 nhóm ứng viên, chọn 5–8 nhóm phù hợp để phân bổ 2 bài thử và 5–10 phản hồi thực sự liên quan. Dùng PC và tư liệu sẵn có, 0 đ tiền mặt phát sinh. Chốt số 08/12. |
| 09–15/12 | 09/12 so ngày liền kề, 11/12 Fanpage giải đáp đổi vé, 13/12 video chọn giờ tới nơi | Chọn nhóm theo inbox có tuyến và ngày đi. Rà nguồn click hoặc inbox đến booking. Chốt số 15/12. |
| 16–22/12 | 16/12 vé tách, 18/12 Fanpage hỏi đáp vé gia đình, 20/12 video đặt vé cho nhóm | Ưu tiên hai chủ đề mang lại nhiều inbox đủ thông tin. Thay ví dụ theo tuyến Sale đã chốt. Chốt số 22/12. |
| 23–29/12 | 23/12 so khứ hồi, 26/12 Fanpage FAQ, 28/12 video soát thông tin vé | Giữ các nhóm và chủ đề có khách hỏi hoặc booking. Chốt số 29/12 và tổng hợp ngày 30/12. |

- Marketing rà nội quy nhóm, chọn đích đăng và duyệt bản nháp. Dùng tài khoản có nhận diện HeyBay. Trên nhóm, trả lời câu hỏi trước, thêm link nguồn khi nội quy cho phép. Với nội dung đăng tay, lưu URL bài đã lên để đối chiếu.
- Sale dùng câu trả lời mẫu “Bạn cho HeyBay xin điểm đi, điểm đến, ngày đi/về và số khách. Nếu mang hành lý ký gửi, cho mình biết số kiện để so tổng chi phí.” Ghi mã nguồn, trạng thái đơn và loại đơn huỷ trong bản bảng KPI đang dùng.
- Lịch đối soát đọc kho bản nháp và hàng chờ theo mã của pilot trong Marketing Suite. Báo nội dung đến lượt, lỗi hàng chờ và mốc KPI. Bài đăng thủ công cần URL do Marketing cung cấp. Số lượt tiếp cận, inbox đủ thông tin và booking chỉ lấy từ nguồn Marketing hoặc Sale đã xác nhận.

### Bố trí Fanpage HeyBay

- Kết nối Meta Graph API của Fanpage HeyBay đã qua kiểm tra. Bốn bài `HB-PAGE-GIOBAY`, `HB-PAGE-DOIVE`, `HB-PAGE-GIADINH` và `HB-PAGE-FAQ` đã nằm trong **Nuôi Fanpage → Hàng chờ & Lịch sử đăng bài** ở trạng thái bản nháp. Ngày dự kiến lần lượt là 06, 11, 18 và 26/12 theo lịch trên.
- Marketing duyệt và lên lịch bài Fanpage. Người phụ trách cộng đồng duyệt nhóm và phản hồi từ tài khoản được HeyBay cấp quyền. Sale xử lý inbox và ghi mã nguồn vào đơn. Quản trị viên có thể cấp quyền nội dung, bình luận hoặc tin nhắn theo vai trò. [Hướng dẫn quyền Fanpage của Meta](https://en-gb.facebook.com/business/learn/lessons/facebook-creator-page-roles)

### Sử dụng trong Marketing Suite

1. Mở shortcut **Marketing Suite** trên Windows và bấm **Quy trình HeyBay**.
2. Bấm **Tải bảng KPI HeyBay** và nhập booking mốc ở tab **Theo dõi KPI** sau khi Sale xác nhận các tuyến.
3. Mở bản nháp theo lịch để duyệt và sao chép bài hoặc bình luận có mã nguồn. Trên cửa sổ hẹp, **Đến bản nháp** đưa thẳng tới danh sách.
4. Sau khi đăng, ghi nguồn theo đơn và cập nhật booking lũy kế ở các mốc tuần trong bảng. Bảng tải từ tool là bản dùng để nhập số liệu, kết quả cập nhật nằm trong bản Sale sử dụng.

Panel WSL đã cập nhật. Đã xác minh từ Windows rằng giao diện trùng mã nguồn, tải đúng bảng KPI và đọc được cả ba bản nháp. Luồng mở tab, sao chép, tải bảng, lỗi và thử lại đã qua kiểm tra trình duyệt ở 390 px và 1280 px.

### Kiểm tra trước khi chạy liên tục

- Windows đã đặt không tự ngủ khi cắm điện. Panel, AI Pool và Fanpage đều phản hồi sau cập nhật. Việc kiểm thử chưa bao gồm một lượt chạy đủ 24 giờ.
- Trong **Dàn acc**, nút **Sửa proxy** nhận proxy HTTP cấp cho từng acc. Cột Proxy hiển thị thiếu, trùng endpoint hoặc đã gán. Tool từ chối lưu trùng và yêu cầu đóng phiên trước khi thay proxy.
- Trạng thái hiện tại: acc01, acc04 và acc05 thiếu proxy. Acc02 và acc03 dùng chung một cấu hình. Proxy hiện có đã qua phép thử kết nối HTTP CONNECT. Cần thêm bốn endpoint riêng để hoàn tất cấu hình cả năm acc.
- Kiểm thử: 54 test FB Crawler, 3 Web Crawler, 3 AI Pool và 14 Fanpage đã đạt. Các bài kiểm tra Acc Manager dùng dữ liệu tạm và trình duyệt giả. Thay đổi proxy đã qua test API cách ly, giao diện ở 390 px và 1280 px, và xác nhận đọc lại từ server thật.

## Nhu cầu cần đáp ứng

Người vận hành mở tool từ Windows, xem việc đang chạy và phát hiện trạng thái cần xử lý trước khi chuyển sang phân hệ. Giả định cho đợt này là một người dùng trên Windows, với cửa sổ Chrome hoặc Edge có thể thu hẹp đến 390 px. Giao diện dùng tiếng Việt và giữ cả chế độ sáng lẫn tối.

| Mã | Nhu cầu | Tiêu chí nghiệm thu |
| --- | --- | --- |
| MS-01 | Mở Acc Manager và AI Pool bằng Windows Nhanh | Launcher tìm đúng hai thư mục dù gọi từ thư mục khác. Nếu thiếu gói, launcher báo đúng thư mục cần kiểm tra. Lệnh mở CLI chuyển đúng vào thư mục công cụ. |
| MS-02 | Biết Tổng quan đang tải, cập nhật được hay mất kết nối | Trước phản hồi đầu tiên có trạng thái đang tải. Khi một trong hai API lỗi, báo mất kết nối và hiển thị thời điểm cập nhật đầy đủ cuối cùng nếu có. Nút thử lại khôi phục trạng thái sau phản hồi thành công. Bảng phân biệt lỗi với danh sách rỗng. |
| MS-03 | Xem việc đang chạy và thao tác trên cửa sổ hẹp | Tổng quan đưa trạng thái vận hành và hoạt động gần đây lên trước. Ở 390 px và 1280 px, thanh trên nằm trong luồng bố cục. Bảng rộng cuộn trong khung riêng. Menu có tên, trạng thái mở và phím Escape để đóng. Tìm group có tiêu đề tiếng Việt. |
| MS-04 | Giữ dữ liệu sau khi lỗi ghi hoặc khởi động lại | Kiểm thử bằng dữ liệu tạm. Tệp hợp lệ trước đó còn đọc được nếu ghi thất bại. Khi phát sinh lỗi lưu, hệ thống ghi nhận lỗi và người dùng thấy phản hồi phù hợp với thao tác. |
| MS-05 | Phân biệt xử lý song song với độ trễ của toàn luồng Fanpage | Bài kiểm tra xác nhận tác vụ của các tài khoản có chồng thời gian. Thời gian của cả luồng được đo riêng để tìm đoạn chậm. Dùng tài khoản và API giả. |

## Kế hoạch triển khai

1. Sửa hai lối chạy Windows theo MS-01. Kiểm tra từ một thư mục làm việc khác.
2. Cập nhật shell và Tổng quan theo MS-02 và MS-03. Kiểm tra trên Chromium với dữ liệu mẫu, phản hồi chậm, HTTP 503 và khôi phục. Đối chiếu ảnh sáng/tối ở 390 px và 1280 px theo Anti UI Slop.
3. Kiểm tra lưu tệp và scheduler theo MS-04, MS-05 với dữ liệu tạm. Ghi rõ trường hợp đã kiểm chứng và phần còn mở.
4. Ghi kết quả kiểm thử thực tế vào cuối spec. Bản đang chạy trong WSL dùng HTML nhúng trong binary, vì vậy thay đổi giao diện cần build và thay binary ở đợt cập nhật.

## Kết quả đợt đầu

| Mã | Trạng thái | Kiểm chứng |
| --- | --- | --- |
| MS-01 | Đã sửa trong mã nguồn | Từ thư mục `app`, launcher tìm đúng thư mục dự án, Acc Manager và AI Pool. |
| MS-02 | Đã sửa trong mã nguồn | Trình duyệt phân biệt phản hồi chậm, danh sách rỗng, 503 ở lần tải đầu và lỗi sau lần tải thành công. Hai API được thử lỗi riêng. Nút thử lại khôi phục sau khi API ổn định. |
| MS-03 | Đã sửa trong mã nguồn | 12 mục điều hướng hoạt động ở 390 px. Đã kiểm tra 1280 px, sáng/tối, Escape đóng menu và không tràn ngang cấp trang ở Tổng quan hoặc Tìm group. Build release trong WSL thành công. Binary dịch vụ đang chạy vẫn là bản trước. |
| MS-04 | Còn mở | Cần sửa lưu tệp và chạy kịch bản lỗi ghi / lỗi đọc trên dữ liệu tạm, cùng với kiểm tra hành vi khi thao tác được gửi lại. |
| MS-05 | Đã xác minh chạy song song | 14/14 test Fanpage dùng dữ liệu giả đã qua. Bài test chồng thời gian dùng tín hiệu giữa hai tác vụ. Việc đo chi tiết độ trễ từng bước còn mở. |
