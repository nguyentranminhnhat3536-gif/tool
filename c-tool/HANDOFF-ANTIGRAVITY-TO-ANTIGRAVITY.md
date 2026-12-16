# Bàn giao Antigravity — Marketing Suite HeyBay

**Ngày chuẩn bị:** 05/12/2026 (giờ Việt Nam)  
**Nguòi nhận việc:** Antigravity  
**Nguòi chủ đề:** Marketing HeyBay (bàn giao theo tài liệu `HANDOFF-ANTIGRAVITY-MARKETING-SUITE-2026-12-05.md`, `plan.md`, `HANDOFF-ANTIGRAVITY-HEYBAY-CRAWL.md`, `MARKETING-SUITE-SPEC.md`)  
**Thư mục mã nguồn:** `C:\TOOL\marketing-suite-local\marketing-suite` (Windows), bản chạy `/home/ethan/marketing-suite` (WSL Ubuntu)

---

## 1. Phạm vi bàn giao

Antigravity tiếp tục cải thiện Marketing Suite theo ba nhóm ưu tiên:

- **P0 — Tin cậy (làm trước, thay đổi nhỏ có thể quay lui):** mục 1–5 của backlog.
- **P1 — Chất lượng dữ liệu và vận hành:** mục 6–11.
- **P2 — UX và triển khai:** mục 12–14.

Mỗi thay đổi phải đi kèm: tệp đã sửa, kết quả kiểm thử, sai khác giữa ca giả lập và ca chạy thật, lỗi còn mở, thư mục sao lưu, cách hoàn tác.

Nghiệm thu cuối mỗi đợt do người vận hành xác nhận trên bảng chạy thật trước khi mở rộng sang đợt kế tiếp.

---

## 2. Ranh giới — KHÔNG được làm

Dưới đây là ranh giới đã chốt trước, Antigravity **không được triển khai**:

| Không được làm | Lý do |
|----------------|-------|
| Cho acc cá nhân tự đăng bài lên trang cá nhân theo điều phối | Tạo hành vi chéo (astroturfing / coordinated inauthentic behavior), vi phạm chính sách nền tảng xã hội. |
| Tự tạo cuộc hội thoại giữa 2–3 acc mình kiểm soát để "thu hút sự chú ý" | Tương tự trên, là hành vi inauthentic, dễ bị Meta chặn acc và Fanpage. |
| Xây dựng trên multi-account / scraping modules (acc-manager fingerprint + per-account proxy, auto-share spintax, scrape số khách) | Ràng buộc đã chốt: chỉ dùng acc thực tế đã công khai, không xây trên các module này. |

**Định hướng thay thế hợp pháp:** Đăng từ **Fanpage HeyBay** qua Meta Graph API (đã kết nối, 4 bản nháp `HB-PAGE-GIOBAY`, `HB-PAGE-DOIVE`, `HB-PAGE-GIADINH`, `HB-PAGE-FAQ` đã có trong Nuôi Fanpage). Tương tác thật từ **Inbox Hub** (Graph API, quét mỗi 3 phút), sale trả lời từ inbox. Không tạo hội thoại giả, không điều phối nhiều acc ẩn danh.

---

## 3. Tài khoản, phân hệ và Sheet tham khảo

| Thành phần | Chi tiết |
|------------|----------|
| Acc bình luận | `acc02`, `acc04` (luân phiên dùng `data/heybay-saved-posts.jsonl`) |
| Acc share HeyBay | `acc30` |
| Tab bình luận thực tế (Sheet) | `gid=1553952017` |
| Tab kho link bình luận | `gid=663471510` |
| Tab share HeyBay đã xác minh | `gid=464956253` |
| Tab PILOT LEAD THEO TUYẾN | `gid=203047243` |
| Trạng thái acc (04/12) | 6 acc active, 1 acc mới; sổ chặn: `acc11`, `acc22`, `acc29` |
| Quyền nhóm | `acc02` và `acc04` mỗi acc có 8 nhóm có thể bình luận |
| Sổ chia sẻ theo cụm | 5 chờ duyệt, 7 chưa xác minh, 2 lỗi, 1 bị giới hạn (chưa có lượt đã đăng xác minh) |
| Lịch sử bình luận 04/12 | 11 dòng ghi chú tag xanh, cần mở Facebook kiểm tra tag bấm được dẫn đúng Page |
| Hotline | `0365 036 006` chỉ dùng khi nhóm cho phép, không tính vào ca nghiệm thu tag |
| Test baseline (đã chạy) | nuoi-fanpage 22 đạt; marketing-suite 70 + 25 đạt; ai-pool 3 đạt |

---

## 4. Mốc thực hiện

| Ngày | Việc cần hoàn tất | Bằng chứng bàn giao |
|------|-------------------|---------------------|
| **Thứ Sáu 05/12** | Rà từng acc theo vai trò. Lập danh sách nhóm đúng tuyến cho hai acc bình luận (`acc02`, `acc04`) và nhóm đúng thương hiệu cho hai acc share. Kiểm tra quyền đọc, bình luận, chia sẻ bằng đúng acc phụ trách. | Danh sách acc và nhóm với trạng thái thực tế. Ghi acc cần đăng nhập lại, đang checkpoint, hoặc đã xác nhận bị vô hiệu hóa. |
| **Thứ Bảy 06/12 – Chủ Nhật 06/12** | Dùng luồng mục 2 để gửi yêu cầu tham gia cho mỗi cặp acc × nhóm đã duyệt và còn thiếu quyền. Nhóm có câu hỏi xét duyệt chuyển người phụ trách trả lời. Ưu tiên sẵn một nhóm HeyBay phù hợp đã có quyền chia sẻ và một bài phù hợp có thể tag Page. | Danh sách theo acc × nhóm: **Có quyền**, **Đã gửi yêu cầu**, **Chờ duyệt**, hoặc **Cần xử lý**. Một yêu cầu đã gửi chưa đủ để đánh dấu có quyền. |
| **Thứ Hai 07/12** | Nghiệm thu: ít nhất **1 bài chia sẻ HeyBay đã hiển thị** trong nhóm đúng chủ đề và **1 bình luận có đủ câu, kèm tag bấm được đến đúng Page HeyBay**. Dùng bài và nhóm được phép, theo đúng vai trò đã phân. Giữ Green Power trong luồng riêng. | Hai link trực tiếp, thời điểm, tên acc, ảnh đối chiếu sau khi tải lại. Nếu FB chưa cho xem, ghi **Chờ duyệt**, **Chưa xác minh**, hoặc lý do cụ thể. |

---

## 5. Checklist chi tiết theo nhóm

### P0 — Tin cậy (mục 1–5)

**1. Trạng thái job bền qua restart và cập nhật đồng thời**
- Áp dụng đường ghi nguyên tử cho mỗi tệp (tạo file tạm rồi đổi tên), tái sử dụng cách ghi tại `ext_bridge.rs`.
- Giữ bản hợp lệ cuối, trả lỗi ghi có tên phân hệ, lưu trạng thái xác minh nếu worker đã thực hiện thao tác ngoài hệ thống.
- Xác định bên sở hữu từng tệp để tránh hai bên ghi đè.
- **Đạt khi:** Khởi động lại giữa các bước ghi vẫn đọc được phiên bản hợp lệ. Hai job hoàn tất đồng thời giữ đủ kết quả. Lỗi đĩa hiện rõ và job cần hậu kiểm được giữ lại.

**2. Bảo vệ cấu hình và dữ liệu nhạy cảm trên máy**
- Trong bản vận hành, xác thực mặc định **chặn** nếu cấu hình thiếu hoặc lỗi (không cho qua nếu token rỗng).
- Kiểm tra quyền thư mục dữ liệu, SQLite, file WAL, bản sao và tệp Telegram ở Windows.
- Chỉ dùng dữ liệu đã che trong test. Tách secrets khỏi mã, export, ảnh chụp và bản sao bàn giao.
- **Đạt khi:** Thiếu token làm panel từ chối yêu cầu cần xác thực. Dữ liệu nhạy cảm chỉ đọc được bởi tài khoản chạy dịch vụ hoặc người được cấp quyền. Marker giả không xuất hiện trong log, CSV hoặc Telegram.

**3. Tách nhịp dịch vụ khỏi tình trạng từng job**
- Giữ nhịp tiến trình riêng. Mỗi luồng ghi `last_attempt_at`, `last_ok_at`, kết quả và lý do `waiting`, `paused`, `blocked`, `unreachable` hoặc `failed`.
- Trong giờ nghỉ dùng `paused`. Nếu dữ liệu điều phối thiếu, giữ snapshot gần nhất có giờ và hoãn tác vụ phụ thuộc.
- **Đạt khi:** Dashboard và Telegram cùng hiển thị chính xác thời điểm và nguyên nhân. Mỗi lượt chạy có kết quả có thể truy vết.

**4. Đối soát Google Sheet đúng workbook, đúng tab, đúng lần ghi**
- Lập bảng đích cho lead, bình luận đã xác minh, kho bài, share đã xác minh và dashboard từ cấu hình thực tế.
- Cho mỗi tab một đường ghi có trách nhiệm. Dùng kiểm tra gid, header và đọc đối soát theo mã dòng.
- Nếu remote đã ghi mà phản hồi mất, đọc lại trước khi quyết định gửi lại. Áp dụng tương tự cho Sheet đăng ký ở module Web.
- **Đạt khi:** Tab đổi tên vẫn ghi đúng gid. Chọn sai gid hoặc đổi schema thì từ chối có lý do. Hai lần cùng bản ghi hoặc timeout sau ghi chỉ tạo một dòng. Ô công thức và phần dashboard ngoài vùng append giữ nguyên trong bản Sheet test. Báo trạng thái từng tab độc lập.

**5. Một định nghĩa về share và bình luận thành công**
- Share có 4 trường tách biệt: trạng thái, link bài gốc, link bài trong nhóm, thời điểm xác minh.
- Bình luận dùng sổ `comment_delivery_ledger.py` cho trạng thái và bằng chứng. Tag xác minh và phương án dự phòng có cột riêng.
- Dữ liệu lịch sử thiếu bằng chứng đưa vào danh sách cần đối soát.
- **Đạt khi:** Bài chờ duyệt, bài nguồn Reel và trạng thái không rõ không tăng KPI đã xác minh. Link minh chứng trong báo cáo trỏ đúng bài nhóm. Upload timeout không dẫn tới đăng lại. Panel, CSV, Sheet và Telegram cho cùng số theo cùng kỳ và cùng nguồn.

### P1 — Chất lượng dữ liệu và vận hành (mục 6–11)

**6. Facebook, Web, danh bạ và lead theo chuyên môn sale**
- Lấy tập mẫu đã ẩn danh từ nguồn được phép, cân bằng theo Đức, Phần Lan, hãng bay và ngôn ngữ.
- Sale đánh dấu nhu cầu thật, tuyến, người phụ trách và lý do loại. Đo từng bước từ dữ liệu nhập đến lead được nhận.
- Gộp định danh bài, miền doanh nghiệp và danh sách khách đã làm việc. Lưu nguồn và thời điểm thu được của từng lead.
- **Đạt khi:** Ca hãng không kèm nhu cầu, bài quảng cáo, bài trùng từ hai nguồn, khách đã có và bài nhiều tuyến cho kết quả mong muốn. Pilot có bảng chất lượng, lý do loại và kết quả sale xác nhận trước khi mở rộng.

**7. Tìm nhóm và quản lý quyền nhóm**
- Chuẩn hóa danh mục theo ID hoặc URL, quốc gia, ngôn ngữ, chủ đề, thị trường sale, nguồn và lần kiểm tra cuối.
- Nhóm quốc tế chọn theo mức liên quan, quy định nhóm và chất lượng thảo luận. Cập nhật quyền từ thao tác hợp lệ của người phụ trách.
- Chỉ dùng bài có quyền truy cập và giữ số mẫu thành viên ở mức tổng hợp phục vụ đánh giá nhóm.
- **Đạt khi:** Hai URL của cùng nhóm gộp được. Nhóm đổi tên vẫn giữ lịch sử. Nhóm chờ duyệt khác nhóm được phép và bảng chỉ báo quyền có giờ kiểm tra.

**8. Kho bài bình luận, chất lượng AI và duyệt nội dung**
- Hiển thị lý do bài đủ hoặc thiếu điều kiện và hiển thị khâu đọc bài tách khâu viết nháp.
- Giữ Gemini đọc và Claude viết theo cấu hình đã duyệt. Dùng mẫu đã ẩn danh để kiểm tra chất lượng khi đổi model.
- Mốc 50 dùng làm chỉ báo xét bài theo yêu cầu trước; các điều kiện liên quan, có quyền và chống trùng kiểm tra riêng.
- Cho người phụ trách xem nháp, nhận diện thương hiệu rõ và chủ động xác nhận nội dung.
- **Đạt khi:** Chạy lại cùng đích giữa hai tài khoản chỉ có một việc. Nội dung chưa xác minh không lên Sheet thành công. Ca thiếu tag, sai đích và lỗi model không bị chuyển thành đã gửi. Không còn trường hợp bảng chờ im lặng mà người vận hành không biết lý do.

**9. Share theo cụm, seeding và nội dung Fanpage**
- Hiển thị quyết định vì sao Reel vào hoặc rớt một cụm, các nhóm đi kèm và bản xem trước caption theo cụm.
- Khóa nội dung đã duyệt theo phiên bản. So trùng theo thương hiệu, bài gốc và nhóm. Dùng một lịch Fanpage cho những bài Page đã duyệt.
- Theo dõi riêng phần tiếp nhận của nhóm và link thật sau khi xuất hiện.
- **Đạt khi:** Reel cho doanh nghiệp hoặc chủ đề thuế vào đúng cụm, giữ caption có nội dung phù hợp. Hai thương hiệu đi theo danh mục và quyền riêng. Lịch Fanpage hoạt động sau restart. Bản chờ nhóm duyệt tự hiện ở hàng cần đối soát, tránh đăng lặp.

**10. Hộp thư hợp nhất, tài khoản, proxy và tình trạng phiên**
- Tạo một bảng điều hành sáu slot từ `profile_session_lock.py`: có mốc xác minh, khóa đang dùng, điều kiện cần người quản lý và đường mở phiên đúng tài khoản.
- Gom quyền của Inbox theo nguồn và thương hiệu, có nháp và hàng chờ bàn giao cho sale. Mask dữ liệu cá nhân xuyên suốt màn hình và bản xuất.
- Giữ hồ sơ phiên khi cách ly để người có quyền quyết định xử lý.
- **Đạt khi:** Hai tác vụ dùng cùng hồ sơ chỉ một tác vụ tiếp tục. Phiên hết hạn có thông báo phù hợp. Hội thoại cùng tên khác thương hiệu vẫn giữ đúng người gửi và luồng trả lời. Nội dung nhạy cảm chỉ thấy ở đúng vai trò.

**11. Claude Code, báo cáo Telegram 16:00 và soạn bài cá nhân**
- Tách tiêu đề kỳ, số ngày lịch và tình trạng hiện tại. Đưa báo cáo có số cố định ra trước, Claude nhận dữ liệu tối thiểu để viết nhận xét. Tạo báo cáo số liệu ngay cả khi model lỗi.
- Lưu receipt cho từng kỳ, cho phép đối soát lần gửi chưa rõ và hiển thị kỳ bỏ lỡ do máy offline. Dùng chung lịch hiện tại.
- Nhánh cá nhân đề xuất nội dung linh hoạt, mở đầu rõ và dùng nguồn sự kiện cá nhân khi chủ tài khoản cung cấp. Chủ tài khoản duyệt và đăng thủ công.
- **Đạt khi:** Có ca 15:59, 16:00, restart hoặc máy mất kết nối, Claude timeout và Telegram ghi nhận hoặc chưa xác nhận. Một kỳ chỉ có một lần gửi xác nhận thành công. Cùng ngày chỉ có một nháp cá nhân. Người dùng sửa bài đã duyệt phải duyệt lại, còn link bài xác nhận phải khớp trang cá nhân.

### P2 — UX và phân hệ phụ (mục 12–14)

**12. Màn hình điều hành và hiệu năng panel**
- Áp dụng cách bố trí của mục Bài cá nhân và Lời mời cho các luồng khác. Trang Tổng overview cho thấy việc hôm nay, việc cần người xử lý, nhịp gần nhất và link đi đúng bước.
- Hạn chế polling ở tab đang xem và gộp request trùng.
- **Đạt khi:** Từ Tổng quan mở được việc lỗi, xem lý do và tới bước tiếp theo trong tối đa hai lần bấm. Ca có dữ liệu, rỗng, stale và lỗi đều rõ ở desktop và 390 px. Tab ẩn giảm tải và một request chậm không ghi đè snapshot mới.

**13. SEO, Web Crawler, WordPress, backlink và tiện ích**
- Dùng lại trạng thái job và cách hiển thị bằng chứng. SEO/Web lưu nguồn và thời điểm audit.
- WordPress preview diff, xác nhận thay đổi trước ghi, kiểm tra quyền và thử phục hồi trên site bản thử. Backlink ghi lý do lỗi hữu ích và lịch kiểm tra theo website đã cấu hình.
- **Đạt khi:** Audit chỉ đọc chạy trên fixture. WordPress apply và rollback trên site thử trả lại nội dung gốc. Tiện ích gửi cùng mã job hai lần chỉ ghi một lần. Site hoặc worker lỗi không làm các phân hệ còn lại đứng.

**14. Triển khai, kiểm thử và bàn handover phiên bản**
- Tạo manifest build chứa phiên bản và hash các tệp cần deploy. Chọn một đường khởi động mỗi dịch vụ, thêm kiểm tra sức khỏe và xác nhận job đang chạy trước khi restart chọn lọc.
- Sao lưu dữ liệu đúng cách và diễn tập quay lui. Đưa các ca kiểm thử Python, Rust trọng yếu và UI tối thiểu vào một lệnh smoke, chạy với fixture riêng.
- **Đạt khi:** Có thể xác định chính xác bản đang chạy từ panel. Worker đang làm việc không bị mất do cập nhật phân hệ khác. Khởi động và rollback trên bản thử có thể lặp lại. Báo cáo kiểm thử ghi rõ phạm vi, build và lỗi còn lại.

---

## 6. Bằng chứng cần bàn giao cuối mỗi đợt

- **Đợt 1 (độ tin cậy):** Xác minh được ghi nguyên tử, lịch sử sau restart và một định nghĩa thành công có bằng chứng.
- **Đợt 2 (dữ liệu và điều phối):** Số nhóm đã tìm và đã crawl, số bài thiếu link, số lead đạt theo tuyến và loại khách, lý do loại phổ biến, cùng lỗi còn mở. Xác nhận bản Windows khớp bản WSL.
- **Đợt 3 (gọn UI và ổn định release):** Chụp hai kích thước (desktop và 390 px) và kiểm tra toàn bộ luồng thử. Báo cáo kiểm thử ghi rõ phạm vi, build và lỗi còn lại.

Mỗi đợt trả: thay đổi, test đã chạy, bằng chứng và cách khôi phục theo phiên bản.

---

## 7. Lệnh kiểm thử đã chạy (baseline)

Chạy trong WSL tại các thư mục tương ứng:

| Thư mục | Lệnh | Kết quả |
|---------|------|---------|
| `nuoi-fanpage` | `python3 -m unittest discover -s tests -q` | 22 đạt |
| `marketing-suite` | `python3 -m unittest -q test_profile_session_lock test_comment_delivery_goi_a test_comment_group_access test_heybay_sheet_cmt_queue test_heybay_lead_pilot test_reel_share_drafts test_model_eval test_verify_live_comments` | 70 đạt |
| `marketing-suite` | `python3 -m unittest -q test_heybay_group_discovery_join test_nion_saved_posts test_nion_batch` | 25 đạt |
| `ai-pool` | `python3 -m unittest -q test_router` | 3 đạt |

Lệnh kiểm thử hiện tại từ thư mục mã nguồn Windows:

```powershell
python -B -m unittest test_nion_batch test_nion_saved_posts test_comment_group_access
```

Kết quả lần bàn giao: **17/25 ca đạt, 8 ca lỗi có sẵn**. Phân loại lỗi theo mã đang chạy và yêu cầu đã chốt. Ghi riêng lỗi cũ và lỗi do thay đổi mới để nghiệm thu.

---

## 8. Quy tắc dừng và quay lui

- Nếu hết thời gian hoặc chưa đủ mẫu, bàn giao đến bước vừa xác minh, kèm lệnh chạy lại và điều kiện còn thiếu.
- Dừng ở chế độ nháp nếu model mới chưa đạt, chưa kiểm tra được đích gửi hoặc chưa thử quay lui.
- Giữ nguyên lịch sử chống trùng và các lượt đã bấm gửi đang chờ xác minh.
- Khi quay lui: giữ cấu hình cũ, dùng sổ chống trùng và tiếp tục đối chiếu các lượt đã bấm gửi.

---

## 9. Liên hệ và phối hợp

- Người vận hành: xác nhận nghiệm thu từng mục.
- Quản trị viên: thay đổi phân công acc và duyệt nhóm.
- Sale: đánh giá chất lượng lead, xác nhận booking 28 ngày trước khi chốt mục tiêu bằng số.

Văn bản này là backlog bàn giao. Mốc vận hành không thay thế chính sách của nền tảng hoặc quyền người dùng. Nếu cờ đang vận hành khác tài liệu cũ, lưu cả hai giá trị và xác định chủ sở hữu trước khi đổi.

---