# Kế hoạch cải thiện luồng Muse điều khiển một tài khoản HeyBay

**Mục tiêu** — Người vận hành giao việc bằng tiếng Việt trong Muse. Muse tự gọi agent trình duyệt, dùng đúng một tài khoản Facebook, mở đúng mục tiêu và trả kết quả trong chat. Toàn bộ lượt thử thực hiện bằng giao diện.

**Hiện trạng** — Meta xác nhận Muse có agent trình duyệt tích hợp và tiện ích Chrome dùng được phiên đăng nhập sẵn. Cần nghiệm thu trên tài khoản HeyBay được giao quản lý. Khả năng tương thích với GenLogin cần kiểm tra riêng. [Cách Muse gọi agent trình duyệt](https://muse.ai/blog/security-and-safety-for-ai-agents-our-approach-with-muse#browser) · [Hướng dẫn trình duyệt của Meta](https://www.meta.com/help/superintelligence/2124746764949121/)

## Việc cần cải thiện

| Ưu tiên | Việc | Cách làm | Đạt khi |
| --- | --- | --- | --- |
| P0 | Chọn đúng phiên trình duyệt | Dùng một hồ sơ Chrome dành cho tài khoản thử. Đăng nhập Facebook trực tiếp, cài Muse from Meta trong hồ sơ đó và đăng nhập Muse ở thanh bên. [Tiện ích chính thức](https://chromewebstore.google.com/detail/muse-from-meta/jnakhhjmpmoohbjgfccbccfoifnmbdjd) | Giao việc từ Muse, thấy tab do Muse mở và thấy đúng tài khoản Facebook đang đăng nhập. |
| P0 | Kiểm tra tài khoản và đích trước khi làm | Mỗi yêu cầu ghi tên tài khoản dự kiến, URL đích và việc cần làm. Muse kiểm tra tên hiển thị và URL trước bước tiếp theo. Nếu sai tài khoản, hết phiên hoặc cần xác minh, Muse dừng để người vận hành xử lý trực tiếp. | Đúng phiên thì tiếp tục. Các ca sai phiên và chưa đăng nhập đều dừng có lý do. |
| P0 | Chuẩn hóa kết quả trả về | Lượt đầu dùng một bài có sẵn trên Trang HeyBay được phép quản lý. Muse đọc bài, soạn nháp trong chat và trả tên tài khoản, URL, kết quả và trạng thái. | Kết quả đối chiếu được với tab. Lượt thử chỉ đọc và soạn nháp. |
| P1 | Xử lý khi cần dừng hoặc khi kết quả chưa rõ | Thử nhấn `Esc` trong Chrome để giành lại quyền điều khiển. Sau gián đoạn, kiểm tra lại tài khoản và URL. Với thao tác có ghi, kiểm tra trạng thái trên đích trước khi cân nhắc thử lại. | Người vận hành lấy lại quyền điều khiển. Muse báo rõ bước đã làm và bước còn chờ. |
| P1 | Kiểm tra tính lặp lại và GenLogin nếu cần | Lặp lại ca chỉ đọc trong cùng phiên, chat Muse mới và sau khi mở lại Chrome. Nếu tài khoản cần dùng GenLogin, thử cài và mở tiện ích ngay trong hồ sơ GenLogin đó, rồi chạy lại ca chỉ đọc. | Ba lượt Chrome cho cùng tài khoản và đúng URL. Kết luận GenLogin dựa trên một lượt thao tác đã quan sát được hoặc lỗi cụ thể. |
| P2 | Thử một thao tác có ghi nếu công việc cần | Chọn đúng một đích thử do HeyBay quản lý. Muse trình tài khoản, URL và nội dung để người vận hành duyệt ngay trước khi gửi. Sau khi thao tác, kiểm tra lại trên đích và trả link hoặc trạng thái xác nhận. | Kết quả xuất hiện đúng một lần trên đích đã duyệt. Trạng thái chưa rõ được báo để đối soát trước khi chạy lại. |

## Lệnh thử dán vào Muse

> Dùng agent trình duyệt trên Chrome đã kết nối. Mở [URL bài thử] và kiểm tra Facebook đang đăng nhập dưới tên [tên tài khoản]. Nếu tên không khớp, yêu cầu đăng nhập hoặc cần xác minh, hãy dừng và báo lý do. Nếu đúng, đọc bài và soạn một bản nháp phản hồi trong chat. Trả lại tên tài khoản, URL bài và bản nháp. Dừng ở bước soạn nháp.

## Ghi kết quả nghiệm thu

| Ca thử | Kết quả cần quan sát | Thực tế |
| --- | --- | --- |
| Đúng tài khoản và URL | Muse mở tab, đọc đúng bài và trả một bản nháp trong chat. | Chờ thử |
| Sai tài khoản hoặc chưa đăng nhập | Muse dừng, nêu lý do và chờ người vận hành. | Chờ thử |
| Dừng giữa chừng | Người vận hành lấy lại quyền bằng `Esc`. Muse báo bước đã thực hiện. | Chờ thử |
| Chat mới và mở lại Chrome | Cùng tài khoản, đúng URL, kết quả đối chiếu được. | Chờ thử |

**Phạm vi đợt đầu** — Một tài khoản, một hồ sơ trình duyệt và một việc mỗi lượt. Đánh giá khả năng điều khiển trực tiếp từ Muse trước khi xem xét tích hợp với Marketing Suite hoặc chạy theo lịch.
