# Hướng dẫn sử dụng — Hệ thống làm phễu marketing

> ⚠️ **Trạng thái build:** Sáu lệnh đầu từ `/tukhoa` đến `/phanphoi` đã có thể chạy thử. Hai lệnh `/traffic` và `/doluong` chưa build xong, vì vậy chưa dùng hệ thống để quyết định hoặc chi tiền quảng cáo thật.

---

## 1. Hệ thống này là gì?

Là **8 lệnh** gõ trong Claude Code. Mỗi lệnh làm một phần việc của phễu marketing, và trả về tài liệu mở được bằng Word/Excel hoặc trình duyệt.

Giống như có 8 người cùng làm, mỗi người một chuyên môn:

| Gõ lệnh này | Thì máy làm việc này | Nhận được gì |
|---|---|---|
| `/tukhoa` | Tìm khách hàng đang gõ gì trên Google, Facebook | Bảng từ khoá kèm lượng tìm mỗi tháng |
| `/insight` | Phân tích khách là ai, đau ở đâu, muốn gì | Bảng insight + mô hình kinh doanh Canvas |
| `/doithu` | Xem đối thủ đang làm gì, bỏ sót chỗ nào | Hồ sơ đối thủ + danh sách chỗ trống |
| `/usp` | Chốt điểm khác biệt của mình | Một câu định vị + bộ thông điệp cho từng kênh |
| `/quatang` | Thiết kế và viết quà tặng miễn phí | Ebook, chuỗi email, kịch bản video, tài liệu |
| `/phanphoi` | Dựng chỗ để giao quà và lấy thông tin khách | Landing page, kịch bản tin nhắn, chuỗi email |
| `/traffic` | Lên kế hoạch kéo người vào | Lịch đăng bài + cấu trúc chạy quảng cáo |
| `/doluong` | Tính xem hiệu quả thật ra sao | Bảng Excel theo dõi lead, chi phí, tương tác |

**Không cần biết lập trình.** Chỉ cần gõ lệnh và trả lời vài câu hỏi.

---

## 2. Phễu marketing chạy như thế nào?

```
   Người lạ lướt Facebook / tìm Google
              ↓
   Thấy bài viết hoặc quảng cáo của mình          ← /traffic lo phần này
              ↓
   Tò mò, bấm vào / bình luận từ khoá
              ↓
   Được mời nhận QUÀ TẶNG MIỄN PHÍ               ← /quatang làm ra món quà
              ↓
   Để lại tên, email, số điện thoại               ← /phanphoi dựng chỗ nhận
              ↓
   ⭐ Đây gọi là 1 LEAD — mục tiêu của cả hệ thống
              ↓
   Nhận quà, vào nhóm kín, đọc email mỗi ngày
              ↓
   Tin tưởng → sẵn sàng nghe mình bán hàng
```

Bốn lệnh đầu (`/tukhoa` `/insight` `/doithu` `/usp`) là **phần chuẩn bị** — chưa ra bài viết nào, nhưng quyết định toàn bộ nội dung phía sau nói gì. Làm ẩu ở đây thì càng chạy quảng cáo càng lỗ.

---

## 3. Điểm đặc biệt: hệ thống nhớ và giỏi dần

Phần mềm thường thì lần nào chạy cũng như lần đầu. Hệ thống này **khác**: nó có một **cái kho** ghi lại mọi thứ đã học được.

**Lần chạy đầu tiên** — máy chưa biết gì, phải đoán:
> "Từ khoá *cách chốt sale* có khoảng 1.000–2.500 lượt tìm mỗi tháng. Cạnh tranh cao."

**Sau khi chạy quảng cáo thật**, anh/chị nhập số liệu thật vào `/doluong`. Máy ghi vào kho: từ khoá này tốn 87.000đ mỗi lead, ra 34 lead.

**Lần chạy sau** — máy không đoán nữa:
> "Từ khoá *cách chốt sale* đã kiểm chứng: 87.000đ/lead, 34 lead ở đợt trước. Giữ lại, tăng ngân sách."

Càng chạy nhiều vòng, kho càng đầy, máy càng ít đoán và càng đúng. Giống bánh đà — đẩy lần đầu nặng, quay rồi thì tự có đà.

**Điều này có nghĩa gì với anh/chị:**
- Vòng 1 mất khoảng **2–3 tuần**, phải đoán nhiều.
- Vòng 2 chỉ còn **1–2 tuần**, đã có số thật để dựa vào.
- Vòng 3 trở đi chỉ mất **vài ngày** cho một chiến dịch mới.

**Một điều bắt buộc:** sau mỗi đợt chạy quảng cáo, phải nhập số liệu thật vào `/doluong`. Bỏ qua bước này thì kho rỗng, và lần sau máy vẫn phải đoán như lần đầu.

---

## 4. Làm theo thứ tự nào?

```
  ①/tukhoa ──┐
  ②/insight ─┼──▶ ④/usp ──▶ ⑤/quatang ──▶ ⑥/phanphoi ──▶ ⑦/traffic ──▶ ⑧/doluong
  ③/doithu ──┘                                                              │
       ▲                                                                    │
       └──────────── vòng sau quay lại từ đầu, nhưng đã có số thật ─────────┘
```

**Ba lệnh đầu làm trước, thứ tự nào cũng được.** Từ `/usp` trở đi phải theo đúng thứ tự — vì mỗi lệnh cần kết quả của lệnh trước.

Nếu gõ `/usp` mà chưa chạy `/tukhoa`, máy sẽ báo *"thiếu dữ liệu, cần chạy /tukhoa trước"* chứ không tự bịa. Đó là cố ý — thà dừng còn hơn cho ra số sai.

**Mở sơ đồ trực quan:** vào thư mục `docs`, nhấp đúp file `so-do-flywheel.html`. Nó mở bằng trình duyệt như một trang web.

---

## 5. Một vòng chạy thật trông như thế nào

Giả sử làm phễu cho **khoá học tiếng Anh giao tiếp cho người đi làm**.

### Tuần 1 — Chuẩn bị

**Ngày 1.** Gõ `/tukhoa khoá học tiếng Anh giao tiếp cho người đi làm`
→ Máy đề xuất 2 nhóm khách kèm nỗi đau của từng nhóm, hỏi anh/chị một câu để xác nhận.
→ Rồi máy gom từ khoá **theo từng nỗi đau một**, mỗi nỗi đau ít nhất 10 từ, không giới hạn trên.
→ Máy tự quét được Google và YouTube. Còn Facebook, TikTok, Ad Library thì máy không vào được — nó sẽ đưa anh/chị danh sách việc cần tự tìm, ghi rõ tìm ở đâu và tìm quanh nỗi đau nào, anh/chị dán kết quả vào là máy gộp tiếp.
→ Cuối cùng máy chỉ ra 10 từ đáng đánh nhất.

**Ngày 1.** Gõ `/insight`
→ Máy hỏi vài câu rồi trả về bảng: khách chia 2 nhóm — *nhân viên văn phòng sợ họp tiếng Anh* và *quản lý cần tiếng Anh để thăng chức*. Mỗi nhóm một cột riêng: đau ở đâu, muốn gì, nên nói câu gì với họ.

**Ngày 2.** Gõ `/doithu`
→ Nhận hồ sơ các nhóm đối thủ: trung tâm lớn, giáo viên tự do, app học online. Kèm bảng chỉ ra **chỗ chưa ai làm tốt** — ví dụ: chưa ai dạy riêng tình huống họp hành công sở.

**Ngày 3.** Gõ `/usp`
→ Máy ghép từ khoá nhiều người tìm với chỗ trống đối thủ bỏ sót, đề xuất 5 hướng khác biệt, chấm điểm, chốt 1.
→ Kết quả: *"Tiếng Anh cho phòng họp — 12 tình huống công sở thật, không học ngữ pháp từ đầu."*
→ Kèm sẵn câu viết cho quảng cáo, cho landing page, cho tin nhắn.

### Tuần 2 — Làm quà và dựng chỗ nhận

**Ngày 4–6.** Gõ `/quatang`
→ Máy gợi ý nên tặng gì (ebook? chuỗi email? video?), **rà xem đã có sẵn video hay tài liệu cũ nào dùng lại được chưa**, rồi viết luôn nội dung.
→ Ví dụ ra: ebook *"30 câu nói cứu nguy trong phòng họp tiếng Anh"* dạng PDF.

**Ngày 7–8.** Gõ `/phanphoi`
→ Nhận: trang landing page (file mở bằng trình duyệt được luôn), kịch bản trả lời tin nhắn Facebook, chuỗi email giao quà, và cách để thông tin khách tự chảy về file Excel.

### Tuần 3 — Kéo người vào

**Ngày 9.** Gõ `/traffic`
→ Nhận lịch đăng bài 3 tuần + cấu trúc chạy quảng cáo: chạy bao nhiêu tiền một ngày, nhắm ai, khi nào thì tắt.

**Ngày 10.** Gõ `/doluong` (chạy phần dự toán **trước khi** tiêu tiền)
→ Nhận bảng Excel tính sẵn: nếu mỗi lead tốn 100.000đ thì cần bao nhiêu lead để hoà vốn, lãi bao nhiêu.
→ **Quan trọng nhất:** máy đưa ra **mức trần chi phí mỗi lead**. Vượt mức đó là dừng, không chạy tiếp theo cảm tính.

### Tuần 4 — Đo và sửa

**Ngày 17.** Gõ `/doluong`, nhập số thật từ Facebook
→ Máy tính chi phí mỗi lead, tỷ lệ người điền form, bài nào nhiều tương tác nhất.
→ Rồi chỉ đích danh chỗ phải sửa, ví dụ: *"Chi phí lead ổn (92.000đ) nhưng chỉ 18% người vào trang chịu điền form. Vấn đề ở trang landing, không phải quảng cáo. Chạy lại `/phanphoi` để sửa phần tiêu đề và form."*

→ Máy ghi toàn bộ số thật vào kho. **Vòng 2 bắt đầu, và lần này nhanh hơn nhiều.**

---

## 6. Ba nguyên tắc của hệ thống

**1. Không bịa số.** Thiếu dữ liệu thì máy báo thiếu và chỉ rõ cần chạy lệnh nào trước. Thà chậm còn hơn sai.

**2. Luôn chia theo nhóm khách.** Mọi bảng đều có nhiều cột, mỗi nhóm khách một cột. Vì nhân viên văn phòng và quản lý đau khác nhau, nói chuyện với họ phải khác nhau.

**3. Có số mới được quyết.** Trước khi tiêu tiền quảng cáo phải có dự toán và mức trần chi phí. Trong khi chạy có mức đèn vàng (cảnh báo) và đèn đỏ (dừng ngay). Muốn tăng ngân sách phải thoả **đồng thời** nhiều điều kiện, không chỉ nhìn mỗi chi phí lead.

---

## 7. Gặp vấn đề thì làm gì

| Tình huống | Cách xử lý |
|---|---|
| Gõ lệnh mà máy báo "thiếu dữ liệu" | Đúng như thiết kế. Làm theo lệnh máy chỉ, chạy lệnh còn thiếu trước |
| Kết quả chung chung, không dùng được | Trả lời kỹ hơn khi máy hỏi. Càng nói rõ sản phẩm và khách hàng, kết quả càng sát |
| Muốn sửa kết quả | Cứ gõ lại lệnh đó và nói rõ muốn sửa gì. Không mất gì cả |
| Không biết đang ở bước nào | Mở thư mục `du-an`, xem đã có file 01, 02, 03… đến đâu |
| Máy đưa ra số ước lượng dù đã chạy quảng cáo rồi | **Đây là lỗi.** Nghĩa là chưa nhập số thật vào `/doluong`, hoặc bước ghi vào kho bị sót. Báo lại để sửa |
| Muốn làm phễu cho sản phẩm khác | Cứ chạy `/tukhoa` với sản phẩm mới. Hệ thống tạo hồ sơ riêng, nhưng vẫn dùng chung kho kinh nghiệm |

---

## 8. Các file trong thư mục này

| Thư mục / File | Là gì | Có cần mở không |
|---|---|---|
| `HUONG-DAN-CHO-NGUOI-DUNG.md` | File anh/chị đang đọc | ✅ |
| `docs/so-do-flywheel.html` | Sơ đồ trực quan, nhấp đúp mở bằng trình duyệt | ✅ Nên xem |
| `du-an/` | Kết quả từng phễu — file 01 đến 08 | ✅ Đây là nơi lấy kết quả |
| `kho/` | Kho kinh nghiệm tích luỹ | Máy tự quản, không cần sửa tay |
| `KE-HOACH.md` | Bản thiết kế kỹ thuật | ❌ Không cần |
| `CLAUDE.md`, `agents/`, `skills/` | Phần ruột hệ thống | ❌ Không cần, và không nên sửa |

**Lưu ý về `du-an/`:** thư mục này chứa thông tin khách hàng thật nên không được đưa lên mạng, không chia sẻ ra ngoài.

---

## 9. Cần chuẩn bị gì trước khi bắt đầu

- **Máy tính** có cài Claude Code.
- **Biết rõ sản phẩm**: bán gì, giá bao nhiêu, cho ai.
- **Tài nguyên sẵn có**: video cũ, bản ghi buổi dạy, bài viết, tài liệu — càng nhiều càng đỡ phải làm mới. Lệnh `/quatang` sẽ hỏi đến.
- **Tài khoản quảng cáo Facebook** (nếu định chạy trả phí).
- **Một file Excel/Google Sheet** để nhận thông tin khách.

Chưa có đủ cũng không sao — cứ chạy 4 lệnh đầu trước, đó là phần chuẩn bị và không tốn đồng nào.

---

**Có chỗ nào chưa rõ, xin nói ngay khi chạy thử sáu bước đầu.** Chưa dùng đầu ra để chi tiền quảng cáo cho đến khi `/traffic` và `/doluong` được build và nghiệm thu.
