# PATCH NOTE — playwright_engine.py — membersfix 2026-11-23

**File:** `worker/engines/playwright_engine.py`
**md5 trước:** `e9bc73b7201dc3fa44c0bd24f6ee9f82` → **sau:** `728b7d60372a3e7b2a49f0120c59c35f`
**Backup:** `playwright_engine.py.bak-membersfix-20261123` (cạnh file gốc trên VPS)

## Thay đổi — CHỈ khối `_EXTRACT_MEMBERS_JS`

- Lỗi cũ: extractor lấy tên thành viên từ `innerText` của link profile rồi
  loại mọi tên rỗng. Giao diện FB hiện tại để link avatar trống chữ (tên nằm
  ở aria-label / alt ảnh / link tên anh em trong cùng hàng thành viên) →
  `/crawl/group-members` trả 0 cho mọi group.
- Cách vá: suy ra tên theo thứ tự aria-label → innerText → alt của img trong
  link → title → các link cùng-profile trong khối tổ tiên gần nhất → dòng đầu
  của text hàng thành viên. Chỉ loại khi KHÔNG nguồn nào cho ra tên.
- Giữ nguyên: làm sạch URL, dedupe theo profile URL, cờ is_page, headline.
- KHÔNG đụng vào extractor bài/comment (two-phase v3.5) hay bất kỳ filter nào.

## Kiểm chứng

- Restart fb-crawler.service: active, /health ok (logged_in, 3 nick, 0 cooling).
- Chạy lại qua tool all-in-scraper (group 1998083910206781, limit 100):
  found 100 / new 100 / dup 0, status ok (nick acc3). Trước vá: 0.
- Lưu ý nhỏ: 1/100 dòng dính nhãn giao diện ("Share with another") lọt qua
  đường fallback — chấp nhận được, chưa vá thêm.

## Bổ sung 18:28 cùng ngày — vá "uilabel" (nhãn giao diện lọt vào tên thành viên)
- Lượt chạy thành viên đầu tiên (100 người) có 1 dòng tên là **"Share with another"** — nhãn của nút hành động trong hàng thành viên lọt qua chuỗi fallback lấy tên.
- Vá: denylist cụm-từ-chính-xác (exact phrase, không phân biệt hoa thường, EN+VI: share with another / share / see more / add friend / message / follow / invite / joined / xem thêm / kết bạn / nhắn tin / theo dõi / mời / đã tham gia) — khớp TOÀN BỘ ứng viên tên mới loại, tên thật chứa một phần từ này vẫn giữ (test: "Share Nguyễn" còn nguyên).
  - Worker: `_EXTRACT_MEMBERS_JS` — mọi nguồn tên (aria-label → innerText → img alt → title → link cùng profile → dòng đầu của block) đều qua `okName()`, filter cuối cũng chặn lại lần nữa.
  - Tool: `all-in-scraper/modules/members_parse.py` — cùng denylist (`UI_LABELS`/`is_ui_label()`), áp ở `member_to_row` + `parse_members_html` (2 lớp).
- md5 worker: trước 728b7d60372a3e7b2a49f0120c59c35f → sau **ea5733b4ee5b12559b1579157a869d5a** (live ↔ canonical local khớp). Backup: `playwright_engine.py.bak-uilabel-20261123`. members_parse.py: 293358fc… → 2b539827…
- Test: JS chạy trên DOM giả 4/4 ca (dòng rác bị loại hẳn, fallback bỏ qua nhãn lấy dòng tên thật, tên thật giữ); Python unit test 27/27 PASS.
- Store của tool đã xoá đúng 1 dòng rác đó (backup store.json.bak-uilabel-20261123): còn **99 fb-members + 5 maps = 104 dòng**; xuất lại xlsx kiểm chứng 99 dòng members, 0 tên nhãn giao diện.
- Restart fb-crawler + scraper-tool lúc 18:26 trong lúc worker rảnh; health sau restart: logged_in, 3 nick present, 0 cooling, journal 0 lỗi. KHÔNG chạy lại lượt cào thành viên (không đốt hoạt động nick chỉ để chứng minh lại).

## PATCH memberfields (23/11/2026 ~20:43–20:45) — thêm join_date + verified cho members

- Worker `_EXTRACT_MEMBERS_JS`: mỗi member dict thêm `join_date` (dòng thô khớp EN "Joined on/in ..." hoặc VI "Đã tham gia (vào) ..." ngay trong block của thành viên — lưu nguyên văn, không chuẩn hoá, không bịa) và `verified` (badge Verified/Đã xác minh trong block). Leo tổ tiên tối đa 4 tầng, dừng khi container chứa thành viên thứ 2 hoặc text > 600 ký tự. Denylist uilabel giữ nguyên; extractor bài/comment + filter không đụng.
- md5 worker: ea5733b4ee5b12559b1579157a869d5a → **e3bccf79750cfb3ea52ad9f6d49b9524** (live ↔ canonical local khớp). Backup: `playwright_engine.py.bak-memberfields-20261123` (= ea5733b4…, byte-identical).
- Restart fb-crawler 20:43:50 lúc journal trống; health: logged_in, acc3 khỏe, journal 0 lỗi.
- Tool: `members_parse.py` 2b539827… → 6f5f6ba1… — Ghi chú thêm "Vào nhóm: <join_date>" + "✓ Đã xác minh".
- Test: Python unit 21/21; JS thật trong Chromium trên fixture DOM 8/8.
- Chạy thật (tool, group 1998083910206781, limit 30, acc3, 20:45:15): 30/30 mới. Phủ: **join_date 23/30, verified 0/30** (không ai trong 30 người này có badge ở list view). Store cuối: fb-members 109 dòng (99 cũ đã merge trả đủ, 20 dòng trùng được làm mới ghi chú; backup `store.json.bak-memberfields-20261123`). Export xlsx kiểm chứng khớp (23 ghi chú "Vào nhóm:").
