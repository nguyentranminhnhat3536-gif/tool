# CODEX TASK: Tối ưu Nion 100 CMT + 25 Tim/Like/ngày & Vá `extract_company` (HeyBay Marketing Suite)

> **Ngày tạo**: 03/12/2026 (20:35 ICT)
> **Môi trường**: Windows (`C:\TOOL\marketing-suite-local\`) đồng bộ 2 chiều với WSL2 (`Ubuntu`, user `ethan`, `/home/ethan/marketing-suite/` và `/home/ethan/marketing-suite-sources/`).
> **Bối cảnh vận hành LIVE**:
> - Panel Marketing Suite đang chạy tại `http://127.0.0.1:3462` (`marketing-suite`).
> - `heybay_autopilot.py loop` đang vận hành 5 luồng:
>   1. **Nion (`acc02`, IP riêng `:12028`)**: 100 CMT/ngày (không deadline 3h, giọng tự nhiên 0 mùi seeding) + ≥ 25 Tim/Like thuần/ngày + Auto-Reply.
>   2. **Crawl B2B v4 (`main`, `acc03`, dự phòng `acc05`/`acc04`)**: `mode=both` (120 bài mới ≤ 60 ngày + 600 TV) + `quanlyluhanh.vn` Outbound + Auto-Enrich Website.
>   3. **Share 2 Fanpage (`acc03` / pool `acc30, acc22, acc11, acc29`)**: 2 bài mới nhất × ≥ 5 nhóm cho HeyBay & Green Power Sài Gòn (hôm nay đã đạt 20/20).
>   4. **Auto-Reply**: 4 Fanpage 12p/lần + Clone (`acc02`/`acc03`) 20p/lần (hôm nay đã rep 10 lượt).
>   5. **Post Hunter (`acc30`, 0 like · 0 cmt)**: Đã gom **114 bài viết ổn** tại `/home/ethan/marketing-suite/data/heybay-saved-posts.jsonl` (mirror Windows: `C:\TOOL\BAO-CAO-HEYBAY\BAI-VIET-ON-DE-CMT-HEYBAY.csv`).

---

## RÀNG BUỘC BẮT BUỘC (KHÔNG ĐƯỢC VI PHẠM)

1. **KHÔNG động vào Google Sheet cũ** (`1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II`) — mọi thay đổi chỉ áp dụng cho lượt chạy/crawl kế tiếp.
2. **KHÔNG lộ bí mật** trong log/output: tuyệt đối không in `.token`, `heybay-gsheet.json` `secret`, mật khẩu proxy, cookie `c_user`/`xs`, hay Page Access Token.
3. **KHÔNG đụng vào `account-blocks.json`** — giữ nguyên 5 acc đang trong cầu dao checkpoint (`acc04`, `acc05`, `acc11`, `acc22`, `acc29`), không tự mở khóa hay vượt checkpoint/CAPTCHA.
4. **Đồng bộ Windows ↔ WSL2 100%**:
   - Sửa code ở Windows (`C:\TOOL\marketing-suite-local\...`), copy đồng bộ sang WSL2 (`/home/ethan/marketing-suite/` và `/home/ethan/marketing-suite-sources/`).
   - Biên dịch Rust (`cargo test` → `cargo build --release`) trong WSL2 bằng `/home/ethan/.cargo/bin/cargo`.
   - Deploy binary bằng **atomic replace** (`cp` ra `.new` → `chmod +x` → `mv` đè binary live, tạo backup `.bak-pre-codex-20261203` trước khi ghi đè) và copy binary ngược về `C:\TOOL\marketing-suite-local\marketing-suite\`.
5. **Khởi động lại tiến trình nền trong WSL không treo shell**: luôn dùng `stdin=subprocess.DEVNULL, close_fds=True, start_new_session=True` và đóng file log handle ở process cha trước khi thoát.
6. **An toàn cho nick Nion (`acc02`)**: giữ nguyên xác minh reload sau khi comment, giữ cơ chế phát hiện checkpoint/logout dừng ngay lập tức, không spam tốc độ phi thực tế, giữ 0 raw link & 0 từ khóa cấm.

---

## TASK 1: Sửa `warm-engage` (Rust) — Không làm rơi bình luận & Không lãng phí thời gian trên bài lỗi

**File nguồn**:
- Windows: `C:\TOOL\marketing-suite-local\src\warm-engage-src\src\main.rs`
- WSL2 build dir: `/home/ethan/marketing-suite-sources/warm-engage-src`
- Binary đích: `/home/ethan/marketing-suite/warm-engage` (và mirror về `C:\TOOL\marketing-suite-local\marketing-suite\warm-engage`)

### Vấn đề thực tế đo được lúc 20:15 (03/12/2026)
Trong batch 9 bài của Nion (`acc02`, `19:27` → `20:12`, kéo dài > 45 phút mà mới chạy tới bài 6/9):
- **Item #2 bị bỏ gửi bình luận (`khong_chac`)** với log:
  `[mention] không có một gợi ý khớp chính xác '@HeyBay'; bỏ gửi bình luận`
- **Items #3, #4, #5, #6 bị `bo_qua`** với note:
  `Không tìm thấy nút cảm xúc của bài (cả 2 chế độ tìm) — bài bị gỡ hoặc giao diện đổi`
- Mỗi item `bo_qua` đốt mất **~55–70 giây** (`10 × 2s` vòng lặp `postview` + `5` lượt `scroll_feed` trong `article` + tải trang `35s`) rồi lại đi ngủ tiếp `gap` hoặc làm trễ cả batch!

### Yêu cầu sửa chính xác trong `warm-engage-src/src/main.rs`

1. **Fallback an toàn khi Facebook không hiện gợi ý tag `@HeyBay`** (hàm `type_comment_with_mentions`, khoảng dòng **745–752**):
   - Hiện tại:
     ```rust
     } else if exact_only {
         println!("[mention] không có một gợi ý khớp chính xác '{query}'; bỏ gửi bình luận");
         return None;
     }
     ```
   - **Sửa thành**: Khi không tìm thấy gợi ý khớp chính xác cho `exact_only` (`@HeyBay` / `@HeyBayFanpage` / `@Heyday`), **KHÔNG trả về `None` (không hủy cả bình luận!)**:
     - Gọi `press_backspace_n(page, query.chars().count()).await;` để xóa chuỗi `@HeyBay` vừa gõ.
     - Chèn tên thương hiệu dạng chữ tự nhiên **không có `@`** (VD `seg` = `"HeyBay"`, không URL, không link) qua `InsertTextParams::new(seg.to_string())`, nghỉ `150ms`, thêm khoảng trắng nếu đoạn sau không bắt đầu bằng dấu câu/khoảng trắng, rồi **tiếp tục gõ phần còn lại và gửi bình luận bình thường**!
     - In log rõ: `println!("[mention] FB không hiện gợi ý tag xanh cho '{query}' → chuyển sang chữ thường '{seg}' và tiếp tục gửi");`

2. **Tăng tốc phát hiện bài chết / bài bị giới hạn & mở rộng selector nút cảm xúc** (khoảng dòng **1842–1934**):
   - Trước khi lặp tìm nút cảm xúc, chạy 1 check JS nhanh kiểm tra trang bài viết có thông báo chết/bị khóa không (`"Nội dung này hiện không hiển thị"`, `"This content isn't available"`, `"Bạn phải tham gia nhóm"`, `"Join group"` ở khối chặn xem bài, `"Bài viết đã bị gỡ"`). Nếu có → đánh `bo_qua` với lý do cụ thể và `continue 'outer` **ngay lập tức** (không đốt 20–50 giây chờ vô ích!).
   - Giảm vòng lặp tìm nút cảm xúc `postview` từ `0..10` (`20s`) xuống `0..5` (`10s`) và `article` từ `0..5` xuống `0..3` (vẫn đủ thời gian DOM tải qua proxy, nhưng cắt một nửa thời gian chết trên bài lỗi).
   - Bổ sung fallback selector tìm nút Thích/Like trong `div[role="article"]` (hoặc `div[role="dialog"]` khi mở permalink dạng modal): chấp nhận `div[role="button"][aria-label="Thích"]`, `aria-label="Like"`, `aria-label^="Bày tỏ cảm xúc"`, `aria-label^="React"` nằm trong bài chính.
   - **Quan trọng**: Với item `action == "like_comment"` mà bài viết CÓ hiển thị và mở được ô bình luận (`js_find_comment_target`), nếu chỉ thiếu nút cảm xúc (do giao diện thảo luận nhóm) thì ghi chú `"Bỏ qua bước thả cảm xúc (không thấy nút)"` và **vẫn đi tiếp xuống bước `// --- COMMENT ---`** thay vì `continue 'outer` vứt bỏ cả lượt bình luận!

3. **KHÔNG ngủ `gap` dài sau item bị `bo_qua` & tinh chỉnh nhịp nghỉ cho IP riêng** (khoảng dòng **2136–2165**):
   - Khi `status.items[idx].status == "bo_qua"` (tức là KHÔNG bấm Like và KHÔNG gửi Comment — 0 tác động lên Facebook), chỉ nghỉ ngắn **4–8 giây** thay vì đốt trọn `gap` (60–120s) + lướt newsfeed làm nóng!
   - Chỉ chạy `gap` + `browse_feed` đầy đủ sau khi đã thực sự thả cảm xúc hoặc bình luận (`xong` / `khong_chac`).

4. **Kiểm tra cách `warm-engage --plan` gọi `smart_commenter.py plan_batch`** (kiểm tra trong `warm-engage-src/src/main.rs` đoạn gọi `smart_commenter.py`):
   - Đọc rõ `max_pick` và `comment_ratio` được truyền vào `plan_batch` (xem Task 2 bên dưới để khớp hoàn toàn).

---

## TASK 2: Sửa tỷ lệ Tim/Like thuần (`0/25` → đạt đủ `≥ 25/ngày`) & Nạp nguồn bài từ Post Hunter cho Nion (`acc02`)

**File nguồn**:
- `C:\TOOL\marketing-suite-local\marketing-suite\smart_commenter.py`
- `C:\TOOL\marketing-suite-local\marketing-suite\heybay_autopilot.py`
- (Và đoạn `--plan` trong `warm-engage-src/src/main.rs` nếu cần)

### Nguyên nhân gốc đã xác minh
1. **Tại sao `Tim/Like thuần` hôm nay là `0 / 25`**:
   - `heybay_autopilot.py` (dòng **1229–1232**) tính `cratio` khoảng `76–80%`, gửi vào `/api/warm/plan`.
   - Nhưng `warm-engage --plan` gọi `smart_commenter.py plan_batch` **từng nhóm một** với `max_pick` nhỏ (thường `1` hoặc `2`).
   - Tại `smart_commenter.py` dòng **1240–1246**:
     ```python
     elif max_pick >= 2:
         max_comments_allowed = min(max_pick - 1, max(1, round(max_pick * (comment_ratio / 100.0))))
     else:
         max_comments_allowed = 1 if comment_ratio >= 50 else 0
     ```
     Khi `max_pick == 1` (hoặc nhóm chỉ có 1 bài đạt điểm), `max_comments_allowed = 1` → **100% bài chọn ra thành `like_comment`**, không sinh ra bất kỳ slot `action == "like"` nào! Do đó `heybay-liked-posts.json` luôn bằng `0`!
2. **Tại sao Nion chỉ mới đạt `20/100` CMT trong cả ngày**:
   - Mỗi đợt `--plan` quét 8 nhóm + gọi Claude chấm điểm mất **10–12 phút**, rồi `--run` chạy 9 bài (mà dính 4 bài `bo_qua` + 1 bài lỗi tag `@HeyBay`) mất thêm **45 phút** → 1 tiếng mới được 2–4 CMT thật!
   - Trong khi đó `acc30` (Post Hunter) đã gom sẵn **114 bài viết ổn** trong `data/heybay-saved-posts.jsonl` (đã có sẵn `post_url`, `author`, `snippet`, `topic`, `source`) mà Nion chưa hề tận dụng lại!

### Yêu cầu sửa chính xác

1. **Đảm bảo ĐÚNG tỷ lệ `like` thuần ở cấp toàn batch (không phụ thuộc `max_pick` từng nhóm)** trong `heybay_autopilot.py` (ở hàm kiểm tra `pending_plan_run` ngay trước khi bấm `/api/warm/run` hoặc hàm sửa `data/warm/plan.json`):
   - Khi `plan.json` sinh xong với `N >= 3` items và `comment_ratio < 100` (hoặc `rem_like_day > 0`):
     - Đếm số item đã có `action == "like"`.
     - Tính số slot `like` thuần cần có trong batch: `want_likes = max(1, min(rem_like_day, round(N * (100 - comment_ratio) / 100.0)))` (tối thiểu **2 slot `like` thuần** trong batch `>= 6` bài nếu `rem_like_day >= 2`).
     - Nếu `cur_likes < want_likes`: chuyển `(want_likes - cur_likes)` item cuối (hoặc điểm thấp nhất / không phải bài hỏi vé bay trực tiếp) từ `action = "like_comment"` sang `action = "like"` và `comment = ""`, rồi ghi nguyên tử lại `data/warm/plan.json` trước khi gọi `/api/warm/run`!
   - Ngoài ra, nếu `rem_like_day > 0` và `like_today == 0` sau 2 đợt CMT, cho phép xen kẽ 1 đợt `like` thuần nhanh (`cratio = 0`, 6–8 bài, không tốn AI Claude, chạy mất ~3 phút) để đảm bảo luôn có Tim/Like tự nhiên.

2. **Tối ưu tốc độ vòng lặp cho Nion (`acc02`, IP riêng `:12028`) tiến sát 100 CMT/ngày**:
   - Khi gọi `/api/warm/run` cho Nion trên IP riêng (`acc02`):
     - Chỉnh `gap_min = 30`, `gap_max = 55`, `warm_min = 6`, `warm_max = 12` (giảm từ mức mặc định quá chậm ~90–140s, nhưng vẫn là nhịp người thật có lướt newsfeed & xác minh reload!).
     - Chỉnh `SEEDER_COMMENT_GAP_MIN = 90`, `SEEDER_COMMENT_GAP_MAX = 150` (nghỉ 1.5–2.5p giữa 2 batch).
   - **Tích hợp nguồn bài từ Post Hunter (`data/heybay-saved-posts.jsonl`)**:
     - Thêm tùy chọn/fallback trong `heybay_autopilot.py` (`build_plan_from_saved_posts`): khi trong `heybay-saved-posts.jsonl` có ≥ 6 bài mới (trong 48h gần nhất, chưa có trong `heybay-commented-posts.json` & `heybay-liked-posts.json`, thuộc nhóm mà `acc02` có thể truy cập hoặc nhóm công khai):
       - Gọi thẳng `smart_commenter.py analyze_one` (Claude Judge + Writer) để lọc & viết comment trực tiếp cho tối đa 10 bài → xuất thẳng ra `data/warm/plan.json` và chạy `/api/warm/run` **chỉ mất ~20–30 giây chuẩn bị thay vì 12 phút mở Chrome quét 8 nhóm**!
       - Luân phiên: 1 batch dùng bài sẵn từ Post Hunter (`acc30`), 1 batch dùng `--plan` quét trực tiếp (hoặc ưu tiên dùng Post Hunter mỗi khi có ≥ 6 bài chưa xử lý, hết bài mới quay về `--plan`).
     - Giữ nguyên hoàn toàn bộ lọc chống lặp, giọng văn tự nhiên, 0 `"nhẹ đầu"`, 0 link, 0 từ khóa cấm của `smart_commenter.py`.

3. **Kiểm tra lại ghi nhận `heybay-liked-posts.json`** (`export_comment_links_csv` trong `heybay_autopilot.py`, dòng **2072–2086**):
   - Đảm bảo khi `warm-engage` hoàn tất 1 item `action == "like"` với `status == "xong"` (kể cả note `"Đã thả 'Yêu thích'"`, `"Đã Thích"`, `"đã xác nhận"`), nó được lưu chuẩn vào `data/heybay-liked-posts.json` và cộng đúng vào `nion_metrics["like_today"]`!

---

## TASK 3: Vá `extract_company` & `clean_company` trong `fb-group-crawler` (Rust)

**File nguồn**:
- Windows: `C:\TOOL\marketing-suite-local\src\fb-crawler-rust-src4\src\heybay.rs`
- WSL2 build dir: `/home/ethan/marketing-suite-sources/fb-crawler-rust-src4`
- Binary đích: `/home/ethan/marketing-suite/fb-group-crawler` (mirror về `/home/ethan/fb-crawler/fb-group-crawler` và `C:\TOOL\marketing-suite-local\marketing-suite\fb-group-crawler`)

### Vấn đề thực tế phát hiện ở `job-1796298405-145929-7` (18:46 ngày 03/12/2026)
Một lead crawl từ bài viết mới (`mode=both`) bị cắt nhầm tiêu đề/nội dung bài viết làm `company_name`:
- `name`: `"NHÀ Ở ÚC SẼ ĐƯỢC TĂNG LƯƠNG TỐI THIỂU LÊN ĐẾN 15%. Vậy những ai đ"` (hoặc trích từ câu văn dài chứa `"làm việc tại ..."` trong bài đăng).
- Thực tế tác giả là `"Van Duong Tran"` / công ty `"Edunetwork Australia"` (`email=cskh@edunetwork.com.au`).

### Yêu cầu sửa chính xác trong `heybay.rs` (dòng **286–345**)

1. **Siết `clean_company(raw, fallback)`**:
   - Từ chối (trả về `fallback`) nếu chuỗi sau khi làm sạch có dấu hiệu là **câu văn xuôi / tiêu đề bài viết**, cụ thể:
     - Chứa ký tự câu văn: `?`, `!`, `%`, `"`, `“`, `”` hoặc dấu chấm kết câu `". "` (trừ viết tắt công ty kiểu `Co.,Ltd`, `JSC.`, `T.N.H.H`, `Mr.`, `Ms.`).
     - Quá dài: `> 58` ký tự **hoặc** `> 9` từ (`split_whitespace().count() > 9`).
     - Chứa cụm từ văn xuôi/bài đăng Facebook: `"sẽ được"`, `"vậy những"`, `"những ai"`, `"mọi người"`, `"các bạn"`, `"anh chị"`, `"cho em hỏi"`, `"cho mình hỏi"`, `"cần tìm"`, `"lương tối thiểu"`, `"tăng lương"`, `"ai biết"`, `"xin hỏi"`, `"review"`, `"kinh nghiệm"`, `"hôm nay"`.
2. **Siết regex `work` và `legal` trong `extract_company(name, text)`**:
   - Đổi `[^|()·\n]{3,65}` → `[^|()·\n.!?,;:%"]{3,55}` để tuyệt đối không nuốt nguyên câu văn sau chữ `"tại"` / `"at"`.
   - Với `legal` (`công ty tnhh/cp/cổ phần...`): dừng cắt ở `[|()·\n.!?,;]` và chạy qua `clean_company`.
   - Nếu `name` bản thân nó cũng là câu văn dài (bị DOM lấy nhầm nội dung bài làm `author`), thử rút thương hiệu từ domain email doanh nghiệp (nếu không phải gmail/yahoo/outlook/hotmail) hoặc rút từ `username` sạch, rồi mới fallback sang `name` rút gọn.
3. **Bổ sung unit test vào `heybay.rs`**:
   - Test case thật:
     - `name = "Van Duong Tran"`, `text = "NHÀ Ở ÚC SẼ ĐƯỢC TĂNG LƯƠNG TỐI THIỂU LÊN ĐẾN 15%. Vậy những ai đang làm việc tại Úc cần tư vấn định cư liên hệ 0898470290 cskh@edunetwork.com.au"` → `company_name` **KHÔNG ĐƯỢC** chứa `"TĂNG LƯƠNG"` hay `"15%"` hay `"Vậy những ai"`; phải sạch là `"Van Duong Tran"` (hoặc tên công ty thật nếu có `"Công ty TNHH ..."`).
     - Test case công ty hợp lệ: `"Công ty TNHH Du Học Đức Thanh Giang | LH 0912345678"` và `"Tuyển sinh tại Du học Hàn cùng Vietlink"` → **PHẢI VẪN PASS** 100% toàn bộ 56 unit test cũ!

---

## QUY TRÌNH BUILD, TRIỂN KHAI & KIỂM CHỨNG BẮT BUỘC

Sau khi sửa xong cả 3 Task, thực hiện tuần tự:

1. **Kiểm tra cú pháp Python** (trên cả Windows & sau khi sync sang WSL2):
   ```bash
   python3 -m py_compile /home/ethan/marketing-suite/smart_commenter.py /home/ethan/marketing-suite/heybay_autopilot.py
   ```
2. **Test & Build `fb-group-crawler` (Rust)** trong WSL2:
   ```bash
   export PATH="/home/ethan/.cargo/bin:$PATH"
   cd /home/ethan/marketing-suite-sources/fb-crawler-rust-src4
   cargo test
   cargo build --release
   ```
   - Yêu cầu: **100% test PASS (≥ 57 passed, 0 failed)**.
   - Backup & atomic deploy:
     ```bash
     cp /home/ethan/marketing-suite/fb-group-crawler /home/ethan/marketing-suite/fb-group-crawler.bak-pre-codex-20261203
     cp target/release/fb-group-crawler /home/ethan/marketing-suite/fb-group-crawler.new
     chmod +x /home/ethan/marketing-suite/fb-group-crawler.new
     mv -f /home/ethan/marketing-suite/fb-group-crawler.new /home/ethan/marketing-suite/fb-group-crawler
     cp /home/ethan/marketing-suite/fb-group-crawler /home/ethan/fb-crawler/fb-group-crawler
     cp /home/ethan/marketing-suite/fb-group-crawler /mnt/c/TOOL/marketing-suite-local/marketing-suite/fb-group-crawler
     ```
3. **Test & Build `warm-engage` (Rust)** trong WSL2:
   ```bash
   export PATH="/home/ethan/.cargo/bin:$PATH"
   cd /home/ethan/marketing-suite-sources/warm-engage-src
   cargo test
   cargo build --release
   ```
   - Backup & atomic deploy:
     ```bash
     cp /home/ethan/marketing-suite/warm-engage /home/ethan/marketing-suite/warm-engage.bak-pre-codex-20261203
     cp target/release/warm-engage /home/ethan/marketing-suite/warm-engage.new
     chmod +x /home/ethan/marketing-suite/warm-engage.new
     mv -f /home/ethan/marketing-suite/warm-engage.new /home/ethan/marketing-suite/warm-engage
     cp /home/ethan/marketing-suite/warm-engage /mnt/c/TOOL/marketing-suite-local/marketing-suite/warm-engage
     ```
   - *Lưu ý*: Không kill `warm-engage` nếu đang chạy dở 1 comment; `mv -f` trên Linux thay thế inode an toàn nên tiến trình đang chạy vẫn xong lượt hiện tại, còn lượt sau sẽ dùng binary mới!
4. **Unit test logic batch Tim/Like & Post-Hunter plan**:
   - Viết 1 script test ngắn kiểm chứng:
     - Với `plan.json` có 9 items đều `like_comment` và `comment_ratio = 76`, hàm điều phối chuyển chính xác **2 item** sang `action = "like"`, `comment = ""` (giữ 7 `like_comment`).
     - Với `heybay-saved-posts.jsonl` (114 bài sẵn), hàm `build_plan_from_saved_posts` lọc đúng bài chưa bình luận và tạo được `plan` hợp lệ (không ghi đè file live khi test!).
5. **Khởi động lại `heybay_autopilot.py loop`** an toàn:
   - `pkill -f "heybay_autopilot.py loop"`, chờ 1.5s, spawn lại bằng Python `Popen(..., stdin=DEVNULL, close_fds=True, start_new_session=True)` ghi log vào `/home/ethan/marketing-suite/logs/heybay-autopilot.log`.
   - Kiểm tra `pgrep -af heybay_autopilot.py` chỉ có **đúng 1 tiến trình `loop` đang chạy** và không có lỗi Traceback trong `tail -n 30 /home/ethan/marketing-suite/logs/heybay-autopilot.log`.

---

## TIÊU CHÍ NGHIỆM THU (DEFINITION OF DONE)

- [ ] `warm-engage` không còn bỏ gửi bình luận khi FB không hiện gợi ý tag `@HeyBay` (tự rơi về chữ `"HeyBay"` sạch), không đốt `gap` 60–120s sau các item `bo_qua`, và phát hiện bài bị khóa/gỡ trong vài giây.
- [ ] Mỗi đợt chạy của Nion (`acc02`) khi `rem_like_day > 0` chắc chắn sinh ra đúng số slot `action == "like"` thuần và ghi nhận đầy đủ vào `heybay-liked-posts.json` (`like_today` tăng thực tế, mục tiêu `≥ 25/ngày`).
- [ ] Nion (`acc02`) có thể ăn trực tiếp bài viết ổn từ kho Post Hunter (`heybay-saved-posts.jsonl`, 114 bài sẵn) để rút ngắn thời gian chuẩn bị batch từ ~12 phút xuống ~30 giây, đẩy nhịp thực tế tiến sát `100 CMT/ngày`.
- [ ] `fb-group-crawler` (`heybay.rs`) pass 100% unit test kể cả test case câu văn dài `"NHÀ Ở ÚC SẼ ĐƯỢC TĂNG LƯƠNG..."`, không bao giờ cắt nhầm nội dung bài viết thành `company_name`.
- [ ] Mọi file sửa đã đồng bộ đầy đủ Windows (`C:\TOOL\marketing-suite-local\`) ↔ WSL2 (`/home/ethan/marketing-suite/`), cả 2 binary Rust đã build release & deploy, `heybay_autopilot.py loop` chạy ổn định không lỗi.
