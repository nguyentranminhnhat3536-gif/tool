/* safety.js — Lõi 7 lớp bảo vệ chống die cho mọi thao tác:
 * CMT Seeding + Share Tường/Group + Đăng bài Group/Page + Up tin + Tạo Fanpage mới.
 * Chạy đồng thời trong MV3 Service Worker (importScripts) và Node.js (unit test).
 */
(function (root) {
  'use strict';

  const HARD_LIMITS = Object.freeze({
    MIN_GAP_SECS_FLOOR: 180,          // Tối thiểu 3 phút giữa 2 thao tác Auto
    MAX_GAP_SECS_CEILING: 1800,
    DEFAULT_MIN_GAP_SECS: 210,        // Mặc định nghỉ 3.5 - 7 phút
    DEFAULT_MAX_GAP_SECS: 420,
    SHARE_SAME_URL_MIN_GAP_SECS: 900, // Cùng 1 link bài gốc: các Page share cách nhau >= 15 phút tránh spam phối hợp!
    MAX_PER_HOUR_CEILING: 3,          // Tối đa 3 thao tác/giờ/Page
    DEFAULT_MAX_PER_HOUR: 2,
    MAX_CMT_PER_DAY_CEILING: 12,
    DEFAULT_MAX_CMT_PER_DAY: 6,
    MAX_SHARE_PER_DAY_CEILING: 10,
    DEFAULT_MAX_SHARE_PER_DAY: 5,
    MAX_POST_PER_DAY_CEILING: 10,
    DEFAULT_MAX_POST_PER_DAY: 4,
    MAX_BUMP_PER_DAY_CEILING: 10,
    DEFAULT_MAX_BUMP_PER_DAY: 5,
    MAX_PAGE_CREATE_PER_DAY_CEILING: 2, // KHÓA CỨNG: tối đa 2 Page mới / ngày / Via chống khóa tạo Page!
    DEFAULT_MIN_POST_COMMENTS: 5,       // Lọc bài > 5 CMT (từ 6 trở lên)
    DEFAULT_ACTIVE_START_HOUR: 8,
    DEFAULT_ACTIVE_END_HOUR: 21,
    DEFAULT_ACTIVE_END_MIN: 30,
    CIRCUIT_BREAKER_LOCK_MS: 24 * 3600 * 1000,   // Cảnh báo FB -> khóa 24h
    CONSECUTIVE_ERR_COOLDOWN_MS: 30 * 60 * 1000, // 2 lỗi liên tiếp -> nghỉ 30p
    SIMILARITY_THRESHOLD: 0.58,
    SELF_CHECK_DELAY_MS: 30 * 60 * 1000,
    SELF_CHECK_MAX_LOST_STREAK: 2,
  });

  const DEFAULT_SETTINGS = Object.freeze({
    mode: 'semi_auto', // 'semi_auto' | 'auto'
    iconOpenMode: 'full_panel', // 'full_panel' | 'sidepanel'
    showFloatingDock: true,
    requirePageProfile: true,
    protectedPageKeywords: [
      'tổng đại lý vé máy bay heybay',
      'heybay',
      'heysoft',
      'green power',
    ],
    minPostComments: HARD_LIMITS.DEFAULT_MIN_POST_COMMENTS,
    maxPerDay: HARD_LIMITS.DEFAULT_MAX_CMT_PER_DAY,
    maxSharePerDay: HARD_LIMITS.DEFAULT_MAX_SHARE_PER_DAY,
    maxPostPerDay: HARD_LIMITS.DEFAULT_MAX_POST_PER_DAY,
    maxBumpPerDay: HARD_LIMITS.DEFAULT_MAX_BUMP_PER_DAY,
    maxPerHour: HARD_LIMITS.DEFAULT_MAX_PER_HOUR,
    minGapSecs: HARD_LIMITS.DEFAULT_MIN_GAP_SECS,
    maxGapSecs: HARD_LIMITS.DEFAULT_MAX_GAP_SECS,
    shareSameUrlGapSecs: HARD_LIMITS.SHARE_SAME_URL_MIN_GAP_SECS,
    readMinSecs: 12,
    readMaxSecs: 24,
    likeProbability: 0.45,
    activeStartHour: HARD_LIMITS.DEFAULT_ACTIVE_START_HOUR,
    activeEndHour: HARD_LIMITS.DEFAULT_ACTIVE_END_HOUR,
    activeEndMin: HARD_LIMITS.DEFAULT_ACTIVE_END_MIN,
    allowPhoneInComment: false,
    enableSelfCheck30m: true,
    includeKeywords: [],
    excludeKeywords: [
      'bóc phốt',
      'lừa đảo',
      'nội quy nhóm',
      'rớt visa',
      'trượt visa',
      'phòng vé',
      'đại lý vé',
      'bán vé máy bay',
      'tuyển cộng tác viên',
      'tuyển ctv',
    ],
    aiProvider: 'ai_pool', // 'ai_pool' | 'gemini' | 'openai' | 'spintax'
    aiEndpoint: 'http://127.0.0.1:18720/v1/chat/completions',
    aiModel: 'gemini-3.5-flash-lite',
    aiApiKey: '',
    pagePersona:
      'Fanpage chia sẻ kinh nghiệm du lịch quốc tế, săn vé máy bay và thủ tục hành lý/visa hữu ích, thân thiện, không chèo kéo.',
    spintaxTemplates: [
      '{Mình thấy|Theo kinh nghiệm bên mình|Góc nhìn thực tế là} lịch trình này khá hợp lý, bạn nhớ {kiểm tra kỹ hạn mức hành lý ký gửi|canh giờ nối chuyến dư dả chút|xem trước thời tiết đợt đi} để chuyến đi đỡ vất vả nhé.',
      '{Đi đợt này|Tầm thời gian này} thời tiết khá ổn, bạn nên {chốt vé và phòng sớm một chút|so sánh kỹ giờ bay thẳng và quá cảnh|chuẩn bị sẵn giấy tờ bản mềm trên điện thoại} cho chủ động nha.',
      '{Chia sẻ thêm cho bạn|Góp ý nhỏ cho bạn} là nên {để dư ít nhất 3 tiếng nếu bay nối chuyến|hỏi rõ điều kiện đổi hoàn vé trước khi thanh toán|kiểm tra kỹ quy định mang thực phẩm khi nhập cảnh} để tránh phát sinh không đáng có nhé.',
    ],
    shareCaptionTemplates: [
      '{Lưu lại thông tin hữu ích cho anh chị sắp bay đợt tới|Chia sẻ lại bài viết rất thực tế cho mọi người tham khảo|Một kinh nghiệm hay cho ai chuẩn bị đi du lịch/công tác nước ngoài} nhé!',
      '{Đọc thấy khá hay nên lưu về Trang để mọi người dễ tìm|Thông tin cập nhật hữu ích cho cả nhà tham khảo thêm ạ|Góc chia sẻ thực tế cho anh chị đang tìm hiểu lịch trình bay}!',
    ],
    bumpTemplates: [
      '{Chấm nhẹ cho bài đỡ trôi để anh chị cần dễ thấy ạ|Đẩy bài lên cho mọi người tham khảo thêm thông tin nhé|Cập nhật nhẹ cho bài lên đầu để ai đang tìm đỡ phải lội lại ạ}.',
      '{Mọi người cần thêm kinh nghiệm thực tế cứ để lại câu hỏi bên dưới nhé|Gửi lại thông tin cho anh chị nào hôm qua chưa kịp đọc ạ|Lên bài cho cả nhà cùng trao đổi thêm kinh nghiệm nha}.',
    ],
  });

  const RISK_PATTERNS = [
    { code: 'checkpoint', re: /checkpoint|xác minh danh tính|verify your identity|tài khoản của bạn đã bị khóa|account has been locked|bị vô hiệu hóa|disabled/i },
    { code: 'page_create_limit', re: /bạn đã tạo quá nhiều trang|created too many pages|không thể tạo trang lúc này|cannot create a page/i },
    { code: 'comment_blocked', re: /bạn tạm thời bị chặn|temporarily blocked|không thể bình luận lúc này|can't comment right now|hạn chế bình luận|restricted from commenting|bạn không thể sử dụng tính năng này|không thể chia sẻ lúc này|không thể đăng bài lúc này/i },
    { code: 'policy_warning', re: /tiêu chuẩn cộng đồng|community standards|bình luận của bạn bị từ chối|comment was declined|bài viết của bạn bị từ chối|post was declined|bị gỡ do spam/i },
    { code: 'session_expired', re: /phiên đăng nhập đã hết hạn|session expired|đăng nhập vào facebook|log in to facebook/i },
  ];

  const URL_RE = /(?:https?:\/\/|www\.|\b[a-z0-9-]+\.(?:com|vn|net|org|io|me|link|ly)\b)/i;
  const PHONE_RE = /(?<!\d)(?:0|\+?84)[ .\-()]*(?:3[2-9]|5[25689]|7[06-9]|8[1-9]|9[0-9])(?:[ .\-()]?\d){7}(?!\d)/;
  const SPAM_CTA_RE = /\b(?:inbox\s*gấp|ib\s*ngay|liên\s*hệ\s*ngay|chốt\s*đơn\s*ngay|mua\s*ngay\s*giảm|giá\s*sốc\s*hôm\s*nay)\b/i;

  function clamp(num, min, max) {
    const n = Number(num);
    if (!Number.isFinite(n)) return min;
    return Math.min(max, Math.max(min, n));
  }

  function sanitizeSettings(raw) {
    const s = Object.assign({}, DEFAULT_SETTINGS, raw || {});
    s.mode = s.mode === 'auto' ? 'auto' : 'semi_auto';
    s.iconOpenMode = s.iconOpenMode === 'sidepanel' ? 'sidepanel' : 'full_panel';
    s.showFloatingDock = s.showFloatingDock !== false;
    s.requirePageProfile = Boolean(s.requirePageProfile);
    s.minPostComments = Math.round(clamp(s.minPostComments, 0, 500));
    s.maxPerDay = Math.round(clamp(s.maxPerDay, 1, HARD_LIMITS.MAX_CMT_PER_DAY_CEILING));
    s.maxSharePerDay = Math.round(clamp(s.maxSharePerDay, 1, HARD_LIMITS.MAX_SHARE_PER_DAY_CEILING));
    s.maxPostPerDay = Math.round(clamp(s.maxPostPerDay, 1, HARD_LIMITS.MAX_POST_PER_DAY_CEILING));
    s.maxBumpPerDay = Math.round(clamp(s.maxBumpPerDay, 1, HARD_LIMITS.MAX_BUMP_PER_DAY_CEILING));
    s.maxPerHour = Math.round(clamp(s.maxPerHour, 1, HARD_LIMITS.MAX_PER_HOUR_CEILING));
    s.minGapSecs = Math.round(clamp(s.minGapSecs, HARD_LIMITS.MIN_GAP_SECS_FLOOR, HARD_LIMITS.MAX_GAP_SECS_CEILING));
    s.maxGapSecs = Math.round(clamp(s.maxGapSecs, s.minGapSecs + 30, HARD_LIMITS.MAX_GAP_SECS_CEILING));
    s.shareSameUrlGapSecs = Math.round(clamp(s.shareSameUrlGapSecs, HARD_LIMITS.SHARE_SAME_URL_MIN_GAP_SECS, 7200));
    s.readMinSecs = Math.round(clamp(s.readMinSecs, 8, 60));
    s.readMaxSecs = Math.round(clamp(s.readMaxSecs, s.readMinSecs + 4, 90));
    s.likeProbability = clamp(s.likeProbability, 0, 0.8);
    s.activeStartHour = Math.round(clamp(s.activeStartHour, 6, 22));
    s.activeEndHour = Math.round(clamp(s.activeEndHour, 8, 23));
    s.activeEndMin = Math.round(clamp(s.activeEndMin, 0, 59));
    s.allowPhoneInComment = Boolean(s.allowPhoneInComment);
    s.enableSelfCheck30m = Boolean(s.enableSelfCheck30m);
    if (!Array.isArray(s.protectedPageKeywords)) s.protectedPageKeywords = [...DEFAULT_SETTINGS.protectedPageKeywords];
    if (!Array.isArray(s.includeKeywords)) s.includeKeywords = [];
    if (!Array.isArray(s.excludeKeywords)) s.excludeKeywords = [...DEFAULT_SETTINGS.excludeKeywords];
    if (!Array.isArray(s.spintaxTemplates)) s.spintaxTemplates = [...DEFAULT_SETTINGS.spintaxTemplates];
    if (!Array.isArray(s.shareCaptionTemplates)) s.shareCaptionTemplates = [...DEFAULT_SETTINGS.shareCaptionTemplates];
    if (!Array.isArray(s.bumpTemplates)) s.bumpTemplates = [...DEFAULT_SETTINGS.bumpTemplates];
    return s;
  }

  function normalizeText(text) {
    return String(text || '')
      .toLowerCase()
      .replace(/https?:\/\/\S+/g, ' ')
      .replace(/[^\p{L}\p{N}\s]/gu, ' ')
      .replace(/\s+/g, ' ')
      .trim();
  }

  function normalizePostUrl(rawUrl) {
    try {
      const u = new URL(String(rawUrl || '').trim());
      if (!/facebook\.com$/i.test(u.hostname)) return '';
      u.hash = '';
      for (const k of [...u.searchParams.keys()]) {
        if (/^(__cft__|__tn__|__xts__|__eep__|mibextid|rdid|sfnsn|share_url|ref|refsrc|locale|paipv|eav|notif_|acontext|fs|s|comment_id|reply_comment_id)/i.test(k)) {
          u.searchParams.delete(k);
        }
      }
      return u.toString().replace(/\/+$/, '');
    } catch {
      return '';
    }
  }

  function normalizeGroupUrl(rawUrl) {
    const clean = normalizePostUrl(rawUrl);
    if (!clean) return '';
    const m = clean.match(/^(https:\/\/(?:www\.|m\.)?facebook\.com\/groups\/[^/?#]+)/i);
    return m ? m[1] : '';
  }

  function extractPostId(rawUrl) {
    const clean = normalizePostUrl(rawUrl);
    if (!clean) return '';
    const pats = [
      /\/groups\/[^/?#]+\/(?:posts|permalink)\/(\d+)/i,
      /\/posts\/([^/?#]+)/i,
      /\/reel\/(\d+)/i,
      /\/videos\/(\d+)/i,
      /\/share\/[pvr]\/([^/?#]+)/i,
      /\/permalink\/(\d+)/i,
      /[?&]story_fbid=([^&#]+)/i,
      /[?&]fbid=(\d+)/i,
      /[?&]v=(\d+)/i,
    ];
    for (const p of pats) {
      const m = clean.match(p);
      if (m && m[1]) return m[1];
    }
    return clean;
  }

  function jaccardSimilarity(a, b) {
    const wa = new Set(normalizeText(a).split(' ').filter((w) => w.length >= 2));
    const wb = new Set(normalizeText(b).split(' ').filter((w) => w.length >= 2));
    if (!wa.size || !wb.size) return 0;
    let inter = 0;
    for (const w of wa) {
      if (wb.has(w)) inter += 1;
    }
    const union = wa.size + wb.size - inter;
    return union > 0 ? inter / union : 0;
  }

  function isTooSimilarToRecent(candidate, recentComments, threshold = HARD_LIMITS.SIMILARITY_THRESHOLD) {
    const normCand = normalizeText(candidate);
    if (!normCand) return { similar: true, score: 1, matched: '' };
    for (const prev of recentComments || []) {
      const normPrev = normalizeText(prev);
      if (!normPrev) continue;
      if (normCand === normPrev) return { similar: true, score: 1, matched: prev };
      const score = jaccardSimilarity(normCand, normPrev);
      if (score >= threshold) return { similar: true, score: Number(score.toFixed(3)), matched: prev };
    }
    return { similar: false, score: 0, matched: '' };
  }

  function expandSpintax(template, rng = Math.random, options = {}) {
    let out = String(template || '');
    let guard = 0;
    while (/\{[^{}]+\}/.test(out) && guard < 20) {
      out = out.replace(/\{([^{}]+)\}/g, (_m, group) => {
        const opts = group.split('|').map((s) => s.trim()).filter(Boolean);
        if (!opts.length) return '';
        const idx = Math.floor(rng() * opts.length);
        return opts[Math.min(idx, opts.length - 1)];
      });
      guard += 1;
    }
    if (options.preserveNewlines) {
      return out
        .replace(/\r\n/g, '\n')
        .split('\n')
        .map((line) => line.replace(/[ \t]+/g, ' ').trim())
        .join('\n')
        .replace(/\n{3,}/g, '\n\n')
        .trim();
    }
    return out.replace(/\s+/g, ' ').trim();
  }

  function isProtectedPageName(name, settings) {
    const s = sanitizeSettings(settings);
    const normName = normalizeText(name);
    if (!normName) return { protected: false, matched: '' };
    for (const kw of s.protectedPageKeywords || []) {
      const nk = normalizeText(kw);
      if (nk && normName.includes(nk)) return { protected: true, matched: kw };
    }
    return { protected: false, matched: '' };
  }

  function validateCommentText(text, settings, recentComments, options = {}) {
    const s = sanitizeSettings(settings);
    const kind = options.kind || 'comment'; // 'comment' | 'share' | 'post' | 'bump'
    const trimmed =
      kind === 'post'
        ? String(text || '')
            .replace(/\r\n/g, '\n')
            .split('\n')
            .map((line) => line.replace(/[ \t]+/g, ' ').trim())
            .join('\n')
            .replace(/\n{3,}/g, '\n\n')
            .trim()
        : String(text || '').replace(/\s+/g, ' ').trim();
    const minLen = kind === 'share' ? 8 : 15;
    const maxLen = kind === 'post' ? 2000 : 420;
    if (trimmed.length < minLen) {
      return { ok: false, reason: `Nội dung quá ngắn (< ${minLen} ký tự), dễ bị FB đánh giá là spam.` };
    }
    if (trimmed.length > maxLen) {
      return { ok: false, reason: `Nội dung quá dài (> ${maxLen} ký tự).` };
    }
    if (kind !== 'post' && URL_RE.test(trimmed)) {
      return { ok: false, reason: 'Chặn link/tên miền trong bình luận/caption share để tránh ẩn hoặc khóa Page.' };
    }
    if (kind === 'comment' && !s.allowPhoneInComment && PHONE_RE.test(trimmed)) {
      return { ok: false, reason: 'Chặn SĐT trần trong CMT (tên Fanpage đã là biển hiệu, tránh dính lọc spam SĐT).' };
    }
    if (kind === 'comment' && SPAM_CTA_RE.test(trimmed)) {
      return { ok: false, reason: 'Phát hiện cụm từ kêu gọi bán hàng lộ (ib ngay / inbox gấp / giá sốc).' };
    }
    const sim = isTooSimilarToRecent(trimmed, recentComments || []);
    if (sim.similar) {
      return { ok: false, reason: `Nội dung quá giống bài/câu gần đây (${Math.round(sim.score * 100)}%) — bắt buộc đổi biến thể khác.` };
    }
    return { ok: true, reason: 'ok', text: trimmed };
  }

  function checkIdentityGuard(identity, settings, options = {}) {
    const s = sanitizeSettings(settings);
    const id = identity || {};
    const name = String(id.name || '').trim();
    if (!id.loggedIn) {
      return { ok: false, code: 'not_logged_in', reason: 'Tab Facebook chưa đăng nhập.' };
    }
    const prot = isProtectedPageName(name, s);
    if (prot.protected) {
      return {
        ok: false,
        code: 'protected_main_page',
        reason: `CHẶN AN TOÀN: "${name}" khớp danh sách Fanpage chính cần bảo vệ ("${prot.matched}"). Chỉ chạy seeding bằng Fanpage vệ tinh!`,
      };
    }
    const needPage = options.requirePageProfile !== undefined ? Boolean(options.requirePageProfile) : s.requirePageProfile;
    if (needPage && !id.isPageProfile) {
      return {
        ok: false,
        code: 'not_page_profile',
        reason: `Đang đứng ở tài khoản cá nhân ("${name || 'Chưa rõ'}"). Hãy chuyển sang Fanpage vệ tinh trước khi chạy.`,
      };
    }
    return { ok: true, code: 'ok', reason: `An toàn — đang chạy bằng "${name || 'Page vệ tinh'}".` };
  }

  function checkPostEligibility(post, settings, seenPostIds) {
    const s = sanitizeSettings(settings);
    const p = post || {};
    const postId = p.postId || extractPostId(p.postUrl || p.url || '');
    if (!postId) return { ok: false, code: 'invalid_url', reason: 'Không nhận diện được ID bài viết.' };
    if (seenPostIds && seenPostIds[postId]) {
      return { ok: false, code: 'already_seen', reason: 'Bài viết này đã từng bình luận trước đó.' };
    }
    const cnt = typeof p.commentCount === 'number' ? p.commentCount : -1;
    if (s.minPostComments > 0 && cnt >= 0 && cnt <= s.minPostComments) {
      return {
        ok: false,
        code: 'too_few_comments',
        reason: `Bài mới có ${cnt} bình luận (yêu cầu > ${s.minPostComments} CMT để tránh bài chết/ẩn CMT).`,
      };
    }
    const blob = normalizeText(`${p.author || ''} ${p.snippet || ''}`);
    if (blob.length < 12) {
      return { ok: false, code: 'empty_snippet', reason: 'Bài quá ít chữ, không đủ ngữ cảnh để viết câu tự nhiên.' };
    }
    for (const ex of s.excludeKeywords || []) {
      const nex = normalizeText(ex);
      if (nex && blob.includes(nex)) {
        return { ok: false, code: 'excluded_keyword', reason: `Bỏ qua do chứa từ khóa né "${ex}".` };
      }
    }
    const inc = (s.includeKeywords || []).map(normalizeText).filter(Boolean);
    if (inc.length > 0 && !inc.some((k) => blob.includes(k))) {
      return { ok: false, code: 'missing_include_keyword', reason: 'Không khớp danh sách từ khóa mục tiêu.' };
    }
    return { ok: true, code: 'ok', postId };
  }

  function detectRiskInText(domText) {
    const t = String(domText || '');
    if (!t) return null;
    for (const item of RISK_PATTERNS) {
      if (item.re.test(t)) {
        return { code: item.code, matched: (t.match(item.re) || [''])[0] };
      }
    }
    return null;
  }

  function getDayKey(nowMs) {
    const d = new Date(nowMs || Date.now());
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  }

  function isWithinActiveWindow(settings, nowMs) {
    const s = sanitizeSettings(settings);
    const d = new Date(nowMs || Date.now());
    const mins = d.getHours() * 60 + d.getMinutes();
    return mins >= s.activeStartHour * 60 && mins <= s.activeEndHour * 60 + s.activeEndMin;
  }

  function _dailyCapForAction(actionType, settings) {
    const s = sanitizeSettings(settings);
    if (actionType === 'share') return s.maxSharePerDay;
    if (actionType === 'post') return s.maxPostPerDay;
    if (actionType === 'bump') return s.maxBumpPerDay;
    if (actionType === 'create_page') return HARD_LIMITS.MAX_PAGE_CREATE_PER_DAY_CEILING;
    return s.maxPerDay;
  }

  function canDispatchAction(actionType, pageKey, pageStat, lockInfo, settings, nowMs, extra = {}) {
    const now = nowMs || Date.now();
    const s = sanitizeSettings(settings);
    const key = String(pageKey || 'default');
    const kind = actionType || 'comment';

    // 1. Cầu dao khóa 24h
    if (lockInfo && lockInfo.lockedUntil && now < lockInfo.lockedUntil) {
      const waitMin = Math.ceil((lockInfo.lockedUntil - now) / 60000);
      return {
        ok: false,
        code: 'circuit_breaker_locked',
        waitMs: lockInfo.lockedUntil - now,
        reason: `Cầu dao đang khóa "${key}" thêm ~${waitMin} phút (${lockInfo.reason || 'bảo vệ an toàn'}).`,
      };
    }

    // 2. Khung giờ hoạt động an toàn (không áp dụng cho tạo Page thủ công ban ngày nhưng vẫn khóa đêm khuya)
    if (!isWithinActiveWindow(s, now)) {
      return {
        ok: false,
        code: 'outside_active_hours',
        waitMs: 15 * 60 * 1000,
        reason: `Ngoài khung giờ an toàn (${String(s.activeStartHour).padStart(2, '0')}:00–${String(s.activeEndHour).padStart(2, '0')}:${String(s.activeEndMin).padStart(2, '0')}).`,
      };
    }

    const st = pageStat || {};
    const dayKey = getDayKey(now);
    const allTs = Array.isArray(st.timestamps) ? st.timestamps.filter((t) => getDayKey(t) === dayKey) : [];
    const byType = (st.timestampsByType && Array.isArray(st.timestampsByType[kind]))
      ? st.timestampsByType[kind].filter((t) => getDayKey(t) === dayKey)
      : (kind === 'comment' ? allTs : []);
    const hourTs = allTs.filter((t) => now - t < 3600 * 1000);

    // 3. Trần ngày theo đúng loại hành động
    const capDay = _dailyCapForAction(kind, s);
    if (byType.length >= capDay) {
      return {
        ok: false,
        code: 'daily_cap_reached',
        waitMs: 60 * 60 * 1000,
        reason: `Đã đạt trần an toàn ${byType.length}/${capDay} lượt (${kind}) hôm nay cho "${key}".`,
      };
    }

    // 4. Trần giờ tổng cho mọi thao tác trên cùng Page
    if (kind !== 'create_page' && hourTs.length >= s.maxPerHour) {
      const oldestInHour = Math.min(...hourTs);
      const waitMs = Math.max(60 * 1000, oldestInHour + 3600 * 1000 - now);
      return {
        ok: false,
        code: 'hourly_cap_reached',
        waitMs,
        reason: `Đã đạt trần ${hourTs.length}/${s.maxPerHour} thao tác/giờ · chờ ~${Math.ceil(waitMs / 60000)} phút.`,
      };
    }

    // 5. Chống spam phối hợp khi nhiều Page share cùng 1 link bài gốc quá sát nhau
    if (kind === 'share' && extra.lastSameUrlShareAt) {
      const sameGapMs = s.shareSameUrlGapSecs * 1000;
      const nextSame = Number(extra.lastSameUrlShareAt) + sameGapMs;
      if (now < nextSame) {
        const waitMs = nextSame - now;
        return {
          ok: false,
          code: 'same_url_share_cooldown',
          waitMs,
          reason: `Chống spam phối hợp: bài gốc này vừa được Page khác share · chờ thêm ~${Math.ceil(waitMs / 60000)} phút.`,
        };
      }
    }

    // 6. Giãn nhịp tối thiểu giữa 2 thao tác
    const lastTs = allTs.length ? Math.max(...allTs) : 0;
    const minWaitMs = (s.mode === 'auto' ? s.minGapSecs : 45) * 1000;
    const nextAllowed = Math.max(lastTs + minWaitMs, Number(st.nextAllowedAt || 0));
    if (kind !== 'create_page' && now < nextAllowed) {
      const waitMs = nextAllowed - now;
      return {
        ok: false,
        code: 'pacing_cooldown',
        waitMs,
        reason: `Đang giãn nhịp an toàn · chờ thêm ${Math.ceil(waitMs / 1000)} giây.`,
      };
    }

    return { ok: true, code: 'ok', waitMs: 0, dayCount: byType.length, hourCount: hourTs.length };
  }

  function canDispatchComment(pageKey, pageStat, lockInfo, settings, nowMs) {
    return canDispatchAction('comment', pageKey, pageStat, lockInfo, settings, nowMs);
  }

  function computeNextGapMs(settings, rng = Math.random) {
    const s = sanitizeSettings(settings);
    const span = Math.max(30, s.maxGapSecs - s.minGapSecs);
    return Math.round((s.minGapSecs + rng() * span) * 1000);
  }

  const api = {
    HARD_LIMITS,
    DEFAULT_SETTINGS,
    sanitizeSettings,
    normalizeText,
    normalizePostUrl,
    normalizeGroupUrl,
    extractPostId,
    jaccardSimilarity,
    isTooSimilarToRecent,
    expandSpintax,
    isProtectedPageName,
    validateCommentText,
    checkIdentityGuard,
    checkPostEligibility,
    detectRiskInText,
    getDayKey,
    isWithinActiveWindow,
    canDispatchAction,
    canDispatchComment,
    computeNextGapMs,
  };

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  } else {
    root.FanpageSafety = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this);
