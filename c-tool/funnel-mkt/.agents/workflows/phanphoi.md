---
name: phanphoi
description: Agent ⑥ (/phanphoi) — Thiết kế kênh phân phối quà & thu lead (Landing opt-in, Thank-you, kịch bản Messenger, chuỗi Email 7 ngày, dự toán CFO). Dùng ở bước ⑥ hoặc gõ /phanphoi.
---

# Funnel MKT — Lệnh `/phanphoi`

> **Thư mục gốc dự án Funnel MKT**: `C:/TOOL/funnel-mkt`
> **Trục bánh đà tích luỹ (`kho/`)**: `C:/TOOL/funnel-mkt/kho/`
> **Hồ sơ từng chiến dịch (`du-an/`)**: `C:/TOOL/funnel-mkt/du-an/`

## Quy trình bắt buộc (3 bước Bánh Đà)
1. **ĐỌC KHO**: Đọc `C:/TOOL/funnel-mkt/CLAUDE.md` và các tệp liên quan trong `C:/TOOL/funnel-mkt/kho/` trước khi làm bất kỳ việc gì. Nếu kho đã có số liệu thật, bắt buộc ưu tiên số đã kiểm chứng (không đoán mò).
2. **LÀM VIỆC**: Đọc `C:/TOOL/funnel-mkt/agents/phanphoi.md` rồi thực thi đúng theo file đó, không bỏ bước nào.

Sản phẩm/dịch vụ người dùng đưa vào: (yêu cầu của người dùng trong tin nhắn)

Nếu phần trên trống, hỏi anh/chị sản phẩm hoặc dịch vụ nào cần làm phễu rồi mới chạy. Không tự chọn thay.
   - Mọi đường dẫn tương đối (`skills/...`, `templates/...`, `kho/...`, `du-an/...`, `scripts/html-to-pdf.js`) đều tính từ gốc `C:/TOOL/funnel-mkt/`.
3. **BƠM KHO**: Ghi phát hiện/tài sản mới ngược vào `C:/TOOL/funnel-mkt/kho/` theo đúng hợp đồng đầu ra của agent.
