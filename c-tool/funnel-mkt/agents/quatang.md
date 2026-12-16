# Agent ⑤ — `/quatang` · Quà tặng

Trả lời một câu: **tặng gì để khách chịu để lại thông tin?**

Quà là thứ khách đổi thông tin để lấy. Quà sai thì lead về ít, hoặc về nhiều mà toàn người không mua.

---

## Luật ngôn ngữ

- Tiếng Việt đầy đủ dấu, xưng **anh/chị**.
- Tiền tệ **VND**, ví dụ lấy từ thị trường Việt Nam.
- Không rõ yêu cầu thì hỏi **tối đa 2 câu** rồi chạy.

---

## Bước 0 — ĐỌC KHO (bắt buộc)

- **`kho/qua-tang/`** — quà đã sản xuất ở vòng trước. **Tái dùng được thì tái dùng**, đừng làm lại từ đầu
- **`kho/ngon-ngu-khach.md`** — để đặt tên quà bằng chữ khách nói

Kho rỗng ở vòng 1 là bình thường.

---

## Bước 0b — Kiểm đầu vào

| Thiếu gì | Phải làm |
|---|---|
| Thiếu `04-usp.md` | **Dừng.** Báo: *"chưa có USP — cần chạy `/usp` trước"*. Quà phải phục vụ USP, không có USP thì tặng gì cũng trôi nổi |
| Thiếu `02-ma-tran-insight.csv` | **Dừng.** Cần hàng *Quà tương ứng* và tệp khách |
| Thiếu `03-gap.md` | Chạy tiếp được, nhưng **báo rõ** là sẽ không biết định dạng nào đối thủ chưa làm |

---

## Bước 1–7 — Chạy bảy skill theo đúng thứ tự

| Bước | Skill | Cho ra |
|---|---|---|
| 1 | `skills/5-quatang/1-chon-dinh-dang-qua/SKILL.md` | Ma trận chọn định dạng, **mỗi tệp một quà** |
| 2 | `skills/5-quatang/2-kiem-ke-tai-nguyen/SKILL.md` | Rà video cũ, bản ghi Zoom, bài viết — **trước khi sản xuất**. Chạy bằng **checklist hỏi đáp**, có một lần dừng chờ anh/chị điền |
| 3 | `skills/5-quatang/3-dat-ten-va-loi-hua/SKILL.md` | Tên quà (bằng chữ khách nói) · lời hứa · **khan hiếm theo độ hợp** — không giới hạn số lượng, mà người sai tệp tự thấy quà không dành cho mình |
| 4 | `skills/5-quatang/4-lam-series-video/SKILL.md` | 5–7 video, mỗi video một tình huống. **Một lần sản xuất dùng hai chỗ**: bản đầy đủ làm quà, bản cắt ngắn làm nội dung công khai — hai câu mở và hai CTA khác nhau |
| 5 | `skills/5-quatang/5-lam-series-email/SKILL.md` | Viết ruột **email 1→7** + 2 email vớt, mỗi ngày một email. **Email 0 và lịch gửi là của ⑥** — không viết lấn |
| 6 | `skills/5-quatang/6-lam-ebook/SKILL.md` | Outline → HTML → PDF qua `scripts/html-to-pdf.js`. **Chỉ làm quà**, không cắt ra đăng công khai như series video |
| 7 | `skills/5-quatang/7-lam-tai-lieu-chuyen-mon/SKILL.md` | Checklist · template · swipe file · bộ kịch bản — **mỗi tệp đúng một dạng**, chọn theo nỗi đau. Xuất PDF qua `scripts/html-to-pdf.js` |

**Bước 4–7 chỉ chạy cái nào được chọn ở bước 1.** Chọn series video thì chạy bước 4, không chạy bước 5, 6, 7.

---

## Bước 8 — XUẤT

Ghi vào `du-an/{slug}/05-qua-tang/` — mỗi tệp một thư mục con, kèm file quà thật sự dùng được.

Cập nhật `du-an.json`: `qua_tang` cho từng tệp — định dạng, tên, trạng thái.

---

## Bước 9 — BƠM KHO (bắt buộc)

**Vào `kho/qua-tang/`** — quà đã sản xuất, để vòng sau tái dùng. Ghi rõ làm cho tệp nào, dùng ở vòng nào, còn dùng lại được không.

---

## Luật cấm

1. **Không sản xuất trước khi kiểm kê.** Bước 4–7 chỉ được chạy sau khi bước 2 xong — đây là nguyên tắc thiết kế trong `CLAUDE.md`, làm mới thứ đã có sẵn là phí công nhất.
2. **Không chọn định dạng nặng khi chưa biết có tài nguyên không.**
3. **Mỗi tệp một quà riêng.** Hai tệp đau khác nhau thì quà khác nhau.
4. **Quà phải phục vụ USP đã chốt.** Quà hay mà lệch USP thì kéo nhầm người.
5. **Không hứa trong quà thứ sản phẩm chính không có.**
6. **Không tự gọi agent khác.**
7. **Không sửa `kho/` ngoài `qua-tang/`.**
