# HeyBay Auto First-Comment v2

Webhook server (Node 18+, **không cần `npm install`**, 0 dependency) cho **một** Fanpage của chính bạn:
khi Page đăng bài mới → Facebook bắn webhook `feed` → server đăng **1 bình luận brand** (tag chính Page + SĐT/Zalo)
và **like bài**, qua Graph API chính thức bằng Page access token hợp lệ.

> Bản v1 (một file `index.js`) được giữ nguyên ở [`legacy/`](legacy/) để đối chiếu.

## 1. Làm gì — và KHÔNG làm gì

- Chạy trên **đúng một Page**, bằng token chính chủ. Mọi sự kiện không phải "bài mới do chính Page đăng" đều bị bỏ.
- **Không** đa tài khoản, **không** nick ảo, **không** proxy/giả lập hành vi người, **không** né cơ chế phát hiện của Facebook,
  **không** thu thập dữ liệu người dùng. Log chỉ chứa `post_id`, `comment_id` và nội dung bình luận do chính Page đăng.
- `COMMENT_DELAY_MS` là độ trễ **cố định** (mặc định 2 giây) chỉ để bài kịp xử lý xong — không phải kỹ thuật "giống người".
  Nhiều biến thể spintax để nội dung đa dạng cho người đọc, không nhằm đánh lừa hệ thống chống spam.
- Có **cầu chì** `MAX_COMMENTS_PER_HOUR` (mặc định 20): nếu lỗi lọc/lặp khiến server định cmt dồn dập, nó dừng và ghi log.

## 2. Luồng xử lý

```
Facebook ── POST /webhook ──► [1] đọc body thô (Buffer), kiểm X-Hub-Signature-256 timing-safe ── sai → 401
                              [2] trả 200 EVENT_RECEIVED NGAY (≪ 2 giây)
                                  ↓ (chạy nền)
                              [3] lọc: field=feed · verb=add · item là bài · đã publish · from.id = PAGE_ID · post_id hợp lệ · không quá cũ
                              [4] "giành quyền" post_id → ghi + fsync data/processed.jsonl ── trùng (kể cả sau restart) → bỏ
                              [5] chờ COMMENT_DELAY_MS → dựng bình luận từ templates.txt (spintax) → kiểm tag + SĐT/Zalo
                              [6] POST /{post_id}/comments   (retry/backoff; lỗi mạng mơ hồ → kiểm tra cmt đã lên chưa rồi mới thử lại)
                              [7] POST /{post_id}/likes      (best-effort, lỗi không ảnh hưởng cmt)
                              [8] ghi trạng thái done + log file logs/YYYY-MM-DD.log
```

## 3. Cài đặt lần đầu

### 3.1 Facebook App
1. [developers.facebook.com](https://developers.facebook.com) → **Create App** (loại *Business*). Vào **Settings → Basic** lấy **App Secret** (→ `APP_SECRET`).
2. Thêm sản phẩm **Webhooks**.

### 3.2 Quyền và token
- Quyền cần: **`pages_manage_engagement`** (đăng bình luận, like) và **`pages_read_engagement`** (đọc bình luận để chống đăng trùng).
  Để subscribe Page vào App cần thêm `pages_show_list` + `pages_manage_metadata`. **Không cần** `pages_manage_posts` (README v1 ghi nhầm).
- Người tạo token phải có task **Moderate** (hoặc cao hơn) trên Page.
- Lấy token: Graph API Explorer → chọn App → *Get User Access Token* (tick các quyền trên) → đổi sang token dài hạn
  (Access Token Debugger → *Extend Access Token*) → gọi `GET /me/accounts` → copy `access_token` của **đúng Page** (→ `PAGE_ACCESS_TOKEN`).
- Page token sinh từ user token dài hạn **không có ngày hết hạn** (README v1 ghi "~60 ngày" là của *user* token),
  nhưng vẫn mất hiệu lực khi đổi mật khẩu, gỡ vai trò, gỡ App… — khi đó log báo `auth #190` (xem mục 10).
- **Không** dán token/secret vào chat, Zalo, ảnh chụp màn hình, git.

### 3.3 Cấu hình
```powershell
cd C:\TOOL\heybay-auto-comment
Copy-Item .env.example .env      # rồi mở .env bằng Notepad, điền 6 biến bắt buộc (lưu UTF-8)
node index.js --check            # kiểm tra mọi giá trị + in thử vài bình luận; chưa gọi Facebook, chưa mở cổng
```
Server **từ chối chạy** nếu thiếu/sai biến, hoặc nếu bất kỳ nhánh spintax nào làm mất thẻ `@[PAGE_ID]` hoặc SĐT/Zalo.

### 3.4 Chạy thử không đăng thật
Đặt `DRY_RUN=1` trong `.env` (token có thể để trống): server nhận webhook, dựng bình luận, ghi log, **không** gọi Graph.
Dry-run dùng file riêng `data/processed.dry-run.jsonl` nên không "đốt" post_id của lần chạy thật.

### 3.5 Public HTTPS URL
Facebook cần URL HTTPS công khai tới máy bạn:
```powershell
ngrok http 3000      # hoặc cloudflared tunnel — lấy URL dạng https://xxxx.ngrok-free.app
```
URL ngrok miễn phí **đổi mỗi lần chạy** → phải cập nhật lại Callback URL trên Facebook; chạy lâu dài nên dùng tên miền cố định.
Dùng tunnel cùng máy thì nên đặt `HOST=127.0.0.1` để cổng không mở ra mạng.

### 3.6 Nối webhook
- App Dashboard → **Webhooks** → object **Page** → *Callback URL* = `https://<domain>/webhook`, *Verify token* = giá trị `VERIFY_TOKEN` → **Verify and save**
  (log hiện `webhook.verified`) → **Subscribe** trường **`feed`**.
- Subscribe **Page** vào App:
```powershell
Invoke-RestMethod -Method Post -Uri "https://graph.facebook.com/v25.0/<PAGE_ID>/subscribed_apps" -Body @{ subscribed_fields = "feed"; access_token = "<PAGE_ACCESS_TOKEN>" }
```
- Nút **Test** trên Dashboard gửi payload với id giả → server **cố ý bỏ qua** (`not_from_page`/`bad_post_id`). Hãy đăng bài thật để thử.

### 3.7 Checklist lần chạy thật đầu tiên (chưa được kiểm chứng với Facebook thật — xem mục 11)
1. Đăng 1 bài chữ → log có `post.queued` → `comment.ok` → `like.ok` (hoặc `like.skipped`).
2. Mở bài: **thẻ `@Page` có hiện tên Page (màu xanh) không?** Nếu tên biến mất, Facebook không nhận tag tự thân → sửa `templates.txt`.
3. Thử bài ảnh nhiều tấm, video, reel, bài **hẹn giờ**; quan sát `webhook.skip` / `post.queued` trong log.

## 4. Chạy

```powershell
node index.js              # hoặc: npm start
node index.js --check      # kiểm tra cấu hình + mẫu (không gọi Facebook)
node index.js --selftest   # chạy bộ test tự động (= npm test)
```
Dừng bằng **Ctrl+C**: server ngừng nhận việc mới, cho việc đang chạy nốt (tối đa 15 giây), rồi đóng kho dữ liệu.

## 5. Sửa nội dung bình luận — [`templates.txt`](templates.txt)

| Cú pháp | Ý nghĩa |
|---|---|
| mẫu cách nhau bằng 1 dòng `---` | mỗi lần đăng chọn ngẫu nhiên 1 mẫu, **không lặp mẫu liền trước** |
| `{a\|b\|c}` | chọn ngẫu nhiên 1 phương án; lồng nhau được `{a\|{b\|c}}`; phương án rỗng `{\|b}` được |
| `{{SĐT}}` `{{ZALO}}` | lấy từ `PHONE` / `ZALO` trong `.env` (điền sau spintax nên giá trị có `{ } \|` cũng an toàn) |
| `@[PAGE_ID]` | tự đổi thành `@[<id thật>]` — tag chính Page |
| dòng bắt đầu `# ` | ghi chú (`#HeyBay` viết liền vẫn là nội dung/hashtag) |

Sửa xong → `node index.js --check` để xem thử → khởi động lại server. Quy định brand (ảnh, giọng văn): `..\CONTENT-CMT-BRAND-HEYBAY.md`.
Lưu ý: bình luận có **link** (vd `https://zalo.me/...`) có thể bị Facebook ẩn/đánh dấu spam; nếu gặp, đổi `ZALO` sang số điện thoại.

## 6. Log và dữ liệu

| Đường dẫn | Nội dung |
|---|---|
| `logs/YYYY-MM-DD.log` | JSON-lines: `ts` (giờ máy + múi giờ), `level`, `event`, `post_id`, `comment_id`, lỗi… Giữ `LOG_RETENTION_DAYS` ngày. Token/secret luôn được che `[REDACTED]`. |
| `data/processed.jsonl` | Mỗi `post_id` một bản ghi trạng thái; **chính là bộ nhớ chống trùng**, sống sót qua restart (giữ 90 ngày). Đừng sửa tay khi server đang chạy. |

Trạng thái trong `processed.jsonl`: `claimed` (đã nhận) → `commented` (cmt đã lên) → `done` · `failed` (kèm `error`, vd `auth #190`, `hourly_cap`, `queue_full`, `template`) ·
`interrupted` (lần chạy trước tắt giữa chừng — **không bao giờ tự đăng lại**, hãy mở bài kiểm tra tay).

Tra cứu (PowerShell):
```powershell
Select-String -Path logs\*.log -Pattern "<post_id>"                       # toàn bộ lịch sử 1 bài
Select-String -Path logs\*.log -Pattern '"event":"comment.ok"'            # các cmt đã đăng
Select-String -Path logs\*.log -Pattern '"level":"(warn|error)"'           # mọi cảnh báo/lỗi
Get-Content logs\2026-12-11.log -Tail 30 -Wait                             # theo dõi trực tiếp
Invoke-RestMethod http://127.0.0.1:3000/healthz                            # trạng thái (không chứa bí mật)
```
Sự kiện chính: `webhook.verified`, `webhook.received`, `webhook.skip`, `post.queued`, `post.duplicate`, `comment.ok`, `comment.retry`, `comment.failed`,
`like.ok`, `like.skipped`, `startup.token_ok`, `recover.interrupted`, `shutdown.*`.

## 7. Chạy lâu dài, tự khởi động lại

- **Task Scheduler**: Trigger *At startup* · Action `node.exe` · Argument `index.js` · Start in `C:\TOOL\heybay-auto-comment` · bật *Restart on failure*.
- Hoặc **PM2**: `npm i -g pm2` → `pm2 start index.js --name heybay-comment`.
- Dù tắt đột ngột (kill/mất điện), bài đã nhận **không bị cmt lại** — chỉ có thể bị đánh dấu `interrupted` để bạn kiểm tra.
- Không chạy **2 tiến trình** cùng một thư mục `data/` (kho dữ liệu là file, không an toàn khi nhiều tiến trình).

## 8. Biến môi trường (`.env`)

| Biến | Mặc định | Ghi chú |
|---|---|---|
| `PAGE_ID` | — (**bắt buộc**) | ID số của Page; chỉ bài `from.id` = giá trị này mới được xử lý |
| `PAGE_ACCESS_TOKEN` | — (**bắt buộc**; trống được khi `DRY_RUN=1`) | Page token; không bao giờ được log |
| `APP_SECRET` | — (**bắt buộc**) | kiểm chữ ký webhook + tính `appsecret_proof` |
| `VERIFY_TOKEN` | — (**bắt buộc**, ≥ 8 ký tự) | trùng ô *Verify token* trên Facebook |
| `PHONE`, `ZALO` | — (**bắt buộc**) | điền `{{SĐT}}`, `{{ZALO}}`; để nguyên placeholder là bị từ chối |
| `PORT` / `HOST` | `3000` / (mọi giao diện) | dùng tunnel cùng máy → `HOST=127.0.0.1` |
| `LIKE_POST` | `1` | `0` tắt like |
| `DRY_RUN` | `0` | `1` chạy thử, không gọi Graph |
| `COMMENT_DELAY_MS` | `2000` | chờ cố định trước khi cmt |
| `MAX_POST_AGE_MIN` | `360` | bỏ bài có `created_time` cũ hơn N phút (`0` = tắt). Dùng đồng hồ máy → giữ đồng hồ chính xác |
| `MAX_COMMENTS_PER_HOUR` | `20` | cầu chì an toàn |
| `GRAPH_VER` | `v25.0` | v21.0 (mặc định cũ) **ngừng hoạt động 2027-01-21**; v25.0 hết hạn 2028-07-29 |
| `APPSECRET_PROOF` | `1` | gửi kèm `appsecret_proof` |
| `SKIP_STARTUP_CHECK` | `0` | bỏ bước `GET /me` kiểm token lúc khởi động |
| `DATA_DIR`, `LOG_DIR`, `TEMPLATES_FILE` | `data`, `logs`, `templates.txt` | đường dẫn tương đối tính từ thư mục dự án |
| `LOG_LEVEL`, `LOG_RETENTION_DAYS` | `info`, `30` | `debug` để xem cả các sự kiện bị lọc |
| `GRAPH_BASE_URL` | `https://graph.facebook.com` | chỉ để test với Graph giả trên localhost |

## 9. Test tự động

```powershell
npm test          # = node --test  (hoặc: node index.js --selftest)
```
~200 test, không cần cài gì, chạy ~2 giây: `spintax` (resolver, render, validate), `signature` (HMAC timing-safe, đọc body đa byte),
`filter` ("bài mới của chính Page"), `config`, `logger` (che bí mật), `store` (chống trùng bền), `graph` (phân loại lỗi, retry, cầu dao),
`worker` (luồng cmt/like), `server` (HTTP thật, ACK nhanh) và `e2e` (chạy `node index.js` thật với **Graph giả** trên localhost, có kill + restart).
**Không test nào gọi Facebook thật.**

## 10. Xử lý sự cố

| Triệu chứng (trong log / Facebook) | Nguyên nhân thường gặp | Cách xử lý |
|---|---|---|
| Facebook báo không xác minh được callback; log `webhook.verify_failed` | `VERIFY_TOKEN` khác ô trên Facebook; URL tunnel đã đổi; server chưa chạy | đối chiếu `VERIFY_TOKEN`, cập nhật URL |
| `webhook.bad_signature` (HTTP 401) | `APP_SECRET` không phải của App này | copy lại ở Settings → Basic |
| Đăng bài mà không thấy `webhook.received` | chưa subscribe Page vào App / chưa chọn `feed`; URL tunnel đổi; App ở chế độ Development và tài khoản đăng bài không có vai trò trong App | `GET /{page-id}/subscribed_apps` (mục 3.6) |
| `webhook.skip … not_from_page` | bài do người khác đăng lên tường Page, hoặc `PAGE_ID` sai | kiểm `PAGE_ID` |
| `startup.page_mismatch` | `PAGE_ACCESS_TOKEN` là token người dùng / của Page khác | lấy lại token từ `/me/accounts` |
| `comment.failed … auth #190` | token hết hiệu lực | tạo token mới, khởi động lại (server tạm ngừng gọi Graph 10 phút) |
| `permission #200 / #10` | thiếu `pages_manage_engagement` hoặc người tạo token không có task Moderate | cấp lại quyền, tạo lại token |
| `rate` (`#4 #17 #32 #613 #341 #80001`) | chạm giới hạn gọi API | server tự chờ theo `Retry-After` rồi thử lại tối đa 5 lần |
| `blocked #368` | Facebook chặn tạm thời hành động của Page | dừng thao tác, xem thông báo/chất lượng Page; server ngừng gọi 30 phút |
| `duplicate #506` | Facebook coi là nội dung trùng | thêm mẫu/biến thể vào `templates.txt` |
| `hourly_cap` | vượt `MAX_COMMENTS_PER_HOUR` | đọc log xem vì sao có nhiều bài; chỉ nâng hạn mức khi đã hiểu nguyên nhân |
| `like.skipped` | Facebook không cho Page tự like bài / thiếu quyền | bình thường; đặt `LIKE_POST=0` để khỏi thử |
| `recover.interrupted` | lần chạy trước tắt giữa chừng | mở các bài trong danh sách, cmt tay nếu cần |

## 11. Giới hạn và edge case còn sót

- **Chưa được kiểm chứng với Facebook thật.** Toàn bộ test dùng Graph giả. Đặc biệt cần xem bằng mắt: thẻ `@[PAGE_ID]` tự tag chính Page (tài liệu/cộng đồng nói được, chưa thử thật), và like của Page lên bài của chính nó.
- **Webhook gửi trùng**: chặn theo `post_id` (bền qua restart). Nhưng bài nhiều ảnh có thể sinh nhiều sự kiện với `post_id` khác nhau → `MAX_COMMENTS_PER_HOUR` chặn thiệt hại; cần quan sát khi chạy thật.
- **Item ảnh không có `published`** được coi là đã đăng; nếu thực ra chưa publish, cmt sẽ lỗi `#100` (thử lại vài lần rồi `failed`, vô hại).
- **Page không được tự like bài** → `like.skipped`, bình luận vẫn nguyên.
- **Bài hẹn giờ**: sự kiện lúc tạo bị bỏ (`published=0`/`is_published=false`). Dạng sự kiện lúc bài *thực sự lên sóng* chưa kiểm chứng; nếu Facebook gửi `verb` khác `add` thì bài đó **sẽ không được cmt** — cmt tay.
- **Reels**: giá trị `item` của reel không được tài liệu hoá (đang coi `reel`/`video`/`status` đều hợp lệ); cần thử thật.
- **Tắt đột ngột giữa lúc đang cmt** → bài thành `interrupted`, **không tự cmt lại** (thà thiếu 1 cmt còn hơn cmt trùng); log liệt kê `post_id`.
- **Token chết giữa chừng**: các bài đến trong lúc đó bị `failed`, **không có lệnh phát lại tự động** (Facebook không gửi lại sự kiện đã được ACK) → cmt tay.
- Hàng đợi **một worker**: Facebook bắt chờ rate-limit lâu thì các bài sau phải xếp hàng (tối đa 200).
- **Đồng hồ máy lệch** làm `MAX_POST_AGE_MIN` sai (máy chạy nhanh hơn thật > 6 giờ sẽ bỏ hết bài mới) → bật đồng bộ giờ Windows.
- **Chưa đính kèm ảnh** vào bình luận (tài liệu brand yêu cầu 1 ảnh/cmt). Graph có `attachment_url` cho comment nếu cần làm tiếp.
- **Chỉ một tiến trình** cho mỗi thư mục `data/`.
- App ở chế độ **Development** vs **Live**: giới hạn nhận webhook phụ thuộc vai trò tài khoản trong App; cần xem khi chuyển sang Live.
- Đã chạy test trên Node 26.13.1. Code chỉ dùng API có từ Node 18 (`fetch`, `AbortSignal.timeout`, `node:test`) nhưng **chưa chạy thật trên Node 18/20/22**. Node 18 đã hết hỗ trợ và in cảnh báo `ExperimentalWarning` khi dùng `fetch` — nên dùng Node 20 LTS trở lên.
- Test chặn được 9/10 lỗi cố tình chèn thử (bỏ kiểm chữ ký, bỏ chống trùng, bỏ lọc `from`, để token lên URL, tắt che secret trong log…). Chỗ **chưa** có test: thứ tự "ACK trước, xử lý sau" ở mức vòng lặp sự kiện (hiện được bảo đảm bằng cách `send()` rồi mới `setImmediate`, và worker vốn bất đồng bộ).

## 12. So với bản v1

| Mục | v1 | v2 |
|---|---|---|
| Chữ ký webhook | đọc body bằng `raw += chunk` → hỏng ký tự đa byte bị cắt giữa chunk → có thể từ chối nhầm sự kiện thật | gom `Buffer`, HMAC trên bytes gốc, `timingSafeEqual`, kiểm định dạng header |
| Ack | xử lý rồi mới trả lời | trả 200 ngay, xử lý nền; giới hạn body 1 MB, timeout request, chống slowloris |
| Chống trùng | `Set` trong RAM, mất khi restart | `processed.jsonl` ghi + fsync **trước** khi gọi Graph |
| Lỗi Graph | không retry | phân loại theo mã lỗi Meta, backoff có jitter, tôn trọng `Retry-After`, cầu dao khi token hỏng, chống đăng trùng khi lỗi mạng mơ hồ |
| Bộ lọc | thiếu item `post`/`link`/`photo-album`; thiếu `from` vẫn cho qua; `published:true` bị chặn nhầm | fail-closed; đủ item; chuẩn hoá `published`; kiểm `post_id`, tuổi bài |
| Cấu hình | `PHONE/ZALO` mặc định là chữ `{{SĐT}}` → có thể đăng nguyên placeholder | `.env` + kiểm toàn bộ lúc khởi động; mẫu bị kiểm mọi nhánh spintax |
| Token | trong body JSON, không `appsecret_proof` | trong body form (không nằm trên URL), có `appsecret_proof`, che trong log |
| Graph | `v21.0` (ngừng 2027-01-21) | `v25.0` |
| Log | `console.log` | file JSON-lines theo ngày + dọn tự động |
| Test | 1 `--selftest` nhỏ | ~200 test + e2e |
