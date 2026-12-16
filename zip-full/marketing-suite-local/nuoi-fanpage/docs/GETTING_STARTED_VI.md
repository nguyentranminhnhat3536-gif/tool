# Bắt đầu trong 10 phút (tiếng Việt)

## 1. Cài & mở app

```bash
git clone https://github.com/hieutdbc/nuoi-kenh-facebook-pro.git
cd nuoi-kenh-facebook-pro
```

- Windows: `install.bat` rồi `run.bat`
- Mac/Linux: `./install.sh` rồi `./run.sh`

Mở http://localhost:8501

## 2. Lấy Page Access Token (bắt buộc để đăng chính thức)

1. https://developers.facebook.com/ → tạo App  
2. https://developers.facebook.com/tools/explorer/  
3. Chọn Page của bạn  
4. Quyền tối thiểu gợi ý: `pages_show_list`, `pages_read_engagement`, `pages_manage_posts`  
5. Generate Access Token → copy  

## 3. Dán vào tool

**Tài khoản / Graph API** → thêm Fanpage:

- Tên page  
- Graph Page ID (số)  
- Page Access Token  

App sẽ test token khi lưu (nếu Meta trả lỗi, kiểm tra quyền/hết hạn).

## 4. Nuôi kênh

1. **Nuôi kênh** → tạo kênh, mode **Warm-up** nếu mới  
2. **Kho nội dung** → seed mẫu, sửa caption  
3. **Sinh lịch thông minh**  
4. Giữ **Scheduler** bật khi cần auto-publish  
5. Mỗi ngày làm **Checklist** (reply tay)  

## 5. An toàn

- Giữ publish mode = **graph**  
- Browser automation **TẮT**  
- Đọc `POLICY.md`  

Chúc anh nuôi page khỏe và bền!
