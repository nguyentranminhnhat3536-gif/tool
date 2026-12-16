# Bàn giao Antigravity — Nâng cấp Marketing Suite

**Mốc rà soát 05/12/2026, giờ Việt Nam.** Marketing Suite chạy panel trên Windows/WSL, điều phối dữ liệu lead, nội dung, lịch Fanpage, hộp thư và báo cáo. Backlog dưới đây giả định một máy vận hành, sáu slot phân vai và nhiều job có thể chạm cùng dữ liệu. Các báo cáo tổng hợp HeyBay và Green Power cần nhận diện rõ thương hiệu.

**Thứ tự thực hiện.** Sửa trường hợp báo thành công sai, ghi nhầm đích và mất trạng thái trước. Sau đó cải thiện chất lượng lead, quyền vận hành và UX. Ưu tiên làm từng thay đổi nhỏ để kiểm thử và quay lui theo phân hệ.

## 1. Hiện trạng đã kiểm tra

| Phân hệ | Kết quả lúc rà | Ý nghĩa cho triển khai |
| --- | --- | --- |
| Panel, Fanpage, AI Pool | Panel và bridge trả HTTP 200. Scheduler Fanpage báo đang chạy. AI Pool trả 200 ở `/healthz`. | Dịch vụ có phản hồi. Kết quả đăng hoặc đồng bộ phải đối chiếu riêng. |
| Autopilot và phiên tài khoản | Nhịp tiến trình mới, đang ở trạng thái nghỉ đêm. Bảng sáu slot cũ khoảng 119 phút, ghi 4 sẵn sàng và 2 tạm nghỉ. | Hiển thị khoảng thời gian và lý do giữ dữ liệu cũ. Trạng thái phiên lấy từ thời điểm kiểm tra gần nhất. |
| Lead và Sheet | Số cục bộ ngày 04/12 ghi 818 lead Facebook và 6 từ danh bạ. Pilot chính xuất 0 lead trên 730 lượt đọc. Pilot Finnair xuất 0 trên 38 lượt đọc. | Tách số lên Sheet, số đọc và số đạt chuẩn bán hàng. Các lý do loại có thể chồng lên nhau. |
| Kho bài và quyền nhóm | Snapshot kho lưu ghi 18 bài chờ, cũ khoảng 123 phút. Có 45 cặp tài khoản–nhóm ghi có thể bình luận, 234 cặp cần tham gia và 1 cần kiểm tra quyền. | Số cặp khác số nhóm duy nhất và khác số bài đủ điều kiện. |
| Bình luận và chia sẻ HeyBay | Ledger hiện có một mục `chua_bam_gui`. Lịch sử share theo cụm đang lưu 5 chờ quản trị viên duyệt, 3 chưa xác minh, 2 lỗi và 1 bị giới hạn. | Đây là phạm vi hai sổ đã đọc. Tổng seeding lịch sử dùng phạm vi khác, cần đối chiếu trước khi đưa KPI. |
| Bài cá nhân, Fanpage, Telegram | SQLite có 1 bài cá nhân đã duyệt, 11 nháp Fanpage và 0 việc mời. Bot đã ghép chat riêng, lịch 16:00 đang bật. Tại mốc kiểm tra chưa thấy file biên nhận báo cáo định kỳ. | Kiểm tra riêng luồng nháp cá nhân và luồng Fanpage. Xác minh lần gửi thực tế bằng biên nhận Telegram. |

Bảy tệp trọng yếu đã so khớp giữa nguồn Windows và bản WSL sau chuẩn hóa xuống dòng. Đã chạy **120 kiểm thử, tất cả đạt** trong bốn nhóm được liệt kê ở cuối. Các con số ở bảng lấy từ trạng thái cục bộ và kiểm tra loopback. Chưa đối chiếu Sheet hoặc Facebook trực tiếp bằng tài khoản thật ở đợt này.

## 2. Backlog bàn giao

### P0 — Sửa trước khi mở rộng

**1. Trạng thái job bền qua restart và cập nhật đồng thời**

- **Bằng chứng.** `src/marketing-suite-src6/src/main.rs`, `AppState::persist` ghi đè trực tiếp các tệp jobs, tools, seeds, campaigns, schedules và bỏ qua lỗi ghi. Đọc lại khi khởi động dựa vào các tệp này. Dừng giữa lúc ghi hoặc hết dung lượng có thể làm mất lịch sử.
- **Việc làm.** Dùng một đường ghi nguyên tử cho mỗi tệp, tái sử dụng cách ghi bản tạm rồi đổi tên ở `ext_bridge.rs`. Giữ bản hợp lệ cuối, trả lỗi ghi có tên phân hệ và lưu trạng thái xác minh nếu worker đã thực hiện thao tác ngoài hệ thống. Xác định bên sở hữu từng tệp để tránh hai bên ghi đè.
- **Đạt khi.** Khởi động lại giữa các bước ghi vẫn đọc được phiên bản hợp lệ. Hai job hoàn tất đồng thời giữ đủ kết quả. Lỗi đĩa hiện rõ và job cần hậu kiểm được giữ lại.

**2. Bảo vệ cấu hình và dữ liệu nhạy cảm trên máy**

- **Bằng chứng.** Hàm đọc token panel trong `main.rs` trả chuỗi rỗng khi đọc lỗi, nhánh đầu của xác thực cho qua nếu token rỗng. SQLite Fanpage có cột token và file đang có quyền `0644` trong WSL. Workspace có hai tệp tên giống danh sách mật khẩu, đã xác nhận có dữ liệu bằng metadata.
- **Việc làm.** Trong bản vận hành, xác thực mặc định chặn nếu cấu hình thiếu hoặc lỗi. Kiểm tra quyền của thư mục dữ liệu, SQLite, file WAL, bản sao và tệp Telegram ở Windows. Chỉ dùng dữ liệu đã che trong test. Tách secrets khỏi mã, export, ảnh chụp và bản sao bàn giao. Nhờ người quản lý kiểm kê các thông tin đăng nhập từng xuất hiện trong chat và thực hiện đổi mới qua luồng chính thức.
- **Đạt khi.** Thiếu token làm panel từ chối yêu cầu cần xác thực. Dữ liệu nhạy cảm chỉ đọc được bởi tài khoản chạy dịch vụ hoặc người được cấp quyền. Kiểm tra đầu ra và backup bằng marker giả, xác nhận marker không xuất hiện trong log, CSV hoặc Telegram.

**3. Tách nhịp dịch vụ khỏi tình trạng từng job**

- **Bằng chứng.** `heybay_autopilot.py::run_once` cập nhật `updated_at` trước nhánh nghỉ đêm và trước việc đọc đủ trạng thái dịch vụ. Có nhánh bỏ qua exception. Khi đọc jobs, campaigns hoặc warm lỗi, một số giá trị rơi về danh sách rỗng.
- **Việc làm.** Giữ nhịp tiến trình riêng. Mỗi luồng ghi `last_attempt_at`, `last_ok_at`, kết quả và lý do `waiting`, `paused`, `blocked`, `unreachable` hoặc `failed`. Trong giờ nghỉ dùng `paused`. Nếu dữ liệu điều phối thiếu, giữ snapshot gần nhất có giờ và hoãn tác vụ phụ thuộc.
- **Đạt khi.** Kiểm thử nghỉ đêm, panel mất kết nối và lỗi ghi. Dashboard và Telegram cùng hiển thị chính xác thời điểm và nguyên nhân. Mỗi lượt chạy có kết quả có thể truy vết.

**4. Đối soát Google Sheet đúng workbook, đúng tab, đúng lần ghi**

- **Bằng chứng.** Có nhiều đường ghi trong `heybay_gsheet_push.py`, `heybay_lead_pilot.py`, `heybay_seeding_tracker.py` và luồng panel. Pilot đã xác minh đích bằng spreadsheet ID và gid. Từng có phản ánh bảng dashboard xung đột. Đường bảo trì dashboard cần tách với đợt append thường.
- **Việc làm.** Lập bảng đích cho lead, bình luận đã xác minh, kho bài, share đã xác minh và dashboard từ cấu hình thực tế. Cho mỗi tab một đường ghi có trách nhiệm. Dùng kiểm tra gid, header và đọc đối soát theo mã dòng. Nếu remote đã ghi mà phản hồi mất, đọc lại trước khi quyết định gửi lại. Biện pháp tương tự áp dụng cho Sheet được đăng ký ở module Web.
- **Đạt khi.** Tab đổi tên vẫn ghi đúng gid. Chọn sai gid hoặc đổi schema thì từ chối có lý do. Hai lần cùng bản ghi hoặc timeout sau ghi chỉ tạo một dòng. Ô công thức và phần dashboard ngoài vùng append giữ nguyên trong bản Sheet test. Báo trạng thái từng tab độc lập.

**5. Một định nghĩa về share và bình luận thành công**

- **Bằng chứng.** `heybay_seeding_tracker.py::collect_share_history_records` có lọc trạng thái và ghi chú chờ duyệt cho Sheet sạch. `heybay_daily_report.py` có logic đếm riêng. Báo cáo tuần cũ có đường đếm theo `da_dang` của chiến dịch. Khi các nguồn lệch điều kiện, KPI có thể khác nhau.
- **Việc làm.** Dùng chung bộ đọc bằng chứng có phiên bản. Share có bốn trường tách biệt gồm trạng thái, link bài gốc, link bài trong nhóm và thời điểm xác minh. Bình luận dùng sổ `comment_delivery_ledger.py` cho trạng thái và bằng chứng. Tag xác minh và phương án dự phòng có cột riêng. Dữ liệu lịch sử thiếu bằng chứng đưa vào danh sách cần đối soát.
- **Đạt khi.** Bài chờ duyệt, bài nguồn Reel và trạng thái không rõ không tăng KPI đã xác minh. Link minh chứng trong báo cáo trỏ đúng bài nhóm. Upload timeout không dẫn tới đăng lại. Panel, CSV, Sheet và Telegram cho cùng số theo cùng kỳ và cùng nguồn.

### P1 — Chất lượng dữ liệu và vận hành

**6. Facebook, Web, danh bạ và lead theo chuyên môn sale**

- **Bằng chứng.** Pilot `heybay_lead_pilot.py` đã có nhận diện hãng, tuyến, nhu cầu, nhóm và người phụ trách. Snapshot pilot chính ghi 638 lượt thiếu câu hỏi về chuyến bay và 144 lượt thiếu link xác minh. Quota danh bạ cũ vẫn tồn tại trong Autopilot. Chưa biết từ snapshot có bao nhiêu bài tốt bị loại nhầm.
- **Việc làm.** Lấy tập mẫu đã ẩn danh từ nguồn được phép, cân bằng theo Đức, Phần Lan, hãng bay và ngôn ngữ. Sale đánh dấu nhu cầu thật, tuyến, người phụ trách và lý do loại. Đo từng bước từ dữ liệu nhập đến lead được nhận. Giao theo tuyến rõ trước, ưu tiên hãng và nhóm khi có bằng chứng phù hợp, giữ trường hợp mơ hồ ở hàng chờ. Gộp định danh bài, miền doanh nghiệp và danh sách khách đã làm việc. Lưu nguồn và thời điểm thu được của từng lead.
- **Đạt khi.** Ca hãng không kèm nhu cầu, bài quảng cáo, bài trùng từ hai nguồn, khách đã có và bài nhiều tuyến cho kết quả mong muốn. Pilot có bảng chất lượng, lý do loại và kết quả sale xác nhận trước khi mở rộng. Số lượng theo ngày là số quan sát, chất lượng do sale xác nhận.

**7. Tìm nhóm và quản lý quyền nhóm**

- **Bằng chứng.** Group Finder và kho nhóm đã có. Bảng quyền đang theo cặp tài khoản–nhóm, nhóm trạng thái cần kiểm tra hoặc chờ quyền có số lượng đáng kể.
- **Việc làm.** Chuẩn hóa danh mục theo ID hoặc URL, quốc gia, ngôn ngữ, chủ đề, thị trường sale, nguồn và lần kiểm tra cuối. Nhóm quốc tế chọn theo mức liên quan, quy định nhóm và chất lượng thảo luận. Cập nhật quyền từ thao tác hợp lệ của người phụ trách. Chỉ dùng bài có quyền truy cập và giữ số mẫu thành viên ở mức tổng hợp phục vụ đánh giá nhóm.
- **Đạt khi.** Hai URL của cùng nhóm gộp được. Nhóm đổi tên vẫn giữ lịch sử. Nhóm chờ duyệt khác nhóm được phép và bảng chỉ báo quyền có giờ kiểm tra.

**8. Kho bài bình luận, chất lượng AI và duyệt nội dung**

- **Bằng chứng.** `heybay_sheet_cmt_queue.py` có hàng chờ từ kho đã lưu. `model_eval_cli.py` có đánh giá nháp, hiệu chỉnh ngưỡng và so model. Báo cáo hiện chưa quy được số bài chờ qua từng lý do hết hạn, thiếu quyền hoặc thiếu căn cứ.
- **Việc làm.** Hiển thị lý do bài đủ hoặc thiếu điều kiện và hiển thị khâu đọc bài tách khâu viết nháp. Giữ Gemini đọc và Claude viết theo cấu hình đã duyệt. Dùng mẫu đã ẩn danh để kiểm tra chất lượng khi đổi model. Mốc 50 dùng làm chỉ báo xét bài theo yêu cầu trước, các điều kiện liên quan, có quyền và chống trùng vẫn cần kiểm tra riêng. Cho người phụ trách xem nháp, nhận diện thương hiệu rõ và chủ động xác nhận nội dung.
- **Đạt khi.** Chạy lại cùng đích giữa hai tài khoản chỉ có một việc. Nội dung chưa xác minh không lên Sheet thành công. Ca thiếu tag, sai đích và lỗi model không bị chuyển thành đã gửi. Không còn trường hợp bảng chờ im lặng mà người vận hành không biết lý do.

**9. Share theo cụm, seeding và nội dung Fanpage**

- **Bằng chứng.** `reel_share_drafts.py` đã quyết định thị trường và soạn caption theo nhóm. Có nháp bị bỏ qua bởi model và kết quả chờ duyệt của quản trị viên nhóm. Scheduler Fanpage và lịch seeding có đường riêng.
- **Việc làm.** Hiển thị quyết định vì sao Reel vào hoặc rớt một cụm, các nhóm đi kèm và bản xem trước caption theo cụm. Khóa nội dung đã duyệt theo phiên bản. So trùng theo thương hiệu, bài gốc và nhóm. Dùng một lịch Fanpage cho những bài Page đã duyệt. Theo dõi riêng phần tiếp nhận của nhóm và link thật sau khi xuất hiện.
- **Đạt khi.** Reel cho doanh nghiệp hoặc chủ đề thuế vào đúng cụm, giữ caption có nội dung phù hợp. Hai thương hiệu đi theo danh mục và quyền riêng. Lịch Fanpage hoạt động sau restart. Bản chờ nhóm duyệt tự hiện ở hàng cần đối soát, tránh đăng lặp.

**10. Hộp thư hợp nhất, tài khoản, proxy và tình trạng phiên**

- **Bằng chứng.** `inbox_hub.py` có cả nguồn Fanpage và hội thoại nhóm, cài đặt reply theo nguồn. Snapshot ghi auto-reply Fanpage tắt và nhánh clone bật. Panel có ba chỗ xem tài khoản, cộng màn hình Nuôi acc và tiện ích trình duyệt.
- **Việc làm.** Tạo một bảng điều hành sáu slot từ `profile_session_lock.py`, có mốc xác minh, khóa đang dùng, điều kiện cần người quản lý và đường mở phiên đúng tài khoản. Gom quyền của Inbox theo nguồn và thương hiệu, có nháp và hàng chờ bàn giao cho sale. Mask dữ liệu cá nhân xuyên suốt màn hình và bản xuất. Giữ hồ sơ phiên khi cách ly để người có quyền quyết định xử lý.
- **Đạt khi.** Hai tác vụ dùng cùng hồ sơ chỉ một tác vụ tiếp tục. Phiên hết hạn có thông báo phù hợp. Hội thoại cùng tên khác thương hiệu vẫn giữ đúng người gửi và luồng trả lời. Nội dung nhạy cảm chỉ thấy ở đúng vai trò.

**10a. Nhập danh sách tài khoản và hướng dẫn thiết lập phiên Facebook**

- **Hiện trạng.** Mục Dàn acc hiện thêm từng hồ sơ qua `/api/farm/add`. Mục Tài khoản & proxy có luồng mở trình duyệt qua `/api/login/start` và nút đăng nhập. Rà soát mã panel và Acc Manager chưa thấy luồng nhập danh sách rồi theo dõi việc thiết lập phiên theo từng dòng.
- **Việc làm.** Mục **Nhập danh sách** trong Tài khoản & proxy nhận CSV và TXT UTF-8. Hai mẫu có các cột `ten_hien_thi`, `ma_ho_so`, `vai_tro`. TXT nhận dấu tab hoặc dấu phẩy. Hiện trước hồ sơ mới và dòng trùng rồi lưu hồ sơ chờ chủ tài khoản xác nhận. File sai mẫu bị từ chối ngay trên trình duyệt. Danh sách hồ sơ dùng một file riêng với mật khẩu, mã 2FA, cookie hoặc token.
- **Luồng đăng nhập.** Mỗi dòng có nút **Mở Facebook** để người được phép đăng nhập trực tiếp trên Facebook trong đúng hồ sơ. Người dùng tự xử lý xác minh của Facebook. Panel dùng trạng thái phiên sẵn có để hiển thị **Chờ đăng nhập**, **Cần xác minh**, **Sẵn sàng** hoặc **Phiên hết hạn**, kèm thời điểm kiểm tra. Chỉ cho gán slot khi phiên đã xác nhận và mã hồ sơ khớp. Dùng khóa phiên hiện hành để một hồ sơ chỉ được một tác vụ sử dụng cùng lúc.
- **Đạt khi.** Nhập lại cùng file không tạo trùng. CSV và TXT có cột ngoài mẫu bị từ chối trước khi gửi yêu cầu; log không chứa giá trị ô. Phiên của tài khoản khác không được đánh dấu sẵn sàng. Khi Facebook cần xác minh, hồ sơ giữ tại bước đó và tiếp tục được sau khi người dùng xử lý. Chạy nghiệm thu bằng dữ liệu giả và một tài khoản được phép.

**11. Claude Code, báo cáo Telegram 16:00 và soạn bài cá nhân**

- **Bằng chứng.** `heybay_daily_report.py` đếm theo kỳ 16:00–16:00 nhưng lead Sheet và pilot theo ngày lịch, trong khi trạng thái tài khoản là snapshot. `heybay_daily_agent.py` có sổ chống trùng nhưng lần Telegram trả kết quả không rõ cần người vận hành đối soát. Bài cá nhân có khóa một nháp/ngày và đi qua duyệt.
- **Việc làm.** Tách tiêu đề kỳ, số ngày lịch và tình trạng hiện tại. Đưa báo cáo có số cố định ra trước, Claude nhận dữ liệu tối thiểu để viết nhận xét. Tạo báo cáo số liệu ngay cả khi model lỗi. Lưu receipt cho từng kỳ, cho phép đối soát lần gửi chưa rõ và hiển thị kỳ bỏ lỡ do máy offline. Dùng chung lịch hiện tại. Nhánh cá nhân đề xuất nội dung linh hoạt, mở đầu rõ và dùng nguồn sự kiện cá nhân khi chủ tài khoản cung cấp. Chủ tài khoản duyệt và đăng thủ công. Video nằm ngoài backlog theo yêu cầu đã chốt.
- **Đạt khi.** Có ca 15:59, 16:00, restart hoặc máy mất kết nối, Claude timeout và Telegram ghi nhận hoặc chưa xác nhận. Một kỳ chỉ có một lần gửi xác nhận thành công. Cùng ngày chỉ có một nháp cá nhân. Người dùng sửa bài đã duyệt phải duyệt lại, còn link bài xác nhận phải khớp trang cá nhân.

### P2 — UX và phân hệ phụ

**12. Màn hình điều hành và hiệu năng panel**

- **Bằng chứng.** Sidebar có 14 mục. `index.html` Poll jobs, tools, campaigns và schedules mỗi 5 giây, cùng các interval khác. Người vận hành từng khó tìm Bài cá nhân và Lời mời do nằm cạnh phần Graph API.
- **Việc làm.** Dùng cách bố trí của mục Bài cá nhân và Lời mời cho các luồng khác. Trang Tổng quan cho thấy việc hôm nay, việc cần người xử lý, nhịp gần nhất và link đi đúng bước. Phân hệ thường dùng là Lead, Nội dung, Hộp thư và Báo cáo. Đặt cấu hình, proxy và công cụ kỹ thuật trong khu riêng. Hạn chế polling ở tab đang xem và gộp request trùng.
- **Đạt khi.** Từ Tổng quan mở được việc lỗi, xem lý do và tới bước tiếp theo trong tối đa hai lần bấm. Ca có dữ liệu, rỗng, stale và lỗi đều rõ ở desktop và 390 px. Tab ẩn giảm tải và một request chậm không ghi đè snapshot mới.

**13. SEO, Web Crawler, WordPress, backlink và tiện ích**

- **Bằng chứng.** Marketing Suite có các phân hệ này chạy tool job riêng. `wp_seo_autofix.py` đã có backup và rollback cơ bản. Tiện ích đọc, ghi cùng panel qua `ext_bridge.rs`.
- **Việc làm.** Dùng lại trạng thái job và cách hiển thị bằng chứng. SEO/Web lưu nguồn và thời điểm audit. WordPress preview diff, xác nhận thay đổi trước ghi, kiểm tra quyền và thử phục hồi trên site bản thử. Backlink ghi lý do lỗi hữu ích và lịch kiểm tra theo website đã cấu hình. Tiện ích đối chiếu phiên bản và trạng thái hàng đợi, giữ UI báo mất kết nối có hành động khôi phục.
- **Đạt khi.** Audit chỉ đọc chạy trên fixture. WordPress apply và rollback trên site thử trả lại nội dung gốc. Tiện ích gửi cùng mã job hai lần chỉ ghi một lần. Site hoặc worker lỗi không làm các phân hệ còn lại đứng.

**14. Triển khai, kiểm thử và bàn giao phiên bản**

- **Bằng chứng.** Có bản nguồn Windows, bản WSL và binary đang chạy. `start-local.sh` khởi động lại nhiều tiến trình cùng lúc. Hai service systemd hiện có là panel và AI Pool. Kho gốc chưa có metadata Git thống nhất, trong khi Fanpage là kho con có thay đổi cục bộ.
- **Việc làm.** Tạo manifest build chứa phiên bản và hash các tệp cần deploy. Chọn một đường khởi động mỗi dịch vụ, thêm kiểm tra sức khỏe và xác nhận job đang chạy trước khi restart chọn lọc. Sao lưu dữ liệu đúng cách và diễn tập quay lui. Đưa các ca kiểm thử Python, Rust trọng yếu và UI tối thiểu vào một lệnh smoke, chạy với fixture riêng.
- **Đạt khi.** Có thể xác định chính xác bản đang chạy từ panel. Worker đang làm việc không bị mất do cập nhật phân hệ khác. Khởi động và rollback trên bản thử có thể lặp lại. Báo cáo kiểm thử ghi rõ phạm vi, build và lỗi còn lại.

## 3. Cách giao việc cho Antigravity

1. **Đợt 1, độ tin cậy.** Thực hiện các mục 1–5 bằng thay đổi nhỏ có thể hoàn tác. Sao lưu SQLite bằng cơ chế nhất quán và giữ manifest bản đang chạy. Tạo Sheet test có cùng schema. Kết thúc đợt khi xác minh được ghi nguyên tử, lịch sử sau restart và một định nghĩa thành công có bằng chứng.
2. **Đợt 2, dữ liệu và điều phối.** Làm các mục 6–11. Dùng pilot Đức và Phần Lan trước cùng mẫu từ nguồn được phép. So kết quả cũ–mới trên cùng mẫu. Luồng có thao tác Facebook tiếp tục theo quyền và các bước duyệt hiện hành. Khi bàn giao, chỉ rõ việc nào đang chờ người xử lý và link đến đúng mục trong panel.
3. **Đợt 3, gọn UI và ổn định release.** Làm các mục 12–14. Chụp hai kích thước và kiểm tra toàn bộ luồng thử. Mỗi đợt trả thay đổi, test đã chạy, bằng chứng và cách khôi phục theo phiên bản. Ưu tiên tái sử dụng thành phần có sẵn trong Rust, Python và giao diện HTML.

### Lệnh kiểm thử đã chạy

Chạy trong WSL tại các thư mục tương ứng. Các test dưới đây dùng mock hoặc dữ liệu thử theo từng mô-đun.

| Thư mục trong `marketing-suite-local` | Lệnh | Kết quả |
| --- | --- | --- |
| `nuoi-fanpage` | `python3 -m unittest discover -s tests -q` | 22 đạt |
| `marketing-suite` | `python3 -m unittest -q test_profile_session_lock test_comment_delivery_goi_a test_comment_group_access test_heybay_sheet_cmt_queue test_heybay_lead_pilot test_reel_share_drafts test_model_eval test_verify_live_comments` | 70 đạt |
| `marketing-suite` | `python3 -m unittest -q test_heybay_group_discovery_join test_nion_saved_posts test_nion_batch` | 25 đạt |
| `ai-pool` | `python3 -m unittest -q test_router` | 3 đạt |

### Tài liệu nền và giới hạn

- Kế hoạch trước dành cho khóa phiên, chất lượng bình luận và quyền nhóm. [plan.md](C:/TOOL/plan.md)
- Bàn giao pilot và phân tuyến sale. [HANDOFF-ANTIGRAVITY-HEYBAY-CRAWL.md](C:/TOOL/HANDOFF-ANTIGRAVITY-HEYBAY-CRAWL.md)
- Mã được kiểm tra trọng điểm ở luồng vận hành và điều phối. SEO, WordPress, extension và một số worker Rust mới rà bề mặt tích hợp. Chưa kiểm thử trực tiếp đăng/chia sẻ, ghi Sheet, chỉnh WordPress, xử lý trình duyệt sau checkpoint hoặc báo cáo Telegram lúc 16:00 trong lần rà này.
- Tài liệu này là backlog. Mốc vận hành không thay thế chính sách của nền tảng hoặc quyền người dùng. Nếu cờ đang vận hành khác tài liệu cũ, lưu cả hai giá trị và xác định chủ sở hữu trước khi đổi.
