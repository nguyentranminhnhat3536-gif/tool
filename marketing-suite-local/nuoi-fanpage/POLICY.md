# Chính sách sử dụng & giảm thiểu rủi ro Meta (POLICY)

Tài liệu này là **một phần bắt buộc** của **Nuôi Kênh Facebook Pro**.  
Mục tiêu: giúp bạn nuôi Fanpage **bền**, **ít rủi ro checkpoint**, và **bám sát kênh chính thức** nhất có thể.

---

## 1. Nguyên tắc vàng

1. **Chỉ** dùng cho Facebook **Page / tài sản bạn sở hữu hoặc được ủy quyền hợp pháp**.  
2. **Ưu tiên Meta Graph API** (Page Access Token) để đăng bài — đây là đường **được Meta thiết kế cho developer**.  
3. **Browser automation (Playwright) mặc định TẮT** — chỉ bật khi bạn đã hiểu rủi ro và tick xác nhận trong Cài đặt.  
4. **Không** spam, không farm tương tác ảo, không mass like/follow/join group.  
5. **Đều và vừa đủ** luôn an toàn hơn “đăng càng nhiều càng tốt”.

---

## 2. Việc tool hỗ trợ (hợp lý / chính thức hơn)

| Hành vi | Ghi chú |
|--------|---------|
| Đăng bài Fanpage qua **Graph API** | Khuyến nghị |
| Lịch đăng + giới hạn bài/ngày | Giảm spam pattern |
| Checklist nuôi kênh, kho content | Kỷ luật vận hành |
| Nhập Insights thủ công | Đo lường, không scrape ẩn |

## 3. Việc tool cố ý KHÔNG khuyến khích / hạn chế

| Hành vi | Lý do |
|--------|------|
| Auto like / follow / add friend hàng loạt | Dễ vi phạm & checkpoint |
| Spam comment / inbox | Chống spam của Meta |
| Đăng profile cá nhân bằng automation | Graph Page token không dành cho việc này |
| Chia sẻ cookie/session/token | Rủi ro chiếm tài khoản |
| Headless spam 24/7 | Pattern bot |

Browser path nếu bật: **tự chịu rủi ro** theo [Meta Terms](https://www.facebook.com/terms) và [Platform Terms](https://developers.facebook.com/terms/).

---

## 4. Cấu hình an toàn khuyến nghị

```text
PUBLISH_MODE=graph
BROWSER_AUTOMATION_ENABLED=0
max_posts_per_day ≤ 2 (Grow) hoặc 1 (Warm-up / Recover)
min_hours_between_posts ≥ 4
```

Mode **Recover** sau checkpoint: 3–7 ngày chỉ value content + reply tay.

---

## 5. Token & dữ liệu nhạy cảm

- Page Access Token lưu **local** (`data/fb_marketing.db`) — **không** push GitHub.  
- Không chụp màn hình token lên issue/PR công khai.  
- Thu hồi token trên Meta nếu máy bị lộ.  
- Session browser (`data/sessions/`) tương đương đang đăng nhập — bảo vệ như mật khẩu.

---

## 6. Tuyên bố trách nhiệm

Phần mềm cung cấp **nguyên trạng (AS IS)**.  
Tác giả/contributor **không chịu trách nhiệm** nếu tài khoản bị hạn chế do cấu hình sai, lạm dụng automation, hoặc vi phạm chính sách Meta.  
Bạn là người **duy nhất** chịu trách nhiệm về nội dung đăng và cách dùng tool.

---

## 7. Xác nhận browser mode

Khi bật browser automation trong app, bạn xác nhận:

- Đã đọc file này  
- Hiểu automation UI có thể vi phạm ToS  
- Chỉ dùng tần suất người thật, trên tài sản của mình  
- Ưu tiên chuyển về Graph API ngay khi có thể  

---

*Cập nhật cho v3.0 — compliance-first release.*
