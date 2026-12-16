/* ops-canvas.js — Sơ đồ vận hành toàn dàn 20 Acc (Interactive HTML5 Canvas + Live Telemetry) */
(function () {
  const sec = document.getElementById('sec-ops-canvas');
  const wrap = document.getElementById('oc-wrap');
  const canvas = document.getElementById('ms-ops-canvas');
  if (!sec || !wrap || !canvas) return;
  const ctx = canvas.getContext('2d');

  let telemetry = null;
  let strictMode = true;
  let activeFlow = 'all';
  let animating = true;
  let selectedId = null;
  let hoveredId = null;
  let draggingNode = null;
  let dragOffset = { x: 0, y: 0 };
  let panning = false;
  let panStart = { x: 0, y: 0 };
  let cam = { x: 24, y: 18, scale: 0.85 };
  let pulseT = 0;
  let fittedOnce = false;

  const LANES = [
    { x: 20,   w: 255, title: 'TẦNG 1 · NGUỒN & ĐIỀU KHIỂN', colorKey: 'blue' },
    { x: 305,  w: 265, title: 'TẦNG 2 · BỘ NÃO AI & NỘI QUY', colorKey: 'purple' },
    { x: 600,  w: 285, title: 'TẦNG 3 · DÀN ACC PHÂN TẦNG', colorKey: 'acc' },
    { x: 915,  w: 265, title: 'TẦNG 4 · THỰC THI TRÌNH DUYỆT', colorKey: 'warn' },
    { x: 1210, w: 265, title: 'TẦNG 5 · SOI CHÉO & GOOGLE SHEET', colorKey: 'blue' },
  ];

  function liveData() {
    const cm = (telemetry && telemetry.comment_mode) || {};
    const fl = (telemetry && telemetry.fleet) || {};
    const rt = (telemetry && telemetry.runtime) || {};
    return { cm, fl, rt };
  }

  const INITIAL_NODES = [
    {
      id: 'mode_toggle', x: 36, y: 62, w: 223, h: 112,
      stage: 'Tầng 1 · Panel :3462', colorKey: 'blue', flows: ['all', 'cmt'],
      title: '🎛️ Nút Bật/Tắt Chế Độ CMT',
      badgeFn: () => strictMode ? '🟢 ĐANG BẬT' : '🔥 ĐANG TẮT',
      linesFn: () => {
        const { cm } = liveData();
        const dis = cm.strict_disallowed_count ?? 41;
        return strictMode
          ? ['Chỉ tìm & CMT nhóm cho phép @HeyBay', 'Tự né ' + dis + ' nhóm cấm QC / giữ duyệt', 'Auto-Join dồn quota vào nhóm mở']
          : ['CMT phủ rộng mọi nhóm Việt / Việt Kiều', 'Bắt buộc nhắc chữ "HeyBay" tự nhiên', '0 @ · 0 link · 0 SĐT (né Admin Assist)'];
      },
      detailsFn: () => {
        const { cm } = liveData();
        return {
          summary: 'Công tắc 1 chạm đồng bộ trực tiếp giữa Tổng quan, Nuôi acc và Canvas này qua API /api/comment-mode.',
          bullets: [
            'BẬT (strict_allowed): Chỉ tìm & bình luận ở nhóm cho phép gắn thẻ xanh @HeyBay (đang né ' + (cm.strict_disallowed_count ?? 41) + ' nhóm cấm QC hoặc giữ "Đang chờ").',
            'TẮT (broad_plain_heybay): Đi bình luận phủ rộng mọi nhóm Việt / Việt Kiều, bắt buộc nhắc tự nhiên chữ "HeyBay" đúng 1 lần (không @, không link, không SĐT).',
            'Bấm nút đổi chế độ ngay trên thanh công cụ Canvas sẽ áp dụng thật cho toàn bộ đội CMT.'
          ],
          action: { label: strictMode ? '🔥 Chuyển sang TẮT (Phủ rộng)' : '🟢 Chuyển sang BẬT (Nhóm cho phép)', fn: toggleLiveMode },
        };
      }
    },
    {
      id: 'post_hunter', x: 36, y: 194, w: 223, h: 108,
      stage: 'Tầng 1 · 20p/lần', colorKey: 'blue', flows: ['all', 'cmt'],
      title: '🔎 Post Hunter (Thụ động)',
      badgeFn: () => ((liveData().cm.saved_posts_count ?? 0) + ' bài sẵn sàng'),
      linesFn: () => ['acc30 · main · acc05 (0 like · 0 cmt)', 'Lướt 6 nhóm + 2 từ khóa mỗi 20 phút', '100% bài người Việt & Việt Kiều'],
      detailsFn: () => ({
        summary: 'Thu gom liên tục bài viết mới (<48h) từ nhóm Du lịch · Du học · XKLĐ · Visa vào heybay-saved-posts.jsonl.',
        bullets: [
          'Kho bài hiện có: ' + (liveData().cm.saved_posts_count ?? 0) + ' bài viết hợp lệ.',
          'Đọc ngầm nội quy nhóm (/about) khi lướt mà không tốn lượt tương tác.',
          'Loại bỏ bài phòng vé đối thủ, bóc phốt, rớt visa, tin tiếng Anh không phải Việt Kiều.'
        ],
      })
    },
    {
      id: 'fanpage_src', x: 36, y: 322, w: 223, h: 108,
      stage: 'Tầng 1 · Nội dung gốc', colorKey: 'blue', flows: ['all', 'share'],
      title: '📢 Bài Fanpage HeyBay & GP',
      badge: '1 bài/nhóm/ngày',
      lines: ['HeyBay: Vé đoàn Hàn, Đức, Úc, Mỹ, 4 năm', 'Green Power: Tủ điện, M&E, Solar', 'Khớp đúng cụm nhóm theo tuyến bay'],
      detailsFn: () => ({
        summary: 'Nguồn bài viết & Reel từ Fanpage HeyBay và Green Power Sài Gòn đưa vào fanpage-reel-plan.json.',
        bullets: [
          'Giới hạn cứng MAX_DAILY_SHARES_PER_GROUP = 1 (tối đa 1 bài / nhóm / ngày).',
          'Ưu tiên bài mới nhất (VD: Vé đoàn du học Hàn Quốc 1186423100962822).',
        ],
        action: { label: '🎯 Mở bảng Điều phối Share', fn: () => typeof goTab === 'function' && goTab('facebook-tasks', 'share-coord') },
      })
    },
    {
      id: 'group_finder', x: 36, y: 450, w: 223, h: 108,
      stage: 'Tầng 1 · Tự mở rộng', colorKey: 'blue', flows: ['all', 'crawl', 'cmt'],
      title: '🧭 Tìm Group ≥100K & Join',
      badge: '100% Việt / VK',
      lines: ['4 mảng: Du lịch · Du học · XKLĐ · Định cư', 'Kỳ cựu ≤12 nhóm/ngày · Clone 1–3/ngày', 'Tự đồng bộ tab Nhóm Tự Tìm & Duyệt Join'],
      detailsFn: () => ({
        summary: 'main & acc05 tự tìm nhóm ≥100K thành viên và nạp hàng đợi Auto-Join cho cả dàn.',
        bullets: [
          'Khi chế độ CMT đang BẬT, Auto-Join tự né các nhóm cấm QC/tag.',
          'Clone ngách chỉ vào đúng 1 trong 8 ngách chuyên biệt của mình.'
        ],
        action: { label: '🧭 Mở tab Tìm group', fn: () => typeof goTab === 'function' && goTab('groups') },
      })
    },

    {
      id: 'gemini_judge', x: 321, y: 62, w: 233, h: 112,
      stage: 'Tầng 2 · AI Pool :18720', colorKey: 'purple', flows: ['all', 'cmt', 'crawl'],
      title: '⚖️ Gemini 3.1 Flash Lite (Chấm)',
      badgeFn: () => (liveData().rt.gemini_keys_active ?? 7) + ' Key LIVE',
      lines: ['Chấm điểm liên quan 0–100 (duyệt ≥50đ)', 'Loại bài rác, tìm lớp học, pass đồ cũ', 'Xoay vòng đa key · độ trễ ~0.9 giây'],
      detailsFn: () => ({
        summary: 'Bộ lọc Giám khảo độc lập trên AI Pool (:18720), đọc kỹ toàn văn bài viết trước khi cho viết bình luận.',
        bullets: [
          'Số key Gemini đang hoạt động: ' + (liveData().rt.gemini_keys_active ?? 7) + ' key.',
          'Chỉ duyệt bài có nhu cầu thực: bay, hành lý, nối chuyến, đậu visa, du học, XKLĐ, du lịch.'
        ],
        action: { label: '⚡ Xem Pool AI', fn: () => typeof goTab === 'function' && goTab('pool') },
      })
    },
    {
      id: 'claude_writer', x: 321, y: 194, w: 233, h: 120,
      stage: 'Tầng 2 · OAuth + Failover', colorKey: 'purple', flows: ['all', 'cmt', 'share'],
      title: '✍️ Claude OAuth + Dự Phòng AI',
      badgeFn: () => (liveData().rt.claude_status || 'Failover <2.6s').slice(0, 22),
      linesFn: () => {
        const st = liveData().rt.claude_status || 'Sẵn sàng';
        return [
          'Sonnet 4.6 (Điều phối) · Haiku 4.5 (Viết)',
          'OAuth chính hãng api.anthropic.com',
          'Trạng thái: ' + st,
          'Hết quota -> Tự failover sang Gemini tức thì'
        ];
      },
      detailsFn: () => ({
        summary: 'Tầng viết bình luận tự nhiên & điều phối Share. Dùng token OAuth chính hãng kết hợp dự phòng 0 độ trễ sang AI Pool Gemini.',
        bullets: [
          'Trạng thái Claude OAuth hiện tại: ' + (liveData().rt.claude_status || 'đang kiểm tra') + '.',
          'Khi chạm trần 7 ngày sẽ tự ngủ đúng theo mốc reset từ Anthropic và tự bật lại không cần cài lại.',
          'Hậu kiểm độc lập audit_heybay_draft: cấm bịa giá, đóng vai khách giả, SĐT lạ hay link.'
        ],
      })
    },
    {
      id: 'rules_guard', x: 321, y: 334, w: 233, h: 112,
      stage: 'Tầng 2 · Tuân thủ & Chống lặp', colorKey: 'purple', flows: ['all', 'cmt', 'share', 'safety'],
      title: '📜 Group Rules Guard (/about)',
      badgeFn: () => (liveData().rt.rules_cached ?? 168) + ' nhóm cache',
      lines: ['Đọc nội quy /about trước khi Share/CMT', 'Chống lặp câu (Jaccard < 0.65)', 'Nhóm giữ "Đang chờ" -> đẩy xuống cuối / né'],
      detailsFn: () => ({
        summary: 'Tự đọc, phân loại và lưu cache nội quy 14 ngày cho từng nhóm Facebook.',
        bullets: [
          'Đã lưu cache nội quy cho ' + (liveData().rt.rules_cached ?? 168) + ' nhóm.',
          'Tự chặn tuyệt đối nhóm chỉ dùng tiếng Anh (blocked_non_vietnamese).'
        ],
      })
    },
    {
      id: 'ledger_lock', x: 321, y: 466, w: 233, h: 92,
      stage: 'Tầng 2 · Sổ chống trùng', colorKey: 'purple', flows: ['all', 'cmt', 'safety'],
      title: '📒 Sổ Nguyên Tử (Ledger)',
      badge: '0% CMT trùng',
      lines: ['Khóa theo brand:post_id (fcntl.flock)', 'Cấm 2 acc cùng bình luận 1 bài viết'],
      detailsFn: () => ({
        summary: 'Sổ khóa dùng chung giữa Python và Rust (warm-engage) chống bình luận trùng tuyệt đối.',
        bullets: [
          'Đang theo dõi ' + (liveData().rt.cmt_pending_mod ?? 0) + ' bình luận ở trạng thái "Đang chờ" QTV duyệt.',
          'Tự phân loại chính xác "Đang chờ" ở cuối câu thay vì báo lỗi lệch văn bản.'
        ],
      })
    },

    {
      id: 'acc_crawlers', x: 616, y: 62, w: 253, h: 108,
      stage: 'Tầng 3 · 2 Acc Kỳ Cựu', colorKey: 'acc', flows: ['all', 'crawl', 'cmt'],
      title: '🕷️ Đội Crawl → Tự Nhập CMT',
      badge: 'main · acc05',
      linesFn: () => {
        const cr = liveData().fl.crawlers || [{ id: 'main', batches: 12, max: 12 }, { id: 'acc05', batches: 12, max: 12 }];
        const txt = cr.map(c => c.id + ': ' + c.batches + '/' + c.max + ' đợt').join(' · ');
        return ['Tiến độ Crawl: ' + txt, 'Xong 12/12 -> Tự động sang đi CMT (4 bài/đợt)', 'Soi chéo lẫn nhau: main ↔ acc05'];
      },
      detailsFn: () => {
        const cr = liveData().fl.crawlers || [];
        return {
          summary: '2 tài khoản chuyên cào Lead B2B trên 2 IP độc lập (:12021 và :1059); xong định mức ngày sẽ tự động chuyển sang đi CMT.',
          bullets: cr.map(c => c.id + ': đã cào ' + c.batches + '/' + c.max + ' đợt · ' + (c.cmt_today || 0) + ' CMT live hôm nay.'),
        };
      }
    },
    {
      id: 'acc_core_cmt', x: 616, y: 190, w: 253, h: 118,
      stage: 'Tầng 3 · 4 Acc Kỳ Cựu', colorKey: 'acc', flows: ['all', 'cmt', 'share'],
      title: '⚡ Đội CMT & Share Chủ Lực',
      badge: 'acc02 · 04 · 30 · 03',
      linesFn: () => {
        const core = liveData().fl.core_cmt_share || [];
        const activeList = core.filter(x => !x.blocked && x.cooldown_h <= 0).map(x => x.id).join(', ') || 'acc02, acc04';
        const cdList = core.filter(x => x.cooldown_h > 0).map(x => x.id + ' (' + x.cooldown_h + 'h)').join(', ') || 'Không có';
        return [
          'Đang trực chiến: ' + activeList,
          'Nghỉ giới hạn FB 24h: ' + cdList,
          'Kỳ cựu: tối đa 4 bài/đợt · nghỉ 18–28p',
          'acc02 & acc04 gánh thêm Share HeyBay (1/nhóm)'
        ];
      },
      detailsFn: () => {
        const core = liveData().fl.core_cmt_share || [];
        return {
          summary: '4 tài khoản kỳ cựu gánh chính luồng CMT và Share Fanpage trên 4 IP riêng.',
          bullets: core.map(x => x.id + ': đã vào ' + x.joined + ' nhóm · ' + x.cmt_today + ' CMT hôm nay' + (x.cooldown_h > 0 ? ' · nghỉ giới hạn FB còn ' + x.cooldown_h + 'h' : ' · sẵn sàng')),
        };
      }
    },
    {
      id: 'acc_clones_ready', x: 616, y: 328, w: 253, h: 116,
      stage: 'Tầng 3 · Clone Đã Ngâm Đủ', colorKey: 'acc', flows: ['all', 'cmt', 'crawl'],
      title: '🌱 Clone Ngách (Đã Ngâm ≥24h)',
      badgeFn: () => ((liveData().fl.clones_ready || []).length) + ' acc ĐÃ MỞ',
      linesFn: () => {
        const arr = liveData().fl.clones_ready || [];
        const ids = arr.map(x => x.id).join(', ') || 'Đang tải…';
        return [
          'Đã vào đội CMT: ' + ids.slice(0, 34) + (ids.length > 34 ? '…' : ''),
          'GĐ 1: 1 bài/đợt · tối đa 4 CMT/ngày · nghỉ 60p',
          'Tự tăng trần: 3.5d (8) → 7d (15) → 14d (25)',
          'Giãn IP chung ≥ 90p · kết bạn 2/ngày'
        ];
      },
      detailsFn: () => {
        const arr = liveData().fl.clones_ready || [];
        return {
          summary: 'Toàn bộ Clone đã ngâm đủ ≥24h (có Proxy riêng) tự động mở luồng CMT nhẹ theo bậc an toàn.',
          bullets: arr.map(x => x.id + ' (' + x.age_h + 'h · ' + x.stage + '): ' + x.cmt_today + '/' + x.cmt_cap + ' CMT hôm nay · đã vào ' + x.joined + ' nhóm'),
        };
      }
    },
    {
      id: 'acc_clones_soak', x: 616, y: 464, w: 253, h: 100,
      stage: 'Tầng 3 · Clone Đang Ngâm', colorKey: 'warn', flows: ['all', 'crawl', 'safety'],
      title: '🧊 Clone Đang Ngâm (0–24h)',
      badgeFn: () => ((liveData().fl.clones_soaking || []).length) + ' acc · 0 CMT',
      linesFn: () => {
        const arr = liveData().fl.clones_soaking || [];
        const ids = arr.map(x => x.id + '(' + x.age_h + 'h)').join(' · ') || 'Không còn nick ngâm';
        return [
          ids.slice(0, 38) + (ids.length > 38 ? '…' : ''),
          'KHÓA CỨNG 0 CMT · 0 Join · 0 Share',
          'Đủ 24h -> Tự động tốt nghiệp sang CMT nhẹ!'
        ];
      },
      detailsFn: () => {
        const arr = liveData().fl.clones_soaking || [];
        return {
          summary: 'Vùng bảo vệ tuyệt đối (stage0_soak_16h) — chưa ngâm đủ 24h tuyệt đối không cho đi CMT hay Join.',
          bullets: arr.length
            ? arr.map(x => x.id + ': đã ngâm ' + x.age_h + 'h · còn ~' + x.remain_h + 'h nữa tự mở đi CMT nhẹ')
            : ['Tất cả clone đã hoàn tất giai đoạn ngâm tĩnh 24h!'],
        };
      }
    },

    {
      id: 'warm_engage', x: 931, y: 78, w: 233, h: 124,
      stage: 'Tầng 4 · Rust CDP Worker', colorKey: 'warn', flows: ['all', 'cmt'],
      title: '⚙️ warm-engage (Like & CMT)',
      badgeFn: () => liveData().rt.warm_running ? '🟢 ĐANG CHẠY' : 'Sẵn sàng',
      linesFn: () => [
        'Lướt feed làm nóng 6–12s trước khi vào bài',
        strictMode ? 'Gõ tag xanh @HeyBay -> tải lại kiểm đủ câu' : 'Gõ chữ "HeyBay" tự nhiên (0 @) -> tải lại kiểm',
        'Đóng Chrome có timeout 5s (0 zombie)',
        'Hôm nay: ' + (liveData().rt.cmt_today_total ?? 0) + ' CMT xác minh tải lại'
      ],
      detailsFn: () => ({
        summary: 'Binary Rust chạy trên Chrome CDP, thả Tim/Like và gửi bình luận giãn 45–80s giữa các bài.',
        bullets: [
          'Trạng thái worker: ' + (liveData().rt.warm_state || 'idle') + '.',
          'Tự nhận diện tên Facebook thật của toàn bộ 20 acc (kể cả clone acc06..acc88).'
        ],
        action: { label: '🔥 Mở tab Nuôi acc', fn: () => typeof goTab === 'function' && goTab('warm') },
      })
    },
    {
      id: 'share_worker', x: 931, y: 228, w: 233, h: 124,
      stage: 'Tầng 4 · Share Coordinator', colorKey: 'warn', flows: ['all', 'share'],
      title: '🚀 Share Engine (1 Bài/Nhóm)',
      badgeFn: () => (liveData().rt.share_pending ?? 0) + ' bài chờ duyệt',
      lines: ['Chỉ chọn acc đã da_tham_gia thật', 'Kiểm tra /about trước khi bấm Chia sẻ', 'Khóa cứng tối đa 1 bài / nhóm / ngày', 'Gặp rate_limit -> nghỉ 24h cả Share & CMT'],
      detailsFn: () => ({
        summary: 'Thực thi chia sẻ bài Fanpage vào nhóm đích; tuyệt đối không ghi lên Sheet trước khi qua soi chéo 2 acc.',
        bullets: [
          'Share đã xác minh LIVE lên Sheet: ' + (liveData().rt.share_verified ?? 0) + ' bài.',
          'Đang chờ QTV duyệt / soi chéo: ' + (liveData().rt.share_pending ?? 0) + ' bài.'
        ],
      })
    },
    {
      id: 'crawl_care', x: 931, y: 378, w: 233, h: 124,
      stage: 'Tầng 4 · Lead & Dưỡng Nick', colorKey: 'warn', flows: ['all', 'crawl'],
      title: '🤝 Crawl B2B & Friend Care',
      badge: '2.000 Lead/ngày',
      lines: ['fb-group-crawler: 600 TV + 300 bài/nhóm', 'Lọc 100% Việt & Việt Kiều ngành bay', 'Friend Care (/friends): 2 bạn mới · 5 bạn cũ', 'Tự kết bạn & xác nhận lời mời thật'],
      detailsFn: () => ({
        summary: 'Vừa thu lead B2B chất lượng cho 4 Sale vừa dưỡng tương tác thật hàng ngày cho toàn bộ 20 acc.',
        bullets: [
          'Dùng trang /friends 1 màn hình ổn định cho cả Xác nhận & Thêm bạn bè.',
          'Dữ liệu crawl từ nhóm nước ngoài chỉ giữ Việt Kiều ngành Du lịch / Du học / XKLĐ / Định cư.'
        ],
        action: { label: '🕷️ Mở tab Cào Facebook', fn: () => typeof goTab === 'function' && goTab('fb') },
      })
    },

    {
      id: 'cross_verify', x: 1226, y: 108, w: 233, h: 146,
      stage: 'Tầng 5 · Bắt buộc 2 Acc', colorKey: 'blue', flows: ['all', 'cmt', 'share', 'safety'],
      title: '🔍 Soi Chéo Công Khai (2 Acc)',
      badge: 'viewer ≠ author',
      linesFn: () => [
        'CẤM tự soi! Phải dùng acc khác mở link',
        'main ↔ acc05 · acc02 ↔ acc04 · Clone chéo',
        'CMT đã soi LIVE công khai: ' + (liveData().rt.cmt_live_verified ?? 0) + ' bài',
        'Share: soi sau 12p (Admin Assist) & 45p–24h',
        'Bị ẩn/xóa sau đó -> Tự gỡ khỏi Sheet!'
      ],
      detailsFn: () => ({
        summary: 'Cổng kiểm định trung thực bắt buộc: acc khác phải nhìn thấy bài/CMT công khai mới được đưa lên Google Sheet.',
        bullets: [
          'CMT đã xác minh công khai (live_verified): ' + (liveData().rt.cmt_live_verified ?? 0) + ' bài.',
          'CMT đang chờ QTV duyệt (cho_duyet_binh_luan): ' + (liveData().rt.cmt_pending_mod ?? 0) + ' bài.',
          'Nếu bài bị ẩn/xóa sau khi đăng, hệ thống tự chạy prune_invisible_sheet_rows gỡ khỏi Sheet.'
        ],
      })
    },
    {
      id: 'google_sheet', x: 1226, y: 294, w: 233, h: 152,
      stage: 'Tầng 5 · Báo cáo 11 Tab', colorKey: 'blue', flows: ['all', 'cmt', 'share', 'crawl'],
      title: '📊 Google Sheet Báo Cáo Sale',
      badge: '100% Dữ liệu thật',
      lines: ['• DATA Khách B2B (Việt & Việt Kiều)', '• CMT Thực Tế (Đã Xác Minh 2 Acc)', '• Share Group (Đã Xác Minh 2 Acc)', '• Nhóm Tự Tìm & Duyệt Join (42/42 LIVE)', '• Tự dọn sạch mọi dòng bị ẩn/pending'],
      detailsFn: () => ({
        summary: 'Bảng tính Google Sheet 11 tab tự động đồng bộ sạch sẽ cho quản lý và đội Sale.',
        bullets: [
          'Đóng dấu cột I:J trên tab CMT cho từng bình luận đã được acc khác kiểm chứng.',
          'Đồng bộ song song ra thư mục C:\\TOOL\\BAO-CAO-HEYBAY\\.'
        ],
        action: { label: '📊 Mở tab Google Sheet', fn: () => typeof goTab === 'function' && goTab('auto', 'sheet') },
      })
    },

    {
      id: 'safety_bus', x: 36, y: 594, w: 1423, h: 86,
      stage: 'Lớp bảo vệ nền · Luôn kích hoạt 24/7', colorKey: 'bad', flows: ['all', 'safety', 'cmt', 'share', 'crawl'],
      title: '🛡️ LÁ CHẮN ZERO-DEATH & WATCHDOG 20 PHÚT/LẦN',
      badgeFn: () => {
        const fl = liveData().fl;
        return (fl.total_live ?? 20) + '/' + ((fl.total_live ?? 20) + (fl.blocked_count ?? 0)) + ' ACC LIVE';
      },
      linesFn: () => {
        const rt = liveData().rt;
        const winTxt = rt.in_lunch_rest ? '🌙 Đang nghỉ trưa 12:00–13:15' : (rt.in_work_window ? '☀️ Đang trong khung chạy 08:00–21:30' : '🌙 Đang ngủ đêm ngoài khung');
        return [
          '🔒 Khóa 1-1 Chrome (profile-sessions.json)   ·   🌐 Giãn ≥90p khi đổi acc trên IP chung   ·   🧊 Ngâm tĩnh 24h (0 CMT/Join) cho nick mới   ·   ⛔ Cấm mở nick thiếu Proxy',
          '⏳ Nghỉ 24h cả Share & CMT nếu gặp rate_limit   ·   ' + winTxt + '   ·   🩺 Watchdog 20p/lần check UID sống, khóa treo, dịch vụ (:3462 · :18720)'
        ];
      },
      detailsFn: () => ({
        summary: '7 lớp bảo vệ cứng giúp dàn 20 tài khoản vận hành ổn định 0% chết chéo.',
        bullets: [
          'Khóa 1-1 profile-sessions.json + 90 phút giãn cách trên IP dùng chung.',
          'Tôn trọng tuyệt đối mốc nghỉ share_cooldown_until (24h) cho cả Share lẫn CMT.',
          'Check UID công khai trước khi mở Chrome — tuyệt đối không mở nick có dấu hiệu die trên IP chung.'
        ],
        action: { label: '👤 Mở Tài khoản & Proxy', fn: () => typeof goTab === 'function' && goTab('accounts') },
      })
    }
  ];

  let nodes = INITIAL_NODES.map(n => ({ ...n }));

  const EDGES = [
    { from: 'mode_toggle', to: 'rules_guard', flow: 'cmt', labelFn: () => strictMode ? 'Lọc nhóm @HeyBay' : 'Mở phủ rộng', colorKey: 'blue' },
    { from: 'mode_toggle', to: 'claude_writer', flow: 'cmt', labelFn: () => strictMode ? 'Bắt buộc @HeyBay' : 'Nhắc chữ HeyBay', colorKey: 'blue' },
    { from: 'post_hunter', to: 'gemini_judge', flow: 'cmt', labelFn: () => (liveData().cm.saved_posts_count ?? 0) + ' bài', colorKey: 'blue' },
    { from: 'fanpage_src', to: 'claude_writer', flow: 'share', label: 'Bài/Reel gốc', colorKey: 'blue' },
    { from: 'group_finder', to: 'rules_guard', flow: 'crawl', label: 'Nhóm ≥100K', colorKey: 'blue' },
    { from: 'gemini_judge', to: 'claude_writer', flow: 'cmt', label: '≥50đ duyệt viết', colorKey: 'purple' },
    { from: 'claude_writer', to: 'rules_guard', flow: 'cmt', label: 'Hậu kiểm', colorKey: 'purple' },
    { from: 'rules_guard', to: 'ledger_lock', flow: 'cmt', label: 'Khóa post_id', colorKey: 'purple' },
    { from: 'ledger_lock', to: 'acc_core_cmt', flow: 'cmt', label: 'Gói 4 bài', colorKey: 'acc' },
    { from: 'ledger_lock', to: 'acc_clones_ready', flow: 'cmt', label: 'Gói 1 bài/60p', colorKey: 'acc' },
    { from: 'claude_writer', to: 'acc_core_cmt', flow: 'share', label: 'Giao bài Share', colorKey: 'purple' },
    { from: 'group_finder', to: 'acc_crawlers', flow: 'crawl', label: '12 nhóm/ngày', colorKey: 'blue' },
    { from: 'acc_clones_soak', to: 'acc_clones_ready', flow: 'crawl', label: 'Đủ 24h -> Tự mở!', colorKey: 'warn', dashed: true },
    { from: 'acc_crawlers', to: 'acc_core_cmt', flow: 'cmt', label: 'Xong 12/12 -> CMT', colorKey: 'acc', dashed: true },
    { from: 'acc_crawlers', to: 'crawl_care', flow: 'crawl', label: 'Crawl B2B', colorKey: 'acc' },
    { from: 'acc_core_cmt', to: 'warm_engage', flow: 'cmt', label: 'Chạy CMT', colorKey: 'warn' },
    { from: 'acc_clones_ready', to: 'warm_engage', flow: 'cmt', label: 'CMT nhẹ', colorKey: 'warn' },
    { from: 'acc_core_cmt', to: 'share_worker', flow: 'share', label: 'Share 1/nhóm', colorKey: 'warn' },
    { from: 'acc_clones_ready', to: 'crawl_care', flow: 'crawl', label: 'Join + Bạn bè', colorKey: 'acc' },
    { from: 'warm_engage', to: 'cross_verify', flow: 'cmt', label: '5p soi chéo', colorKey: 'blue' },
    { from: 'share_worker', to: 'cross_verify', flow: 'share', label: '12p / 45p soi chéo', colorKey: 'blue' },
    { from: 'cross_verify', to: 'google_sheet', flow: 'cmt', label: 'Chỉ ghi LIVE thật', colorKey: 'blue' },
    { from: 'crawl_care', to: 'google_sheet', flow: 'crawl', label: 'Lead Việt/VK', colorKey: 'blue' },
  ];

  function getTheme() {
    const dark = document.body.classList.contains('dark');
    const cs = getComputedStyle(document.body);
    const v = (k, fb) => (cs.getPropertyValue(k) || '').trim() || fb;
    return {
      dark,
      bg: v('--bg', dark ? '#090d16' : '#f4f6fa'),
      card: v('--surface', dark ? '#111827' : '#ffffff'),
      border: v('--line2', dark ? '#2c3b57' : '#cbd5e1'),
      fg: v('--txt', dark ? '#edf2f7' : '#0f172a'),
      muted: v('--mut', dark ? '#8fa0bd' : '#475569'),
      acc: v('--acc', dark ? '#10b981' : '#059669'),
      blue: v('--blue', dark ? '#38bdf8' : '#0284c7'),
      purple: dark ? '#a78bfa' : '#7c3aed',
      warn: v('--warn', dark ? '#f59e0b' : '#b45309'),
      bad: v('--bad', dark ? '#f43f5e' : '#dc2626'),
      gridDot: dark ? 'rgba(226,232,240,0.10)' : 'rgba(15,23,42,0.10)',
      laneBg: dark ? 'rgba(255,255,255,0.025)' : 'rgba(15,23,42,0.025)',
      shadow: dark ? 'rgba(0,0,0,0.38)' : 'rgba(15,23,42,0.07)',
    };
  }

  function accentOf(theme, key) { return theme[key] || theme.blue; }
  function screenToWorld(sx, sy) { return { x: (sx - cam.x) / cam.scale, y: (sy - cam.y) / cam.scale }; }
  function nodeById(id) { return nodes.find(n => n.id === id); }

  function roundRect(c, x, y, w, h, r) {
    c.beginPath();
    c.moveTo(x + r, y);
    c.arcTo(x + w, y, x + w, y + h, r);
    c.arcTo(x + w, y + h, x, y + h, r);
    c.arcTo(x, y + h, x, y, r);
    c.arcTo(x, y, x + w, y, r);
    c.closePath();
  }

  function edgeEndpoints(a, b) {
    const acx = a.x + a.w / 2, acy = a.y + a.h / 2;
    const bcx = b.x + b.w / 2, bcy = b.y + b.h / 2;
    const dx = bcx - acx, dy = bcy - acy;
    if (Math.abs(dx) < a.w * 0.45) {
      return dy > 0
        ? { x1: acx, y1: a.y + a.h, x2: bcx, y2: b.y, vertical: true }
        : { x1: acx, y1: a.y, x2: bcx, y2: b.y + b.h, vertical: true };
    }
    return dx >= 0
      ? { x1: a.x + a.w, y1: acy, x2: b.x, y2: bcy, vertical: false }
      : { x1: a.x, y1: acy, x2: b.x + b.w, y2: bcy, vertical: false };
  }

  function cubicPoint(t, p0, p1, p2, p3) {
    const mt = 1 - t;
    return {
      x: mt*mt*mt*p0.x + 3*mt*mt*t*p1.x + 3*mt*t*t*p2.x + t*t*t*p3.x,
      y: mt*mt*mt*p0.y + 3*mt*mt*t*p1.y + 3*mt*t*t*p2.y + t*t*t*p3.y
    };
  }

  function isNodeActive(n) { return activeFlow === 'all' || (n.flows && n.flows.includes(activeFlow)); }
  function isEdgeActive(e) {
    if (activeFlow === 'all') return true;
    if (e.flow === activeFlow) return true;
    if (activeFlow === 'safety') return e.to === 'cross_verify' || e.from === 'rules_guard' || e.to === 'rules_guard';
    return false;
  }

  function updateZoomLabel() {
    const el = document.getElementById('oc-zoom-pct');
    if (el) el.textContent = Math.round(cam.scale * 100) + '%';
  }

  function resize() {
    const rect = wrap.getBoundingClientRect();
    if (rect.width < 20 || rect.height < 20) return;
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    canvas.width = Math.floor(rect.width * dpr);
    canvas.height = Math.floor(rect.height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (!fittedOnce) {
      fittedOnce = true;
      fitToScreen();
    } else {
      draw();
    }
  }

  function fitToScreen() {
    const rect = wrap.getBoundingClientRect();
    if (rect.width < 20 || rect.height < 20) return;
    const pad = 24;
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const n of nodes) {
      minX = Math.min(minX, n.x - 20);
      minY = Math.min(minY, n.y - 44);
      maxX = Math.max(maxX, n.x + n.w + 20);
      maxY = Math.max(maxY, n.y + n.h + 24);
    }
    const bw = maxX - minX, bh = maxY - minY;
    cam.scale = Math.max(0.45, Math.min(1.15, Math.min((rect.width - pad * 2) / bw, (rect.height - pad * 2) / bh)));
    cam.x = (rect.width - bw * cam.scale) / 2 - minX * cam.scale;
    cam.y = (rect.height - bh * cam.scale) / 2 - minY * cam.scale;
    updateZoomLabel();
    draw();
  }

  function draw() {
    const rect = wrap.getBoundingClientRect();
    if (rect.width < 20 || rect.height < 20) return;
    const theme = getTheme();
    ctx.clearRect(0, 0, rect.width, rect.height);
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, rect.width, rect.height);

    // Dot grid
    const step = 28 * cam.scale;
    if (step >= 8) {
      const ox = ((cam.x % step) + step) % step;
      const oy = ((cam.y % step) + step) % step;
      ctx.fillStyle = theme.gridDot;
      for (let x = ox; x < rect.width; x += step) {
        for (let y = oy; y < rect.height; y += step) {
          ctx.beginPath();
          ctx.arc(x, y, 1.15, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }

    ctx.save();
    ctx.translate(cam.x, cam.y);
    ctx.scale(cam.scale, cam.scale);

    // 1. Swimlanes
    for (const lane of LANES) {
      const col = accentOf(theme, lane.colorKey);
      roundRect(ctx, lane.x, 16, lane.w, 560, 14);
      ctx.fillStyle = theme.laneBg;
      ctx.fill();
      ctx.strokeStyle = theme.border;
      ctx.globalAlpha = 0.45;
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 4]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
      ctx.fillStyle = col;
      ctx.font = '700 11px Inter, Segoe UI, system-ui, sans-serif';
      ctx.fillText(lane.title, lane.x + 14, 40);
    }

    // 2. Safety bus connectors
    ctx.save();
    ctx.strokeStyle = theme.bad;
    ctx.globalAlpha = (activeFlow === 'all' || activeFlow === 'safety') ? 0.25 : 0.08;
    ctx.lineWidth = 1.4;
    ctx.setLineDash([4, 5]);
    for (const lane of LANES) {
      const lx = lane.x + lane.w / 2;
      ctx.beginPath();
      ctx.moveTo(lx, 594);
      ctx.lineTo(lx, 576);
      ctx.stroke();
    }
    ctx.restore();

    // 3. Edges + pulses
    for (let idx = 0; idx < EDGES.length; idx++) {
      const e = EDGES[idx];
      const a = nodeById(e.from), b = nodeById(e.to);
      if (!a || !b) continue;
      const active = isEdgeActive(e);
      const col = accentOf(theme, e.colorKey);
      const ep = edgeEndpoints(a, b);
      const p0 = { x: ep.x1, y: ep.y1 };
      const p3 = { x: ep.x2, y: ep.y2 };
      let p1, p2;
      if (ep.vertical) {
        const bend = (p3.y - p0.y) * 0.45;
        p1 = { x: p0.x, y: p0.y + bend };
        p2 = { x: p3.x, y: p3.y - bend };
      } else {
        const dx = Math.max(46, Math.abs(p3.x - p0.x) * 0.48);
        p1 = { x: p0.x + (p3.x >= p0.x ? dx : -dx), y: p0.y };
        p2 = { x: p3.x - (p3.x >= p0.x ? dx : -dx), y: p3.y };
      }

      ctx.save();
      ctx.globalAlpha = active ? 0.85 : 0.14;
      ctx.strokeStyle = col;
      ctx.lineWidth = active ? 2.1 : 1.3;
      if (e.dashed) ctx.setLineDash([6, 4]);
      ctx.beginPath();
      ctx.moveTo(p0.x, p0.y);
      ctx.bezierCurveTo(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
      ctx.stroke();
      ctx.setLineDash([]);

      const pre = cubicPoint(0.95, p0, p1, p2, p3);
      const ang = Math.atan2(p3.y - pre.y, p3.x - pre.x);
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.moveTo(p3.x, p3.y);
      ctx.lineTo(p3.x - 8 * Math.cos(ang - 0.42), p3.y - 8 * Math.sin(ang - 0.42));
      ctx.lineTo(p3.x - 8 * Math.cos(ang + 0.42), p3.y - 8 * Math.sin(ang + 0.42));
      ctx.closePath();
      ctx.fill();

      if (active) {
        const pt = cubicPoint((pulseT + idx * 0.17) % 1, p0, p1, p2, p3);
        ctx.beginPath();
        ctx.arc(pt.x, pt.y, 4.2, 0, Math.PI * 2);
        ctx.fillStyle = col;
        ctx.fill();
        ctx.beginPath();
        ctx.arc(pt.x, pt.y, 7.5, 0, Math.PI * 2);
        ctx.globalAlpha = 0.22;
        ctx.fill();
      }

      const lbl = e.labelFn ? e.labelFn() : e.label;
      if (lbl && active) {
        const mid = cubicPoint(0.5, p0, p1, p2, p3);
        ctx.globalAlpha = 0.96;
        ctx.font = '600 10.5px Inter, Segoe UI, system-ui, sans-serif';
        const tw = ctx.measureText(lbl).width + 12;
        roundRect(ctx, mid.x - tw / 2, mid.y - 9, tw, 18, 9);
        ctx.fillStyle = theme.card;
        ctx.fill();
        ctx.strokeStyle = col;
        ctx.lineWidth = 1;
        ctx.stroke();
        ctx.fillStyle = theme.fg;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(lbl, mid.x, mid.y + 0.5);
        ctx.textAlign = 'left';
        ctx.textBaseline = 'alphabetic';
      }
      ctx.restore();
    }

    // 4. Nodes
    for (const n of nodes) {
      const active = isNodeActive(n);
      const col = accentOf(theme, n.colorKey);
      const isSel = selectedId === n.id;
      const isHov = hoveredId === n.id;
      const badgeText = n.badgeFn ? n.badgeFn() : n.badge;
      const lines = n.linesFn ? n.linesFn() : n.lines;

      ctx.save();
      ctx.globalAlpha = active ? 1 : 0.22;
      ctx.shadowColor = theme.shadow;
      ctx.shadowBlur = isSel || isHov ? 18 : 10;
      ctx.shadowOffsetY = isSel || isHov ? 6 : 3;

      roundRect(ctx, n.x, n.y, n.w, n.h, 12);
      ctx.fillStyle = theme.card;
      ctx.fill();
      ctx.shadowColor = 'transparent';
      ctx.lineWidth = isSel ? 2.5 : (isHov ? 2 : 1.25);
      ctx.strokeStyle = isSel || isHov ? col : theme.border;
      ctx.stroke();

      ctx.save();
      roundRect(ctx, n.x, n.y, n.w, n.h, 12);
      ctx.clip();
      ctx.fillStyle = col;
      ctx.fillRect(n.x, n.y, n.w, 4.5);
      ctx.restore();

      ctx.fillStyle = theme.fg;
      ctx.font = '700 12.5px Inter, Segoe UI, system-ui, sans-serif';
      ctx.fillText(n.title, n.x + 12, n.y + 24);

      if (badgeText) {
        ctx.font = '700 10px Inter, Segoe UI, system-ui, sans-serif';
        const bw = ctx.measureText(badgeText).width + 12;
        const bx = n.x + n.w - bw - 10;
        const by = n.y + 11;
        roundRect(ctx, bx, by, bw, 17, 8.5);
        ctx.fillStyle = col;
        ctx.globalAlpha = active ? 0.16 : 0.06;
        ctx.fill();
        ctx.globalAlpha = active ? 1 : 0.22;
        ctx.fillStyle = col;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(badgeText, bx + bw / 2, by + 9);
        ctx.textAlign = 'left';
        ctx.textBaseline = 'alphabetic';
      }

      ctx.strokeStyle = theme.border;
      ctx.globalAlpha = active ? 0.5 : 0.12;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(n.x + 12, n.y + 33);
      ctx.lineTo(n.x + n.w - 12, n.y + 33);
      ctx.stroke();
      ctx.globalAlpha = active ? 1 : 0.22;

      ctx.fillStyle = theme.muted;
      ctx.font = '500 11.2px Inter, Segoe UI, system-ui, sans-serif';
      let ly = n.y + 50;
      for (const line of lines) {
        ctx.fillText(line, n.x + 12, ly, n.w - 24);
        ly += 17;
      }
      ctx.restore();
    }

    ctx.restore();
  }

  function hitTest(wx, wy) {
    for (let i = nodes.length - 1; i >= 0; i--) {
      const n = nodes[i];
      if (wx >= n.x && wx <= n.x + n.w && wy >= n.y && wy <= n.y + n.h) return n;
    }
    return null;
  }

  function openInspector(n) {
    const el = document.getElementById('oc-inspector');
    const stg = document.getElementById('oc-ins-stage');
    const ttl = document.getElementById('oc-ins-title');
    const body = document.getElementById('oc-ins-body');
    if (!el || !body) return;
    stg.textContent = n.stage;
    ttl.textContent = n.title;
    const d = n.detailsFn ? n.detailsFn() : {};
    const badge = n.badgeFn ? n.badgeFn() : n.badge;
    body.innerHTML = '';

    if (badge) {
      const sp = document.createElement('span');
      sp.className = 'badge b-blue';
      sp.style.marginBottom = '8px';
      sp.style.display = 'inline-block';
      sp.textContent = badge;
      body.appendChild(sp);
    }
    if (d.summary) {
      const p = document.createElement('p');
      p.style.margin = '0 0 10px';
      p.style.lineHeight = '1.5';
      p.textContent = d.summary;
      body.appendChild(p);
    }
    if (d.bullets && d.bullets.length) {
      const ul = document.createElement('ul');
      ul.style.margin = '0 0 12px';
      ul.style.paddingLeft = '18px';
      ul.style.color = 'var(--mut)';
      ul.style.lineHeight = '1.55';
      d.bullets.forEach(txt => {
        const li = document.createElement('li');
        li.style.marginBottom = '5px';
        li.textContent = txt;
        ul.appendChild(li);
      });
      body.appendChild(ul);
    }
    if (d.action && typeof d.action.fn === 'function') {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'sm';
      btn.style.width = '100%';
      btn.textContent = d.action.label;
      btn.onclick = d.action.fn;
      body.appendChild(btn);
    }
    el.hidden = false;
  }

  function syncModeBtn() {
    const btn = document.getElementById('oc-mode-btn');
    if (btn) {
      btn.className = strictMode ? 'sm' : 'ghost sm';
      btn.textContent = strictMode
        ? '🟢 CMT: BẬT (Nhóm cho phép @HeyBay) → Bấm TẮT'
        : '🔥 CMT: TẮT (Phủ rộng · nhắc HeyBay) → Bấm BẬT';
    }
    if (selectedId) {
      const cur = nodeById(selectedId);
      if (cur) openInspector(cur);
    }
    draw();
  }

  async function toggleLiveMode() {
    const btn = document.getElementById('oc-mode-btn');
    if (btn) btn.disabled = true;
    try {
      const r = await fetch('api/comment-mode', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ strict_allowed_only: !strictMode })
      });
      const j = await r.json();
      if (j && j.ok !== false) {
        strictMode = !!j.strict_allowed_groups_mode;
        if (telemetry) telemetry.comment_mode = j;
        syncModeBtn();
        if (typeof toast === 'function') {
          toast(strictMode
            ? '🟢 Đã BẬT: Chỉ tìm & CMT nhóm cho phép gắn thẻ @HeyBay!'
            : '🔥 Đã TẮT: Đi CMT phủ rộng mọi nhóm (nhắc chữ HeyBay tự nhiên)!');
        }
        // Đồng bộ nút trên Tổng quan & Nuôi acc
        window.dispatchEvent(new CustomEvent('heybay:comment-mode-changed', { detail: j }));
        loadTelemetry();
      }
    } catch (_) {
      if (typeof toast === 'function') toast('Không đổi được chế độ CMT', 'err');
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  async function loadTelemetry() {
    try {
      const r = await fetch('api/ops-canvas');
      if (!r.ok) return;
      const d = await r.json();
      if (!d || d.ok === false) return;
      telemetry = d;
      strictMode = !!(d.comment_mode && d.comment_mode.strict_allowed_groups_mode);
      const meta = document.getElementById('oc-live-meta');
      if (meta) {
        const fl = d.fleet || {};
        const rt = d.runtime || {};
        meta.textContent =
          '🟢 ' + (fl.total_live ?? 0) + ' nick LIVE · ' +
          'Đội CMT mở: ' + ((d.comment_mode && d.comment_mode.seeder_pool ? d.comment_mode.seeder_pool.length : 0)) + ' acc · ' +
          'Đang ngâm: ' + ((fl.clones_soaking || []).length) + ' acc · ' +
          'Cập nhật ' + (d.updated_ict || '') +
          (rt.in_lunch_rest ? ' (Nghỉ trưa 12:00–13:15)' : '');
      }
      syncModeBtn();
    } catch (_) {}
  }

  // Events
  canvas.addEventListener('mousedown', (e) => {
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left, sy = e.clientY - rect.top;
    const w = screenToWorld(sx, sy);
    const hit = hitTest(w.x, w.y);
    if (hit) {
      draggingNode = hit;
      dragOffset.x = w.x - hit.x;
      dragOffset.y = w.y - hit.y;
      selectedId = hit.id;
      openInspector(hit);
      wrap.classList.add('oc-drag');
      draw();
    } else {
      panning = true;
      panStart.x = sx - cam.x;
      panStart.y = sy - cam.y;
      wrap.classList.add('oc-drag');
    }
  });

  window.addEventListener('mousemove', (e) => {
    if (!sec.classList.contains('on')) return;
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left, sy = e.clientY - rect.top;
    if (draggingNode) {
      const w = screenToWorld(sx, sy);
      draggingNode.x = Math.round(w.x - dragOffset.x);
      draggingNode.y = Math.round(w.y - dragOffset.y);
      draw();
      return;
    }
    if (panning) {
      cam.x = sx - panStart.x;
      cam.y = sy - panStart.y;
      draw();
      return;
    }
    const w = screenToWorld(sx, sy);
    const hit = hitTest(w.x, w.y);
    const nextHov = hit ? hit.id : null;
    if (nextHov !== hoveredId) {
      hoveredId = nextHov;
      wrap.style.cursor = hit ? 'pointer' : 'grab';
      draw();
    }
  });

  window.addEventListener('mouseup', () => {
    draggingNode = null;
    panning = false;
    wrap.classList.remove('oc-drag');
  });

  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left, sy = e.clientY - rect.top;
    const factor = e.deltaY < 0 ? 1.1 : 0.91;
    const nextScale = Math.max(0.4, Math.min(1.8, cam.scale * factor));
    cam.x = sx - (sx - cam.x) * (nextScale / cam.scale);
    cam.y = sy - (sy - cam.y) * (nextScale / cam.scale);
    cam.scale = nextScale;
    updateZoomLabel();
    draw();
  }, { passive: false });

  document.getElementById('oc-mode-btn')?.addEventListener('click', toggleLiveMode);
  document.getElementById('oc-ins-close')?.addEventListener('click', () => {
    document.getElementById('oc-inspector').hidden = true;
    selectedId = null;
    draw();
  });
  document.getElementById('oc-zoom-in')?.addEventListener('click', () => { cam.scale = Math.min(1.8, cam.scale * 1.15); updateZoomLabel(); draw(); });
  document.getElementById('oc-zoom-out')?.addEventListener('click', () => { cam.scale = Math.max(0.4, cam.scale / 1.15); updateZoomLabel(); draw(); });
  document.getElementById('oc-fit')?.addEventListener('click', fitToScreen);
  document.getElementById('oc-reset')?.addEventListener('click', () => { nodes = INITIAL_NODES.map(n => ({ ...n })); fitToScreen(); });
  document.getElementById('oc-refresh')?.addEventListener('click', () => { loadTelemetry(); if (typeof toast === 'function') toast('Đã làm mới số liệu vận hành'); });
  document.getElementById('oc-anim')?.addEventListener('click', (e) => {
    animating = !animating;
    e.target.textContent = animating ? '⏸ Dừng dòng' : '▶ Chạy dòng';
  });
  document.getElementById('oc-export')?.addEventListener('click', () => {
    const a = document.createElement('a');
    a.download = 'so-do-van-hanh-marketing-suite.png';
    a.href = canvas.toDataURL('image/png');
    a.click();
  });

  document.querySelectorAll('[data-oc-flow]').forEach(btn => {
    btn.addEventListener('click', () => {
      activeFlow = btn.dataset.ocFlow;
      document.querySelectorAll('[data-oc-flow]').forEach(b => b.classList.toggle('on', b.dataset.ocFlow === activeFlow));
      draw();
    });
  });

  // Sync theme toggle & comment-mode updates from other tabs
  new MutationObserver(() => { if (sec.classList.contains('on')) draw(); })
    .observe(document.body, { attributes: true, attributeFilter: ['class'] });

  window.addEventListener('resize', () => { if (sec.classList.contains('on')) resize(); });

  window.refreshOpsCanvas = function () {
    setTimeout(() => { resize(); fitToScreen(); loadTelemetry(); }, 20);
  };

  function tick() {
    if (animating && sec.classList.contains('on') && !document.hidden) {
      pulseT = (pulseT + 0.0042) % 1;
      draw();
    }
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);

  setInterval(() => {
    if (sec.classList.contains('on') && !document.hidden) loadTelemetry();
  }, 15000);
})();
