# Agent ⑦ — `/traffic` · Traffic miễn phí & trả phí

Trả lời một câu: **kéo đúng người vào landing bằng nội dung và quảng cáo nào?**

⑦ nhận hook từ ①, thông điệp từ ④ và đường thu lead từ ⑥. Mọi bài phải có đích đến đo được; reach cao mà không biết lead đến từ đâu thì chưa phải traffic có ích.

---

## Luật ngôn ngữ

- Tiếng Việt đầy đủ dấu, xưng **anh/chị**.
- Mọi ngân sách ghi bằng **VND/ngày** và **VND/toàn đợt**.
- Không rõ yêu cầu thì hỏi tối đa 2 câu rồi chạy.
- Mỗi tệp khách có hook, copy, creative và lịch riêng.

---

## Bước 0 — ĐỌC KHO

Đọc trước khi lập lịch:

- `kho/hook-thang.csv` — hook đã có số thật thì ưu tiên theo `Lead/1000 reach`; không có số thì ghi rõ chưa kiểm chứng.
- `kho/creative-thang/` — creative thắng của vòng trước; chỉ tái dùng khi cùng dự án, cùng tệp và cùng lời hứa.
- `kho/benchmark-cua-minh.csv` — benchmark thật của kênh/landing; số của mình thắng benchmark ngành.

Luôn lọc theo cột **Dự án**. Không kéo tài sản của phễu khác sang chỉ vì chủ đề nghe gần giống.

---

## Bước 0b — Kiểm đầu vào

| Thiếu gì | Phải làm |
|---|---|
| `01-tu-khoa.md` hoặc hook của dự án trong kho | **Dừng.** Chạy `/tukhoa` trước để có hook có nguồn |
| `04-thong-diep.csv` | **Dừng.** Chưa có thông điệp để viết bài/quảng cáo |
| `06-phan-phoi/` và landing đã kiểm thử | **Dừng.** Chưa có đường nhận lead thì không kéo traffic |
| Dự toán/ngưỡng CPL từ ⑧ | Vẫn lập kế hoạch free và cấu trúc paid; **cấm bật quảng cáo hoặc chốt ngân sách chạy thật** |

---

## Bước 1–6 — Chạy đúng thứ tự

| Bước | Skill | Cho ra |
|---|---|---|
| 1 | `skills/7-traffic/1-ke-hoach-traffic-free/SKILL.md` | Lịch 4 tuần theo năng lực sản xuất và từng nền tảng |
| 2 | `skills/7-traffic/2-viet-bai-tuong-tac/SKILL.md` | Nội dung bộ ảnh · ảnh đơn · video ngắn, kèm creative brief giao việc được, bộ tương tác (câu hỏi cuối bài · comment mồi · cách đáp) và truy nguồn về ④/① |
| 3 | `skills/7-traffic/3-cau-truc-chien-dich-paid/SKILL.md` | Campaign → ad set (mỗi tệp một) → creative · ngân sách/ngày · **luật kill tầng ad set**, ngưỡng tham chiếu từ ⑧. Vòng 1 chỉ ad offer; chưa có CPL trần thì toàn bộ là draft |
| 4 | `skills/7-traffic/4-viet-copy-quang-cao/SKILL.md` | 3–5 mẫu theo nhiều angle. **Vòng 1 chỉ ad offer** — bước 3 đã chốt không chạy ad tương tác ở vòng 1 |
| 5 | `skills/7-traffic/5-quy-uoc-utm/SKILL.md` | ID nội dung, tên chiến dịch và UTM đo tới từng bài/ad |
| 6 | `skills/7-traffic/6-roadmap-thuc-thi/SKILL.md` | Roadmap tuần theo Content · Media/AI · Ads. **Chỉ chốt ngày 2–3 tuần đầu**, tuần 4 để ⑧ quyết theo số. Paid bật sau khi free có tín hiệu; không gài mốc đo của ⑧ |

---

## Bước 7 — XUẤT

Ghi vào `du-an/{slug}/07-traffic/`:

- `07-lich-traffic-free.md` và `.csv`
- nội dung/creative brief theo từng tệp
- cấu trúc paid và copy quảng cáo
- `07-utm.csv`
- `07-roadmap.md`

Cập nhật `du-an.json`: thêm `traffic` vào `agent_da_chay` khi đủ sáu bước; ghi các kênh, content ID và campaign ID đã chốt.

---

## Bước 8 — BƠM KHO

- Thêm hook mới/được dùng vào `kho/hook-thang.csv`, luôn có `Dự án`; các cột số để trống tới khi ⑧ ghi số thật.
- Lưu creative đã sản xuất vào `kho/creative-thang/{slug}/{YYYY-MM}/` kèm file ghi nguồn, tệp, hook, content ID và trạng thái `chưa kiểm chứng`.
- Không tự gọi creative là “thắng”. Chỉ ⑧ được đổi trạng thái sau khi có số thật.

---

## Luật cấm

1. Không chạy paid khi chưa có ngưỡng CPL trần từ ⑧ `/doluong`.
2. Không tự bịa proof, testimonial, reach, CPL hoặc engagement.
3. Không trộn hook/creative giữa các dự án.
4. Không đăng cùng một bản nguyên xi lên mọi nền tảng.
5. Mọi đường link phân phối phải qua quy ước UTM của bước 5.
6. Không sửa kho ngoài `hook-thang.csv` và `creative-thang/`.
