# HeyBay Auto First-Comment (Graph API, đúng luật)

Mỗi khi **Page HeyBay** đăng bài mới → Facebook bắn webhook → server tự đăng **1 cmt brand**
(tag @HeyBay + SĐT/Zalo) và **like bài** (best-effort). Chạy trên chính Page ông bằng token hợp lệ,
không dùng nick ảo.

## Cần có 1 lần
1. **Facebook App** (developers.facebook.com → Create App → loại *Business*). Lấy **App Secret**.
2. Thêm sản phẩm **Webhooks** và **Messenger/Facebook Login** để cấp quyền Page.
3. **Page access token (long-lived)** với quyền: `pages_manage_posts`, `pages_read_engagement`,
   `pages_manage_engagement`. Lấy nhanh ở Graph API Explorer rồi đổi sang long-lived.
4. **PAGE_ID** của HeyBay.

## Chạy local để test
```powershell
cd C:\TOOL\heybay-auto-comment
$env:PAGE_ID="<id_page>"; $env:PAGE_ACCESS_TOKEN="<token>"; $env:APP_SECRET="<app_secret>"; $env:VERIFY_TOKEN="heybay123"; $env:PHONE="0901234567"; $env:ZALO="https://zalo.me/0901234567"
node index.js
```
Server mở ở `:3000/webhook`. Vì Facebook cần URL public HTTPS, dùng ngrok để lộ ra ngoài:
```powershell
ngrok http 3000
```
Lấy URL `https://xxxx.ngrok.io`.

## Nối webhook trên Facebook App
- Webhooks → **Page** → Callback URL = `https://xxxx.ngrok.io/webhook`, Verify token = `heybay123` (trùng `VERIFY_TOKEN`).
- Subscribe trường **`feed`**.
- Trong App, **Subscribe** Page HeyBay vào app.

Đăng thử 1 bài trên Page → log hiện `[cmt] ... -> ...` là chạy.

## Env
| Biến | Bắt buộc | Ghi chú |
|---|---|---|
| `PAGE_ACCESS_TOKEN` | ✅ | token long-lived của Page |
| `PAGE_ID` | ✅ | chỉ cmt bài do chính Page này đăng |
| `APP_SECRET` | ✅ | để verify chữ ký webhook |
| `VERIFY_TOKEN` | ✅ | chuỗi tự đặt, trùng với cấu hình FB |
| `PHONE`, `ZALO` | nên | thay `{{SĐT}}`/`{{ZALO}}` trong cmt |
| `LIKE_POST` | — | `0` để tắt like bài (mặc định bật) |
| `PORT`, `GRAPH_VER` | — | mặc định 3000, v21.0 |

Tự kiểm logic: `node index.js --selftest`.

## Giới hạn đã biết (shortcut)
- **Không auto-ghim cmt**: Graph API không có API pin comment ổn định → ghim tay 1 chạm trên Page.
- **Dedup trong bộ nhớ**: mất khi restart. Page đăng dày thì nâng cấp lưu `post_id` ra file/Redis.
- **Mẫu cmt** nằm trong `index.js` (mảng `TEMPLATES`). Sửa trực tiếp ở đó; nguồn nội dung: `..\CONTENT-CMT-BRAND-HEYBAY.md`.
- Token long-lived ~60 ngày, hết hạn phải cấp lại.
