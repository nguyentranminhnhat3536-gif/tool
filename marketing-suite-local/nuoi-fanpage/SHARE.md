# Chia sẻ tool / đưa lên GitHub

## A. Đưa lên GitHub (khuyên dùng)

### 1. Tạo repo trống trên GitHub
- Tên gợi ý: `nuoi-kenh-facebook-pro` hoặc `fb-page-nurture-studio`
- **Public** nếu muốn mọi người clone
- **Không** tick “Add README” nếu bạn đã có sẵn file trong máy (tránh conflict)

### 2. Trên máy (PowerShell) — trong thư mục project

```powershell
cd "D:\tool tự làm\marketting fb"

# Đảm bảo không dính data nhạy cảm
# data/*.db, data/sessions, .env đã nằm trong .gitignore

git init
git add .
git status
# Kiểm tra KHÔNG thấy: *.db, sessions/, token, .env

git commit -m "Release v3.0.0 — compliance-first Facebook Page nurture studio"
git branch -M main
git remote add origin https://github.com/hieutdbc/nuoi-kenh-facebook-pro.git
git push -u origin main
```

### Repo công khai (đã publish)

**https://github.com/hieutdbc/nuoi-kenh-facebook-pro**

### 3. Mô tả repo (GitHub About)

```
Local-first Facebook Page nurture studio: Graph API posting, health score,
content bank, safe scheduler. Browser automation off by default.
```

Topics gợi ý: `facebook`, `graph-api`, `streamlit`, `page-management`, `content-calendar`

### 4. Người khác tải về xài

```bash
git clone https://github.com/hieutdbc/nuoi-kenh-facebook-pro.git
cd nuoi-kenh-facebook-pro

# Windows
install.bat
run.bat

# macOS / Linux
chmod +x install.sh run.sh
./install.sh
./run.sh
```

Mở http://localhost:8501 → cấu hình **Page Access Token** → nuôi kênh.

---

## B. Chia sẻ file ZIP (không Git)

### Tạo gói phát hành sạch

**Windows (PowerShell):**

```powershell
cd "D:\tool tự làm\marketting fb"
powershell -ExecutionPolicy Bypass -File scripts\make_release_zip.ps1
```

File ra: `dist/nuoi-kenh-facebook-pro-v3.zip`  
(đã loại `.venv`, `data/sessions`, `*.db`, `__pycache__`)

Gửi ZIP qua Drive/Zalo… kèm dòng:

> Giải nén → chạy `install.bat` → `run.bat` → đọc `POLICY.md` & `README.md`.  
> Cần Page Access Token từ Meta for Developers.

---

## C. Checklist trước khi public

- [ ] `git status` không có token / db / sessions  
- [ ] `LICENSE` + `POLICY.md` + `SECURITY.md` có trong repo  
- [ ] README hướng dẫn Graph API rõ  
- [ ] Không hard-code secret trong code  
- [ ] Version trong `config/settings.py` khớp CHANGELOG  

---

## D. Điều nên nói khi share (minh bạch)

> Tool **local**, ưu tiên **Graph API chính thức**, browser bot **tắt mặc định**.  
> Không phải tool spam. Bạn tự chịu trách nhiệm nội dung & tuân thủ Meta.
