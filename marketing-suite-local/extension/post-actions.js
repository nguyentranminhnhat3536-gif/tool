(() => {
  if (location.protocol !== 'https:' || !['facebook.com', 'www.facebook.com'].includes(location.hostname)) {
    return false;
  }

  const session = Symbol.for('facebook-post-actions');
  globalThis[session]?.();

  const events = new AbortController();
  const { signal } = events;
  const host = document.createElement('div');
  const shadow = host.attachShadow({ mode: 'closed' });
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
    :host { all: initial; position: fixed; inset: 0; z-index: 2147483647; pointer-events: none; }
    [hidden] { display: none !important; }
    .outline { position: fixed; outline: 2px solid #16a580; border-radius: 8px; }
    .panel {
      box-sizing: border-box;
      position: fixed;
      right: 16px;
      bottom: 16px;
      width: min(350px, calc(100vw - 32px));
      padding: 16px;
      border: 1px solid #92b5a6;
      border-radius: 14px;
      box-shadow: 0 8px 24px #12241b33;
      color: #192529;
      background: #f4f8f6;
      font: 14px/1.5 system-ui, sans-serif;
      pointer-events: auto;
    }
    h2 { margin: 0; font-size: 16px; }
    p { margin: 8px 0 12px; }
    .actions, .tools { display: flex; flex-wrap: wrap; gap: 8px; }
    .tools { margin-top: 8px; }
    .actions[hidden] + .tools { margin-top: 0; }
    button {
      min-height: 34px;
      padding: 5px 10px;
      border: 1px solid #92b5a6;
      border-radius: 8px;
      color: inherit;
      background: transparent;
      font: inherit;
      font-weight: 600;
      cursor: pointer;
    }
    button:not(:disabled):hover { background: #dceee5; }
    button:focus-visible { outline: 2px solid #078060; outline-offset: 2px; }
    button:disabled { opacity: .6; cursor: default; }
    @media (prefers-color-scheme: dark) {
      .panel { color: #eff8f3; background: #182622; border-color: #587e70; }
      button { border-color: #587e70; }
      button:not(:disabled):hover { background: #2f4941; }
      button:focus-visible { outline-color: #8ae5c2; }
    }
  `);
  shadow.adoptedStyleSheets = [sheet];

  const outline = document.createElement('div');
  outline.className = 'outline';
  outline.hidden = true;
  const panel = document.createElement('section');
  panel.className = 'panel';
  panel.setAttribute('aria-label', 'Tương tác bài đăng');
  const title = document.createElement('h2');
  title.textContent = 'Tương tác bài đăng';
  const status = document.createElement('p');
  status.setAttribute('role', 'status');
  const actions = document.createElement('div');
  actions.className = 'actions';
  const tools = document.createElement('div');
  tools.className = 'tools';

  function makeButton(action, label) {
    const button = document.createElement('button');
    button.type = 'button';
    button.dataset.action = action;
    button.textContent = label;
    return button;
  }

  const like = makeButton('like', 'Thích');
  const copyId = makeButton('copy-id', 'Copy ID');
  const pick = makeButton('pick', 'Chọn bài khác');
  actions.append(like, makeButton('comment', 'Bình luận'), makeButton('share', 'Chia sẻ'), copyId);
  tools.append(pick, makeButton('close', 'Đóng'));
  panel.append(title, status, actions, tools);
  shadow.append(outline, panel);

  const articleSelector = '[role="article"], article';
  const buttonSelector = 'button, [role="button"]';
  const labels = {
    like: ['thích', 'like'],
    liked: ['bỏ thích', 'gỡ lượt thích', 'unlike', 'remove like', 'gỡ cảm xúc', 'remove reaction'],
    comment: ['bình luận', 'comment', 'viết bình luận', 'write a comment'],
    share: ['chia sẻ', 'share'],
  };
  const labelPatterns = {
    like: {
      good: /^(?:thích|like|bày tỏ cảm xúc thích về bài viết)/i,
      bad: /bình luận|comment|trả lời|reply|bỏ thích|unlike|gỡ/i,
    },
    liked: {
      good: /^(?:bỏ thích|gỡ lượt thích|unlike|remove like|gỡ cảm xúc|remove reaction)/i,
      bad: /bình luận|comment|trả lời|reply/i,
    },
    comment: {
      good: /^(?:bình luận|comment|viết bình luận|write a comment|bình luận về bài viết)/i,
      bad: /trả lời|reply|bình luận bằng|nhãn dán|gif|biểu tượng|đính kèm|xem thêm|view more/i,
    },
    share: {
      good: /^(?:chia sẻ|share|chia sẻ bài viết|gửi nội dung này cho bạn bè|send this to friends)/i,
      bad: /chia sẻ ảnh|share photo|tạo tin|create story|sao chép|copy|^\d+\s*(?:lượt chia sẻ|chia sẻ|shares?)$/i,
    },
  };
  let selectedPost = null;
  let selectedPage;

  function extractPostRef(post) {
    const cleanUrl = (raw) => {
      try {
        const u = new URL(raw, location.origin);
        u.hash = '';
        for (const k of [...u.searchParams.keys()]) {
          if (/^(__cft__|__tn__|__xts__|__eep__|mibextid|rdid|sfnsn|share_url|ref|refsrc|locale|paipv|eav|notif_|acontext|fs|s)/i.test(k)) {
            u.searchParams.delete(k);
          }
        }
        return u.toString();
      } catch {
        return '';
      }
    };
    const primary = [];
    const secondary = [];
    if (post) {
      for (const a of post.querySelectorAll('a[href*="/posts/"], a[href*="/permalink/"], a[href*="/reel/"], a[href*="story_fbid="]')) {
        const href = cleanUrl(a.href);
        if (href && !href.includes('comment_id=')) primary.push(href);
      }
      for (const a of post.querySelectorAll('a[href*="fbid="]')) {
        const href = cleanUrl(a.href);
        if (href && !href.includes('comment_id=')) secondary.push(href);
      }
    }
    const pageClean = cleanUrl(location.href);
    if (/\/(posts|permalink|reel)\/|story_fbid=/i.test(pageClean)) primary.push(pageClean);
    else if (/fbid=/i.test(pageClean)) secondary.push(pageClean);
    const url = primary[0] || secondary[0] || '';
    let postId = '';
    for (const pat of [/\/posts\/([^/?#]+)/, /\/reel\/(\d+)/, /\/permalink\/(\d+)/, /[?&]story_fbid=([^&#]+)/, /[?&]fbid=(\d+)/]) {
      const m = url.match(pat);
      if (m) { postId = m[1]; break; }
    }
    let author = '';
    let title = '';
    if (post) {
      for (const sel of ['h2', 'h3', 'h4', 'strong']) {
        const h = post.querySelector(sel);
        const t = (h?.innerText || '').trim().replace(/\s+/g, ' ');
        if (t && t.length >= 2 && t.length <= 80) { author = t; break; }
      }
      for (const sel of ['[data-ad-preview="message"]', '[data-ad-comet-preview="message"]', 'div[dir="auto"]']) {
        for (const n of post.querySelectorAll(sel)) {
          const line = (n.innerText || '').trim().split('\n').map((s) => s.trim()).find((s) => s.length >= 8);
          if (line && !/^(thích|bình luận|chia sẻ|like|comment|share|xem thêm|see more)$/i.test(line)) {
            title = line.slice(0, 95);
            break;
          }
        }
        if (title) break;
      }
    }
    return { url, postId, author, title };
  }

  function close() {
    events.abort();
    host.remove();
    delete globalThis[session];
    delete globalThis.__MS_SELECTED_POST;
  }

  function startPicking() {
    selectedPost = null;
    delete globalThis.__MS_SELECTED_POST;
    outline.hidden = true;
    actions.hidden = true;
    pick.hidden = true;
    like.disabled = false;
    status.textContent = 'Bấm vào bài Facebook muốn tương tác. Nhấn Esc để thoát.';
  }

  function postFrom(target) {
    let post = target.closest(articleSelector);
    while (post) {
      const parent = post.parentElement?.closest(articleSelector);
      if (!parent) break;
      post = parent;
    }
    if (!post) {
      const dlgs = [...document.querySelectorAll('[role="dialog"], [aria-modal="true"]')]
        .filter((d) => d.contains(target) && d.querySelector('[aria-label*="Chia sẻ" i], [aria-label*="Share" i], [aria-label*="Bình luận" i], [aria-label*="Comment" i]'));
      if (dlgs.length) post = dlgs[dlgs.length - 1];
    }
    return post;
  }

  function showOutline(post) {
    outline.hidden = !post;
    if (!post) return;
    const { left, top, width, height } = post.getBoundingClientRect();
    Object.assign(outline.style, {
      left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px`,
    });
  }

  function nativeControls(action) {
    const visible = [...selectedPost.querySelectorAll(buttonSelector)].filter((button) => {
      const ownerArticle = button.closest(articleSelector);
      if (ownerArticle && ownerArticle !== selectedPost) return false;
      const parentButton = button.parentElement?.closest(buttonSelector);
      if (parentButton && selectedPost.contains(parentButton)) return false;
      if (button.matches(':disabled, [aria-disabled="true"]')) return false;
      if (button.closest('[hidden], [inert], [aria-hidden="true"]')) return false;
      if (!button.getClientRects().length || getComputedStyle(button).visibility !== 'visible') return false;
      return true;
    });
    const exact = visible.filter((button) => {
      const label = (button.getAttribute('aria-label') || button.innerText || '').trim().replace(/\s+/g, ' ').toLowerCase();
      return labels[action].includes(label);
    });
    if (exact.length) return exact;
    const rule = labelPatterns[action];
    if (!rule) return [];
    return visible.filter((button) => {
      const al = (button.getAttribute('aria-label') || '').trim().replace(/\s+/g, ' ');
      const tx = (button.innerText || '').trim().replace(/\s+/g, ' ');
      const text = al || tx;
      if (!text || rule.bad.test(text)) return false;
      return rule.good.test(text);
    });
  }

  function interact(action, button) {
    if (!selectedPost?.isConnected || selectedPage !== location.href) {
      startPicking();
      status.textContent = 'Bài đã thay đổi. Hãy chọn lại bài đăng.';
      return;
    }

    const controls = nativeControls(action);
    if (action === 'like' && (nativeControls('liked').length ||
        controls.some((control) => control.getAttribute('aria-pressed') === 'true'))) {
      like.disabled = true;
      status.textContent = 'Bài này đã có lượt thích hoặc cảm xúc của bạn.';
      return;
    }

    if (controls.length !== 1) {
      status.textContent = controls.length
        ? `Có nhiều nút ${button.textContent} trong bài. Hãy mở bài riêng rồi thử lại.`
        : `Chưa tìm thấy nút ${button.textContent} trong bài đã chọn.`;
      return;
    }

    if (action === 'like') {
      like.disabled = true;
      status.textContent = 'Đã bấm nút Thích của bài.';
    } else {
      close();
    }
    controls[0].click();
  }

  panel.addEventListener('click', (event) => {
    if (!event.isTrusted) return;
    event.stopPropagation();
    const button = event.target.closest('button');
    if (!button) return;
    const { action } = button.dataset;
    if (action === 'close') close();
    else if (action === 'pick') startPicking();
    else if (action === 'copy-id') {
      const ref = extractPostRef(selectedPost);
      const val = ref.postId || ref.url;
      if (!val) {
        status.textContent = 'Chưa đọc được Post ID của bài này (hãy mở bài ở trang riêng).';
      } else {
        navigator.clipboard?.writeText(val).then(
          () => { status.textContent = `Đã copy Post ID sạch: ${val}`; },
          () => { status.textContent = `Post ID sạch: ${val}`; }
        );
      }
    }
    else interact(action, button);
  });

  document.addEventListener('click', (event) => {
    if (!event.isTrusted || selectedPost || event.target === host || !(event.target instanceof Element)) return;
    const post = postFrom(event.target);
    if (!post) return;

    event.preventDefault();
    event.stopImmediatePropagation();
    selectedPost = post;
    selectedPage = location.href;
    const ref = extractPostRef(post);
    globalThis.__MS_SELECTED_POST = (ref.postId || ref.url) ? { ...ref, at: Date.now() } : null;
    copyId.hidden = !(ref.postId || ref.url);
    status.textContent = ref.postId
      ? `Đã chọn bài (ID: ${ref.postId}). Chọn thao tác bên dưới hoặc dùng thanh nút trên Panel.`
      : 'Đã chọn bài. Chọn thao tác bên dưới.';
    actions.hidden = false;
    pick.hidden = false;
    showOutline(post);
    like.focus();
  }, { capture: true, signal });

  document.addEventListener('pointermove', (event) => {
    if (!selectedPost && event.target instanceof Element) showOutline(postFrom(event.target));
  }, { passive: true, signal });

  document.addEventListener('scroll', () => showOutline(selectedPost?.isConnected ? selectedPost : null), {
    capture: true, passive: true, signal,
  });

  window.addEventListener('resize', () => showOutline(selectedPost?.isConnected ? selectedPost : null), { signal });
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    if (event.target === host || !selectedPost) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
    close();
  }, { capture: true, signal });

  globalThis[session] = close;
  document.documentElement.append(host);
  startPicking();
  return true;
})();
