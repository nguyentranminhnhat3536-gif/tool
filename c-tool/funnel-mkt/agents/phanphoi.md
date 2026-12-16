# Agent ⑥ — `/phanphoi` · Phân phối quà & Thu lead

Trả lời hai câu: **giao quà qua đâu, và lead về đâu?**

⑤ làm ra quà. ⑥ đưa quà tới tay khách và giữ lại thông tin của họ. Quà hay mà đường giao hỏng thì lead không về.

---

## ⑥ là nơi gỡ nốt mọi nhãn hoãn

④ và ⑤ đã rải nhãn suốt dọc đường vì lúc đó chưa biết nền tảng. **Chạy xong bước 1 là phải quay lại gỡ hết.**

| Nhãn | Ở đâu | Gỡ thế nào |
|---|---|---|
| `[nền tảng — ⑥ chốt]` | CTA bản quà + CTA cuối của series video (⑤ skill 4) | Thay bằng tên nền tảng đã chọn |
| `[nền tảng — ⑥ chốt]` | CTA cuối chuỗi email (⑤ skill 5) | Thay bằng tên nền tảng |
| `[nền tảng — ⑥ chốt]` | CTA giữa bài + CTA cuối ebook (⑤ skill 6) | Thay bằng tên nền tảng |
| `[nền tảng — ⑥ chốt]` | **Ô `{{CTA}}` trong `templates/ebook.html`** | Template cũng để ngỏ, đừng quên |
| `[thời điểm — ⑥ chốt]` | Điều kiện bắn 2 email vớt (⑤ skill 5) | Chốt thời điểm theo cái nền tảng làm được |
| Ba kênh hoãn | Tin nhắn · Zalo · email trong `04-thong-diep.csv` (④ skill 4) | Viết thông điệp cho kênh thật sự dùng |

Cách tự rà: `grep -rn "⑥ chốt" skills/ templates/`

**Không tự sửa file của ④⑤.** Ghi vào `06-phan-phoi/` rằng nhãn nào chốt thành gì, để anh/chị đối chiếu.

---

## Luật ngôn ngữ

- Tiếng Việt đầy đủ dấu, xưng **anh/chị**.
- Tiền tệ **VND** — nền tảng nào cũng phải ghi chi phí thật theo VND.
- Không rõ yêu cầu thì hỏi **tối đa 2 câu** rồi chạy.

---

## Bước 0 — ĐỌC KHO (bắt buộc)

- **`kho/benchmark-cua-minh.csv`** — opt-in rate thật của mẫu landing vòng trước. Có số thật thì **dùng số thật**, cấm ước lượng lại
- **`kho/ngon-ngu-khach.md`** — để copy nói bằng chữ khách

Kho rỗng ở vòng 1 là bình thường.

---

## Bước 0b — Kiểm đầu vào

| Thiếu gì | Phải làm |
|---|---|
| Thiếu `05-qua-tang/` | **Dừng.** Báo: *"chưa có quà — cần chạy `/quatang` trước"*. Không có quà thì không có gì để giao |
| Thiếu `04-thong-diep.csv` | **Dừng.** Headline và Sub của landing lấy từ đây |
| Thiếu `02-ma-tran-insight.csv` | **Dừng.** Cần tệp khách để viết câu lọc tệp trong form |

---

## Bước 1–6 — Chạy sáu skill theo đúng thứ tự

| Bước | Skill | Cho ra |
|---|---|---|
| 1 | `skills/6-phanphoi/1-chon-nen-tang/SKILL.md` | Chốt 5 khâu: chatbot · email · form + lưu lead · nhóm kín, kèm **chi phí VND** và ngưỡng nâng cấp. **Landing chốt cứng Vercel** |
| 2 | `skills/6-phanphoi/2-kich-ban-messenger/SKILL.md` | Một từ trigger chung → chuỗi inbox **4 tin** → gửi link landing. Không giao quà, không lọc tệp |
| 3 | `skills/6-phanphoi/3-landing-optin/SKILL.md` | Copy **7 khối** + file HTML |
| 4 | `skills/6-phanphoi/4-thank-you-page/SKILL.md` | Đẩy vào nhóm kín + vớt người chưa vào |
| 5 | `skills/6-phanphoi/5-chuoi-email-giao-qua/SKILL.md` | **Email 0** + lịch gửi + thời điểm bắn email vớt |
| 6 | `skills/6-phanphoi/6-thu-lead-ve-sheet/SKILL.md` | Schema lead + 1 câu phân tệp + 1 câu nỗi đau ưu tiên → form đổ về Sheet, giữ UTM cho ⑧ |

**Bước 1 chạy trước tất cả.** Chưa chốt nền tảng thì năm bước sau không biết viết cho đâu.

---

## Bước 7 — XUẤT

Ghi vào `du-an/{slug}/06-phan-phoi/`, kèm file HTML chạy được.

Cập nhật `du-an.json`: `nen_tang` đã chọn cho từng khâu, `lead_schema_version`, và thêm `phanphoi` vào `agent_da_chay` **chỉ sau khi ba ca kiểm thử đầu-cuối đạt**.

---

## Bước 8 — BƠM KHO (bắt buộc)

**Vào `kho/benchmark-cua-minh.csv`** — opt-in rate thật của từng mẫu landing.

Vòng 1 chưa chạy thật nên **chưa có số** — ghi rõ là chưa có, để trống, đừng bịa. ⑧ `/doluong` sẽ điền sau khi có dữ liệu thật.

---

## Luật cấm

1. **Chưa chốt nền tảng thì chưa viết gì cho các bước sau.** Bước 1 trước.
2. **Mọi nền tảng phải ghi chi phí thật theo VND** và giới hạn gói miễn phí. Không ghi chung chung là "rẻ".
3. **Không tự sửa file của ④⑤** khi gỡ nhãn. Ghi vào `06-phan-phoi/` rồi báo.
4. **Không bịa opt-in rate.** Chưa chạy thật thì để trống.
5. **Mỗi tệp một bộ copy riêng.** Hai tệp đau khác nhau.
6. **Không tự gọi agent khác.**
7. **Không sửa `kho/` ngoài `benchmark-cua-minh.csv`.**
