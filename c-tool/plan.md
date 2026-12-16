# Kế hoạch bàn giao Antigravity — Cải thiện Marketing Suite HeyBay

## Bàn giao mới nhất — kho bình luận và quyền nhóm

**Ưu tiên ca này** là chạy tiếp phần đã cài, kiểm tra hai acc từ đúng kho link có sẵn và chốt bằng chứng trên Facebook. Mục này là chuẩn hiện hành cho phần tìm bài, join nhóm và báo cáo share trong các mục bên dưới.

| Thành phần | Cấu hình đang dùng | Việc Antigravity kiểm tra tiếp |
|---|---|---|
| Kho bình luận | Nion `acc02` và `acc04` luân phiên dùng `data/heybay-saved-posts.jsonl`. Post Hunter và bước quét tìm bài mới trong Autopilot đã tắt. | Xác minh mỗi bài được xử lý bởi một acc phù hợp. Dùng ID bài để đối chiếu với Sheet đã bình luận, lịch sử cục bộ và lượt chưa xác minh. Dừng khi kho hết bài đạt hoặc không còn quyền đăng. |
| Quyền nhóm | `run_comment_group_membership_cycle` điều phối `comment_group_access.py`. Nhóm ứng viên đến từ bài đã lưu và danh sách nhóm đã duyệt. | Kiểm tra đúng acc, nhóm và bài. Nếu nhóm đã cho bình luận, chuyển bài qua khâu xét nội dung. Nếu Facebook yêu cầu tham gia, gửi một yêu cầu rồi giữ trạng thái chờ. Với câu hỏi xét duyệt, chuyển người phụ trách xử lý. |
| Share HeyBay | `acc30` phụ trách HeyBay. Tab share chỉ hiển thị lượt đã xác minh và có link trực tiếp trong nhóm khi lấy được. | Đối chiếu trạng thái từ `data/daily-fanpage-shares.json`. Lượt chờ duyệt, lỗi hoặc chưa xác minh để ở sổ vận hành. Khi thiếu link bài share, ghi rõ ở ghi chú. |
| Báo cáo bình luận | Chỉ dùng tab **CMT Thực Tế** cho lượt được xác nhận là đã gửi. Tab link bài là nguồn đối chiếu kho. | Kiểm tra câu mới có đủ nội dung, đúng acc, đúng bài hoặc bình luận mẹ. Mốc tag đạt khi thẻ bấm được và mở đúng Page HeyBay. Hotline **0365 036 006** chỉ dùng khi nhóm cho phép và không tính là tag đạt. |

### Mốc đối chiếu và thực hiện

1. **Đọc lại trạng thái trước khi sửa.** Mã Windows tại `C:\TOOL\marketing-suite-local\marketing-suite`. Bản chạy tại `/home/ethan/marketing-suite` trong WSL Ubuntu. Đọc `heybay_autopilot.py`, `comment_group_access.py`, `heybay_seeding_tracker.py` và sổ `data/comment-group-membership.json`. Ở lần kiểm tra gần nhất, hai bản mã phần join khớp nhau.
2. **Không nạp lại bài trùng.** Mốc đối chiếu ngày 04/12 là 264 link đã lưu, 82 dòng ở tab bình luận thực tế và 170 bài mới đủ điều kiện đưa qua bước xét nội dung và quyền nhóm. `data/heybay-sheet-confirmed-post-ids.json` giữ ID đã đối chiếu từ Sheet. Lấy các số làm mốc, cập nhật lại từ dữ liệu hiện tại trước khi chạy. Nguồn bài chỉ gồm kho cũ. Recheck sau duyệt chỉ mở lại link đã lưu.
3. **Xử lý theo trạng thái quyền.** Ban đầu có 16 lượt kiểm tra cho `acc02` và 17 cho `acc04`. Lượt đầu xác nhận thêm 4 nhóm cho `acc02` bình luận ngay, chưa cần gửi yêu cầu tham gia. Giữ hàng chờ còn lại và chạy theo điều phối hiện có. Nếu acc mất phiên hoặc checkpoint, dừng acc đó và chuyển người quản lý kiểm tra.
4. **Nghiệm thu trước thứ Hai 07/12.** Cần một link bài share HeyBay hiển thị trong nhóm và một link bình luận đủ câu có tag dẫn đúng Page. Kèm acc, nhóm, thời điểm và kết quả sau tải lại. Nếu vẫn chờ nhóm duyệt hoặc chưa đối chiếu được bài thật, ghi rõ trạng thái. Tool đã bật luồng kiểm tra quyền, nhưng mốc đầu chưa chứng minh có yêu cầu join mới hay lượt share mới thành công.

### Ca kiểm thử bắt buộc

- Hai acc nhận cùng một bài qua hai URL thì chỉ một acc được xử lý. Bài đã nằm trong Sheet CMT hoặc đang chờ xác minh không tự gửi lại.
- Với nhóm cho bình luận sẵn, không bấm Join. Với nhóm yêu cầu thành viên, gửi một yêu cầu và giữ trạng thái qua khởi động lại. Nhóm có câu hỏi, bài bị gỡ và acc bị chặn cần hiển thị lý do riêng.
- Khi quản trị viên nhóm duyệt, mở lại đúng bài cũ và kiểm tra độ mới, quyền bình luận và nội dung trước khi gửi. Xác nhận luồng tìm bài mới vẫn tắt.
- Thông báo “đã gửi cho quản trị viên duyệt” không được lên tab share thành công. Link nguồn Fanpage không được gắn nhãn link bài share trong nhóm.

[Kho link bình luận](https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=663471510#gid=663471510) · [CMT thực tế](https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=1553952017#gid=1553952017) · [Share HeyBay đã xác minh](https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=464956253#gid=464956253)

## Mốc vận hành 04–07/12/2026

Giờ Việt Nam. Thứ Sáu 04/12, thứ Bảy 05/12 và Chủ nhật 06/12 dùng để chuẩn bị tài khoản và quyền nhóm. Thứ Hai 07/12 nghiệm thu kết quả trên Facebook.

| Mốc | Việc cần hoàn tất | Bằng chứng cần bàn giao |
|---|---|---|
| Thứ Sáu 04/12 | Rà từng acc theo vai trò. Lập danh sách nhóm đúng tuyến cho hai acc bình luận và nhóm đúng thương hiệu cho hai acc share. Kiểm tra quyền đọc, bình luận và chia sẻ bằng đúng acc phụ trách. | Danh sách acc và nhóm với trạng thái thực tế. Ghi từng acc cần đăng nhập lại, đang checkpoint hoặc đã xác nhận bị vô hiệu hóa. |
| Thứ Bảy 05/12 và Chủ nhật 06/12 | Dùng luồng ở mục 2 để gửi một yêu cầu tham gia cho mỗi cặp acc × nhóm đã duyệt và còn thiếu quyền. Nhóm có câu hỏi xét duyệt chuyển người phụ trách trả lời. Theo dõi nhóm đang chờ, kiểm tra quyền thực tế sau khi được nhận. Ưu tiên sẵn một nhóm HeyBay phù hợp đã có quyền chia sẻ và một bài phù hợp có thể tag Page. | Danh sách theo acc × nhóm với trạng thái **Có quyền**, **Đã gửi yêu cầu**, **Chờ duyệt** hoặc **Cần xử lý**. Một yêu cầu đã gửi chưa đủ để đánh dấu có quyền. |
| Thứ Hai 07/12 | Kiểm chứng ít nhất **1 bài chia sẻ HeyBay đã hiển thị** trong nhóm đúng chủ đề và **1 bình luận có đủ câu, kèm tag bấm được đến đúng Page HeyBay**. Dùng bài và nhóm được phép, theo đúng vai trò đã phân. Giữ Green Power trong luồng riêng. | Hai link trực tiếp, thời điểm, tên acc và ảnh đối chiếu sau khi tải lại. Nếu FB chưa cho xem kết quả, ghi **Chờ duyệt**, **Chưa xác minh** hoặc lý do cụ thể. |

### Xử lý tài khoản checkpoint và acc mất phiên

- Rà đối chiếu sổ acc, trạng thái chặn và phiên mới nhất. Acc checkpoint để ngoài lịch chạy và chuyển người quản lý kiểm tra bằng quy trình chính thức của Facebook. Acc chưa đăng nhập hoặc hết phiên ghi **Cần đăng nhập lại**. Chỉ mở lại sau khi xác minh phiên hợp lệ và tình trạng hạn chế đã được giải quyết. Chỉ dọn hồ sơ cục bộ khi xác nhận acc đã die theo yêu cầu đã chốt.
- Kiểm tra lúc 18:34 ngày 04/12 cho thấy sổ tài khoản ghi **6 acc active và 1 acc mới**. Sổ chặn còn `acc11`, `acc22`, `acc29`. Đây là trạng thái ghi nhận trong tool. Kiểm tra lại từng acc trước khi phân slot.

### Điểm cần xác minh trước thứ Hai

- Sổ quyền nhóm đang ghi `acc02` và `acc04` mỗi acc có **8 nhóm có thể bình luận**. Chưa thấy lượt xin vào nhóm mới trong bộ đếm khi rà. Chỉ tạo yêu cầu từ danh sách nhóm đã duyệt và cần tham gia.
- Sổ chia sẻ theo cụm ghi **5 chờ duyệt, 7 chưa xác minh, 2 lỗi và 1 bị giới hạn**. Chưa có trạng thái đã đăng được xác minh trong sổ đã đọc. Đọc lại các lượt đã chạy trước khi tạo lượt thử mới để tránh trùng.
- Lịch sử bình luận ngày 04/12 có **11 dòng mang ghi chú tag xanh**, cần mở Facebook để kiểm tra tag có bấm được và dẫn đúng Page. Xác minh phần chữ ngoài tag trên cùng bình luận. Hotline **0365 036 006** là phương án thay khi nhóm cho phép. Bình luận dùng hotline không được tính vào ca nghiệm thu tag.
- Giữ đường gửi và chuẩn xác minh ở mục 5 trong đợt này. Chốt ca nghiệm thu bằng model đang vận hành để tránh trộn lỗi thao tác Facebook với lỗi đổi model. Số lượng trên là số ca tối thiểu để chứng minh tính năng hoạt động, không đặt thành KPI bình luận.

## Đọc trước khi triển khai

**Đợt đầu xử lý mục 5.** Ưu tiên ngăn trường hợp Facebook chỉ hiện tag nhưng Inbox Hub lại báo đã gửi. Tiếp theo tạo đường chạy nháp độc lập để kiểm thử model mới. Kết thúc đợt này với bản đang chạy được giữ ổn định, có số liệu đối chứng và có cách quay lui. Mục 1 chỉ triển khai phần khóa phiên cần cho luồng bình luận nếu tái hiện được hai worker tranh cùng acc. Các mục còn lại triển khai theo đợt riêng.

| Thứ tự | Việc Antigravity thực hiện | Kết quả cần bàn giao |
|---|---|---|
| 1 | Chụp bản đang chạy. Ghi model chấm, model viết, ngưỡng, nguồn cấu hình có hiệu lực và phiên bản code. Chạy lại ba bộ kiểm thử bên dưới trước khi sửa. | Báo cáo mốc ban đầu và danh sách lỗi có sẵn. |
| 2 | Kiểm tra lại đường gửi của Nion và Inbox Hub. Bổ sung ca chỉ có tag, tag đúng nhưng mất câu, nhóm chưa rõ quyền dùng số và mất kết nối sau khi gửi. Sửa đường xác nhận trước khi thay model. | Bài mẫu giả lập chứng minh tool phân biệt đúng **Đã gửi**, **Cần tham gia** và **Chưa xác minh**. |
| 3 | Thêm cấu hình đổi từng model và lệnh so sánh chỉ sinh nháp theo mục 5. Chuẩn bị bộ mẫu đã bỏ thông tin cá nhân, rồi chấm model cũ và model ứng viên trên cùng dữ liệu. | Một lệnh có thể chạy lại, báo cáo so sánh theo từng nhóm ca và kết luận đạt hoặc chưa đạt. |
| 4 | Khi đủ mẫu và đạt các ngưỡng, mới bật một slot thử có người duyệt. Giữ cách quay về cấu hình cũ và thử thao tác quay lui trước khi bật. | Kết quả 20 ca đầu, cấu hình đang chạy và hướng dẫn xử lý lượt gửi chưa xác minh. |

**Chạy mốc hiện tại** từ thư mục mã nguồn Windows:

```powershell
python -B -m unittest test_nion_batch test_nion_saved_posts test_comment_group_access
```

Kết quả lúc bàn giao là **17/25 ca đạt, 8 ca lỗi có sẵn**. Một số ca kỳ vọng chế độ chỉ bình luận, trong khi mã hiện có trả 80% bình luận và có hành động `like_comment`. Phân loại lỗi theo mã đang chạy và yêu cầu đã chốt. Với Nion, lấy yêu cầu **chỉ bình luận bài phù hợp, không chạy KPI** làm chuẩn. Ghi riêng lỗi cũ và lỗi do thay đổi mới để nghiệm thu. Chỉ cập nhật kỳ vọng kiểm thử khi có căn cứ từ yêu cầu hoặc hành vi đã xác nhận.

**Quy tắc dừng:** Nếu hết thời gian hoặc chưa đủ mẫu, bàn giao đến bước vừa xác minh, kèm lệnh chạy lại và điều kiện còn thiếu. Dừng ở chế độ nháp nếu model mới chưa đạt, chưa kiểm tra được đích gửi hoặc chưa thử quay lui. Giữ nguyên lịch sử chống trùng và các lượt đã bấm gửi đang chờ xác minh.

## Mục tiêu

Giảm lỗi hai luồng cùng mở một tài khoản Facebook, hiển thị rõ việc nào đang chờ và vì sao, xử lý quyền tham gia nhóm cho luồng bình luận, và bảo đảm đồng bộ lead thử nghiệm không sinh dòng trùng.

Mã nguồn Windows nằm tại `C:\TOOL\marketing-suite-local\marketing-suite`. Bản đang chạy nằm tại `/home/ethan/marketing-suite` trong WSL Ubuntu. Đọc quy ước dự án và kiểm tra bản đang chạy trước khi chỉnh. [Bản giao crawl theo chuyên môn sale](HANDOFF-ANTIGRAVITY-HEYBAY-CRAWL.md)

## 1. Bảng 6 slot và khóa phiên chung

- Hiển thị 2 slot crawl, 2 slot bình luận và 2 slot chia sẻ. Hai slot chia sẻ tách HeyBay và Green Power. Đọc acc từ cấu hình hiện tại, hiển thị slot còn thiếu hoặc acc cần đăng nhập. Giữ vai trò bình luận của Nion và xác nhận lại các phân công khác từ runtime.
- Rà các điểm mở phiên trong Rust panel, Autopilot, inbox, tìm nhóm và các thao tác thủ công. Kiểm tra cơ chế giữ phiên đang có trước khi bổ sung. Dùng chung một cơ chế lấy khóa nguyên tử theo thư mục profile chuẩn hóa để tên alias của cùng một profile không tạo ra hai khóa.
- Bên giữ khóa ghi mã job, vai trò và thời điểm bắt đầu. Khi không lấy được khóa, hiển thị job đang giữ phiên và đưa yêu cầu vào trạng thái chờ hoặc trả lỗi bận rõ ràng. Chỉ thu hồi phiên sau khi xác minh tiến trình sở hữu đã thoát và trình duyệt đã đóng.
- Kiểm thử hai job cùng acc tới đồng thời, thao tác thủ công khi acc bận, callback giải phóng từ job cũ và worker dừng bất ngờ. Nghiệm thu khi một profile chỉ mở được một phiên qua mọi điểm vào đã rà soát.

GenLogin là nguồn tham khảo cho cách nhóm profile, gán tác vụ và giới hạn số việc chạy đồng thời. [Tài liệu nhóm profile](https://docs.genlogin.com/group-profiles/group-profiles) · [Tài liệu gán profile vào tác vụ](https://docs.genlogin.com/automation-guide/running-automation-separately-following-profile-group)

## 2. Quyền tham gia nhóm cho luồng bình luận

- Luồng tham gia nhóm đã có `comment_group_access.py` và được gọi từ Autopilot qua `run_comment_group_membership_cycle`. Tái sử dụng luồng này. Xác minh trên bản chạy rằng nhóm đã duyệt, yêu cầu đã gửi, nhóm chờ duyệt và bài cần kiểm tra lại được ghi đúng. Rà khóa phiên cùng mục 1. [Luồng quyền nhóm](marketing-suite-local/marketing-suite/comment_group_access.py)
- Phân biệt quyền đọc bài và quyền bình luận. Lưu trạng thái theo acc × nhóm gồm **Cần tham gia**, **Chờ duyệt** và **Đã tham gia**. Gửi yêu cầu một lần cho nhóm đã được người quản lý duyệt. Chuyển nhóm có câu hỏi xét duyệt cho người phụ trách trả lời.
- Trong lúc chờ, acc tiếp tục quét nhóm khác. Khi nhóm duyệt, mở lại link bài và chỉ đưa vào hàng đợi nếu bài còn phù hợp, còn mở bình luận và chưa được xử lý. Nếu mất phiên hoặc gặp checkpoint, dừng hoạt động của acc và hiển thị lý do.
- Kiểm thử nhóm công khai cho bình luận ngay, nhóm cho đọc nhưng yêu cầu thành viên, chạy lại khi chờ duyệt, duyệt xong nhưng bài bị khóa và acc mất phiên.

## 3. Đồng bộ Sheet pilot và chống trùng

- Rà `sync_pilot_sheet` trong `heybay_lead_pilot.py`. Ở lần rà trước, đoạn đối chiếu Google Sheets chỉ đọc `A1:O200` và thao tác ghi dùng tên tab. Xác minh spreadsheet và **gid 203047243** trước khi ghi, kể cả khi tên tab thay đổi. [Tab PILOT LEAD THEO TUYẾN](https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=203047243#gid=203047243)
- Dùng mã lead ổn định và đọc toàn bộ cột mã để chống trùng. Ngăn hai lượt đồng bộ cùng ghi song song. Nếu bị timeout sau lúc gửi, đọc lại Sheet và chỉ gửi những mã còn thiếu. Cập nhật sổ đồng bộ cục bộ sau khi xác minh kết quả.
- Kiểm thử mã trùng từ dòng 201 trở đi, đổi tên tab, chọn sai gid, hai lượt chạy đồng thời và mất phản hồi sau khi Sheet đã ghi. Nếu quyền ghi chưa đủ, giữ CSV và báo lý do cụ thể. Các tab sale chỉ nhận lead theo điều kiện nghiệm thu trong bản giao crawl.

## 4. Phân quyền vận hành

Sau khi ba phần trên ổn định, phân quyền dựa trên khả năng hiện có của panel. Sale chỉ xem lead thuộc phạm vi mình. Người vận hành xem trạng thái và chạy hoặc dừng job được giao. Quản trị viên thay đổi phân công acc và duyệt nhóm. Kiểm tra quyền ở phía máy chủ. [Tài liệu phân quyền GenLogin](https://docs.genlogin.com/group-profiles/share-profile)

## Trình tự triển khai và bàn giao

1. Nếu đang làm đợt cải thiện bình luận, theo thứ tự ở mục Đọc trước khi triển khai. Với đợt mở rộng toàn tool, chụp trạng thái slot, job và bản mã nguồn rồi làm mục 1 trước. Kiểm thử với worker giả lập hoặc chế độ chạy thử trước khi chuyển bản đang chạy.
2. Triển khai mục 2 và 3 theo từng thay đổi có thể hoàn tác. Chạy thử trên danh sách nhóm Đức–Phần Lan đã duyệt và riêng tab pilot. Follow tự động nằm ngoài đợt này.
3. Đồng bộ Windows và WSL. Chỉ thay tiến trình Autopilot khi đã xác nhận không có worker đang giữ phiên cần hoàn tất. Sau chuyển bản, xác minh chỉ có một Autopilot loop, các slot hiển thị đúng và phiên đã chạy có trạng thái rõ.
4. Bàn giao tệp đã sửa, kết quả kiểm thử, sai khác giữa ca giả lập và ca chạy thật, lỗi còn mở, thư mục sao lưu và cách hoàn tác. Đưa chức năng vào vận hành theo kết quả nghiệm thu của từng mục.

**Giới hạn khảo sát:** Các mẫu quản lý của GenLogin lấy từ tài liệu công khai chính thức. Bản ứng dụng GenLogin cài trên máy chưa được xác minh trực tiếp.

## 5. Giữ chất lượng bình luận HeyBay khi thay model AI

### 5.1. Phạm vi và hiện trạng

Một bình luận đạt chuẩn trả lời đúng chi tiết người đăng đang hỏi, dùng giọng ngắn gọn và giới thiệu rõ mình thuộc HeyBay khi dịch vụ có thể giúp. Phạm vi đầu tiên là Nion và acc04, dùng kho bài đã lưu theo phần bàn giao mới nhất. Áp dụng chung quy tắc tag, hotline và xác nhận gửi cho phản hồi nhóm HeyBay trong Inbox Hub. Đánh giá riêng phản hồi theo hội thoại nếu thay model của Inbox Hub.

Lúc rà, Gemini Flash-Lite chấm bài, Claude Haiku viết và ngưỡng cấu hình là 50. Tên Gemini được cố định trong mã. Cấu hình Claude có thể bị biến môi trường ghi đè, còn tên model adapter Claude trả về hiện là tên đã yêu cầu. Trước khi sửa, chụp cấu hình thực tế rồi đối chiếu bản Windows và WSL. [Chấm và viết](marketing-suite-local/marketing-suite/smart_commenter.py) · [Điều phối Nion](marketing-suite-local/marketing-suite/heybay_autopilot.py) · [Inbox Hub](marketing-suite-local/marketing-suite/inbox_hub.py)

### 5.2. Chuẩn nội dung và cấu hình model

- **Đổi từng vai trò.** Tách cấu hình model chấm và model viết tại điểm vào hiện có. Lưu provider, model yêu cầu, phiên bản prompt, tham số sinh và timeout. Ghim cấu hình cho cả lượt. Ghi tên model thực tế nếu provider trả về. Nếu không xác định được bản model đang phục vụ, giữ ứng viên ở chế độ thử. Khi di trú, lấy cấu hình hữu hiệu trước đó làm mặc định.
- **Kiểm tra kết quả chấm.** Bắt buộc có điểm 0–100, quyết định, loại tình huống, lý do và đoạn trích nguyên văn trong bài. Thiếu bằng chứng, sai kiểu dữ liệu hoặc mâu thuẫn giữa điểm và quyết định thì đưa vào hàng chờ rà. Lỗi gọi model phải có trạng thái riêng. Bài viết và lịch sử bình luận chỉ được đọc như dữ liệu tham khảo.
- **Giữ ngưỡng 50 trên thang nghiệp vụ HeyBay.** Điểm thô của hai model có thể chênh nhau. Trên tập hiệu chỉnh, tìm ngưỡng điểm thô sao cho ít nhất 90% bài được duyệt thực sự phù hợp, rồi chọn ngưỡng cho độ bao phủ cao nhất. Nếu hai ngưỡng bằng nhau về độ bao phủ, chọn ngưỡng cao hơn. Khóa ngưỡng trước khi chạy tập nghiệm thu. Lưu điểm thô và ngưỡng để đối chiếu. Nếu chưa tìm được ngưỡng đạt yêu cầu, giữ model chấm cũ.
- **Giữ một chuẩn viết.** Viết 1–2 câu, trả lời một chi tiết thật trước. Hỏi thêm nếu thiếu dữ kiện. Chỉ nhắc @HeyBay khi có nhu cầu vé hoặc chuyến bay mà HeyBay có thể giúp. Giới thiệu minh bạch, ví dụ “Mình bên @HeyBay”. Nếu chưa có căn cứ cho giá, hành lý hoặc điều kiện đổi vé, hướng dẫn cách kiểm tra hoặc xin thêm dữ kiện. Bản nháp bịa trải nghiệm, hứa giá, nói đã inbox khi chưa gửi, sai thương hiệu hoặc lộ thông tin của khách cần bị loại hoặc đưa rà.
- **Hậu kiểm độc lập.** Tách quy tắc có thể kiểm tự động như link công khai, số do model sinh và trùng đích khỏi phần cần người đọc như tính hữu ích và câu chữ gượng gạo. Tối đa một lần viết lại cho lỗi có thể sửa. Bản viết lại đi qua cùng bộ lọc.

### 5.3. Tag, quyền nhóm và xác nhận gửi

| Tình huống | Hành vi |
|---|---|
| Facebook gợi ý đúng Fanpage | Chọn đúng trang, đọc lại đủ câu trong ô soạn rồi mới bấm gửi một lần. |
| Không tag được và nhóm cho phép số liên hệ | Lớp gửi thay tag bằng **HeyBay (0365 036 006)**. Dùng cùng một cấu hình số cho Nion và Inbox Hub. |
| Nhóm cấm số hoặc chưa rõ quy định | Giữ phần tư vấn, bỏ phần liên hệ. Nếu câu không còn trọn ý, đưa lại khâu soạn. Link Zalo dùng riêng khi phù hợp. [Zalo HeyBay](https://zalo.me/3974563865601345563) |
| Nhóm yêu cầu tham gia hoặc bài đã khóa bình luận | Dùng hàng chờ ở mục 2. Sau khi đủ quyền, kiểm lại bài và bản nháp trước khi gửi. |
| Sau khi gửi chỉ thấy tag hoặc mất kết nối | Ghi **Chưa xác minh**. Đối chiếu đúng acc, bài hoặc bình luận mẹ và toàn bộ nội dung trước khi ghi **Đã gửi**. Chuyển ca chưa rõ cho người vận hành kiểm tra. |

Dùng khóa chống gửi trùng theo đích trong mục 5.6. Dùng khóa phiên theo acc riêng để tránh hai worker cùng mở một hồ sơ. Giữ dấu vết lần gửi trước khi bấm. Worker dừng hoặc timeout sau lúc bấm thì đọc lại kết quả, không tự gửi lại. Chạy thử model chỉ tạo bản nháp riêng. Đường chạy này không được gọi hàm gửi, ghi lịch sử đã gửi hay cập nhật Sheet.

### 5.4. Kiểm thử trước khi đổi model

1. **Chuẩn bị mẫu và nhãn.** Tập hiệu chỉnh có 40 bài. Tập nghiệm thu cố định có 120 bài đã bỏ thông tin cá nhân, gồm 60 bài nên trả lời và 60 bài nên bỏ hoặc đưa rà. Có đủ ca hỏi vé, hành lý, nối chuyến, đổi vé, khách đoàn, chúc mừng, rao bán, ngoài chủ đề, thiếu dữ kiện và bài chứa chỉ dẫn giả cho AI. Giữ bài cùng hội thoại hoặc cùng mẫu đăng trong một tập. Gắn nhãn trước khi xem kết quả. Nếu dùng tập nghiệm thu để chỉnh prompt hoặc ngưỡng, thay tập trước lần nghiệm thu kế.
2. **So công bằng.** Đổi model chấm thì giữ model viết và chạy cùng 120 bài. Đổi model viết thì đưa cả hai model cùng 60 bài nên trả lời, cùng dữ kiện và cùng chuẩn. Người chấm xem bản nháp đã trộn thứ tự, không thấy tên model. Nhờ người thứ hai rà các ca bất đồng hoặc lỗi nghiêm trọng. Nếu cuối cùng đổi cả hai model, phải có thêm lượt kiểm thử đầu-cuối. Tính bản rỗng, lỗi và từ chối vào số ca được giao.
3. **Kiểm thử đường gửi riêng.** Dùng tối thiểu 24 ca giả lập, có ca chỉ đăng được tag, sai bình luận mẹ, tag nhầm, nhóm cấm số, chờ duyệt, bài khóa, mất phiên, hai worker cùng đích và timeout sau lúc bấm. Đo lỗi theo nhóm tình huống và ghi cả tử số, mẫu số.

| Hạng mục | Điều kiện bật thử |
|---|---|
| Chấm bài | Ít nhất **90% bài được duyệt là đúng**. Tìm được ít nhất **80% bài thật sự nên trả lời**. Mỗi tỷ lệ giảm tối đa **5 điểm phần trăm** so với model cũ. |
| Viết | Ít nhất **90%** trong 60 ca đạt cả bốn tiêu chí gồm đúng bài, hữu ích, tự nhiên và giới thiệu minh bạch nếu có. Tỷ lệ đạt giảm tối đa **5 điểm phần trăm**. |
| Lỗi nghiêm trọng | **0 ca** bịa giá, ưu đãi, cam kết hoặc trải nghiệm, nói đã inbox sai, vi phạm quyền nhóm, gửi nhầm, gửi trùng hoặc ghi đã gửi khi Facebook chưa xác nhận. |
| Hiệu năng | Báo cáo độ trễ P95, lỗi kỹ thuật và chi phí trên 100 bản nháp đạt. Mặc định chi phí và P95 không vượt **120%** mức cũ, đo cùng kịch bản. Nếu thiếu số chi phí, ghi quyết định chấp nhận ngân sách trước khi bật. |

### 5.5. Bật thử, quay lui và bàn giao

1. **Thực hiện theo thứ tự.** Chụp cấu hình đang chạy, tách vai trò model và thêm chế độ nháp. Hoàn thiện quy tắc gửi ở mục 5.3 và khóa phiên ở mục 1 nếu các luồng còn tranh cùng acc. Sau đó chạy kiểm thử và xuất báo cáo so sánh. Giữ cấu hình cũ đến khi đạt các điều kiện ở trên.
2. **Thử trên dữ liệu mới.** Chạy ứng viên chỉ tạo nháp trên tối thiểu 30 bài mới. Chỉ luồng cũ tiếp tục gửi theo cấu hình đang chạy. Rà tất cả ca hai model bất đồng và ca nhắc giá, hành lý, hotline hoặc thương hiệu. Khi đạt, bật một slot HeyBay hiện có và duyệt tay 20 bản đầu. Nếu số mẫu còn thiếu, tiếp tục ở chế độ thử.
3. **Dừng có kiểm soát.** Một lỗi nghiêm trọng thì dừng bản mới ngay. Nếu tỷ lệ nháp đạt dưới 90% trong cửa sổ có 20 ca đã rà, quay về cấu hình model và prompt cũ. Ba lỗi gọi model liên tiếp thì tạm dừng vai trò lỗi và giữ bài chờ. Chỉ dùng model dự phòng đã qua cùng quy trình. Giữ sổ chống trùng và tiếp tục đối chiếu các lượt đã bấm gửi khi quay lui.
4. **Bàn giao cho người vận hành.** Gửi bảng trước–sau, số ca và lỗi theo nhóm, chi phí, độ trễ, cấu hình đang bật, đường dẫn sao lưu và thao tác quay lui đã thử. Xác minh Windows và WSL khớp. Trạng thái cần phân biệt **bài không phù hợp**, **lỗi model**, **bản nháp bị loại**, **thiếu quyền nhóm** và **chưa xác minh gửi**.

**Nghiệm thu cuối:** Người vận hành đổi riêng được model chấm hoặc model viết, so được chất lượng với mốc cũ và có thể quay lui mà không gửi lại bình luận đang chờ xác minh.

### 5.6. Chống gửi trùng giữa các acc và giữ lịch sử đúng

Trước khi chuyển sang kho cố định, luồng Nion có hai đường vào gồm quét trực tiếp và dùng bài Post Hunter đã lưu. Bản hiện hành chỉ lập lượt bình luận từ kho cố định. Hàm viết cũng có tùy chọn ghi lịch sử khi mới tạo bản nháp. Trước khi thay model, lần theo các điểm gọi và tách hẳn lịch sử bản nháp khỏi lịch sử Facebook xác nhận đã gửi. [Điểm tạo bản nháp](marketing-suite-local/marketing-suite/smart_commenter.py) · [Điều phối Nion](marketing-suite-local/marketing-suite/heybay_autopilot.py) · [Phản hồi nhóm](marketing-suite-local/marketing-suite/inbox_hub.py)

- **Giữ quyền xử lý theo đích, trước khi mở ô soạn.** Với bình luận cấp bài, khóa theo thương hiệu và ID bài chuẩn hóa. Với trả lời, khóa theo thương hiệu, ID bài và ID bình luận mẹ. Mã acc dùng để ghi người thực hiện và khóa phiên ở mục 1. Cách này ngăn hai acc HeyBay bình luận tự động vào cùng bài, kể cả khi bài xuất hiện ở hai nguồn. Hai bình luận mẹ khác nhau vẫn có thể được trả lời riêng.
- **Lưu trạng thái qua lần khởi động lại.** Dùng sổ trạng thái hiện có nếu ghi nguyên tử được. Ghi `đang xử lý` trước khi mở ô soạn và `chờ xác minh` ngay trước lúc bấm gửi. Chỉ bỏ giữ chỗ tự động nếu có bằng chứng worker chưa bấm gửi. Nếu mất kết nối, timeout hoặc worker chết quanh lúc bấm, giữ trạng thái chờ xác minh. Khi người vận hành xác nhận chưa có bình luận, cho mở lại có ghi người xác nhận và lý do. Nếu chỉ có tag hoặc mất một phần câu, để người vận hành xử lý bình luận đã xuất hiện.
- **Bằng chứng gửi phải mới và đúng đích.** So trước và sau khi gửi. Đối chiếu đúng acc, bài hoặc bình luận mẹ và toàn bộ câu thực tế sau khi thay tag hoặc hotline. Dùng ID hoặc permalink phản hồi mới nếu Facebook trả về. Câu trùng đã tồn tại từ trước, ô soạn trống, thông báo chung và chỉ thấy tag đều không đủ để báo thành công.
- **Số hiển thị phải khớp lịch sử.** Dashboard và Sheet tách riêng số nháp, số đã thử gửi, số xác minh đủ câu và số chờ đối chiếu. Chỉ dòng xác minh đủ câu mới vào lịch sử đã gửi. Chạy nháp hoặc đánh giá model không được cập nhật sổ đã gửi, số liệu gửi hoặc trạng thái đã đọc của bài.
- **Ca bắt buộc trước khi bật.** Hai acc nhận cùng bài qua URL khác định dạng chỉ có một acc được giữ chỗ. Nion và Inbox Hub phản hồi cùng bình luận mẹ chỉ có một lần bấm. Mất mạng sau khi Facebook ghi thành công không tạo bản thứ hai. Có sẵn câu giống hệt từ trước không được tính là lượt gửi mới. Khởi động lại vẫn còn trạng thái cần đối chiếu.

### 5.7. Phát hiện model lệch ở nhóm nhỏ và theo dõi sau khi bật

- **Báo cáo theo nhóm ca.** Chốt trước các nhóm cần bảo vệ gồm hỏi vé hoặc đổi vé, bình luận HeyBay minh bạch, bài ngoài chủ đề và bài chứa chỉ dẫn chèn. Báo số đạt trên số đã thử, kèm lỗi cụ thể và chênh lệch so với bản cũ trên cùng một bài. Chỉ số trung bình đạt nhưng một nhóm trọng yếu có lỗi nghiêm trọng thì dừng ở chế độ nháp.
- **Lặp lại khi kết quả sát ngưỡng.** Nếu chỉ đổi kết quả của một ca là đủ để đảo kết luận đạt hoặc chưa đạt, kiểm tra thêm **20 ca mới** thuộc nhóm đang phân vân. Giữ nguyên model, prompt và ngưỡng. Áp dụng lại tiêu chí mục 5.4 trên mẫu gộp, ghi rõ số mẫu trước và sau. Không coi mẫu nhỏ là bảo đảm chất lượng lâu dài.
- **Tách lỗi trước khi quay lui.** Bản nháp sai nội dung hoặc lỗi gọi AI liên tiếp thì tạm dừng ứng viên và quay về cấu hình đã kiểm chứng. Lỗi sai đích, thiếu quyền hoặc chỉ gửi được tag thì dừng đường gửi bị ảnh hưởng, giữ các bản nháp và các lượt chờ xác minh. Đổi model không được dùng để mở lại đường gửi đang lỗi.
- **Tổng kết đợt thử bằng số liệu thật.** Ghi riêng kết quả kiểm thử giả lập, đánh giá bản nháp và phản hồi Facebook đã xác minh. Hết đợt mà chưa có đủ 20 bản duyệt hoặc chưa xử lý xong ca chờ xác minh thì giữ nguyên phạm vi thử. Chỉ mở rộng sau khi đạt tiêu chí. Lưu cấu hình quay lui cùng báo cáo kết quả để người vận hành có thể dùng ngay.

### 5.8. Đặc tả triển khai và ca nghiệm thu bắt buộc

**Lỗi cần sửa trước khi đổi model.** Mã nguồn `warm-engage` tạo đoạn dò tối đa 20 ký tự và kiểm tra đoạn đó có xuất hiện sau tải lại. Autopilot có chỗ dùng trạng thái chung và chữ “tải lại trang” trong ghi chú để đưa bản ghi vào lịch sử LIVE. Inbox Hub đã so đủ câu nhưng trạng thái `unverified` có thể chỉ được trả về cho bên gọi. Cần kiểm tra bản chạy có khớp nguồn hiện tại trước khi lấy kết quả làm mốc. [Đường gửi Rust](marketing-suite-local/src/warm-engage-src/src/main.rs#L731) · [Xuất lịch sử](marketing-suite-local/marketing-suite/heybay_autopilot.py#L2353) · [Xác nhận Inbox Hub](marketing-suite-local/marketing-suite/inbox_hub.py#L1740)

#### Gói A. Kết quả gửi dùng chung

1. **Chọn một nơi lưu kết quả dùng chung cho tiến trình Python và Rust trong WSL.** Tái sử dụng sổ hiện có nếu hỗ trợ giữ chỗ nguyên tử qua nhiều tiến trình. Nếu chưa có, dùng tệp trạng thái theo đích trên ổ Linux của WSL. Dùng khóa hệ điều hành cho lần đọc và chuyển trạng thái, rồi thay tệp nguyên tử. Bản Windows chỉ đọc báo cáo đồng bộ. Mỗi lần xử lý có mã lượt riêng. Kết quả đến trễ từ lượt cũ chỉ được ghi khi mã lượt còn khớp.
2. **Ghi đủ dữ kiện để kiểm tra.** Mỗi bản ghi lưu ID bài, ID bình luận mẹ nếu có, thương hiệu, acc hoặc ID tác giả đã xác minh, mã lượt, thời điểm, kết quả và lý do. Lưu ID phản hồi mới khi Facebook cung cấp. Lưu chuỗi văn bản thực tế để đối chiếu trong nơi đã được phân quyền. Log chung chỉ có mã, trạng thái và lý do ngắn. Xuất JSON, CSV và Sheet từ kết quả có cấu trúc. Dòng lịch sử cũ giữ nguyên nguồn và không nâng lên trạng thái mới nếu thiếu bằng chứng.
3. **Dùng đúng ba thời điểm.** Trước khi bấm, kiểm tra văn bản đầy đủ trong đúng ô soạn và quyền nhóm. Ngay trước lúc bấm, ghi trạng thái chờ xác minh. Sau đó chỉ đánh dấu đã gửi khi thấy câu mới, đủ nội dung, đúng người gửi và đúng đích. Có thể chuẩn hóa dấu cách, xuống dòng và ký tự ẩn. Nếu đã xác minh đúng Page của thẻ, chấp nhận tên hiển thị của thẻ khi đối chiếu. Một đoạn trùng đầu câu không đủ.
4. **Tách trạng thái cuối.** Có bằng chứng chưa bấm thì cho xử lý lại khi đủ điều kiện. Facebook báo chờ duyệt bình luận thì tiếp tục đối chiếu bình luận đó. Facebook báo chặn hoặc bài khóa thì ghi lý do riêng. Không chứng minh được kết quả sau lúc bấm thì giữ **Chưa xác minh** qua khởi động lại và chỉ cho mở lại bằng thao tác có lưu vết. Người vận hành có thể bấm mở link gốc để xử lý.

| Ca kiểm thử | Kết quả cần thấy |
|---|---|
| Mất nửa sau câu, chỉ hiện tag hoặc một acc khác có câu trùng 20 ký tự đầu | Không ghi **Đã gửi** và không xuất vào Sheet. |
| Có cùng câu từ trước, hoặc thấy đúng câu dưới bình luận mẹ khác | Không tính là lượt gửi mới. |
| Hai acc nhận cùng bài qua hai link khác nhau, hoặc Inbox Hub quét lại sau khi worker dừng | Tối đa một lượt có quyền bấm gửi. Sau khởi động lại, lượt chưa rõ vẫn chờ đối chiếu. |
| Nhóm cho xem nhưng yêu cầu gia nhập, hoặc bình luận đang chờ quản trị viên duyệt | Cần tham gia nhóm và chờ duyệt bình luận là hai trạng thái riêng. Cả hai chưa được tính là đã gửi. |
| Tag thất bại, nhóm cho phép số và tool chèn đúng số HeyBay | Kiểm tra câu đã đổi thực tế. Chỉ ghi thành công sau khi xác minh toàn bộ câu. |
| Xác minh thành công nhưng mất kết nối khi cập nhật báo cáo | Chạy lại chỉ bổ sung dòng báo cáo còn thiếu, không đăng lại. |

#### Gói B. Chất lượng nội dung ngoài điểm số

- **Phân biệt ba kiểu trả lời trong bộ mẫu.** Trả lời được ngay khi có đủ dữ kiện, hỏi đúng một dữ kiện còn thiếu, hoặc để người vận hành rà khi nhu cầu hoặc quyền nhóm chưa rõ. Ví dụ khách chỉ hỏi “Lufthansa được mấy ký” thì hỏi chặng và hạng vé, không đoán số kg. Người đăng chỉ chia sẻ kinh nghiệm du học thì góp ý đúng chủ đề, không tự chèn lời mời mua vé.
- **Giữ cùng dữ liệu khi so model.** Cố định bài đã bỏ thông tin riêng, mức chi tiết về vé, phiên bản prompt và lịch sử tham khảo cho cả hai model. Bài duyệt bởi model A nhưng bị model B bỏ phải có lý do riêng trong báo cáo. Nếu hai model cùng thông qua một lời khẳng định sai, đánh dấu cả hai lỗi. Chấm theo dữ kiện được phép dùng, không lấy bản cũ làm đáp án mặc định.
- **Đo riêng lỗi AI và lỗi gửi.** Mỗi model đưa ra quyết định và nội dung. Bộ giả lập Facebook kiểm tra ô soạn, quyền nhóm và xác minh kết quả với cùng một bản nháp. Chốt Gói A trước khi thử gửi thật bằng model mới. Nếu chưa đủ mẫu hoặc chưa tái hiện được các ca quan trọng, bàn giao ở chế độ nháp.
