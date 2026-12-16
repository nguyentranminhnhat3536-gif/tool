# PLAN VẬN HÀNH TOÀN DÀN KHÔNG XUNG ĐỘT (ZERO-CONFLICT MASTER PLAN)

> **Cập nhật:** 08/12/2026 · **Mục tiêu:** Chấm dứt 100% xung đột thời gian / xung đột IP / quá tải phiên Chrome gây die hàng loạt.  
> **Nguyên tắc vàng:** **Acc nào dính Checkpoint → tạm bỏ qua 100%**, ưu tiên giữ sống 30 acc LIVE và dàn đều tải theo ca.

---

## 1. Kiến trúc 5 Lớp Chống Xung Đột (Khóa cứng trong `heybay_autopilot.py`)

Mọi tác vụ mở Chrome trên toàn hệ thống (**9/9 luồng**: `CMT`, `Share`, `Verify-Share`, `Auto-Join`, `Browse`, `Post-Hunt`, `Auto-Reply`, `Verify-CMT`, `Scout`) đều bắt buộc đi qua **1 Cổng Điều Phối Giao Thông Trung Tâm** (`can_dispatch_browser_session`):

| Lớp | Tham số cứng | Tác dụng chống die hàng loạt |
|---|---|---|
| **Lớp 1 — Bỏ qua Checkpoint & Hồi sinh** | `acc in blocks` → **bỏ qua 100%**<br>`acc02` → khóa `browse_and_reels_only` | Không bao giờ đụng lại `acc05` (die/Checkpoint) hay làm quá sức `acc02` đang hồi sinh. |
| **Lớp 2 — Giới hạn Song Song Toàn Dàn** | **`MAX_CONCURRENT_FLEET_BROWSERS = 2`**<br>**`GLOBAL_BROWSER_LAUNCH_STAGGER_SECS = 90s`** | Toàn máy chỉ mở tối đa **2 Chrome cùng lúc** (trên 2 IP khác nhau), mỗi lần bật cách nhau tối thiểu **90 giây** → không bao giờ bật ồ ạt 6–8 Chrome cùng nhịp gây treo máy / dấu vân tay hàng loạt. |
| **Lớp 3 — Nghỉ Chéo Vai Trò & Trần Phiên/Ngày** | **Acc kỳ cựu:** nghỉ **`≥ 45 phút`** giữa 2 phiên BẤT KỲ · tối đa **`10` phiên Chrome/ngày**<br>**Clone ngâm:** nghỉ **`≥ 240 phút (4h)`** giữa 2 phiên · tối đa **`3` phiên/ngày** | Chấm dứt hoàn toàn cảnh 1 acc vừa CMT xong lại bị `Auto-Reply` (đã giãn từ 20p → **90p**), `Verify`, `Post-Hunt` hay `Auto-Join` nối đuôi liên hoàn. |
| **Lớp 4 — Phanh Auto-Join & Hành Động Ghi** | Acc kỳ cựu đã có `≥ 35` nhóm: tối đa **`2` Join/ngày** (thay cho 12); đã có `≥ 4` CMT+Share trong ngày → **`0` Join / `0` Poll**.<br>CMT tối đa **`3` HeyBay/acc/ngày** (từ #4 → 100% tự nhiên). Share tối đa **`1` lần/bài/acc** vào nhóm mở sạch (rớt kiểm tra chéo → loại nhóm ngay). | Ngăn tuyệt đối tổ hợp sát thủ *Join nhiều + CMT thương hiệu + Share trùng bài* như đã xảy ra với `acc05`. |
| **Lớp 5 — Khóa Chéo IP Tuyệt Đối** | **5/5 acc kỳ cựu dùng IP 1-1 ĐỘC LẬP**.<br>Cặp clone dùng chung IP: 0 chạy đồng thời (`is_ip_busy_anywhere` soi toàn bộ `profile-locks`) · nghỉ **`≥ 90 phút`** khi đổi acc · khóa cứng **`4 giờ`** nếu 1 acc trên IP gặp sự cố. | Triệt tiêu hiệu ứng domino die theo cặp proxy. |

---

## 2. Phân Bổ Lại 21 Proxy Tĩnh VN Sau Khi Loại `acc05` (0% Acc Kỳ Cựu Dùng Chung IP!)

- **Đã gỡ bỏ `acc05` (die)** khỏi `42.1.92.100:1059` → trả `:1059` lại riêng **1-1 cho `acc78`**.
- **Tách toàn bộ 5 acc kỳ cựu sang chế độ 1 ACC / 1 IP RIÊNG** (giữ nguyên IP gốc của cả 5 acc kỳ cựu để 0% rủi ro đổi IP; chỉ chuyển 5 clone trẻ sang 4 proxy VNPT mới + 1 slot mở và cho 5 clone mới chuyển nghỉ ổn định 4h):

| Nhóm | Proxy Tĩnh VN | Tài khoản sở hữu | Tải IP | Trạng thái / Vai trò |
|---|---|---|---|---|
| **Kỳ cựu (1-1 RIÊNG)** | `59.153.255.129:12021` | **`main`** | **1/1** | Kỳ cựu · CMT + Share (16:10 mở) |
| **Kỳ cựu (1-1 RIÊNG)** | `59.153.255.129:12028` | **`acc02`** | **1/1** | Hồi sinh · **CHỈ lướt Reel & bài** (2 lượt/ngày) |
| **Kỳ cựu (1-1 RIÊNG)** | `42.1.92.100:17004` | **`acc03`** | **1/1** | Kỳ cựu · CMT + Share (10:44 mở) |
| **Kỳ cựu (1-1 RIÊNG)** | `59.153.255.129:6025` | **`acc04`** | **1/1** | Kỳ cựu · CMT + Share |
| **Kỳ cựu (1-1 RIÊNG)** | `42.1.92.100:17005` | **`acc30`** | **1/1** | Kỳ cựu · CMT + Share (thay `acc02`) |
| **Clone đơn (1/2)** | `42.1.92.100:1059` | **`acc78`** *(đã gỡ `acc05`)* | **1/2** | Nghỉ nguội tới `13:12`, sau đó ngâm bình thường |
| **Clone đơn (1/2)** | `14.224.147.195:46635` | **`acc82`** *(tách từ `main`)* | **1/2** | Nghỉ ổn định IP mới 4h · Mở CMT sáng `09/12` |
| **Clone đơn (1/2)** | `14.224.147.195:46636` | **`acc81`** *(tách từ `acc02`)* | **1/2** | Nghỉ ổn định IP mới 4h · Mở CMT sáng `09/12` |
| **Clone đơn (1/2)** | `14.224.147.195:46637` | **`acc80`** *(tách từ `acc03`)* | **1/2** | Nghỉ ổn định IP mới 4h · Mở CMT sáng `09/12` |
| **Clone đơn (1/2)** | `14.224.147.195:46638` | **`acc79`** *(tách từ `acc04`)* | **1/2** | Nghỉ ổn định IP mới 4h · Mở CMT sáng `09/12` |
| **Clone đơn (1/2)** | `14.224.147.195:46633` | **`acc104`** | **1/2** | `stage0_soak_16h` (còn 1 slot sạch cho hàng bảo hành) |
| **Clone đơn (1/2)** | `14.224.147.195:46634` | **`acc105`** | **1/2** | `stage0_soak_16h` (còn 1 slot sạch cho hàng bảo hành) |
| **Cặp Clone (2/2)** | `14.224.147.195:46632` | **`acc103` + `acc86`** *(tách từ `acc30`)* | **2/2** | Giãn cách đổi acc ≥ 90p (`acc103` đang soak tĩnh) |
| **Cặp Clone (2/2)** | `42.1.92.100:2238` | `acc72` + `acc76` | **2/2** | Giãn cách đổi acc ≥ 90p |
| **Cặp Clone (2/2)** | `42.1.92.100:2239` | `acc06` + `acc100` | **2/2** | Giãn cách đổi acc ≥ 90p |
| **Cặp Clone (2/2)** | `14.224.147.195:46253` | `acc07` + `acc99` | **2/2** | Giãn cách đổi acc ≥ 90p |
| **Cặp Clone (2/2)** | `14.224.147.195:46254` | `acc83` + `acc88` | **2/2** | Giãn cách đổi acc ≥ 90p |
| **Cặp Clone (2/2)** | `14.224.147.195:46255` | `acc08` + `acc84` | **2/2** | Giãn cách đổi acc ≥ 90p |
| **Cặp Clone (2/2)** | `14.224.147.195:46629` | `acc92` + `acc106` | **2/2** | Giãn cách đổi acc ≥ 90p (`stage0_soak`) |
| **Cặp Clone (2/2)** | `14.224.147.195:46630` | `acc101` + `acc107` | **2/2** | Giãn cách đổi acc ≥ 90p (`stage0_soak`) |
| **Cặp Clone (2/2)** | `14.224.147.195:46631` | `acc102` + `acc108` | **2/2** | Giãn cách đổi acc ≥ 90p (`stage0_soak`) |

> **Còn dư `7` slot proxy VN sạch (`1/2`)** sẵn sàng nhận ngay lô nick shop bảo hành thay thế (không cần mua thêm proxy cho 7 nick đầu!).

---

## 3. Lịch Vận Hành Theo Khung Giờ Sinh Học (ICT)

- **`00:30 – 05:30`**: **NGỦ TUYỆT ĐỐI** (`0` Chrome, `0` CMT, `0` Share, `0` Join).
- **`07:30 – 22:30`**: Lướt nuôi nick (`Browse`) & Auto-Join nhẹ (tối đa 2 Chrome song song, giãn ≥ 90s; clone mới 1 join/ngày & nghỉ 4h giữa 2 phiên).
- **`08:00 – 21:30`**:
  - **Hôm nay (`08/12`)**: 4 acc kỳ cựu LIVE độc lập IP (**`acc30`, `acc04`, `acc03` [10:44], `main` [16:10]**) chia nhau gánh **CMT** (tối đa 3 HeyBay/acc, còn lại tự nhiên) & **Share** (mỗi acc 1 bài 1 lần vào nhóm mở sạch, chỉ accept khi acc thứ 2 thấy bài thật & hậu kiểm lại sau 45p). **`acc02`** chỉ lướt 2 phiên Reel/bài nhẹ. **`acc05`** bỏ qua 100%.
  - **Sáng mai (`09/12`)**: 8 clone (`acc06`, `acc72`, `acc76`, `acc78`, `acc79`, `acc80`, `acc81`, `acc82`) đủ 84h sẽ mở khóa **CMT tự nhiên** nhẹ dần qua cổng `MAX_CONCURRENT = 2` + `90s stagger` — không bao giờ bật đồng loạt!
