# Bản giao Antigravity — Setup crawl data HeyBay theo chuyên môn sale

**Mục tiêu:** Tìm khách đang hỏi vé và đối tác có nhu cầu thật từ bài viết Facebook. Phân lead theo tuyến và thế mạnh của từng sale. Chạy pilot Đức–Phần Lan trước, đo chất lượng rồi mới mở rộng.

## 1. Tiếp tục từ pilot hiện có

- Mã nguồn Windows tại `C:\TOOL\marketing-suite-local\marketing-suite`. Bản chạy tại `/home/ethan/marketing-suite` trong WSL Ubuntu.
- Đọc `heybay_lead_pilot.py`, `data/heybay-lead-pilot.json` và `test_heybay_lead_pilot.py` trước khi sửa. Hai bộ nhóm **HeyBay pilot DE - Đức** và **HeyBay pilot FI - Phần Lan** đã có trong Marketing Suite.
- Lượt trước tìm được **53 nhóm ứng viên Đức và 36 nhóm ứng viên Phần Lan**. Crawl thử 4 nhóm có **73 bài có link và 67 mục thiếu link**, nhưng **0 lead đạt**. Nút thắt hiện tại là nguồn bài và tín hiệu nhu cầu. Chạy thử trên nguồn có ý định mua rõ hơn trước khi cân nhắc nới bộ lọc.
- [Tab PILOT LEAD THEO TUYẾN](https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=203047243#gid=203047243) đã tạo và có tiêu đề. Chưa bật đồng bộ tự động.

## 2. Tìm nhóm và crawl theo nhu cầu

1. **Tìm nguồn theo cặp tuyến và nhu cầu.** Tạo bộ từ khóa tiếng Việt, tiếng Anh và tiếng địa phương. Ví dụ `vé đi Đức Lufthansa`, `Frankfurt checked baggage`, `Finnair hành lý đi Helsinki`, `lennot Helsinkiin matkatavarat`. Tách nhóm du học, du lịch và nhóm đối tác lữ hành. Rà bài gần đây để chọn nguồn có người hỏi vé hoặc cần báo giá, kể cả khi nhóm ít thành viên hơn.
2. **Crawl bài và thống kê thành viên.** Dùng hai slot crawl khi hai acc đủ điều kiện và đang rảnh. Nhóm dùng chung chỉ crawl một lần. Thống kê thành viên để đánh giá nguồn. Bài viết hoặc bình luận công khai có nhu cầu rõ mới là căn cứ tạo lead.
3. **Ghi rõ lý do nhận hoặc loại.** Một lead cần có link nguồn, tuyến thể hiện trong nội dung và nhu cầu cụ thể. Ghi riêng sân bay đi, điểm đến và điểm nối chuyến nếu nhận diện được. Hãng bay là tín hiệu bổ sung. Bài chỉ nhắc tên hãng, thiếu link hoặc có nhiều tuyến chưa phân biệt được thì đưa vào hàng chờ hoặc ghi lý do loại. Kiểm tra riêng lỗi mất permalink vì lượt trước có 67 mục gặp vấn đề này.
4. **Tách hai loại lead.** Khách cá nhân gồm người hỏi vé, hành lý, lịch bay hoặc đổi chuyến. B2B gồm đơn vị lữ hành, du học hoặc tổ chức đoàn có yêu cầu báo giá hay tìm đối tác. Lưu dữ liệu pilot riêng để các job thử nghiệm không lọt vào luồng chia đều cũ.

## 3. Chống trùng và giao đúng sale

- Cấu hình **Chị Tú, Chị Thoa, Thu Hằng và Thùy Vân** theo tuyến chính, tuyến phụ, hãng thường xử lý và danh sách nhóm. Lấy phân công thật từ đội sales. Khi chưa có tên phụ trách, ghi **Chờ phân công**. Nếu hai sale cùng tuyến, ưu tiên người phụ trách chính đã khai báo.
- Đối chiếu với lịch sử giao lead và kho khách cũ. Dùng ID bài để loại bài đã xử lý, dấu vân tay nội dung để nhận ra bài đăng lại và mã số thuế hoặc tên miền công ty để gộp đầu mối B2B. Nhu cầu mới của khách cũ được đánh dấu **Khách quay lại**.
- Chỉ đồng bộ kết quả pilot vào `gid=203047243`. Dùng mã lead ổn định để chạy lại không sinh dòng trùng. Các cột cần có tuyến, hãng, nhu cầu, loại khách, sale đề xuất, trạng thái, link bài, link nhóm và lý do chọn. Nếu kết nối hiện có không ghi được tab này, xuất CSV đối chiếu và báo rõ quyền còn thiếu.

## 4. Nghiệm thu trước khi mở giao lead

- Rà **20 lead đầu**, hoặc rà toàn bộ và tiếp tục thu mẫu nếu chưa đủ 20. Chỉ mở giao tự động khi **ít nhất 16/20 lead đúng tuyến và có nhu cầu rõ**, mọi lead có link bài, không có bản trùng đã biết và đã chốt phân công bốn sale.
- Chạy lại cùng job để xác nhận không phát sinh dòng trùng. Kiểm thử tối thiểu các ca hãng phục vụ nhiều nước, bài có điểm nối chuyến, bài hỏi vé tàu, khách cũ quay lại và nhóm dùng chung.
- Bàn giao số nhóm đã tìm và đã crawl, số bài thiếu link, số lead đạt theo tuyến và loại khách, lý do loại phổ biến, cùng lỗi còn mở. Xác nhận bản Windows khớp bản WSL. Phạm vi chính gồm crawl, lọc, phân tuyến và đồng bộ pilot. Mục 5 mô tả phần bổ sung cho quyền bình luận.

## 5. Tham gia nhóm để bình luận

- Tách quyền đọc bài và quyền bình luận theo từng acc × nhóm. Có nhóm công khai cho đọc bài nhưng chỉ thành viên mới được bình luận. Khi Facebook báo cần tham gia, lưu bài và đánh dấu **Cần tham gia** thay vì thử gửi bình luận liên tục.
- Dùng lại chức năng gửi yêu cầu tham gia đang có trong Autopilot. Hiện lệnh gọi nằm sau một nhánh return, nên cần nối vào luồng được gọi thực tế. Chỉ gửi với nhóm đã duyệt, bằng acc phụ trách bình luận. Kiểm tra trạng thái thành viên trước khi gửi và lưu dấu vết để tránh yêu cầu trùng.
- Theo dõi các trạng thái **Cần tham gia → Chờ duyệt → Đã tham gia**. Trong lúc chờ, acc tiếp tục quét các nhóm khác. Nhóm có câu hỏi xét duyệt cần người quản lý xác nhận câu trả lời.
- Khi nhóm đã duyệt, mở lại bài để kiểm tra bài còn mới, còn cho bình luận và vẫn phù hợp. Chỉ đưa lại vào hàng đợi nếu đạt bộ lọc hiện tại và chưa bình luận trước đó.
- Kiểm thử nhóm cho bình luận ngay, nhóm chỉ cho đọc, gửi yêu cầu một lần, chờ duyệt, duyệt xong nhưng bài đã khóa bình luận, và acc mất phiên. Phạm vi bổ sung chỉ gồm xử lý quyền tham gia cho luồng bình luận và kiểm tra lại bài sau khi được duyệt.
