# Hướng Dẫn Chạy Marketing Suite Local Trên Windows

Gói này bao gồm đầy đủ toàn bộ bộ tool **Marketing Suite**, **AI Pool Router**, toàn bộ **mã nguồn Rust mới nhất**, **dữ liệu công việc / cấu hình**, **ảnh seeding (`fb-uploads`)**, và toàn bộ thư mục **`fb-crawler`** (kèm 6 profile trình duyệt Facebook đã đăng nhập, cookies, tín hiệu crawl — chỉ loại bỏ bộ nhớ cache tạm của Chrome và file lock để gói nhẹ hơn và mở sạch trên máy mới).

> **Lưu ý bảo mật:** File nén này có chứa `.token`, `.env`, `ai-pool.json`, và các profile Facebook đã đăng nhập (`fb-crawler/data/fb-profile*`). **Không chia sẻ link Google Drive hoặc file nén này cho người ngoài.**

---

## Cấu trúc thư mục trong gói

- `marketing-suite/` — Panel chính (`marketing-suite`), các binary tool (`fb-group-crawler`, `group-finder`, `seo-tool`, `warm-engage`, `seed-poster`, `web-crawler`), các script Python SEO/Backlink/GSheet, `acc-manager/`, `data/`, `.token`.
- `ai-pool/` — Router AI Pool (port `18720`) kèm `.env`.
- `fb-crawler/` — Thư mục dữ liệu, cấu hình, worker và các profile Chrome Facebook (`data/fb-profile*`).
- `fb-uploads/` — Tệp ảnh / media dùng cho seeding.
- `src/` — Toàn bộ mã nguồn Rust mới nhất (`marketing-suite-src6`, `group-finder-src`, `seo-tool-src`, `warm-engage-src`, `seed-poster-src`, `fb-crawler-rust-src4`, `web-crawler-src`) phòng trường hợp bạn muốn chỉnh sửa và build lại.
- `setup-wsl.sh`, `start-local.sh`, `stop-local.sh` — Script cài đặt và bật/tắt tự động.

---

## Cách 1 (Khuyên dùng): Chạy Full Marketing Suite trên Windows qua WSL2 Ubuntu 24.04

Vì hệ thống tool được xây dựng cho Linux (dùng `xvfb-run` để chạy trình duyệt ảo và các binary Rust x86_64), **WSL2 (Ubuntu 24.04)** trên Windows 10/11 là cách chạy **ổn định nhất, nhanh nhất, không cần biên dịch lại code** và mở trực tiếp giao diện web trên Chrome của Windows qua `http://localhost:3462`.

### Bước 1: Cài WSL2 Ubuntu 24.04 (nếu máy chưa có)
Mở **PowerShell với quyền Administrator** (chuột phải Start -> Terminal Admin) và chạy:

```powershell
wsl --install -d Ubuntu-24.04
```

Sau khi cài xong (có thể cần khởi động lại máy 1 lần), mở ứng dụng **Ubuntu 24.04** từ Start Menu, đặt username và mật khẩu Ubuntu.

### Bước 2: Giải nén file vào bên trong Ubuntu (WSL2)
Giả sử bạn tải file `marketing-suite-windows-full-20261130.tar.gz` về thư mục `Downloads` trên Windows (thay `<TenUserWindows>` bằng tên user Windows của bạn):

Mở terminal **Ubuntu 24.04** và chạy:

```bash
mkdir -p ~/install-suite
tar -xzf /mnt/c/Users/<TenUserWindows>/Downloads/marketing-suite-windows-full-20261130.tar.gz -C ~/install-suite
cd ~/install-suite/marketing-suite-local
```

> **Quan trọng:** Luôn giải nén và chạy từ `~/` (bên trong hệ thống tệp Linux của WSL), **không** chạy trực tiếp từ `/mnt/c/...` vì sẽ rất chậm và dễ lỗi khóa SQLite của Chrome profile.

### Bước 3: Chạy script cài đặt tự động (chỉ cần chạy 1 lần duy nhất)

```bash
bash setup-wsl.sh
```

Script sẽ tự động:
1. Cài `xvfb`, `python3`, `python3-requests`, `curl`, các thư viện và font cho Chrome.
2. Cài **Google Chrome** bản `.deb` ổn định cho WSL2 và gắn symlink `/usr/local/bin/chromium`.
3. Copy toàn bộ dự án, dữ liệu, `fb-crawler` (profile Facebook), `fb-uploads`, `ai-pool` và mã nguồn vào `~`.
4. Tạo symlink `/home/ethan -> $HOME` để giữ tương thích 100% với các đường dẫn trong binary.
5. Dọn sạch file khóa Chrome (`SingletonLock`, `SingletonSocket`, `SingletonCookie`).

*(Tuỳ chọn cho 2 nút SEO Vitals / Audit sâu)*: Nếu cần Lighthouse & SEOmator, cài thêm Node.js 20+ trong Ubuntu rồi chạy:
```bash
sudo npm i -g lighthouse @seomator/seo-audit
```

### Bước 4: Khởi động & mở trên trình duyệt Windows

```bash
bash ~/start-local.sh
```

Terminal sẽ in ra đường link kèm token, dạng:
```text
http://localhost:3462/?token=xxxx
```

Chỉ cần mở link đó trên **Chrome / Edge của Windows** là dùng được toàn bộ panel!

Để dừng tool:
```bash
bash ~/stop-local.sh
```

---

## Cách 2: Chạy riêng Acc Manager trực tiếp trên Windows (không cần WSL)

Nếu bạn chỉ muốn dùng công cụ **Acc Manager** (mở profile Facebook bằng Chrome thật ngay trên Windows):
1. Giải nén file `.tar.gz` trên Windows (mở PowerShell ở thư mục chứa file: `tar -xzf marketing-suite-windows-full-20261130.tar.gz`).
2. Cài **Python 3** và **Google Chrome** trên Windows.
3. Vào thư mục `marketing-suite-local\marketing-suite\acc-manager` và bấm chạy `start-panel.bat`.

---

## Tuỳ chọn: Tự sửa code & build lại binary Rust

Toàn bộ mã nguồn mới nhất đã nằm sẵn trong `~/marketing-suite-sources/` (sau khi chạy `setup-wsl.sh`):
1. Cài Rust trong WSL2:
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source "$HOME/.cargo/env"
   ```
2. Vào thư mục mã nguồn cần sửa (ví dụ `marketing-suite-src6`), chạy:
   ```bash
   cargo build --release
   cp target/release/marketing-suite ~/marketing-suite/marketing-suite
   ```
   rồi chạy lại `bash ~/start-local.sh`.
