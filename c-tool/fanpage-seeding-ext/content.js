/* content.js V2.0 — Thao tác DOM Facebook chuẩn Comet 2026:
 * - Nhận diện danh tính & cầu dao cảnh báo rủi ro
 * - Quét danh sách Fanpage & Tự động chuyển sang Page Profile (Switch Now)
 * - Hỗ trợ điền form Tạo Fanpage mới an toàn
 * - Quét danh sách Group đã tham gia
 * - Share bài/Reels lên Tường Fanpage hoặc vào Group (caption riêng từng Page)
 * - Đăng bài lên Group / Tường Fanpage & Up tin (Bump)
 * - Seeding CMT thông minh (lọc > 5 CMT, gõ Lexical người thật, tự check 30p)
 */
(() => {
  if (globalThis.__FP_SEEDING_SAFE_LOADED_V2__) return;
  globalThis.__FP_SEEDING_SAFE_LOADED_V2__ = true;

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const rand = (min, max) => min + Math.random() * Math.max(0, max - min);

  const RISK_PATTERNS = [
    { code: 'checkpoint', re: /checkpoint|xác minh danh tính|verify your identity|tài khoản của bạn đã bị khóa|account has been locked|bị vô hiệu hóa|account (?:has been |is |was )?disabled|disabled your account/i },
    { code: 'page_create_limit', re: /bạn đã tạo quá nhiều trang|created too many pages|không thể tạo trang lúc này|cannot create a page/i },
    { code: 'comment_blocked', re: /bạn tạm thời bị chặn|temporarily blocked|không thể bình luận lúc này|can't comment right now|hạn chế bình luận|restricted from commenting|bạn không thể sử dụng tính năng này|không thể chia sẻ lúc này|không thể đăng bài lúc này/i },
    { code: 'policy_warning', re: /tiêu chuẩn cộng đồng|community standards|bình luận của bạn bị từ chối|comment was declined|bài viết của bạn bị từ chối|post was declined|bị gỡ do spam/i },
    { code: 'session_expired', re: /phiên đăng nhập đã hết hạn|session expired/i },
  ];

  function detectRiskOnPage() {
    if (/\/checkpoint\/|\/login\.php|\/recover\//i.test(location.pathname)) {
      return { code: 'checkpoint', matched: location.pathname };
    }
    if (document.querySelector('form[action*="login"] input[name="pass"], form[action*="login"] input[name="email"]')) {
      return { code: 'session_expired', matched: 'login_form_detected' };
    }
    const alertContainers = document.querySelectorAll('[role="dialog"], [role="alert"], [role="alertdialog"], [data-visualcompletion="ignore-dynamic"]');
    for (const el of alertContainers) {
      const txt = (el.innerText || '').replace(/\s+/g, ' ').trim();
      if (!txt || txt.length > 1200) continue;
      for (const p of RISK_PATTERNS) {
        const m = txt.match(p.re);
        if (m) return { code: p.code, matched: m[0] };
      }
    }
    const bodyHead = (document.body?.innerText || '').slice(0, 1200);
    if (/tài khoản của bạn đã bị khóa|account has been locked|xác minh danh tính của bạn/i.test(bodyHead)) {
      return { code: 'checkpoint', matched: 'body_lock_banner' };
    }
    return null;
  }

  function detectIdentity() {
    const risk = detectRiskOnPage();
    const siteWarning = /^(?:m|mbasic|mobile|touch|free)\.facebook\.com$/i.test(location.hostname) ? 'mobile_site' : null;
    const hasLogin = Boolean(
      /\/login/i.test(location.pathname) ||
      document.querySelector('form[action*="login"] input[name="pass"]')
    );
    if (hasLogin) {
      return { loggedIn: false, isPageProfile: false, name: '', url: location.href, risk, siteWarning, checkedAt: Date.now() };
    }

    let name = '';
    let isPageProfile = false;

    const hasProDash = Boolean(
      document.querySelector(
        'a[href*="/professional_dashboard"], a[href*="/latest/insights"], a[href*="/ad_center"], a[href*="business.facebook.com"]'
      )
    );
    const navText = (document.querySelector('[role="navigation"]')?.innerText || '').slice(0, 2200);
    const hasPageNavText = /bảng điều khiển chuyên nghiệp|professional dashboard|quản lý trang|manage page|trung tâm quảng cáo|ad center|meta business suite/i.test(navText);

    for (const box of document.querySelectorAll('[contenteditable="true"][role="textbox"], [aria-label*="Bình luận dưới tên" i], [aria-label*="Comment as" i]')) {
      const lbl = (box.getAttribute('aria-label') || box.getAttribute('aria-placeholder') || '').trim();
      const m = lbl.match(/(?:Bình luận dưới tên|Comment as|Viết bình luận công khai dưới tên|Write a public comment as)\s+(.+)$/i);
      if (m && m[1]) {
        name = m[1].trim();
        break;
      }
    }

    if (!name) {
      const leftLinks = document.querySelectorAll('[role="navigation"] a[role="link"], [data-pagelet="LeftRail"] a');
      for (const a of leftLinks) {
        const href = a.getAttribute('href') || '';
        const t = (a.innerText || '').replace(/\s+/g, ' ').trim();
        if (
          t &&
          t.length >= 2 &&
          t.length <= 75 &&
          !/^(trang chủ|home|bạn bè|friends|video|reels|nhóm|groups|marketplace|kỷ niệm|memories|đã lưu|saved|bảng feed|feeds|xem thêm|see more|meta ai|bảng điều khiển|professional dashboard|trung tâm quảng cáo|ad center|quản lý|manage)/i.test(t) &&
          (/^\/(?:profile\.php\?id=\d+|[a-zA-Z0-9._-]+\/?$)/.test(href) || /facebook\.com\/(?:profile\.php\?id=\d+|[a-zA-Z0-9._-]+\/?$)/.test(href))
        ) {
          name = t;
          break;
        }
      }
    }

    const topAria = [...document.querySelectorAll('[role="banner"] [aria-label], [role="navigation"] [aria-label]')]
      .map((e) => e.getAttribute('aria-label') || '')
      .join(' | ');
    if (hasProDash || hasPageNavText || /chuyển sang trang cá nhân|switch to personal|trang của bạn|your page/i.test(topAria)) {
      isPageProfile = true;
    }

    const switcher = document.querySelector('[aria-label*="Chọn cách bạn muốn tương tác" i], [aria-label*="Voice selector" i], [aria-label*="Tương tác với tư cách" i]');
    if (switcher) {
      const stxt = (switcher.getAttribute('aria-label') || '').trim();
      const sm = stxt.match(/(?:với tư cách|as)\s+(.+)$/i);
      if (sm && sm[1] && !name) name = sm[1].trim();
    }

    if (!name) {
      const acctAvatar = document.querySelector(
        '[role="banner"] [aria-label*="Trang cá nhân của bạn" i] image, [role="banner"] [aria-label*="Your profile" i] image, [role="banner"] [aria-label*="Tài khoản" i] svg[aria-label], [role="banner"] [aria-label*="Account" i] svg[aria-label]'
      );
      const aLbl = (acctAvatar?.getAttribute('aria-label') || acctAvatar?.closest('[aria-label]')?.getAttribute('aria-label') || '').trim();
      const am = aLbl.match(/^(?:Trang cá nhân của bạn|Your profile|Tài khoản|Account)\s*[:,-]?\s*(.+)$/i);
      if (am && am[1] && am[1].length >= 2 && am[1].length <= 75) name = am[1].trim();
    }

    return {
      loggedIn: true,
      isPageProfile,
      name: name || 'Chưa nhận diện rõ tên (mở Trang chủ FB để cập nhật)',
      url: location.href,
      risk,
      siteWarning,
      checkedAt: Date.now(),
    };
  }

  /* ==================== 1. QUÉT & CHUYỂN FANPAGE + TẠO PAGE ==================== */

  function scanManagedPages() {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, pages: [] };
    const out = [];
    const seen = new Set();
    const main = document.querySelector('[role="main"]') || document.body;

    // Quét thẻ Page trên facebook.com/pages/?category=your_pages
    for (const a of main.querySelectorAll('a[href]')) {
      const rawHref = a.href || a.getAttribute('href') || '';
      if (!rawHref.includes('facebook.com/')) continue;
      let cleanUrl = '';
      try {
        const u = new URL(rawHref);
        if (/^\/(?:pages|groups|events|watch|marketplace|messages|notifications|settings|help|privacy|legal|ads|business|reel|videos|photo|friends|bookmarks|gaming)\b/i.test(u.pathname)) {
          continue;
        }
        if (u.pathname === '/' || u.pathname.includes('/posts/') || u.pathname.includes('/insights')) continue;
        u.hash = '';
        if (u.pathname === '/profile.php' && u.searchParams.get('id')) {
          cleanUrl = `${u.origin}/profile.php?id=${u.searchParams.get('id')}`;
        } else {
          cleanUrl = `${u.origin}${u.pathname.replace(/\/+$/, '')}`;
        }
      } catch {
        continue;
      }
      if (!cleanUrl || seen.has(cleanUrl)) continue;
      const txt = (a.innerText || '').replace(/\s+/g, ' ').trim();
      if (!txt || txt.length < 2 || txt.length > 90) continue;
      if (/^(chuyển ngay|switch now|quảng cáo|promote|tạo bài viết|create post|xem trang|view page|quản lý|manage|tạo trang mới|create new page|thích|like|theo dõi|follow)$/i.test(txt)) {
        continue;
      }
      // Ưu tiên link nằm trong card có nút "Chuyển ngay / Switch Now" hoặc tiêu đề Page
      const card = a.closest('[role="article"], div[style*="border-radius"], [data-visualcompletion="ignore-dynamic"] > div') || a.parentElement?.parentElement;
      const cardTxt = (card?.innerText || '').toLowerCase();
      const looksLikeManaged =
        /chuyển ngay|switch now|tạo quảng cáo|create promotion|quản lý trang|manage|bảng điều khiển/i.test(cardTxt) ||
        Boolean(a.querySelector('span, strong') && a.closest('h2, h3, h4, span'));
      if (!looksLikeManaged && location.pathname.includes('/pages')) continue;

      seen.add(cleanUrl);
      const idMatch = cleanUrl.match(/(?:profile\.php\?id=|facebook\.com\/)([^/?#]+)/i);
      out.push({
        name: txt,
        pageUrl: cleanUrl,
        pageId: idMatch ? idMatch[1] : cleanUrl,
      });
    }
    return { ok: true, pages: out, risk: null };
  }

  async function switchToCurrentPage() {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, reason: `Cảnh báo FB (${risk.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    // Tìm nút "Chuyển ngay" / "Switch Now" / "Sử dụng Trang" / "Chuyển" trên thanh đầu Fanpage
    const btns = [...document.querySelectorAll('div[role="button"], button')].filter(
      (b) => b.getClientRects().length > 0 && b.getAttribute('aria-disabled') !== 'true'
    );
    for (const b of btns) {
      const lbl = (b.getAttribute('aria-label') || b.innerText || '').replace(/\s+/g, ' ').trim();
      if (/^(?:chuyển ngay|switch now|chuyển sang trang|switch into page|sử dụng trang|use page|chuyển)$/i.test(lbl)) {
        b.scrollIntoView({ behavior: 'smooth', block: 'center' });
        await sleep(500);
        b.click();
        await sleep(1600);
        // Nếu hiện popup xác nhận "Chuyển" lần 2
        const dialog = [...document.querySelectorAll('[role="dialog"]')].pop();
        if (dialog) {
          for (const db of dialog.querySelectorAll('div[role="button"], button')) {
            if (db.getAttribute('aria-disabled') === 'true') continue;
            const dlbl = (db.getAttribute('aria-label') || db.innerText || '').trim();
            if (/^(?:chuyển|switch|chuyển ngay|switch now|sử dụng trang|use page|xác nhận|confirm)$/i.test(dlbl)) {
              db.click();
              await sleep(2500);
              break;
            }
          }
        }
        return { ok: true, switched: true, note: 'Đã bấm Chuyển sang Fanpage.' };
      }
    }

    // Kiểm tra xem đã đang ở đúng Page Profile rồi hay chưa
    const cur = detectIdentity();
    if (cur.isPageProfile) {
      return { ok: true, switched: false, note: `Đang ở sẵn chế độ Fanpage (${cur.name}).` };
    }
    return {
      ok: false,
      reason: 'Không thấy nút "Chuyển ngay" trên trang này (hãy mở đúng link Fanpage bạn quản trị).',
    };
  }

  function setNativeInputValue(el, value) {
    const proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
    el.focus();
    if (setter) setter.call(el, value);
    else el.value = value;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }

  async function fillCreatePageForm(payload) {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, reason: `Cảnh báo FB (${risk.code})` };

    const inputs = [...document.querySelectorAll('input[type="text"], input:not([type]), textarea')].filter(
      (el) => el.getClientRects().length > 0 && !el.disabled
    );
    const nameInput = inputs.find((el) => /tên trang|page name/i.test(el.getAttribute('aria-label') || el.placeholder || el.closest('label')?.innerText || '')) || inputs[0];
    const catInput = inputs.find((el) => /hạng mục|danh mục|category/i.test(el.getAttribute('aria-label') || el.placeholder || el.closest('label')?.innerText || '')) || inputs[1];
    const bioInput = document.querySelector('textarea') || inputs.find((el) => /tiểu sử|mô tả|bio/i.test(el.getAttribute('aria-label') || el.placeholder || el.closest('label')?.innerText || ''));

    if (!nameInput) {
      return { ok: false, reason: 'Chưa thấy form Tạo Trang trên facebook.com/pages/creation/.' };
    }
    if (payload.name) {
      setNativeInputValue(nameInput, payload.name);
      await sleep(700);
    }
    if (catInput && payload.category) {
      setNativeInputValue(catInput, payload.category);
      await sleep(1200);
      // Chọn gợi ý danh mục đầu tiên nếu hiện dropdown
      const opt = document.querySelector('[role="option"], [role="listbox"] [role="button"], ul[role="listbox"] li');
      if (opt) {
        opt.click();
        await sleep(600);
      }
    }
    if (bioInput && payload.bio) {
      setNativeInputValue(bioInput, payload.bio);
      await sleep(500);
    }

    // Highlight nút Tạo Trang để người dùng tự kiểm tra 1 giây rồi bấm (chống tạo ồ ạt die Via!)
    for (const b of document.querySelectorAll('div[role="button"], button')) {
      const lbl = (b.getAttribute('aria-label') || b.innerText || '').trim();
      if (/^(?:tạo trang|create page)$/i.test(lbl)) {
        b.style.outline = '3px solid #10b981';
        b.scrollIntoView({ behavior: 'smooth', block: 'center' });
        break;
      }
    }
    return {
      ok: true,
      note: `Đã điền sẵn Tên "${payload.name}", Danh mục "${payload.category || ''}". Kiểm tra nhanh rồi bấm nút Tạo Trang (viền xanh)!`,
    };
  }

  /* ==================== 2. QUÉT NHÓM ĐÃ THAM GIA (ZOO NHÓM) ==================== */

  function scanJoinedGroups() {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, groups: [] };
    const out = [];
    const seen = new Set();
    const main = document.querySelector('[role="main"]') || document.body;

    for (const a of main.querySelectorAll('a[href*="/groups/"]')) {
      const href = a.href || a.getAttribute('href') || '';
      const m = href.match(/^(https:\/\/(?:www\.|m\.)?facebook\.com\/groups\/([^/?#]+))/i);
      if (!m) continue;
      const slug = m[2].toLowerCase();
      if (['joins', 'feed', 'discover', 'create', 'notifications', 'search'].includes(slug)) continue;
      const groupUrl = m[1];
      if (seen.has(slug)) continue;
      const name = (a.innerText || '').replace(/\s+/g, ' ').trim();
      if (!name || name.length < 2 || name.length > 100 || /^(xem nhóm|view group|truy cập|visit)$/i.test(name)) continue;
      seen.add(slug);
      out.push({ name, groupUrl, slug });
    }
    return { ok: true, groups: out, risk: null };
  }

  /* ==================== 3. ĐẾM CMT & QUÉT BÀI ==================== */

  function parseMetric(numRaw, unitRaw) {
    if (!numRaw) return -1;
    let s = String(numRaw).trim().replace(/\s+/g, '');
    const u = String(unitRaw || '').trim().toLowerCase();
    if (u) {
      s = s.replace(',', '.');
      const v = parseFloat(s);
      if (!Number.isFinite(v)) return -1;
      if (u === 'k' || u.startsWith('ngh') || u.startsWith('ngà') || u === 'ngan') return Math.round(v * 1000);
      if (u === 'm' || u.startsWith('tri')) return Math.round(v * 1000000);
      return Math.round(v);
    }
    if (/^\d{1,3}(?:[.,]\d{3})+$/.test(s)) return parseInt(s.replace(/[.,]/g, ''), 10);
    const n = parseInt(s.replace(/[^\d]/g, ''), 10);
    return Number.isFinite(n) ? n : -1;
  }

  function countCommentsInContainer(rootEl) {
    const root = rootEl || document.querySelector('[role="main"]') || document.body;
    if (!root) return -1;
    let best = -1;
    const reVi = /(\d+(?:[.,]\d+)?)\s*(k|m|nghìn|ngàn|nghin|ngan|triệu|trieu)?\s*(?:lượt\s*)?bình\s*luận/i;
    const reEn = /(\d+(?:[.,]\d+)?)\s*(k|m)?\s*comments?\b/i;

    for (const el of root.querySelectorAll('span, div[role="button"], a[role="link"], a')) {
      if (
        el.closest(
          '[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"], [role="article"][aria-label^="Reply by"], [role="article"][aria-label^="Phản hồi của"], [data-ad-rendering-role="story_message"], [data-ad-preview="message"], [data-ad-comet-preview="message"]'
        )
      ) {
        continue;
      }
      const txt = (el.innerText || el.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim();
      if (!txt || txt.length > 60) continue;
      const m = txt.match(reVi) || txt.match(reEn);
      if (m) {
        const val = parseMetric(m[1], m[2]);
        if (val > best) best = val;
      }
    }

    let visible = 0;
    for (const art of root.querySelectorAll('[role="article"]')) {
      const aria = (art.getAttribute('aria-label') || '').trim();
      if (/^(Comment by|Reply by|Bình luận của|Phản hồi của)/i.test(aria)) visible += 1;
    }
    if (visible > best) best = visible;

    if (best < 0) {
      const hasBar = Boolean(
        root.querySelector('[aria-label*="Bình luận" i], [aria-label*="Comment" i], [aria-label*="Thích" i], [aria-label*="Like" i]')
      );
      if (hasBar) best = 0;
    }
    return best;
  }

  function normalizeFeedPostUrl(raw) {
    if (!raw) return '';
    let u = String(raw).trim();
    if (/comment_id=|reply_comment_id=/i.test(u)) return '';
    try {
      const parsed = new URL(u, location.origin);
      parsed.hash = '';
      const mp = parsed.searchParams.get('multi_permalinks');
      if (mp && parsed.pathname.includes('/groups/')) {
        const gm = parsed.pathname.match(/^(\/groups\/[^/?#]+)/);
        if (gm) return `${parsed.origin}${gm[1]}/posts/${mp}/`;
      }
      for (const k of [...parsed.searchParams.keys()]) {
        if (/^(__cft__|__tn__|__xts__|__eep__|mibextid|rdid|sfnsn|share_url|ref|refsrc|locale|paipv|eav|notif_|acontext|fs|s)/i.test(k)) {
          parsed.searchParams.delete(k);
        }
      }
      const clean = parsed.toString().replace(/\/+$/, '');
      if (/facebook\.com\/groups\/[^/]+\/(?:posts|permalink)\/\d+$/i.test(clean)) return clean + '/';
      if (/facebook\.com\/[^/]+\/posts\/[^/?#]+$/i.test(clean)) return clean;
      if (/facebook\.com\/reel\/\d+$/i.test(clean)) return clean;
      if (/facebook\.com\/(?:permalink\.php|story\.php)\?/i.test(clean)) return clean;
      return '';
    } catch {
      return '';
    }
  }

  function scanFeedPosts() {
    const out = [];
    const seen = new Set();
    const cards = [];
    const seenNodes = new Set();

    for (const el of document.querySelectorAll('[role="feed"] > div, [role="article"], [data-pagelet*="FeedUnit"]')) {
      if (seenNodes.has(el)) continue;
      if (el.parentElement && el.parentElement.closest('[role="article"]')) continue;
      const aria = (el.getAttribute('aria-label') || '').trim();
      if (/^(Comment by|Reply by|Bình luận của|Phản hồi của)/i.test(aria)) continue;
      seenNodes.add(el);
      cards.push(el);
    }

    for (const card of cards) {
      let postUrl = '';
      for (const a of card.querySelectorAll('a[href]')) {
        const u = normalizeFeedPostUrl(a.href || a.getAttribute('href') || '');
        if (u) {
          postUrl = u;
          break;
        }
      }
      if (!postUrl || seen.has(postUrl)) continue;

      let author = '';
      for (const a of card.querySelectorAll('[data-ad-rendering-role="profile_name"] a, h2 a, h3 a, h4 a, strong a')) {
        const cArt = a.closest('[role="article"]');
        if (cArt && cArt !== card && /^(Comment by|Reply by|Bình luận của|Phản hồi của)/i.test(cArt.getAttribute('aria-label') || '')) continue;
        const t = (a.innerText || '').replace(/\s+/g, ' ').trim();
        if (t && t.length >= 2 && t.length <= 75) {
          author = t;
          break;
        }
      }

      const msgNode = card.querySelector('[data-ad-rendering-role="story_message"], [data-ad-preview="message"], [data-ad-comet-preview="message"]');
      let snippet = (msgNode ? msgNode.innerText : '').replace(/\s+/g, ' ').trim();
      if (snippet.length < 20) {
        const autos = [...card.querySelectorAll('div[dir="auto"]')]
          .filter((n) => !n.closest('[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"]'))
          .map((n) => (n.innerText || '').replace(/\s+/g, ' ').trim())
          .filter((t) => t.length >= 20);
        snippet = autos[0] || snippet;
      }
      if (snippet.length < 20) continue;

      const commentCount = countCommentsInContainer(card);
      seen.add(postUrl);
      out.push({
        postUrl,
        author: author || 'Trang / Thành viên công khai',
        snippet: snippet.slice(0, 360),
        commentCount,
      });
      if (out.length >= 25) break;
    }
    return { ok: true, posts: out, risk: detectRiskOnPage() };
  }

  function inspectCurrentPost() {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, reason: `Cảnh báo rủi ro FB (${risk.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    const bodyText = (main?.innerText || '').slice(0, 2000);
    if (/nội dung này hiện không hiển thị|this content isn't available|trang này không hiển thị/i.test(bodyText)) {
      return { ok: false, reason: 'Bài viết đã bị xóa hoặc không xem được.' };
    }

    const msgNode = main.querySelector('[data-ad-rendering-role="story_message"], [data-ad-preview="message"], [data-ad-comet-preview="message"]');
    let snippet = (msgNode ? msgNode.innerText : '').replace(/\s+/g, ' ').trim();
    if (snippet.length < 15) {
      const divs = [...main.querySelectorAll('div[dir="auto"]')]
        .filter((d) => !d.closest('[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"]'))
        .map((d) => (d.innerText || '').replace(/\s+/g, ' ').trim())
        .filter((t) => t.length >= 20);
      snippet = divs[0] || '';
    }

    let author = '';
    for (const h of main.querySelectorAll('[data-ad-rendering-role="profile_name"] a, h2 a, h3 a, strong a')) {
      const t = (h.innerText || '').replace(/\s+/g, ' ').trim();
      if (t && t.length >= 2 && t.length <= 75) {
        author = t;
        break;
      }
    }

    const commentCount = countCommentsInContainer(main);
    return { ok: true, url: location.href, author, snippet: snippet.slice(0, 420), commentCount, risk: null };
  }

  /* ==================== 4. GÕ CHỮ LEXICAL NHỊP NGƯỜI THẬT ==================== */

  async function typeHumanIntoLexical(box, text) {
    box.scrollIntoView({ behavior: 'smooth', block: 'center' });
    await sleep(400);
    box.focus();
    box.click();
    await sleep(350);

    document.execCommand('selectAll', false, null);
    document.execCommand('delete', false, null);
    await sleep(200);

    const lines = String(text || '').split('\n');
    for (let li = 0; li < lines.length; li++) {
      const line = lines[li];
      let pos = 0;
      while (pos < line.length) {
        const step = Math.min(line.length - pos, Math.floor(rand(2, 6)));
        const chunk = line.slice(pos, pos + step);
        box.focus();
        const inserted = document.execCommand('insertText', false, chunk);
        if (!inserted) {
          box.dispatchEvent(new InputEvent('beforeinput', { inputType: 'insertText', data: chunk, bubbles: true, cancelable: true }));
          box.textContent = (box.textContent || '') + chunk;
          box.dispatchEvent(new InputEvent('input', { inputType: 'insertText', data: chunk, bubbles: true }));
        }
        pos += step;
        await sleep(Math.round(rand(55, 145)));
        if (/[.,!?]/.test(chunk)) await sleep(Math.round(rand(150, 340)));
      }
      if (li < lines.length - 1) {
        // Xuống dòng trong Lexical bằng Shift+Enter
        box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', shiftKey: true, bubbles: true, cancelable: true }));
        document.execCommand('insertLineBreak', false, null);
        await sleep(160);
      }
    }
  }

  /* ==================== 4B. ĐÍNH KÈM ẢNH ĐỘC NHẤT (UNIQUE SHA-256) ==================== */

  async function mutateImageToUniqueFile(imgItem, idx = 0) {
    const dataUrl = String(imgItem?.dataUrl || '');
    if (!dataUrl.startsWith('data:image/')) return null;
    try {
      const img = await new Promise((resolve, reject) => {
        const im = new Image();
        im.onload = () => resolve(im);
        im.onerror = reject;
        im.src = dataUrl;
      });
      const canvas = document.createElement('canvas');
      canvas.width = img.naturalWidth || img.width || 800;
      canvas.height = img.naturalHeight || img.height || 800;
      const ctx = canvas.getContext('2d');
      ctx.drawImage(img, 0, 0);
      // Biến đổi siêu nhỏ 1 pixel góc (không nhìn thấy bằng mắt thường) -> SHA-256 duy nhất mỗi lần đăng!
      const px = ctx.getImageData(0, 0, 2, 2);
      for (let i = 0; i < px.data.length; i += 4) {
        const delta = Math.floor(Math.random() * 5) - 2 || 1;
        px.data[i] = Math.max(0, Math.min(255, px.data[i] + delta));
      }
      ctx.putImageData(px, 0, 0);
      const q = 0.89 + Math.random() * 0.07;
      const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/jpeg', q));
      if (!blob) return null;
      const fname = `photo_${Date.now()}_${idx}_${Math.random().toString(36).slice(2, 6)}.jpg`;
      return new File([blob], fname, { type: 'image/jpeg', lastModified: Date.now() });
    } catch {
      return null;
    }
  }

  async function attachUniqueImagesToScope(scope, images) {
    if (!Array.isArray(images) || !images.length) return { attached: 0 };
    const root = scope || document;
    let fileInput = [...root.querySelectorAll('input[type="file"]')].find((inp) =>
      /image/i.test(inp.getAttribute('accept') || 'image/*')
    );
    if (!fileInput) {
      // Thử bấm nút "Ảnh/video" / "Đính kèm ảnh" để Facebook mount input file
      for (const b of root.querySelectorAll('div[role="button"], button')) {
        const lbl = (b.getAttribute('aria-label') || b.innerText || '').trim();
        if (/ảnh\/video|photo\/video|đính kèm ảnh|attach a photo/i.test(lbl)) {
          b.click();
          await sleep(1000);
          fileInput = [...root.querySelectorAll('input[type="file"]')].find((inp) =>
            /image/i.test(inp.getAttribute('accept') || 'image/*')
          );
          if (fileInput) break;
        }
      }
    }
    if (!fileInput) return { attached: 0, reason: 'no_file_input' };

    const dt = new DataTransfer();
    let count = 0;
    const allowMulti = Boolean(fileInput.multiple);
    const slice = allowMulti ? images.slice(0, 4) : images.slice(0, 1);
    for (let i = 0; i < slice.length; i++) {
      const f = await mutateImageToUniqueFile(slice[i], i);
      if (f) {
        dt.items.add(f);
        count += 1;
      }
    }
    if (!count) return { attached: 0, reason: 'image_decode_failed' };
    fileInput.files = dt.files;
    fileInput.dispatchEvent(new Event('input', { bubbles: true }));
    fileInput.dispatchEvent(new Event('change', { bubbles: true }));
    await sleep(2200);
    return { attached: count };
  }

  /* ==================== 5. SHARE BÀI / REELS (LÊN TƯỜNG PAGE HOẶC GROUP) ==================== */

  function findShareButton(root) {
    const scope = root || document.querySelector('[role="main"]') || document.body;
    const btns = [...scope.querySelectorAll('div[role="button"], button')].filter((b) => b.getClientRects().length > 0);
    for (const b of btns) {
      if (b.closest('[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"]')) continue;
      const al = (b.getAttribute('aria-label') || '').trim();
      const tx = (b.innerText || '').trim();
      const txt = al || tx;
      if (/chia sẻ ảnh|share photo|tạo tin|create story|sao chép|copy|^\d+\s*(?:lượt chia sẻ|chia sẻ|shares?)$/i.test(txt)) continue;
      if (/^(?:chia sẻ|share|chia sẻ bài viết|gửi nội dung này cho bạn bè|send this to friends)/i.test(txt)) {
        return b;
      }
    }
    return null;
  }

  async function executeShare(payload) {
    const riskBefore = detectRiskOnPage();
    if (riskBefore) return { ok: false, risk: riskBefore, reason: `Cảnh báo FB (${riskBefore.code})` };

    const readSecs = Math.max(4, Number(payload.readSecs || 8));
    window.scrollBy({ top: Math.round(rand(120, 260)), behavior: 'smooth' });
    await sleep(readSecs * 1000);

    const shareBtn = findShareButton(document.querySelector('[role="main"]') || document.body);
    if (!shareBtn) {
      return { ok: false, reason: 'Không tìm thấy nút Chia sẻ trên bài viết/Reel này (có thể bài đặt riêng tư).' };
    }
    shareBtn.scrollIntoView({ behavior: 'smooth', block: 'center' });
    await sleep(600);
    shareBtn.click();
    await sleep(2200);

    const target = payload.target || 'feed'; // 'feed' (Tường Page hiện tại) | 'group' (Vào nhóm)
    const sharePopup =
      [...document.querySelectorAll('[role="dialog"]')].pop() ||
      [...document.querySelectorAll('[role="menu"]')].pop();
    if (!sharePopup) {
      return { ok: false, reason: 'Không mở được hộp thoại hoặc menu Chia sẻ của Facebook.' };
    }

    if (target === 'feed' && !sharePopup.querySelector('div[contenteditable="true"][role="textbox"]')) {
      // FB Comet cũ mở [role="menu"] trước -> chọn "Chia sẻ lên bảng feed / Viết bài" để mở ô nhập caption
      let feedOpt = null;
      for (const b of sharePopup.querySelectorAll('div[role="button"], button, [role="menuitem"]')) {
        const t = (b.innerText || b.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim();
        if (/chia sẻ lên bảng feed|share to feed|viết bài|write post/i.test(t)) {
          feedOpt = b;
          break;
        }
      }
      if (feedOpt) {
        feedOpt.click();
        await sleep(2000);
      }
    }

    if (target === 'group') {
      // Bấm "Chia sẻ lên nhóm" / "Share to a group" (tìm trên cả dialog lẫn menu)
      let groupOpt = null;
      for (const b of sharePopup.querySelectorAll('div[role="button"], button, [role="menuitem"]')) {
        const t = (b.innerText || b.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim();
        if (/chia sẻ lên nhóm|share to a group|^nhóm$|^group$/i.test(t) && !/bảng feed|feed|tin của bạn|story/i.test(t)) {
          groupOpt = b;
          break;
        }
      }
      if (!groupOpt) {
        return { ok: false, reason: 'Không thấy tùy chọn "Chia sẻ lên nhóm" (có thể bài không hỗ trợ share nhóm).' };
      }
      groupOpt.click();
      await sleep(2000);

      const gDialog = [...document.querySelectorAll('[role="dialog"]')].pop() || document;
      const searchInput = gDialog.querySelector('input[type="search"], input[aria-label*="Tìm" i], input[aria-label*="Search" i], input[placeholder*="Tìm" i], input[placeholder*="Search" i]');
      if (searchInput && payload.groupName) {
        setNativeInputValue(searchInput, payload.groupName);
        await sleep(2000);
      }

      // Chọn dòng nhóm khớp tên
      const gTargetNorm = String(payload.groupName || '').toLowerCase().trim();
      let pickedGroupBtn = null;
      for (const b of gDialog.querySelectorAll('div[role="button"], [role="listitem"] [role="button"]')) {
        const t = (b.innerText || '').replace(/\s+/g, ' ').trim();
        if (!t || t.length < 3 || /^(đóng|close|quay lại|back|tìm kiếm|search)$/i.test(t)) continue;
        if (!gTargetNorm || t.toLowerCase().includes(gTargetNorm)) {
          pickedGroupBtn = b;
          break;
        }
      }
      if (!pickedGroupBtn) {
        return { ok: false, reason: `Không tìm thấy nhóm "${payload.groupName || ''}" trong danh sách Share của Page này (Page có thể chưa tham gia hoặc nhóm chặn Page).` };
      }
      pickedGroupBtn.click();
      await sleep(2200);
    }

    // Nhập caption vào ô soạn trong hộp thoại Share hiện tại
    const activeDlg =
      [...document.querySelectorAll('[role="dialog"]')].pop() ||
      [...document.querySelectorAll('[role="menu"]')].pop() ||
      document;
    const composer = activeDlg.querySelector('div[contenteditable="true"][role="textbox"]');
    if (composer && payload.caption) {
      await typeHumanIntoLexical(composer, payload.caption);
      composer.style.outline = '2px solid #10b981';
    }

    if (!payload.submit) {
      return {
        ok: true,
        submitted: false,
        note: `Đã mở sẵn khung Share (${target === 'group' ? 'nhóm ' + payload.groupName : 'Tường Page'}) & điền caption — bạn kiểm tra rồi bấm Chia sẻ ngay.`,
      };
    }

    await sleep(Math.round(rand(1500, 3000)));
    // Tìm nút "Chia sẻ ngay" / "Share now" / "Đăng" / "Post"
    let sendBtn = null;
    for (const b of activeDlg.querySelectorAll('div[role="button"], button, [role="menuitem"]')) {
      if (b.getAttribute('aria-disabled') === 'true') continue;
      const lbl = (b.getAttribute('aria-label') || b.innerText || '').replace(/\s+/g, ' ').trim();
      if (/^(?:chia sẻ ngay|share now|đăng|post|chia sẻ|share)$/i.test(lbl)) {
        sendBtn = b;
        break;
      }
    }
    if (!sendBtn) {
      return { ok: false, reason: 'Không tìm thấy nút "Chia sẻ ngay / Đăng" trong hộp thoại Share.' };
    }
    sendBtn.click();
    await sleep(4500);

    const riskAfter = detectRiskOnPage();
    if (riskAfter) return { ok: false, risk: riskAfter, reason: `Cảnh báo FB sau khi Share (${riskAfter.matched})` };

    return {
      ok: true,
      submitted: true,
      note: `Đã Share thành công (${target === 'group' ? 'vào nhóm ' + (payload.groupName || '') : 'lên Tường Fanpage'})`,
    };
  }

  /* ==================== 6. ĐĂNG BÀI LÊN GROUP / TƯỜNG PAGE (ZOO NHÓM) ==================== */

  async function executeGroupOrPagePost(payload) {
    const riskBefore = detectRiskOnPage();
    if (riskBefore) return { ok: false, risk: riskBefore, reason: `Cảnh báo FB (${riskBefore.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    const bodyHead = (main?.innerText || '').slice(0, 1500);
    if (/tham gia nhóm|join group/i.test(bodyHead) && !/bạn viết gì đi|write something|tạo bài viết công khai/i.test(bodyHead)) {
      return { ok: false, skipped: true, reason: 'Page chưa tham gia nhóm này hoặc nhóm không cho Page đăng bài.' };
    }

    const readSecs = Math.max(4, Number(payload.readSecs || 8));
    window.scrollBy({ top: Math.round(rand(100, 220)), behavior: 'smooth' });
    await sleep(readSecs * 1000);
    window.scrollTo({ top: 0, behavior: 'smooth' });
    await sleep(1000);

    // Tìm nút mở khung tạo bài ("Bạn viết gì đi..." / "Write something..." / "Bạn đang nghĩ gì...")
    let trigger = null;
    for (const el of main.querySelectorAll('div[role="button"], span, button')) {
      if (!el.getClientRects().length) continue;
      const t = (el.innerText || el.getAttribute('aria-label') || '').replace(/\s+/g, ' ').trim();
      if (/^(?:bạn viết gì đi|write something|bạn đang nghĩ gì|what's on your mind|tạo bài viết công khai|create a public post)/i.test(t)) {
        trigger = el.closest('[role="button"]') || el;
        break;
      }
    }
    if (!trigger) {
      return { ok: false, skipped: true, reason: 'Không thấy khung đăng bài (nhóm khóa đăng bài hoặc chặn Fanpage).' };
    }
    trigger.scrollIntoView({ behavior: 'smooth', block: 'center' });
    await sleep(500);
    trigger.click();
    await sleep(2200);

    const dialog = [...document.querySelectorAll('[role="dialog"]')].pop();
    const box = dialog?.querySelector('div[contenteditable="true"][role="textbox"]');
    if (!box) {
      return { ok: false, reason: 'Không mở được ô soạn bài viết trong hộp thoại.' };
    }

    await typeHumanIntoLexical(box, String(payload.content || ''));
    box.style.outline = '2px solid #10b981';

    let attachedImgs = 0;
    if (Array.isArray(payload.images) && payload.images.length) {
      const imgRes = await attachUniqueImagesToScope(dialog, payload.images);
      attachedImgs = imgRes.attached || 0;
    }

    if (!payload.submit) {
      return {
        ok: true,
        submitted: false,
        note: `Đã điền sẵn bài viết${attachedImgs ? ` + ${attachedImgs} ảnh unique hash` : ''} trong khung đăng — bạn kiểm tra rồi tự bấm Đăng.`,
      };
    }

    await sleep(Math.round(rand(1800, 3400)));
    let postBtn = null;
    for (const b of dialog.querySelectorAll('div[role="button"], button')) {
      if (b.getAttribute('aria-disabled') === 'true') continue;
      const lbl = (b.getAttribute('aria-label') || b.innerText || '').trim();
      if (/^(?:đăng|post)$/i.test(lbl)) {
        postBtn = b;
        break;
      }
    }
    if (!postBtn) {
      return { ok: false, reason: 'Không tìm thấy nút "Đăng / Post" đang khả dụng.' };
    }
    postBtn.click();
    await sleep(4800);

    const riskAfter = detectRiskOnPage();
    if (riskAfter) return { ok: false, risk: riskAfter, reason: `Cảnh báo FB sau khi đăng bài (${riskAfter.matched})` };

    const afterTxt = (document.body?.innerText || '').slice(0, 1500);
    if (/đang chờ quản trị viên phê duyệt|pending admin approval|cảm ơn bạn đã đăng bài/i.test(afterTxt)) {
      return { ok: true, submitted: true, publishedUrl: '', note: '⏳ Đã gửi bài — đang chờ QTV nhóm phê duyệt.' };
    }

    // Thử bắt link bài vừa đăng ở đầu feed để phục vụ Up tin (Auto Bump) sau này
    let publishedUrl = '';
    const leadNeedle = String(payload.content || '').replace(/\s+/g, ' ').trim().toLowerCase().slice(0, 28);
    if (leadNeedle.length >= 10) {
      const topCards = [...main.querySelectorAll('[role="article"]')].slice(0, 3);
      for (const card of topCards) {
        const cTxt = (card.innerText || '').replace(/\s+/g, ' ').trim().toLowerCase();
        if (!cTxt.includes(leadNeedle)) continue;
        for (const a of card.querySelectorAll('a[href]')) {
          const u = normalizeFeedPostUrl(a.href || a.getAttribute('href') || '');
          if (u) {
            publishedUrl = u;
            break;
          }
        }
        if (publishedUrl) break;
      }
    }
    return {
      ok: true,
      submitted: true,
      publishedUrl,
      note: publishedUrl
        ? `✅ Đã đăng bài thành công bằng Fanpage${attachedImgs ? ` (+${attachedImgs} ảnh)` : ''} · đã bắt link bài viết.`
        : `✅ Đã đăng bài thành công bằng Fanpage${attachedImgs ? ` (+${attachedImgs} ảnh)` : ''}.`,
    };
  }

  /* ==================== 7. BÌNH LUẬN SEEDING & UP TIN (BUMP) ==================== */

  function findLikeButton(root) {
    const btns = [...(root || document).querySelectorAll('div[role="button"], button')];
    for (const b of btns) {
      if (b.closest('[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"], [role="article"][aria-label^="Reply by"], [role="article"][aria-label^="Phản hồi của"]')) {
        continue;
      }
      if (!b.getClientRects().length) continue;
      const txt = (b.getAttribute('aria-label') || b.innerText || '').trim();
      if (/^(?:bỏ thích|unlike|gỡ cảm xúc|remove like)/i.test(txt)) return null;
      if (/^(?:thích|like|bày tỏ cảm xúc thích về bài viết)/i.test(txt) && !/bình luận|comment|trả lời|reply/i.test(txt)) {
        return b;
      }
    }
    return null;
  }

  function findCommentComposer(root) {
    const scope = root || document.querySelector('[role="main"]') || document.body;
    const boxes = [...scope.querySelectorAll('div[contenteditable="true"][role="textbox"]')].filter((el) => {
      if (!el.getClientRects().length) return false;
      const lbl = (el.getAttribute('aria-label') || el.getAttribute('aria-placeholder') || '').toLowerCase();
      if (/trả lời|reply|tạo bài viết|create a post|bạn đang nghĩ gì|what's on your mind|nhắn tin|message/i.test(lbl)) return false;
      if (/bình luận|comment/i.test(lbl)) return true;
      return Boolean(el.closest('form'));
    });
    return boxes[0] || null;
  }

  async function openCommentComposer(root) {
    let box = findCommentComposer(root);
    if (box) return box;
    const scope = root || document.querySelector('[role="main"]') || document.body;
    for (const b of scope.querySelectorAll('div[role="button"], button')) {
      if (b.closest('[role="article"][aria-label^="Comment by"], [role="article"][aria-label^="Bình luận của"]')) continue;
      const lbl = (b.getAttribute('aria-label') || b.innerText || '').trim();
      if (/^(?:bình luận|comment|viết bình luận|write a comment)/i.test(lbl) && !/trả lời|reply|xem thêm/i.test(lbl)) {
        b.scrollIntoView({ behavior: 'smooth', block: 'center' });
        await sleep(500);
        b.click();
        await sleep(1400);
        box = findCommentComposer(root);
        if (box) return box;
      }
    }
    return null;
  }

  async function executeComment(payload) {
    const riskBefore = detectRiskOnPage();
    if (riskBefore) return { ok: false, risk: riskBefore, reason: `Phát hiện cảnh báo FB (${riskBefore.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    const minCmts = Number(payload.minPostComments || 0);
    const liveCnt = countCommentsInContainer(main);
    if (minCmts > 0 && liveCnt >= 0 && liveCnt <= minCmts) {
      return {
        ok: false,
        skipped: true,
        reason: `Bỏ qua trên DOM: bài chỉ có ${liveCnt} bình luận (yêu cầu > ${minCmts} CMT).`,
      };
    }

    const readSecs = Math.max(2, Number(payload.readSecs || 12));
    const steps = readSecs >= 10 ? 3 : 1;
    const perStep = Math.round((readSecs * 1000) / steps);
    for (let i = 0; i < steps; i++) {
      window.scrollBy({ top: Math.round(rand(160, 340)), behavior: 'smooth' });
      await sleep(perStep);
      const rMid = detectRiskOnPage();
      if (rMid) return { ok: false, risk: rMid, reason: `Cảnh báo FB khi đọc bài (${rMid.code})` };
    }

    let liked = false;
    if (payload.shouldLike) {
      const likeBtn = findLikeButton(main);
      if (likeBtn) {
        likeBtn.scrollIntoView({ behavior: 'smooth', block: 'center' });
        await sleep(Math.round(rand(500, 1100)));
        likeBtn.click();
        liked = true;
        await sleep(Math.round(rand(1200, 2400)));
      }
    }

    const box = await openCommentComposer(main);
    if (!box) {
      return { ok: false, reason: 'Không tìm thấy ô bình luận (có thể bài/nhóm tắt bình luận hoặc chặn Fanpage).' };
    }

    await typeHumanIntoLexical(box, String(payload.comment || ''));
    const oldOutline = box.style.outline;
    box.style.outline = '2px solid #10b981';

    let attachedCmtImg = 0;
    if (Array.isArray(payload.images) && payload.images.length) {
      const cForm = box.closest('form') || box.parentElement?.parentElement || main;
      const imgRes = await attachUniqueImagesToScope(cForm, payload.images.slice(0, 1));
      attachedCmtImg = imgRes.attached || 0;
    }

    if (!payload.submit) {
      return {
        ok: true,
        submitted: false,
        note: `Đã điền sẵn câu${attachedCmtImg ? ' + 1 ảnh unique hash' : ''} vào ô bình luận (${liveCnt >= 0 ? liveCnt + ' cmt' : 'ok'}). Kiểm tra rồi bấm Enter để gửi.`,
      };
    }

    await sleep(Math.round(rand(1400, 2900)));
    box.style.outline = oldOutline;

    const form = box.closest('form') || box.parentElement?.parentElement;
    const submitBtn = form?.querySelector(
      '#focused-state-composer-submit [role="button"], [aria-label="Bình luận" i][role="button"], [aria-label="Comment" i][role="button"]'
    );
    if (submitBtn && submitBtn.getAttribute('aria-disabled') !== 'true') {
      submitBtn.click();
    } else {
      box.focus();
      for (const evType of ['keydown', 'keypress', 'keyup']) {
        box.dispatchEvent(
          new KeyboardEvent(evType, {
            key: 'Enter',
            code: 'Enter',
            keyCode: 13,
            which: 13,
            bubbles: true,
            cancelable: true,
          })
        );
      }
    }

    await sleep(4200);
    const riskAfter = detectRiskOnPage();
    if (riskAfter) {
      return { ok: false, risk: riskAfter, reason: `Cảnh báo FB sau khi gửi (${riskAfter.code}: ${riskAfter.matched})` };
    }

    const remainingInBox = (box.innerText || '').trim();
    const normExp = String(payload.comment || '').toLowerCase().replace(/\s+/g, ' ').trim().slice(0, 28);
    if (remainingInBox && remainingInBox.toLowerCase().includes(normExp)) {
      return { ok: false, reason: 'Chữ vẫn nằm trong ô bình luận sau khi nhấn gửi (có thể FB chặn Page tại bài này).' };
    }

    return {
      ok: true,
      submitted: true,
      note: `${liked ? 'Đã Thích · ' : ''}Đã gửi bình luận bằng Fanpage (${liveCnt >= 0 ? liveCnt + ' cmt trên bài' : 'ok'})`,
    };
  }

  async function checkCommentAlive(payload) {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, status: 'check_error', label: `⚠️ Cảnh báo FB (${risk.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    const bodyText = (main?.innerText || '').slice(0, 2000);
    if (/nội dung này hiện không hiển thị|this content isn't available/i.test(bodyText)) {
      return { ok: true, status: 'post_unavailable', label: '🔒 Bài đã xóa / không xem được' };
    }

    for (const b of main.querySelectorAll('[role="button"], span')) {
      const t = (b.innerText || '').trim();
      if (/^(?:phù hợp nhất|most relevant)$/i.test(t)) {
        b.click();
        await sleep(1200);
        for (const opt of document.querySelectorAll('[role="menuitem"], [role="menuitemradio"], [role="option"]')) {
          if (/tất cả bình luận|all comments/i.test(opt.innerText || '')) {
            opt.click();
            await sleep(2200);
            break;
          }
        }
        break;
      }
    }

    window.scrollBy({ top: 700, behavior: 'smooth' });
    await sleep(1200);

    const expNorm = String(payload.expectedComment || '')
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s]/gu, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    const expWords = expNorm.split(' ').filter((w) => w.length >= 3);

    const articles = [...main.querySelectorAll('[role="article"]')].filter((a) =>
      /^(Comment by|Reply by|Bình luận của|Phản hồi của)/i.test((a.getAttribute('aria-label') || '').trim())
    );

    for (const art of articles) {
      const txt = (art.innerText || '')
        .toLowerCase()
        .replace(/[^\p{L}\p{N}\s]/gu, ' ')
        .replace(/\s+/g, ' ')
        .trim();
      if (!txt) continue;
      if (expNorm.length >= 20 && txt.includes(expNorm.slice(0, 32))) {
        if (/đang chờ duyệt|pending/i.test(txt)) {
          return { ok: true, status: 'pending_moderation', label: '⏳ Chờ duyệt lúc 30p' };
        }
        return { ok: true, status: 'live_verified', label: '✅ Pass 30p (còn CMT trên bài)' };
      }
      if (expWords.length) {
        const obsSet = new Set(txt.split(' '));
        const hits = expWords.filter((w) => obsSet.has(w)).length;
        if (hits / expWords.length >= 0.55 && hits >= Math.min(4, expWords.length)) {
          return { ok: true, status: 'live_verified', label: '✅ Pass 30p (còn CMT trên bài)' };
        }
      }
    }
    return { ok: true, status: 'not_found', label: '❌ Không thấy CMT sau 30p (có thể bị xóa/ẩn)' };
  }

  /* ==================== 8. QUÉT KHÁCH TƯƠNG TÁC TỪ BÌNH LUẬN (READ-ONLY) ==================== */

  async function scanCommentLeads(payload) {
    const risk = detectRiskOnPage();
    if (risk) return { ok: false, risk, leads: [], reason: `Cảnh báo FB (${risk.code})` };

    const main = document.querySelector('[role="main"]') || document.body;
    // Chuyển bộ lọc sang "Tất cả bình luận" nếu có
    for (const b of main.querySelectorAll('[role="button"], span')) {
      const t = (b.innerText || '').trim();
      if (/^(?:phù hợp nhất|most relevant)$/i.test(t)) {
        b.click();
        await sleep(1000);
        for (const opt of document.querySelectorAll('[role="menuitem"], [role="menuitemradio"], [role="option"]')) {
          if (/tất cả bình luận|all comments/i.test(opt.innerText || '')) {
            opt.click();
            await sleep(2000);
            break;
          }
        }
        break;
      }
    }

    const maxExpand = Math.min(6, Math.max(1, Number(payload?.maxExpand || 4)));
    for (let i = 0; i < maxExpand; i++) {
      window.scrollBy({ top: 750, behavior: 'smooth' });
      await sleep(900);
      let expanded = false;
      for (const b of main.querySelectorAll('[role="button"], span')) {
        const t = (b.innerText || '').replace(/\s+/g, ' ').trim();
        if (/^(?:xem thêm bình luận|view more comments|xem các bình luận trước|view previous comments)/i.test(t)) {
          b.click();
          expanded = true;
          await sleep(1600);
          break;
        }
      }
      if (!expanded) break;
    }

    const phoneRe = /(?<!\d)(?:0|\+?84)[ .\-()]*(?:3[2-9]|5[25689]|7[06-9]|8[1-9]|9[0-9])(?:[ .\-()]?\d){7}(?!\d)/g;
    const emailRe = /[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,15}/g;
    const seen = new Set();
    const leads = [];

    const articles = [...main.querySelectorAll('[role="article"]')].filter((a) =>
      /^(Comment by|Reply by|Bình luận của|Phản hồi của)/i.test((a.getAttribute('aria-label') || '').trim())
    );
    for (const art of articles) {
      let author = '';
      let profileUrl = '';
      let uid = '';
      for (const a of art.querySelectorAll('a[href]')) {
        const href = a.href || a.getAttribute('href') || '';
        if (!href.includes('facebook.com/') || /comment_id=|\/hashtag\/|\/photo/i.test(href)) continue;
        const t = (a.innerText || '').replace(/\s+/g, ' ').trim();
        if (!t || t.length < 2 || t.length > 75) continue;
        author = t;
        try {
          const u = new URL(href);
          u.hash = '';
          const idParam = u.searchParams.get('id');
          if (u.pathname === '/profile.php' && idParam) {
            profileUrl = `${u.origin}/profile.php?id=${idParam}`;
            uid = idParam;
          } else {
            const mUser = u.pathname.match(/\/groups\/[^/]+\/user\/(\d+)/i);
            if (mUser) {
              uid = mUser[1];
              profileUrl = `${u.origin}/profile.php?id=${uid}`;
            } else {
              profileUrl = `${u.origin}${u.pathname.replace(/\/+$/, '')}`;
              uid = u.pathname.replace(/^\/+|\/+$/g, '');
            }
          }
        } catch {}
        break;
      }

      const rawText = [...art.querySelectorAll('div[dir="auto"]')]
        .map((n) => (n.innerText || '').replace(/\s+/g, ' ').trim())
        .filter((s) => s.length >= 2 && s !== author)
        .join(' ');
      if (!author && !rawText) continue;

      const dedupKey = `${profileUrl || author}::${rawText.slice(0, 60)}`;
      if (seen.has(dedupKey)) continue;
      seen.add(dedupKey);

      const phones = [...new Set((rawText.match(phoneRe) || []).map((p) => p.replace(/[^\d+]/g, '')))];
      const emails = [...new Set(rawText.match(emailRe) || [])];
      leads.push({
        author: author || 'Thành viên',
        uid,
        profileUrl,
        comment: rawText.slice(0, 300),
        phones: phones.join(' | '),
        emails: emails.join(' | '),
        sourcePostUrl: location.href.split('?')[0],
      });
    }
    return { ok: true, leads, total: leads.length, risk: null };
  }

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    (async () => {
      try {
        switch (msg?.type) {
          case 'DETECT_IDENTITY':
            sendResponse(detectIdentity());
            return;
          case 'SCAN_MANAGED_PAGES':
            sendResponse(scanManagedPages());
            return;
          case 'SWITCH_TO_CURRENT_PAGE':
            sendResponse(await switchToCurrentPage());
            return;
          case 'FILL_CREATE_PAGE_FORM':
            sendResponse(await fillCreatePageForm(msg.payload || {}));
            return;
          case 'SCAN_JOINED_GROUPS':
            sendResponse(scanJoinedGroups());
            return;
          case 'SCAN_FEED_POSTS':
            sendResponse(scanFeedPosts());
            return;
          case 'INSPECT_CURRENT_POST':
            sendResponse(inspectCurrentPost());
            return;
          case 'EXECUTE_COMMENT':
            sendResponse(await executeComment(msg.payload || {}));
            return;
          case 'EXECUTE_SHARE':
            sendResponse(await executeShare(msg.payload || {}));
            return;
          case 'EXECUTE_GROUP_POST':
            sendResponse(await executeGroupOrPagePost(msg.payload || {}));
            return;
          case 'CHECK_COMMENT_ALIVE':
            sendResponse(await checkCommentAlive(msg.payload || {}));
            return;
          case 'SCAN_COMMENT_LEADS':
            sendResponse(await scanCommentLeads(msg.payload || {}));
            return;
          default:
            sendResponse({ ok: false, error: 'unknown_content_msg' });
        }
      } catch (err) {
        sendResponse({ ok: false, error: err?.message || String(err) });
      }
    })();
    return true;
  });

  /* ==================== 9. THANH ĐIỀU KHIỂN NỔI GÓC DƯỚI PHẢI FACEBOOK (SHADOW DOM) ==================== */

  function mountFloatingDock() {
    try {
      if (window.top !== window.self) return;
      if (document.getElementById('__fp_safe_dock_host__')) return;
      if (!document.body) return;

      const host = document.createElement('div');
      host.id = '__fp_safe_dock_host__';
      host.style.cssText = 'position:fixed;right:14px;bottom:14px;z-index:2147483640;font-family:system-ui,-apple-system,Segoe UI,sans-serif;';
      const shadow = host.attachShadow({ mode: 'open' });
      shadow.innerHTML = `
        <style>
          .wrap { display:flex; flex-direction:column; align-items:flex-end; gap:6px; }
          .pill-min {
            display:flex; align-items:center; gap:6px; padding:7px 11px; border-radius:99px;
            background:rgba(15,23,42,0.95); color:#f1f5f9; border:1px solid #10b981;
            box-shadow:0 6px 20px rgba(0,0,0,0.45); cursor:pointer; font-size:12px; font-weight:700;
          }
          .pill-min:hover { background:#064e3b; }
          .dot { width:8px; height:8px; border-radius:99px; background:#10b981; flex-shrink:0; }
          .dot.auto { background:#38bdf8; box-shadow:0 0 8px #38bdf8; }
          .dot.lock { background:#ef4444; box-shadow:0 0 8px #ef4444; }
          .card {
            width:262px; background:rgba(15,23,42,0.97); color:#f1f5f9;
            border:1px solid #334155; border-radius:12px; padding:10px;
            box-shadow:0 12px 32px rgba(0,0,0,0.55); backdrop-filter:blur(8px);
          }
          .head { display:flex; align-items:center; justify-content:space-between; gap:6px; margin-bottom:6px; }
          .title { display:flex; align-items:center; gap:6px; font-size:12px; font-weight:700; }
          .sub { font-size:11px; color:#94a3b8; margin-bottom:8px; line-height:1.35; word-break:break-word; }
          .grid { display:grid; grid-template-columns:1fr 1fr; gap:5px; }
          button.b {
            border:1px solid #334155; border-radius:8px; padding:6px 7px; font-size:11.5px;
            font-weight:700; cursor:pointer; color:#f1f5f9; background:#1e293b;
          }
          button.b:hover { filter:brightness(1.15); }
          button.primary { background:#10b981; color:#052e16; border-color:#10b981; }
          button.sec { background:#3b82f6; color:#fff; border-color:#3b82f6; }
          button.danger { background:#ef4444; color:#fff; border-color:#ef4444; }
          button.mini { border:0; background:transparent; color:#94a3b8; cursor:pointer; font-size:13px; padding:2px 5px; }
          .hidden { display:none !important; }
        </style>
        <div class="wrap">
          <div id="dockCard" class="card hidden">
            <div class="head">
              <div class="title"><span id="dotFull" class="dot"></span><span>Page &amp; Group Safe v2</span></div>
              <button id="btnCollapse" class="mini" title="Thu gọn">▾</button>
            </div>
            <div id="dockMsg" class="sub">Sẵn sàng · 7 lớp chống die đang bật</div>
            <div class="grid">
              <button id="dOpenTab" class="b primary">🖥️ Mở Panel</button>
              <button id="dOpenWin" class="b sec">🪟 Cửa sổ rời</button>
              <button id="dScanPost" class="b">🔎 Quét bài</button>
              <button id="dScanLeads" class="b">🧲 Quét khách</button>
            </div>
            <button id="dStop" class="b danger" style="width:100%;margin-top:6px;">⏹ STOP KHẨN CẤP</button>
          </div>
          <button id="dockPill" class="pill-min" title="Mở thanh điều khiển nhanh">
            <span id="dotMini" class="dot"></span>
            <span id="pillLabel">🛡️ Safe v2 · Panel</span>
          </button>
        </div>
      `;
      document.body.appendChild(host);

      const $s = (id) => shadow.getElementById(id);
      let expanded = false;
      const syncExpanded = () => {
        $s('dockCard').classList.toggle('hidden', !expanded);
        $s('dockPill').classList.toggle('hidden', expanded);
      };

      $s('dockPill').addEventListener('click', () => { expanded = true; syncExpanded(); });
      $s('btnCollapse').addEventListener('click', () => { expanded = false; syncExpanded(); });

      const sendBg = (msg) =>
        new Promise((resolve) => {
          try {
            chrome.runtime.sendMessage(msg, (r) => resolve(r || { ok: false }));
          } catch {
            resolve({ ok: false });
          }
        });

      $s('dOpenTab').addEventListener('click', () => sendBg({ type: 'OPEN_FULL_PANEL', mode: 'tab' }));
      $s('dOpenWin').addEventListener('click', () => sendBg({ type: 'OPEN_FULL_PANEL', mode: 'window' }));
      $s('dScanPost').addEventListener('click', async () => {
        $s('dockMsg').textContent = '🔎 Đang quét bài viết trên trang này...';
        const r = await sendBg({ type: 'SCAN_ACTIVE_TAB' });
        $s('dockMsg').textContent = r.ok ? `✅ Nạp ${r.added} bài (>5 CMT) vào Hàng đợi.` : `⚠️ ${r.error || 'Lỗi quét'}`;
      });
      $s('dScanLeads').addEventListener('click', async () => {
        $s('dockMsg').textContent = '🧲 Đang quét bình luận khách (chỉ đọc)...';
        const r = await sendBg({ type: 'SCAN_COMMENT_LEADS', maxExpand: 4 });
        $s('dockMsg').textContent = r.ok ? `✅ Quét thấy ${r.found} CMT · +${r.added} khách mới.` : `⚠️ ${r.error || 'Lỗi quét'}`;
      });
      $s('dStop').addEventListener('click', async () => {
        await sendBg({ type: 'STOP_ALL' });
        $s('dockMsg').textContent = '⏹️ Đã dừng khẩn cấp toàn bộ hàng đợi.';
      });

      const refreshDockFromStorage = () => {
        try {
          chrome.storage.local.get(['settings', 'autoRunning', 'taskQueue', 'locks', 'statusMessage'], (data) => {
            if (chrome.runtime.lastError) return;
            const show = data?.settings?.showFloatingDock !== false;
            host.style.display = show ? 'block' : 'none';
            const pending = Array.isArray(data?.taskQueue)
              ? data.taskQueue.filter((q) => q.status === 'pending' || q.status === 'drafted').length
              : 0;
            const hasLock = Object.values(data?.locks || {}).some((v) => v && v.lockedUntil > Date.now());
            const cls = hasLock ? 'dot lock' : data?.autoRunning ? 'dot auto' : 'dot';
            $s('dotMini').className = cls;
            $s('dotFull').className = cls;
            $s('pillLabel').textContent = hasLock
              ? '🛑 Safe v2 · Khóa 24h'
              : data?.autoRunning
              ? `🚀 Auto (${pending} lệnh)`
              : `🛡️ Safe v2 · ${pending} lệnh`;
            if (data?.statusMessage) $s('dockMsg').textContent = String(data.statusMessage).slice(0, 120);
          });
        } catch {}
      };

      refreshDockFromStorage();
      if (chrome.storage?.onChanged) {
        chrome.storage.onChanged.addListener(() => refreshDockFromStorage());
      }
    } catch {}
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', mountFloatingDock, { once: true });
  } else {
    mountFloatingDock();
  }
})();
