---
name: tukhoa
description: Agent ① (/tukhoa) — Nghiên cứu từ khoá theo tệp khách, chốt 10 từ khoá trụ và sinh hook cho Agent ⑦. Dùng khi bắt đầu vòng bánh đà Funnel MKT hoặc gõ /tukhoa.
---

# Funnel MKT — Lệnh `/tukhoa`

> **Thư mục gốc dự án Funnel MKT**: `C:/TOOL/funnel-mkt`
> **Trục bánh đà tích luỹ (`kho/`)**: `C:/TOOL/funnel-mkt/kho/`
> **Hồ sơ từng chiến dịch (`du-an/`)**: `C:/TOOL/funnel-mkt/du-an/`

## Quy trình bắt buộc (3 bước Bánh Đà)
1. **ĐỌC KHO**: Đọc `C:/TOOL/funnel-mkt/CLAUDE.md` và các tệp liên quan trong `C:/TOOL/funnel-mkt/kho/` trước khi làm bất kỳ việc gì. Nếu kho đã có số liệu thật, bắt buộc ưu tiên số đã kiểm chứng (không đoán mò).
2. **LÀM VIỆC**: Đọc `C:/TOOL/funnel-mkt/agents/tukhoa.md` rồi thực thi đúng theo file đó, từ Bước 0 tới Bước 7, không bỏ bước nào.

Sản phẩm/dịch vụ người dùng đưa vào: (yêu cầu của người dùng trong tin nhắn)

Nếu phần trên trống, hỏi anh/chị sản phẩm hoặc dịch vụ nào cần làm phễu rồi mới chạy. Không tự chọn thay.
   - Mọi đường dẫn tương đối (`skills/...`, `templates/...`, `kho/...`, `du-an/...`, `scripts/html-to-pdf.js`) đều tính từ gốc `C:/TOOL/funnel-mkt/`.
3. **BƠM KHO**: Ghi phát hiện/tài sản mới ngược vào `C:/TOOL/funnel-mkt/kho/` theo đúng hợp đồng đầu ra của agent.
