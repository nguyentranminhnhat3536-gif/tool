# KẾ HOẠCH CHỐT — Hệ thống Funnel Marketing 8 Agent

> Bản chốt kỹ thuật, thống nhất ngày 11/09/2026. Mọi đợt build sau đều bám theo file này.
> Người dùng cuối đọc `HUONG-DAN-CHO-NGUOI-DUNG.md` thay vì file này.

---

## 1. Bối cảnh

Cần **8 Agent riêng biệt**, mỗi Agent một khối việc với bộ skill riêng — không phải một agent tự chạy từ đầu đến cuối. Dự án đặt riêng, độc lập với GiangxAI Lab.

**8 khối việc:**

1. Nghiên cứu từ khoá
2. Insight khách hàng theo Business Model Canvas
3. Phân tích đối thủ
4. Chọn và định nghĩa USP = Từ khoá + GAP thị trường
5. Chuẩn bị quà tặng (video series / email series / ebook / tài liệu chuyên môn)
6. Phân phối quà tặng (tin nhắn Facebook, landing page, email marketing)
7. Phân phối để thu lead trên mạng xã hội — traffic free hoặc trả phí
8. Đánh giá hiệu quả — số lead, chi phí/lead, lượng quan tâm (like, share, comment)

**Điểm mấu chốt:** 8 agent chạy theo **flywheel** chứ không phải dây chuyền. Dây chuyền chạy xong là hết. Flywheel để lại **kho tài sản tích luỹ** ở trục — vòng sau đọc kho của vòng trước nên rẻ hơn, nhanh hơn, chính xác hơn. Không có kho thì 8 agent chỉ là 8 cái máy rời.

---

## 2. Nguồn gốc mô hình

Thiết kế dựa trên file **"MASSIVE ACTION PLAN : BÁN HÀNG"** đã vận hành thủ công. Chi tiết 13 tab và ánh xạ sang agent: xem `docs/mo-hinh-goc.md`.

**Luồng phễu thật đang chạy:**

```
[Free Traffic (Page) + Paid Ads]
   → [Quà tặng: Khóa Coaching 1-1 qua Email 7 ngày]
   → [Thank-you Page] → [Nhóm Zalo kín ~65%]
   → [Zoom 1 chốt 10-15%] → [Zoom 2 "Vớt"] → [Email/Zalo Follow-up 3%]
```

**Ba điểm mạnh giữ nguyên từ cách làm hiện tại:**

| Điểm mạnh | Cụ thể |
|---|---|
| Chia theo TỆP khách | Mọi tài liệu song song 2 cột, mỗi tệp một cột. Nỗi đau và ngôn ngữ hai tệp khác hẳn nhau |
| Kỷ luật số liệu kiểu CFO | Đèn vàng CPL 120–150k trong 3 ngày. Đèn đỏ >150k 3 ngày liên tục. Scale khi CPL ≤120k VÀ vào nhóm ≥60% VÀ mở email ngày 1 ≥40% |
| Kỹ thuật vớt | Email "đánh áy náy", Zoom 2 vớt, retarget người ghé landing chưa điền form |

---

## 3. Mô hình Flywheel

### 3.1. Bánh đà 8 Agent

```
                          ①  /tukhoa
                     Từ khoá & volume theo tệp
              ┌──────────────  ▲  ──────────────┐
              │                │                │
   ⑧ /doluong │                │                │ ② /insight
   Lead·CPL·  │    ╔═══════════╧═══════════╗    │ Ma trận Insight
   ROAS·      │    ║                       ║    │ + BMC + VPC
   Tương tác  ▼    ║   TRỤC BÁNH ĐÀ        ║    ▼
              │    ║   ───────────────     ║    │
   ⑦ /traffic │    ║   kho/ — tài sản      ║    │ ③ /doithu
   Free+Paid  │    ║   tích luỹ qua mọi    ║    │ Hồ sơ nhóm
   + Roadmap  ▲    ║   vòng quay           ║    ▼ đối thủ + GAP
              │    ║                       ║    │
              │    ╚═══════════╤═══════════╝    │
              │                │                │
 ⑥ /phanphoi  │                │                │ ④ /usp
 Mess·Landing ▲────────────────┴────────────────▼ USP = Từ khoá × GAP
 ·Email                  ⑤ /quatang
                 Video·Email·Ebook·Tài liệu

     Chiều quay:  ① → ② → ③ → ④ → ⑤ → ⑥ → ⑦ → ⑧ → ① (vòng mới)
     Mọi agent:   ĐỌC từ kho  →  làm việc  →  BƠM ngược vào kho
```

**Vì sao là flywheel chứ không phải vòng tròn vẽ cho đẹp:** mỗi agent bắt buộc kết thúc bằng bước *Bơm vào kho*. Kho càng đầy thì vòng sau càng ít phải đoán. Vòng 1, Agent ① đoán volume từ khoá. Vòng 2, nó đọc `kho/tu-khoa-da-kiem-chung.csv` và biết từ khoá nào thật sự ra lead với giá bao nhiêu.

### 3.2. Kho tài sản ở trục

```
kho/
 ├── tu-khoa-da-kiem-chung.csv   ← ⑧ bơm: CPL thật & số lead thật/từ khoá   → ① đọc
 ├── ngon-ngu-khach.md           ← ②⑧ bơm: comment, inbox, trả lời form     → ②④⑥ đọc
 ├── doi-thu-theo-doi.csv        ← ③⑧ bơm: đối thủ gặp trong Ad Library     → ③ đọc
 ├── usp-da-kiem-chung.md        ← ④⑧ bơm: USP nào giữ, USP nào trượt tệp   → ④ đọc
 ├── qua-tang/                   ← ⑤ bơm: quà đã sản xuất, tái dùng         → ⑤ đọc
 ├── hook-thang.csv              ← ⑦⑧ bơm: hook + engagement + lead/1000    → ①⑦ đọc
 ├── creative-thang/             ← ⑦⑧ bơm: ad/bài ra lead rẻ nhất           → ⑦ đọc
 └── benchmark-cua-minh.csv      ← ⑧ bơm: chỉ số thật, thay benchmark ngành → ⑥⑦⑧ đọc
```

### 3.3. Mũi tên hồi tiếp từ ⑧

| ⑧ thấy gì | Bắn về | Sửa cái gì |
|---|---|---|
| Search term thật / CPL theo từ khoá | ① `/tukhoa` | Bỏ từ khoá đắt, nhân từ khoá rẻ |
| Comment · inbox · trả lời form | ② `/insight` | Nỗi đau mới, ngôn ngữ khách thật |
| Đối thủ xuất hiện khi mình chạy ads | ③ `/doithu` | Cập nhật hồ sơ, tìm gap mới |
| Lead về sai người (trượt tệp) | ④ `/usp` | Siết lại USP & câu lọc tệp |
| Tỷ lệ tiêu thụ quà thấp | ⑤ `/quatang` | Đổi định dạng / rút ngắn quà |
| Opt-in thấp · vào nhóm <60% | ⑥ `/phanphoi` | Sửa landing, thank-you, kịch bản mess |
| CPL vượt trần · engagement tụt | ⑦ `/traffic` | Kill ad set, đổi hook, đổi creative |

### 3.4. Ba vòng quay — bánh đà nặng dần

| Vòng | Thời gian | Trạng thái dữ liệu | Mục tiêu | Kho sau vòng |
|---|---|---|---|---|
| **Vòng 1 — Giả định** | 2–3 tuần | Mọi số là ước lượng | Có phễu chạy được + lô số thật đầu tiên | Kho được tạo, còn mỏng |
| **Vòng 2 — Hiệu chỉnh** | 1–2 tuần | Thay ước lượng bằng số thật | Hạ CPL, tăng opt-in, kill cái kém | Từ khoá/hook/creative đã lọc |
| **Vòng 3+ — Nhân bản** | Liên tục | Đã có benchmark của chính mình | Nhân USP đã chứng minh sang tệp mới / định dạng quà mới | Kho đủ dày để vòng mới chỉ mất vài ngày |

**Quy tắc vàng:** từ vòng 2 trở đi, agent nào cũng phải mở kho trước khi làm. Kho có dữ liệu thật mà agent vẫn đưa con số ước lượng là **lỗi** — bánh đà bị trượt.

---

## 4. Tám Agent — skill và hợp đồng vào/ra

Mỗi Agent = 1 file `agents/` + 1 lệnh `.claude/commands/` + thư mục skill riêng.
**Không agent nào tự gọi agent khác** — người dùng gọi thủ công từng cái.

### ① `/tukhoa` — Nghiên cứu Từ khoá
**Đọc kho:** `tu-khoa-da-kiem-chung.csv`, `hook-thang.csv`

| Skill | Làm gì |
|---|---|
| `thu-thap-tu-khoa` | Gom từ khoá theo từng tệp khách, không gộp chung |
| `uoc-luong-volume` | Mức quan tâm tự nhiên riêng từng nền tảng (Google · FB · YouTube · TikTok) + xu hướng + tín hiệu ý định thô |
| `phan-tang-phieu` | Quy nhãn ý định thành TOFU / MOFU / BOFU, soát tỷ lệ ba tầng và cảnh báo khi phễu hụt tầng |
| `cham-diem-tu-khoa` | 5 chiều (volume · xu hướng · độ khó nổi · khả năng kiếm tiền · độ khớp) → 10 từ khoá trụ |
| `tu-khoa-sang-hook` | Mỗi từ khoá trụ → 3 góc nội dung/hook cho ⑦ |

**Bơm vào kho:** từ khoá trụ + hook mới
**Output:** `01-tu-khoa.md` + `01-tu-khoa.csv`

### ② `/insight` — Insight khách hàng & Business Model Canvas
**Đọc kho:** `ngon-ngu-khach.md`

| Skill | Làm gì |
|---|---|
| `phan-tep-khach` | Chia 2–3 tệp + tiêu chí lọc tệp (dùng cho form & headline) |
| `ma-tran-insight` | Nỗi đau gốc rễ · Biểu hiện thực tế · Desired Outcomes · Hướng thông điệp · Quà tương ứng — mỗi tệp một cột |
| `business-model-canvas` | 9 ô BMC |
| `value-proposition-canvas` | Jobs/Pains/Gains ↔ Pain Relievers/Gain Creators, nối thẳng vào ma trận insight |
| `ngon-ngu-khach-that` | Voice of Customer — câu chữ khách dùng thật, để copy dùng lại nguyên văn |

**Bơm vào kho:** `ngon-ngu-khach.md`
**Output:** `02-insight.md` · `02-ma-tran-insight.csv` · `02-canvas.md`

### ③ `/doithu` — Phân tích Đối thủ
**Đọc kho:** `doi-thu-theo-doi.csv`

| Skill | Làm gì |
|---|---|
| `nhan-dien-doi-thu` | Phân **nhóm** đối thủ, không liệt kê rời |
| `ho-so-doi-thu` | Nhóm · Đại diện · Định vị & Giá · Điểm mạnh · Điểm yếu |
| `mo-phieu-doi-thu` | Mổ phễu đối thủ **từ bên ngoài**: quà gì · landing ra sao · kênh chốt · giá |
| `tim-gap` | 5 loại GAP + bảng ưu tiên theo độ dễ chiếm |

**Bơm vào kho:** `doi-thu-theo-doi.csv`
**Output:** `03-doi-thu.md` · `03-ho-so-doi-thu.csv` · `03-gap.md`

### ④ `/usp` — Chốt USP (trái tim bánh đà)
**Đọc kho:** `usp-da-kiem-chung.md`, `ngon-ngu-khach.md`

| Skill | Làm gì |
|---|---|
| `tong-hop-usp` | **USP = Từ khoá (cầu đã chứng minh) × GAP (chỗ chưa ai làm tốt) × Năng lực thật** — đọc ①②③, sinh 5 ứng viên |
| `cham-diem-usp` | Ma trận: độ lớn cầu · độ rộng gap · độ tin khi mình nói · độ khó sao chép · khớp tệp → chốt 1 |
| `cau-dinh-vi` | Positioning statement 1 câu + 3 proof point |
| `he-thong-thong-diep` | Headline · Sub · Body cho **ads và landing**, mỗi tệp một bộ. Tin nhắn · Zalo · email để ⑥ làm (`kich-ban-messenger`, `chuoi-email-giao-qua`) vì lúc ④ chạy thì ⑥ chưa chốt nền tảng |
| `kiem-chung-usp` | Test rẻ trước khi dồn tiền: 1 bài tương tác + 3 mẫu ads, ngưỡng đạt/không đạt |

**Bơm vào kho:** `usp-da-kiem-chung.md`
**Output:** `04-usp.md` · `04-thong-diep.csv`

### ⑤ `/quatang` — Quà tặng (thiết kế + sản xuất)
**Đọc kho:** `qua-tang/`, `ngon-ngu-khach.md`

| Skill | Làm gì |
|---|---|
| `chon-dinh-dang-qua` | Ma trận chọn: Series Video · Series Email · Ebook · Tài liệu chuyên môn — và combo (Khóa Email 7 ngày + 2 buổi Zoom) |
| `kiem-ke-tai-nguyen` | Loại tài nguyên · Cụ thể · Chất lượng · Số lượng · Lý do cần · Output cuối · Link — rà video/Zoom cũ **trước khi** sản xuất mới |
| `dat-ten-va-loi-hua` | Tên quà · lời hứa · lý do khan hiếm thật |
| `lam-series-video` | Danh sách video · chủ đề · kịch bản · CTA cuối mỗi video |
| `lam-series-email` | Chuỗi 7 ngày + 2 email vớt (vớt mở mail, vớt click) |
| `lam-ebook` | Outline → HTML → PDF |
| `lam-tai-lieu-chuyen-mon` | Checklist · template · swipe file · bộ kịch bản |

**Bơm vào kho:** `qua-tang/`
**Output:** `05-qua-tang/`

### ⑥ `/phanphoi` — Phân phối quà & Thu lead
**Đọc kho:** `benchmark-cua-minh.csv`, `ngon-ngu-khach.md`

| Skill | Làm gì |
|---|---|
| `chon-nen-tang` | Chấm điểm chọn **5 khâu**: chatbot (ManyChat/Chatfuel/Zalo OA) · email (MailerLite/Brevo/GetResponse) · form + lưu lead (Google Form + Sheet) · **nhóm kín** (Zalo/Facebook) — kèm chi phí VND, giới hạn gói free và ngưỡng phải nâng cấp. **Chỗ đặt landing chốt cứng Vercel, không chấm** (đầu ra bước 3 là HTML thô; công cụ kéo thả không nhận). Giá tra lúc chạy, bắt ghi ngày tra |
| `kich-ban-messenger` | Một từ khoá comment-trigger chung (rút từ từ khoá trụ của ①) → chuỗi inbox **4 tin** → gửi link landing. **Không giao quà trong inbox** (giao thẳng là mất email, chuỗi 7 email của ⑤ nằm không) và **không lọc tệp** (lọc ở form, hỏi hai lần là khách bỏ) |
| `landing-optin` | Copy 7 khối: Headline gọi tên nghề · Sub tuyên bố loại trừ · Đánh nỗi đau · Lộ trình · Uy tín · Form lọc · CTA khan hiếm — kèm file HTML |
| `thank-you-page` | Đẩy vào nhóm kín: thông điệp "chưa xong" · nút to + QR · 3 mồi · khan hiếm 48h · vớt người chưa vào |
| `chuoi-email-giao-qua` | Viết **email 0** (giao quà) + lên lịch gửi + chốt thời điểm bắn 2 email vớt. **Email 1→7 và 2 email vớt nhận từ ⑤** `lam-series-email`, không viết lại |
| `thu-lead-ve-sheet` | Schema lead + **1 câu phân tệp** nguyên văn từ ② + **1 câu nỗi đau ưu tiên** từ ma trận insight → form đổ về Google Sheet, giữ UTM để ⑧ đo theo kênh |

**Bơm vào kho:** opt-in rate thật của từng mẫu landing
**Output:** `06-phan-phoi/`

### ⑦ `/traffic` — Traffic & Thu lead
**Đọc kho:** `hook-thang.csv`, `creative-thang/`, `benchmark-cua-minh.csv`

| Skill | Làm gì |
|---|---|
| `ke-hoach-traffic-free` | Lịch nội dung theo tuần, hook lấy từ ①, format riêng từng nền tảng |
| `viet-bai-tuong-tac` | Bài free traffic: bộ ảnh · 1 ảnh · video ngắn |
| `cau-truc-chien-dich-paid` | Campaign → Ad set → Creative · **mỗi tệp một ad set** · ngân sách/ngày VND chia từ tổng đợt · **quy tắc kill tầng ad set** (ngưỡng thuộc ⑧ bước 4, ⑦ chỉ tham chiếu — ⑦ tắt ad set, ⑧ dừng cả phễu). Có phép kiểm đủ dữ liệu: dưới 3 lead/ngày/ad set thì luật kill 3 ngày vô nghĩa, phải cảnh báo. **Vòng 1 chỉ chạy ad offer.** Chưa có `nguong_cpl_tran` từ ⑧ thì toàn bộ là `draft` |
| `viet-copy-quang-cao` | 3–5 mẫu × nhiều angle. **Vòng 1 chỉ viết ad offer** (bước 3 chốt không chạy ad tương tác ở vòng 1); ad tương tác để vòng sau |
| `quy-uoc-utm` | UTM + quy ước đặt tên chiến dịch để ⑧ đo được tới từng bài |
| `roadmap-thuc-thi` | Tuần · Content · Media/AI · Ads |

**Bơm vào kho:** `hook-thang.csv`, `creative-thang/`
**Output:** `07-traffic/`

### ⑧ `/doluong` — Đo lường & Kỷ luật số liệu
**Đọc kho:** toàn bộ · **Bơm vào kho:** nhiều nhất — đây là agent biến số thật thành tài sản

| Skill | Làm gì |
|---|---|
| `du-toan-tai-chinh` | Giả định (giá offer · tổng lead · % qua từng bước · CPL) → data flow → doanh thu → ROAS theo 3 kịch bản CPL. **Chạy TRƯỚC khi tiêu tiền** để có ngưỡng CPL trần |
| `bang-theo-doi-lead` | Lead theo kênh/ngày · CPL · opt-in rate — CSV có sẵn công thức |
| `do-tuong-tac-bai-free` | Like · Share · Comment · Save → engagement rate · lead/1000 reach → xếp hạng bài |
| `nguong-den-vang-den-do` | Chuẩn hoá kỷ luật số liệu thành quy tắc máy chạy được |
| `tim-diem-ro-ri` | So từng bước phễu với dự toán → chỉ ra bước tụt **và bắn về đúng agent phải sửa** |
| `cap-nhat-kho` | Bơm số thật vào **7 đích** trong `kho/` — bước làm bánh đà nặng thêm. (`qua-tang/` thuộc ⑤, ⑧ không đụng.) Hai pha đề xuất → duyệt → ghi trong cùng một lần chạy; cổng 10 lead; mỗi đích xử theo cột khoá riêng của nó (chỉ file có `Vòng` mới giữ lịch sử theo vòng) |
| `bao-cao-tuan` | Báo cáo 1 trang: số thực vs dự toán, việc tuần tới, vòng sau bắt đầu từ agent nào |

**Output:** `08-do-luong/` kèm `.csv` có công thức

---

## 5. Cấu trúc thư mục

```
funnel-marketing/
├── CLAUDE.md                      ← bản đồ dự án + luật đọc/bơm kho
├── KE-HOACH.md                    ← file này
├── HUONG-DAN-CHO-NGUOI-DUNG.md    ← hướng dẫn người dùng cuối
├── package.json                   ← puppeteer-core (ebook → PDF)
├── .claude/commands/              ← 8 lệnh
├── agents/                        ← 8 file agent
├── skills/
│   ├── 1-tukhoa/ (5)   · 2-insight/ (5)   · 3-doithu/ (4)   · 4-usp/ (5)
│   └── 5-quatang/ (7)  · 6-phanphoi/ (6)  · 7-traffic/ (6)  · 8-doluong/ (7)   = 45 skill
├── templates/
│   ├── ma-tran-insight.csv · ho-so-doi-thu.csv · tai-lieu-can.csv
│   ├── landing-optin.html · thank-you.html · ebook.html
│   ├── kich-ban-messenger.md · chuoi-email-7-ngay.md
│   └── du-toan-tai-chinh.csv · scorecard.csv     (có sẵn công thức)
├── docs/
│   ├── so-do-flywheel.html        ← sơ đồ trực quan
│   └── mo-hinh-goc.md             ← nguồn gốc mô hình, lưu vết
├── scripts/html-to-pdf.js
├── kho/                           ← TRỤC BÁNH ĐÀ, tài sản tích luỹ
└── du-an/{tên-dự-án}/             ← hồ sơ từng phễu: 01-… đến 08- + du-an.json
```

`du-an.json` chỉ là sổ ghi các quyết định đã chốt (tệp khách, từ khoá trụ, gap, USP, định dạng quà, nền tảng, ngưỡng CPL) để agent sau khỏi hỏi lại. **Không phải bộ điều khiển tự động.**

---

## 6. Kế thừa từ GiangxAI Lab

Copy có chọn lọc rồi viết lại cho khớp phễu. Dự án chạy độc lập, không liên kết chéo.

| Lấy từ | Dùng cho |
|---|---|
| `skills/keyword-research/` (chấm điểm 5 chiều) | ① |
| `skills/audience-profiling/` | ② (BMC + VPC + ma trận insight là mới hoàn toàn) |
| `skills/competitor-spy/` + `skills/gap-analysis/` (5 loại gap) | ③ |
| `skills/lead-magnet-builder/` (7 loại magnet VN) | ⑤ |
| `skills/email-automation-builder/`, `skills/youtube-script-writer/` | ⑤ |
| `skills/landing-page-builder/` + `templates/landing-page-minimal-clean.html` | ⑥ |
| `skills/paid-ad-copy-writer/`, `skills/viral-post-writer/`, `skills/content-pillar-atomizer/` | ⑦ |
| `skills/conversion-tracker/`, `skills/social-analytics/`, `skills/funnel-planner/` (benchmark VN) | ⑧ |
| `scripts/html-to-pdf.js` + `package.json` | ⑤ track ebook |
| Mẫu `agents/alex.md` + `.claude/commands/alex.md`, frontmatter skill, quy tắc ngôn ngữ | toàn bộ |

**Không** copy: SePay, Telegram, video-studio/Remotion, presentation-studio.

---

## 7. Thứ tự thực thi

### Đợt 0 — Chốt kế hoạch (ĐÃ XONG)

| File | Viết cho ai |
|---|---|
| `KE-HOACH.md` | Kỹ thuật — bản chốt |
| `HUONG-DAN-CHO-NGUOI-DUNG.md` | Người dùng cuối, không từ kỹ thuật |
| `docs/so-do-flywheel.html` | Cả hai — nhìn là hiểu |
| `docs/mo-hinh-goc.md` | Lưu vết nguồn gốc |
| `CLAUDE.md` | Claude Code |

**Điểm dừng nghiệm thu:** người dùng cuối đọc hướng dẫn + mở sơ đồ HTML. Hiểu được mới build tiếp. Chỗ nào khó hiểu thì sửa tài liệu trước — sửa chữ rẻ hơn sửa 45 skill.

### Các đợt build

| Đợt | Nội dung | Khối lượng |
|---|---|---|
| **1** | Khung + trục bánh đà: `package.json`, `templates/` (10 file), `kho/` (8 file có header), `scripts/` | — |
| **2** | Khối nghiên cứu: ① ② ③ | 15 skill + 3 agent + 3 lệnh |
| **3** | USP: ④ — viết kỹ nhất, có công thức, bảng chấm điểm, 2 ví dụ mẫu | 5 skill |
| **4** | Quà & Phân phối: ⑤ ⑥ | 13 skill |
| **5** | Traffic & Đo lường: ⑦ ⑧ + CSV có công thức | 13 skill |

---

## 8. Kiểm chứng

### Kiểm tra từng agent

1. Mở dự án trong Claude Code, gõ `/` — thấy đủ 8 lệnh.
2. `/tukhoa [sản phẩm]` → `01-tu-khoa.csv` mở trong Google Sheets khớp 3 cột gốc + 2 cột mới (Tầng phễu · Điểm).
3. `/insight` → `02-ma-tran-insight.csv` là ma trận 2 cột theo tệp, đủ 5 hàng.
4. `/doithu` → hồ sơ phân **nhóm** đối thủ, không phải danh sách rời; có bảng GAP xếp ưu tiên.
5. `/usp` khi đã có ①②③ → trích dẫn đúng từ khoá và gap cụ thể, ra 1 USP được chốt + bảng điểm.
6. `/usp` trên dự án chưa có ① → báo thiếu dữ liệu, chỉ rõ cần chạy agent nào, **không bịa số liệu**.
7. `/quatang` → `lam-ebook` sinh HTML, `node scripts/html-to-pdf.js` ra PDF mở được.
8. `/phanphoi` → landing HTML mở được và đủ 7 khối; kịch bản messenger ra đủ 4 tin nhắn và gửi được link landing (inbox **không** giao quà, **không** lọc tệp — lọc ở form).
9. `/doluong` → `du-toan-tai-chinh.csv` nhập giả định (offer 14.9tr · 1.000 lead · CPL 100k · chốt 10%) phải ra **ROAS ~9,7x** — phép thử công thức đối chiếu với file gốc.

### Kiểm tra bánh đà có quay không (quan trọng nhất)

10. Chạy hết vòng 1 → mở `kho/`, cả 8 file phải có dữ liệu, không còn rỗng.
11. Nhập số thật giả lập vào `08-do-luong/` → chạy `cap-nhat-kho` → `tu-khoa-da-kiem-chung.csv` và `hook-thang.csv` phải được cập nhật.
12. **Chạy `/tukhoa` lần hai** → phải đọc kho, loại từ khoá CPL cao ở vòng 1, nói rõ "từ khoá X đã kiểm chứng: CPL … VND" thay vì đưa lại con số ước lượng. Nếu vẫn ước lượng như lần đầu → bánh đà chưa quay, phải sửa.
13. `tim-diem-ro-ri` → khi opt-in thấp phải chỉ đích danh "sửa ở ⑥ `/phanphoi`", không nói chung chung.
14. Mở `docs/so-do-flywheel.html` → thấy bánh đà 8 agent, trục kho, 7 mũi tên hồi tiếp.

---

## 9. Phạm vi và giả định

- **Agent không đặt tên nhân vật** — gọi bằng chức năng: `/tukhoa` `/insight` `/doithu` `/usp` `/quatang` `/phanphoi` `/traffic` `/doluong`.
- **Phạm vi dừng ở đo lường lead** (đúng 8 bước). Zoom chốt sale và follow-up bán hàng chỉ để chỗ nối, không build đợt này.
- **Dự toán tài chính nằm trong ⑧** vì nó sinh ra ngưỡng CPL — không có ngưỡng thì không đánh giá được hiệu quả. Muốn tách thành agent thứ 9 thì tách sau.
- **Nền tảng không chốt cứng** — ⑥ có ma trận chọn theo từng dự án dựa trên kết quả research.
- **Không copy nội dung khách hàng thật** vào dự án — chỉ lấy cấu trúc cột, ví dụ minh hoạ viết mới.
- **Git:** repo cục bộ, mỗi đợt một commit, không đẩy lên GitHub cho đến khi được yêu cầu.
