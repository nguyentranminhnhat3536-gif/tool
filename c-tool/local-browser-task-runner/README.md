# Local Browser Task Runner

Dashboard tiếng Việt đọc dữ liệu từ SQLite. **Bàn giao sale** quản lý khách cần tư vấn và nội dung chờ duyệt. **Profile** quản lý hồ sơ Chromium, **Nội dung** lưu mẫu và thư mục media, **Tác vụ QA** chạy kịch bản ngay, **Lịch chạy** đặt giờ tự động và **Live Logs** theo dõi kết quả.

## Chạy trên Windows

Yêu cầu Node.js 22.12 trở lên. Chạy các lệnh sau trong PowerShell.

```powershell
Set-Location C:\TOOL\local-browser-task-runner
npm.cmd ci --ignore-scripts
npx.cmd playwright install chromium
npm.cmd run dev
```

Lệnh cài đặt dùng binary SQLite đi kèm gói `better-sqlite3`. Cờ `--ignore-scripts` ngăn npm gọi `node-gyp` trên Windows. [Chi tiết từ dự án better-sqlite3](https://github.com/WiseLibs/better-sqlite3/issues/1503)

Mở [dashboard Vite](http://127.0.0.1:5173). Vite chuyển tiếp `/api` đến Express tại `127.0.0.1:4317`. Bấm **Làm mới** để đọc lại dữ liệu.

## Chạy bản build

Dừng dev bằng `Ctrl+C` để giải phóng cổng API. Sau đó chạy hai lệnh sau để Express phục vụ cả giao diện và API.

```powershell
npm.cmd run build
npm.cmd start
```

Mở [dashboard Express](http://127.0.0.1:4317).

`API_PORT` đổi cổng Express và đích proxy của Vite. `DATABASE_PATH` đổi đường dẫn SQLite. Đường dẫn mặc định là `data/task-runner.sqlite`. Server tự tạo thư mục dữ liệu và chạy migration khi khởi động. SQLite bật khóa ngoại và WAL cho file dữ liệu.

## Bàn giao sale

Đội marketing có thể thêm khách đã để lại thông tin hoặc nhập danh sách từ tệp CSV UTF-8. Cột `Name` và `Contact` là bắt buộc. `Need`, `Source` và `Assignee` lần lượt ghi nhu cầu, nguồn khách và người phụ trách.

```csv
Name,Contact,Need,Source,Assignee
An,an@example.invalid,Cần báo giá,Form tư vấn,Lan
```

Khi nhập lại cùng một liên hệ, hệ thống bỏ qua dòng trùng để giữ ghi chú và trạng thái đã lưu. Nếu có dòng sai, hãy sửa tệp và nhập lại. Phân công theo tên người phụ trách trên máy chạy ứng dụng. Sale lọc theo tên mình, xem nhu cầu và cập nhật từ **Mới** sang **Đang tư vấn**, **Đã chốt** hoặc **Đã đóng**.

Trong mục **Nội dung** của trang này, đội marketing soạn bài cho kênh của mình, duyệt bản nháp, rồi ghi nhận bài đã đăng. Có thể lưu đường dẫn bài đã đăng để tra cứu sau. Các màn hình dùng cùng cơ sở dữ liệu SQLite trên máy.

## Kiểm thử

Chạy các lệnh sau từ thư mục dự án sau khi cài Chromium.

```powershell
npm.cmd test
npm.cmd run test:e2e
```

`npm.cmd test` chạy kiểm thử đơn vị và tích hợp cho SQLite, API, proxy/CDP, kịch bản, cron và SSE. `npm.cmd run test:e2e` build giao diện rồi chạy Chromium thật trên một cổng loopback do hệ điều hành chọn. Bài kiểm thử tự tạo và dọn SQLite, tệp mẫu và các profile trong thư mục tạm. Kết quả đạt có `fail 0`.

### Thử trên giao diện

1. Trong **Profile**, tạo một thư mục và nhập một tệp CSV UTF-8 với cột `ProfileName`. Ví dụ nội dung có hai dòng `ProfileName` và `QA Chromium`. Chọn thư mục mới rồi xác nhận profile xuất hiện trong danh sách.
2. Trong **Nội dung**, tạo mẫu `Chào {đội {QA|web}|cả nhóm}!` và bấm **Xem biến thể**. Có thể thêm thư mục media chứa ảnh hoặc video trên máy.
3. Trong **Tác vụ QA**, chọn profile, mẫu và `browseAndScroll`, rồi bấm **Start**. Mở **Live Logs** để xem dòng `SUCCEEDED` của kịch bản.
4. Trong **Lịch chạy**, tạo lịch cho `formSubmitter` với `*/10 * * * * *`, múi giờ `Asia/Bangkok` và cùng profile. Bật lịch, chờ log `SUCCEEDED`, sau đó tắt lịch thử để dừng các lần kích hoạt tiếp theo.
5. Chạy một lượt với `/qa/checkpoint` để xem profile chuyển sang `PAUSED`. Khi cần thử **Stop All**, chuyển profile về `READY`, đặt khoảng nghỉ dài hơn rồi dừng khi lượt còn đang chạy. Live Logs hiển thị `STOPPED`.

Nếu Playwright báo thiếu trình duyệt, chạy lại `npx.cmd playwright install chromium`. Nếu cổng `4317` hoặc `5173` đã có tiến trình lắng nghe, dừng phiên dev hoặc Express đang chạy. Có thể đổi cổng API bằng `API_PORT` khi cần chạy nhiều phiên riêng.

## Quản lý profile

- Tạo thư mục và gán profile vào thư mục từ trang **Profile**. Khi xóa thư mục, các profile bên trong chuyển sang nhóm **Chưa phân loại**. Khi xóa một profile khỏi danh sách, ứng dụng giữ thư mục Chromium trên ổ đĩa.
- Chọn **Chromium local** để lưu phiên theo ID trong `data/profiles/<id>/`. `PROFILES_DIR` cho phép đổi thư mục lưu. Khi dùng cơ sở dữ liệu tùy chỉnh, đường dẫn mặc định cho profile có hậu tố `.profiles` bên cạnh tệp SQLite.
- Chọn **CDP WebSocket** và cung cấp WebSocket `ws://` hoặc `wss://` của trình duyệt đang chạy. Đóng phiên CDP trong ứng dụng sẽ ngắt kết nối và giữ các tab của trình duyệt đó mở.
- Proxy dùng URL `http://`, `https://` hoặc `socks5://`. Chromium hỗ trợ thông tin xác thực trong URL HTTP/HTTPS. Proxy SOCKS5 dùng cấu hình không xác thực. Với CDP, cấu hình proxy thuộc về trình duyệt đã khởi chạy.

## Nhập và xuất dữ liệu

TXT, CSV và sheet đầu của XLSX hỗ trợ các cột `ProfileName`, `Username`, `Password`, `2FA`, `Cookie`, `Proxy` và `Endpoint`. Có thể đổi thứ tự hoặc bỏ cột tùy chọn khi có tiêu đề. TXT phân cách bằng `|` và chấp nhận thứ tự mặc định nếu thiếu tiêu đề. Lưu TXT và CSV bằng UTF-8, dùng kiểu văn bản cho ô XLSX cần giữ số 0 ở đầu.

Mỗi lần nhập nhận tối đa 5.000 profile và tệp tối đa 4 MB. Một dòng sai sẽ hủy lần nhập. `Endpoint` có giá trị sẽ chọn chế độ CDP. Thư mục đích được chọn trên giao diện.

Ứng dụng mã hóa mật khẩu, 2FA, cookie, thông tin xác thực proxy và URL CDP đầy đủ khi lưu. Ứng dụng tạo tệp khóa `.key` cạnh cơ sở dữ liệu khi lưu bí mật đầu tiên. Cần tệp khóa khi khôi phục cơ sở dữ liệu. Chọn **Cho phép xuất dữ liệu nhạy cảm để sao lưu cục bộ** để xuất các giá trị đầy đủ ra tệp đọc được. CSV thêm dấu nháy đơn trước ô có thể bị bảng tính hiểu là công thức. Dùng TXT hoặc XLSX nếu cần giữ nguyên nội dung các ô đó.

## Nội dung và tác vụ QA

- Viết mẫu có các lựa chọn lồng nhau, ví dụ `Chào {đội {QA|phát triển}|bạn}!`. Bấm xem trước để lấy một biến thể. Dùng `\{`, `\}`, `\|` hoặc `\\` để nhập dấu tương ứng dưới dạng văn bản.
- Thêm đường dẫn tuyệt đối tới một thư mục media trên máy và chọn số tệp. Mỗi lượt lấy ngẫu nhiên các tệp ảnh hoặc video riêng biệt trong thư mục đã chọn. Trang QA hiển thị tên tệp được chọn.
- Ở **Tác vụ QA**, chọn profile Chromium local và mẫu hoặc thư mục media nếu cần. Mỗi lượt mở phiên kiểm thử riêng trên trang `/qa` của ứng dụng. Phiên Chromium kiểm thử chạy headless với thư mục dữ liệu `qa/` bên trong `PROFILES_DIR`.
- Hàng đợi nhận giới hạn 1–20 phiên chạy song song và khoảng nghỉ 0–10.000 ms giữa các bước. Giá trị mặc định là 5 phiên và 100–300 ms. SQLite lưu cấu hình, trạng thái từng lượt và nhật ký.
- Chọn `/qa/login`, `/qa/verify` hoặc `/qa/checkpoint` để kiểm tra dừng theo URL. Lượt tương ứng sẽ đóng phiên và chuyển profile sang `PAUSED`. Các lượt khác tiếp tục. Chuyển profile về `READY` trước khi chạy lại.

## Kịch bản, lịch chạy và Live Logs

- `browseAndScroll` mở trang QA local và kiểm tra thao tác cuộn. `formSubmitter` điền mẫu đã chọn, ghi tên media vào biểu mẫu QA và kiểm tra phản hồi gửi. Cả hai dùng selector tại `config/selectors.js`.
- Đặt tệp `.js` của dự án trong `scripts/` và khởi động lại server để nạp kịch bản. Mỗi plugin xuất `descriptor` với `id`, `name`, `description` tùy chọn và hàm bất đồng bộ `run(page, profile, taskConfig, helpers)`. Các tác vụ tự động dùng profile Chromium local và trang QA của ứng dụng.
- Trong **Lịch chạy**, chọn kịch bản và profile, nhập biểu thức cron và múi giờ rồi bật lịch. Biểu thức `30 9 * * 1-5` chạy lúc 09:30 từ thứ Hai đến thứ Sáu theo múi giờ đã chọn. Server local thực thi lịch khi đang chạy. Nút **Start** trong từng lịch đưa một lượt vào hàng đợi ngay.
- **Live Logs** nhận nhật ký qua SSE. Sự kiện hiển thị thời gian, profile, kịch bản và trạng thái. Khi kết nối trở lại, trình duyệt nhận tiếp các sự kiện mới hơn ID cuối đã nhận. **Start** mở trang chạy ngay. **Stop All** dừng các lượt đang chờ và đang chạy. Tắt lịch để dừng các lần kích hoạt về sau.

## Cấu trúc

```text
local-browser-task-runner/
├── client/                 React, Tailwind CSS và cấu hình Vite
├── server/
│   ├── index.js            Điểm khởi động HTTP
│   ├── app.js              API đọc và phục vụ bản build
│   ├── db.js               Kết nối SQLite và áp dụng migration
│   ├── browser-adapter.js  Chromium local và kết nối CDP
│   ├── profile-files.js    Đọc và ghi TXT, CSV, XLSX
│   ├── content.js          Kho nội dung Spintax và chọn media
│   ├── task-runner.js      Hàng đợi QA và trạng thái từng lượt
│   ├── scheduler.js        Lập lịch bằng node-cron
│   ├── live-logs.js        SSE đọc nhật ký SQLite
│   └── migrations/         Schema có phiên bản
├── config/                Selector và đường dẫn dừng phiên
├── scripts/               Kịch bản Playwright của dự án
├── test/                   Kiểm tra tích hợp SQLite và HTTP
├── e2e/                    Kiểm thử giao diện Chromium với Express và SQLite
└── data/                   Dữ liệu được tạo khi chạy local
```

| Bảng | Dữ liệu |
| --- | --- |
| `folders`, `profiles` | Nhóm profile, trạng thái, cấu hình local/CDP và proxy theo profile |
| `templates`, `media_folders` | Nội dung mẫu và đường dẫn thư mục media |
| `schedules`, `schedule_profiles` | Tên kịch bản, lịch cron, múi giờ, cấu hình tác vụ và các profile được gán |
| `runs`, `logs` | Trạng thái từng lượt chạy và các dòng nhật ký gắn với lượt chạy |
| `task_runner_settings` | Giới hạn song song và khoảng nghỉ của hàng đợi QA |

Profile có bốn trạng thái `READY`, `RUNNING`, `PAUSED`, `ERROR`. Chuyển profile đang `PAUSED` về `READY` để mở phiên. Lịch mặc định dùng múi giờ `Asia/Bangkok`.

| API | Kết quả |
| --- | --- |
| `GET /api/health` | Trạng thái backend, kết nối SQLite và phiên bản schema |
| `GET /api/overview` | Số lượng tài nguyên, số profile theo trạng thái và tối đa 20 dòng nhật ký mới nhất |
| `/api/folders`, `/api/profiles` | Quản lý thư mục và profile |
| `POST /api/profiles/:id/open`, `POST /api/profiles/:id/close` | Mở và đóng phiên thủ công |
| `POST /api/profiles/import`, `GET /api/profiles/export` | Nhập và xuất profile theo định dạng |
| `/api/templates`, `/api/media-folders` | Quản lý mẫu nội dung và thư mục media |
| `/api/tasks`, `/api/tasks/settings`, `/api/tasks/stop` | Thêm lượt chạy vào hàng đợi, kiểm tra trạng thái, đổi cấu hình hoặc dừng các lượt QA |
| `GET /api/scripts` | Danh sách kịch bản đã nạp |
| `/api/schedules`, `POST /api/schedules/:id/run` | Quản lý lịch hoặc chạy ngay |
| `GET /api/logs/stream` | Luồng nhật ký SSE, hỗ trợ `Last-Event-ID` |
| `/api/sales/leads`, `POST /api/sales/leads/import` | Quản lý khách, phân công và nhập danh sách CSV |
| `/api/sales/content` | Quản lý nội dung từ bản nháp đến khi ghi nhận đã đăng |
