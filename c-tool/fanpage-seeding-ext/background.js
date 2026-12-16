/* background.js V2.0 — Engine điều phối 1:1 thay thế Zoo Page Marketing + Zoo Nhóm (Chống Die).
 * Hỗ trợ:
 *  - Quản lý & tự động chuyển nhiều Fanpage vệ tinh (cấm đụng Page chính)
 *  - Dẫn hướng Tạo Fanpage mới an toàn (trần cứng 2 Page/ngày/Via)
 *  - Share bài/Reels lên Tường nhiều Page hoặc vào danh sách Group mở (chống spam phối hợp >= 15p)
 *  - Đăng bài hàng loạt vào Group / Tường Page kèm ảnh unique SHA-256 + Spin-text/AI
 *  - Up tin tự động (Auto Bump)
 *  - Seeding CMT thông minh (lọc > 5 CMT, AI đọc bài, tự check 30p)
 *  - Quét khách tương tác (UID, SĐT, Email) từ bình luận bài viết (Read-only)
 */
importScripts('safety.js');

const S = globalThis.FanpageSafety;
const ALARM_QUEUE = 'fp_seeding_queue_tick';
const ALARM_SELF_CHECK = 'fp_seeding_self_check';

let busyRunningStep = false;

async function applyIconBehavior(iconOpenMode) {
  try {
    await chrome.sidePanel.setPanelBehavior({
      openPanelOnActionClick: iconOpenMode === 'sidepanel',
    });
  } catch {}
}

async function openFullPanel(mode = 'tab') {
  const panelUrl = chrome.runtime.getURL('panel.html');
  try {
    const existing = await chrome.tabs.query({ url: [panelUrl, `${panelUrl}*`] });
    if (mode === 'window') {
      const popupWin = await chrome.windows.create({
        url: panelUrl,
        type: 'popup',
        width: 1180,
        height: 800,
        focused: true,
      });
      return { ok: true, windowId: popupWin?.id };
    }
    if (existing && existing.length) {
      const target = existing[0];
      await chrome.tabs.update(target.id, { active: true });
      if (target.windowId && chrome.windows?.update) {
        try { await chrome.windows.update(target.windowId, { focused: true }); } catch {}
      }
      return { ok: true, tabId: target.id, reused: true };
    }
    const created = await chrome.tabs.create({ url: panelUrl, active: true });
    return { ok: true, tabId: created?.id, reused: false };
  } catch (err) {
    return { ok: false, error: err?.message || String(err) };
  }
}

chrome.runtime.onInstalled.addListener(async () => {
  const st = await getState();
  const clean = S.sanitizeSettings(st.settings);
  await applyIconBehavior(clean.iconOpenMode);
  await chrome.storage.local.set({
    settings: clean,
    autoRunning: false,
    statusMessage: 'Sẵn sàng (V2.0 — Bảng điều khiển thay Zoo Page & Zoo Nhóm · 7 lớp chống die đang bật).',
  });
  chrome.alarms.create(ALARM_SELF_CHECK, { periodInMinutes: 10 });
});

chrome.runtime.onStartup.addListener(async () => {
  const st = await getState();
  await applyIconBehavior(st.settings.iconOpenMode);
  await chrome.storage.local.set({ autoRunning: false });
  chrome.alarms.create(ALARM_SELF_CHECK, { periodInMinutes: 10 });
});

if (chrome.action?.onClicked) {
  chrome.action.onClicked.addListener(async (tab) => {
    if (tab?.id && tab?.url && /^https:\/\/(?:www\.|m\.)?facebook\.com/i.test(tab.url)) {
      await patchState({ activeTabId: tab.id });
    }
    await openFullPanel('tab');
  });
}

async function getState() {
  const data = await chrome.storage.local.get([
    'settings',
    'managedPages',
    'managedGroups',
    'taskQueue',
    'mediaStore',
    'pageCreateQueue',
    'history',
    'commentLeads',
    'seenPosts',
    'seenShares',
    'shareUrlLastAt',
    'pageStats',
    'locks',
    'autoRunning',
    'lastIdentity',
    'statusMessage',
    'activeTabId',
  ]);
  return {
    settings: S.sanitizeSettings(data.settings),
    managedPages: Array.isArray(data.managedPages) ? data.managedPages : [],
    managedGroups: Array.isArray(data.managedGroups) ? data.managedGroups : [],
    taskQueue: Array.isArray(data.taskQueue) ? data.taskQueue : [],
    mediaStore: data.mediaStore && typeof data.mediaStore === 'object' ? data.mediaStore : {},
    pageCreateQueue: Array.isArray(data.pageCreateQueue) ? data.pageCreateQueue : [],
    history: Array.isArray(data.history) ? data.history : [],
    commentLeads: Array.isArray(data.commentLeads) ? data.commentLeads : [],
    seenPosts: data.seenPosts && typeof data.seenPosts === 'object' ? data.seenPosts : {},
    seenShares: data.seenShares && typeof data.seenShares === 'object' ? data.seenShares : {},
    shareUrlLastAt: data.shareUrlLastAt && typeof data.shareUrlLastAt === 'object' ? data.shareUrlLastAt : {},
    pageStats: data.pageStats && typeof data.pageStats === 'object' ? data.pageStats : {},
    locks: data.locks && typeof data.locks === 'object' ? data.locks : {},
    autoRunning: Boolean(data.autoRunning),
    lastIdentity: data.lastIdentity || null,
    statusMessage: data.statusMessage || 'Sẵn sàng.',
    activeTabId: data.activeTabId || null,
  };
}

async function patchState(patch) {
  await chrome.storage.local.set(patch);
  try {
    chrome.runtime.sendMessage({ type: 'STATE_UPDATED' }).catch(() => {});
  } catch {}
}

function pageKeyFromName(name) {
  const n = S.normalizeText(name);
  return n || 'unknown_page';
}

function actionTypesForKind(kind) {
  if (kind === 'share') return ['share_feed', 'share_group'];
  if (kind === 'post') return ['group_post'];
  if (kind === 'bump') return ['bump'];
  return ['comment'];
}

function recentTextsByType(history, actionTypes, limit = 60) {
  const expanded = [];
  for (const t of actionTypes || ['comment']) {
    if (t === 'share' || t === 'post' || t === 'bump' || t === 'comment') {
      expanded.push(...actionTypesForKind(t));
    } else {
      expanded.push(t);
    }
  }
  const set = new Set(expanded);
  return (history || [])
    .filter((h) => h && h.text && set.has(h.actionType) && ['sent', 'done', 'live_verified'].includes(h.status))
    .slice(0, limit)
    .map((h) => h.text);
}

async function getActiveFacebookTab(preferredTabId = null) {
  if (preferredTabId) {
    try {
      const t = await chrome.tabs.get(preferredTabId);
      if (t && t.url && /^https:\/\/(?:www\.|m\.)?facebook\.com/i.test(t.url)) return t;
    } catch {}
  }
  const [active] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (active && active.url && /^https:\/\/(?:www\.|m\.)?facebook\.com/i.test(active.url)) return active;
  const fbTabs = await chrome.tabs.query({ url: ['https://www.facebook.com/*', 'https://facebook.com/*'] });
  return fbTabs[0] || null;
}

async function sendToTab(tabId, message, timeoutMs = 65000) {
  async function sendOnce() {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('timeout_content_script')), timeoutMs);
      chrome.tabs.sendMessage(tabId, message, (resp) => {
        clearTimeout(timer);
        if (chrome.runtime.lastError) {
          reject(new Error(chrome.runtime.lastError.message));
          return;
        }
        resolve(resp);
      });
    });
  }
  try {
    return await sendOnce();
  } catch (err) {
    if (/Receiving end does not exist|Could not establish connection/i.test(String(err.message || ''))) {
      await chrome.scripting.executeScript({ target: { tabId }, files: ['content.js'] });
      await new Promise((r) => setTimeout(r, 450));
      return await sendOnce();
    }
    throw err;
  }
}

async function navigateTabAndWait(tabId, url, timeoutMs = 28000) {
  return new Promise((resolve, reject) => {
    let done = false;
    const finish = (ok, err) => {
      if (done) return;
      done = true;
      chrome.tabs.onUpdated.removeListener(onUpdated);
      clearTimeout(timer);
      if (ok) resolve();
      else reject(err || new Error('navigation_timeout'));
    };
    const onUpdated = (updatedId, info) => {
      if (updatedId === tabId && info.status === 'complete') {
        setTimeout(() => finish(true), 2300);
      }
    };
    const timer = setTimeout(() => finish(true), timeoutMs);
    chrome.tabs.onUpdated.addListener(onUpdated);
    chrome.tabs.update(tabId, { url }).catch((e) => finish(false, e));
  });
}

async function triggerCircuitBreaker(pageKey, code, reason) {
  const st = await getState();
  const now = Date.now();
  const locks = Object.assign({}, st.locks);
  locks[pageKey] = {
    code,
    reason,
    lockedAt: now,
    lockedUntil: now + S.HARD_LIMITS.CIRCUIT_BREAKER_LOCK_MS,
  };
  await chrome.alarms.clear(ALARM_QUEUE);
  await patchState({
    locks,
    autoRunning: false,
    statusMessage: `🛑 CẦU DAO NGẮT KHẨN CẤP (${pageKey}): ${reason} — Đã khóa an toàn 24h!`,
  });
}

async function ensureTargetPageActive(tabId, targetPage, settings) {
  let idResp = await sendToTab(tabId, { type: 'DETECT_IDENTITY' }, 15000);
  if (idResp?.risk) return { ok: false, risk: idResp.risk, identity: idResp };
  if (!targetPage || !targetPage.pageUrl) {
    return { ok: true, identity: idResp };
  }
  const prot = S.isProtectedPageName(targetPage.name, settings);
  if (prot.protected) {
    return { ok: false, error: `CHẶN AN TOÀN: "${targetPage.name}" thuộc danh sách Fanpage chính cần bảo vệ!` };
  }
  const curNorm = S.normalizeText(idResp?.name);
  const tgtNorm = S.normalizeText(targetPage.name);
  if (idResp?.isPageProfile && tgtNorm && (curNorm === tgtNorm || curNorm.includes(tgtNorm) || tgtNorm.includes(curNorm))) {
    return { ok: true, identity: idResp };
  }

  // Mở URL Fanpage đích và bấm "Chuyển ngay"
  await patchState({ statusMessage: `🔄 Đang chuyển sang Fanpage "${targetPage.name}"...` });
  await navigateTabAndWait(tabId, targetPage.pageUrl);
  const sw = await sendToTab(tabId, { type: 'SWITCH_TO_CURRENT_PAGE' }, 20000);
  if (sw?.risk) return { ok: false, risk: sw.risk, identity: idResp };
  if (!sw?.ok) return { ok: false, error: sw?.reason || `Không chuyển được sang Fanpage "${targetPage.name}".` };

  await new Promise((r) => setTimeout(r, 2800));
  idResp = await sendToTab(tabId, { type: 'DETECT_IDENTITY' }, 15000);
  await patchState({ lastIdentity: idResp });
  if (idResp?.risk) return { ok: false, risk: idResp.risk, identity: idResp };
  return { ok: true, identity: idResp };
}

/* ==================== AI & SPINTAX ENGINE ==================== */

async function generateFromSpintax(templates, kind, settings, history) {
  const recent = recentTextsByType(history, actionTypesForKind(kind), 60);
  const list = (templates || []).map((t) => String(t || '').trim()).filter((t) => t.length >= 8);
  if (!list.length) return { ok: false, error: 'Chưa có mẫu Spin-text.' };
  for (let i = 0; i < 25; i++) {
    const raw = list[Math.floor(Math.random() * list.length)];
    const cand = S.expandSpintax(raw, Math.random, { preserveNewlines: kind === 'post' });
    const chk = S.validateCommentText(cand, settings, recent, { kind });
    if (chk.ok) return { ok: true, text: chk.text, provider: 'spintax' };
  }
  return { ok: false, error: 'Các biến thể Spin-text đều trùng với nội dung gần đây — hãy thêm mẫu mới!' };
}

async function callAiModel(systemPrompt, userPrompt, settings) {
  const s = S.sanitizeSettings(settings);
  if (s.aiProvider === 'gemini') {
    if (!s.aiApiKey) throw new Error('Thiếu Gemini API Key.');
    const model = s.aiModel || 'gemini-2.5-flash';
    const url = `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(model)}:generateContent?key=${encodeURIComponent(s.aiApiKey)}`;
    const resp = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        systemInstruction: { parts: [{ text: systemPrompt }] },
        contents: [{ role: 'user', parts: [{ text: userPrompt }] }],
        generationConfig: { temperature: 0.85, maxOutputTokens: 280 },
      }),
    });
    if (!resp.ok) throw new Error(`Gemini HTTP ${resp.status}`);
    const data = await resp.json();
    return data?.candidates?.[0]?.content?.parts?.[0]?.text || '';
  }
  const endpoint =
    s.aiProvider === 'ai_pool'
      ? (s.aiEndpoint || 'http://127.0.0.1:18720/v1/chat/completions')
      : (s.aiEndpoint || 'https://api.openai.com/v1/chat/completions');
  const headers = { 'Content-Type': 'application/json' };
  if (s.aiApiKey) headers.Authorization = `Bearer ${s.aiApiKey}`;
  const resp = await fetch(endpoint, {
    method: 'POST',
    headers,
    body: JSON.stringify({
      model: s.aiModel || 'gemini-3.5-flash-lite',
      temperature: 0.85,
      max_tokens: 280,
      messages: [
        { role: 'system', content: systemPrompt },
        { role: 'user', content: userPrompt },
      ],
    }),
  });
  if (!resp.ok) throw new Error(`AI HTTP ${resp.status}`);
  const data = await resp.json();
  return data?.choices?.[0]?.message?.content || '';
}

async function generateTextForTask(task, settings, history) {
  const s = S.sanitizeSettings(settings);
  const kind = task.actionType === 'share_feed' || task.actionType === 'share_group'
    ? 'share'
    : task.actionType === 'group_post'
    ? 'post'
    : task.actionType === 'bump'
    ? 'bump'
    : 'comment';

  // Nếu task đã có mẫu template chứa {a|b} và không yêu cầu AI viết lại -> bung spintax trước
  if (task.templateText && (!task.useAiRewrite || s.aiProvider === 'spintax')) {
    const sp = await generateFromSpintax([task.templateText], kind, s, history);
    if (sp.ok) return sp;
    // Nếu không có ngoặc spin, dùng trực tiếp sau khi validate
    const direct = S.validateCommentText(task.templateText, s, recentTextsByType(history, [kind], 60), { kind });
    if (direct.ok) return { ok: true, text: direct.text, provider: 'manual' };
    return { ok: false, error: direct.reason };
  }

  if (s.aiProvider === 'spintax') {
    const tpls =
      kind === 'share'
        ? s.shareCaptionTemplates
        : kind === 'bump'
        ? s.bumpTemplates
        : s.spintaxTemplates;
    return generateFromSpintax(tpls, kind, s, history);
  }

  const recent = recentTextsByType(history, [kind], 10);
  let systemPrompt = '';
  let userPrompt = '';

  if (kind === 'comment') {
    systemPrompt = [
      'Bạn là quản trị viên một Fanpage chia sẻ kinh nghiệm thực tế trên Facebook.',
      `Phong cách Fanpage: ${s.pagePersona}`,
      'QUY TẮC CHỐNG SPAM BẮT BUỘC:',
      '1. Viết ĐÚNG 1–2 câu tiếng Việt tự nhiên, chân thành, bám sát nội dung bài viết (40–180 ký tự).',
      '2. TUYỆT ĐỐI KHÔNG nhắc tên thương hiệu, KHÔNG link, KHÔNG SĐT, KHÔNG kêu gọi inbox/ib/liên hệ, KHÔNG hashtag hay emoji spam.',
      '3. KHÔNG lặp lại câu chữ của các bình luận gần đây.',
      '4. Chỉ trả về văn bản bình luận thuần, không dấu ngoặc kép.',
    ].join('\n');
    userPrompt = [
      `Tác giả: ${task.author || 'Thành viên'}`,
      `Nội dung bài:\n${String(task.snippet || '').slice(0, 500)}`,
      recent.length ? `\nCác bình luận gần đây (CẤM LẶP):\n- ${recent.join('\n- ')}` : '',
    ].join('\n');
  } else if (kind === 'share') {
    systemPrompt = [
      'Viết 1 câu caption chia sẻ bài viết/Reels tự nhiên lên Fanpage hoặc Group Facebook.',
      `Phong cách: ${s.pagePersona}`,
      'Ngắn gọn 1–2 câu (30–160 ký tự), tự nhiên như người thật lưu lại thông tin hay, KHÔNG link, KHÔNG spam, KHÔNG trùng các caption trước.',
    ].join('\n');
    userPrompt = [
      `Gợi ý nội dung gốc: ${task.templateText || task.snippet || task.postUrl}`,
      `Đích chia sẻ: ${task.targetLabel || 'Tường Fanpage'}`,
      recent.length ? `\nCaption đã dùng (CẤM TRÙNG):\n- ${recent.join('\n- ')}` : '',
    ].join('\n');
  } else if (kind === 'post') {
    systemPrompt = [
      'Viết lại bài đăng Facebook thành 1 phiên bản mới hoàn toàn khác câu chữ nhưng giữ nguyên ý chính để tránh Facebook đánh dấu trùng lặp bài giữa nhiều nhóm/Fanpage.',
      'Giữ giọng tự nhiên, dễ đọc, có xuống dòng thoáng. Chỉ trả về nội dung bài viết mới.',
    ].join('\n');
    userPrompt = [
      `Bài gốc:\n${task.templateText || ''}`,
      `Nơi đăng: ${task.targetLabel || 'Nhóm Facebook'}`,
      recent.length ? `\nCác bản đã đăng (viết khác cấu trúc đi):\n- ${recent.slice(0, 4).map((x) => x.slice(0, 120)).join('\n- ')}` : '',
    ].join('\n');
  } else {
    systemPrompt = 'Viết 1 câu bình luận up tin tự nhiên, lịch sự (25–120 ký tự), không spam, không trùng câu cũ.';
    userPrompt = `Mẫu tham khảo: ${task.templateText || 'Đẩy bài lên cho anh chị cần'}\nĐã dùng:\n- ${recent.join('\n- ')}`;
  }

  try {
    const raw = await callAiModel(systemPrompt, userPrompt, s);
    const cleaned = String(raw || '').replace(/^["'“”\s]+|["'“”\s]+$/g, '').trim();
    const chk = S.validateCommentText(cleaned, s, recentTextsByType(history, [kind], 60), { kind });
    if (chk.ok) return { ok: true, text: chk.text, provider: s.aiProvider };
    // Nếu AI viết chưa đạt chuẩn, thử fallback Spintax
    const fallbackTpls =
      task.templateText ? [task.templateText] : kind === 'share' ? s.shareCaptionTemplates : kind === 'bump' ? s.bumpTemplates : s.spintaxTemplates;
    const sp = await generateFromSpintax(fallbackTpls, kind, s, history);
    if (sp.ok) return { ok: true, text: sp.text, provider: 'spintax_fallback' };
    return { ok: false, error: `AI tạo nội dung chưa đạt chuẩn an toàn: ${chk.reason}` };
  } catch (err) {
    const fallbackTpls =
      task.templateText ? [task.templateText] : kind === 'share' ? s.shareCaptionTemplates : kind === 'bump' ? s.bumpTemplates : s.spintaxTemplates;
    const sp = await generateFromSpintax(fallbackTpls, kind, s, history);
    if (sp.ok) return { ok: true, text: sp.text, provider: `spintax_fallback (${err.message})` };
    return { ok: false, error: `Lỗi AI (${err.message}).` };
  }
}

/* ==================== GHI NHẬN KẾT QUẢ & LỊCH ==================== */

function statKindForTask(actionType) {
  if (actionType === 'share_feed' || actionType === 'share_group') return 'share';
  if (actionType === 'group_post') return 'post';
  if (actionType === 'bump') return 'bump';
  if (actionType === 'create_page') return 'create_page';
  return 'comment';
}

async function recordTaskOutcome(pageKey, pageName, task, textUsed, status, note) {
  const st = await getState();
  const now = Date.now();
  const statKind = statKindForTask(task.actionType);
  const history = [...st.history];
  const seenPosts = Object.assign({}, st.seenPosts);
  const seenShares = Object.assign({}, st.seenShares);
  const shareUrlLastAt = Object.assign({}, st.shareUrlLastAt);
  const pageStats = Object.assign({}, st.pageStats);
  const ps = Object.assign(
    { timestamps: [], timestampsByType: {}, nextAllowedAt: 0, consecutiveErrors: 0, lostStreak: 0 },
    pageStats[pageKey]
  );
  ps.timestampsByType = Object.assign({}, ps.timestampsByType);

  const postId = task.postId || S.extractPostId(task.postUrl || task.targetUrl || '');
  const entry = {
    id: `h_${now}_${Math.random().toString(36).slice(2, 7)}`,
    ts: now,
    actionType: task.actionType,
    pageKey,
    pageName: pageName || pageKey,
    targetLabel: task.targetLabel || '',
    postUrl: task.postUrl || task.targetUrl || '',
    postId,
    author: task.author || '',
    commentCount: typeof task.commentCount === 'number' ? task.commentCount : -1,
    text: textUsed || '',
    status, // 'sent' | 'failed' | 'skipped'
    note: note || '',
    selfCheckStatus:
      task.actionType === 'comment' && status === 'sent' && st.settings.enableSelfCheck30m
        ? 'pending_30m'
        : 'not_needed',
    selfCheckAt: 0,
  };
  history.unshift(entry);
  if (history.length > 600) history.length = 600;

  if (status === 'sent' || status === 'skipped') {
    if (task.actionType === 'comment' && postId) seenPosts[postId] = now;
    if ((task.actionType === 'share_feed' || task.actionType === 'share_group') && task.dedupKey) {
      seenShares[task.dedupKey] = now;
    }
  }

  if (status === 'sent') {
    const todayKey = S.getDayKey(now);
    ps.timestamps = [...(ps.timestamps || []).filter((t) => S.getDayKey(t) === todayKey), now];
    const prevKindTs = Array.isArray(ps.timestampsByType[statKind])
      ? ps.timestampsByType[statKind].filter((t) => S.getDayKey(t) === todayKey)
      : [];
    ps.timestampsByType[statKind] = [...prevKindTs, now];
    ps.nextAllowedAt = now + S.computeNextGapMs(st.settings);
    ps.consecutiveErrors = 0;
    if (statKind === 'share' && postId) {
      shareUrlLastAt[postId] = now;
    }
  } else if (status === 'failed') {
    ps.consecutiveErrors = (ps.consecutiveErrors || 0) + 1;
    if (ps.consecutiveErrors >= 2) {
      ps.nextAllowedAt = Math.max(ps.nextAllowedAt || 0, now + S.HARD_LIMITS.CONSECUTIVE_ERR_COOLDOWN_MS);
    }
  }
  pageStats[pageKey] = ps;

  const taskQueue = st.taskQueue.map((q) =>
    q.id === task.id
      ? Object.assign({}, q, { status: status === 'sent' ? 'done' : status, draftText: textUsed || q.draftText, note })
      : q
  );

  await patchState({ history, seenPosts, seenShares, shareUrlLastAt, pageStats, taskQueue });
  return entry;
}

async function scheduleNextAutoTick(delayMs) {
  await chrome.alarms.clear(ALARM_QUEUE);
  chrome.alarms.create(ALARM_QUEUE, { delayInMinutes: Math.max(0.4, delayMs / 60000) });
}

/* ==================== THỰC THI 1 TÁC VỤ BẤT KỲ (AUTO HOẶC BÁN TỰ ĐỘNG) ==================== */

async function executeSingleTask(task, { submit, overrideText = '', shouldLike = null }) {
  const st = await getState();
  const settings = st.settings;
  const tab = await getActiveFacebookTab(st.activeTabId);
  if (!tab) return { ok: false, error: 'Chưa mở tab facebook.com.' };

  // 1. Chuyển đúng Fanpage đích nếu task chỉ định targetPage
  const swRes = await ensureTargetPageActive(tab.id, task.targetPage, settings);
  if (swRes.risk) {
    await triggerCircuitBreaker(pageKeyFromName(swRes.identity?.name), swRes.risk.code, `Cảnh báo FB: ${swRes.risk.matched}`);
    return { ok: false, circuitBroken: true, error: `Cầu dao ngắt khẩn cấp: ${swRes.risk.matched}` };
  }
  if (!swRes.ok) return { ok: false, error: swRes.error };

  const identity = swRes.identity;
  const idGuard = S.checkIdentityGuard(identity, settings);
  if (!idGuard.ok) return { ok: false, error: idGuard.reason };

  const pageKey = pageKeyFromName(identity.name);
  const statKind = statKindForTask(task.actionType);
  const postId = task.postId || S.extractPostId(task.postUrl || '');
  const disp = S.canDispatchAction(statKind, pageKey, st.pageStats[pageKey], st.locks[pageKey], settings, Date.now(), {
    lastSameUrlShareAt: statKind === 'share' && postId ? st.shareUrlLastAt[postId] : 0,
  });
  if (!disp.ok) return { ok: false, waitMs: disp.waitMs, waitCode: disp.code, error: disp.reason };

  const readSecs = submit
    ? Math.round(settings.readMinSecs + Math.random() * Math.max(4, settings.readMaxSecs - settings.readMinSecs))
    : 3;

  // 2. Mở URL đích & kiểm tra riêng theo loại tác vụ (đọc lại URL hiện tại sau khi chuyển Page!)
  const destUrl = task.actionType === 'group_post' ? task.targetUrl : task.postUrl;
  let currentTabUrl = identity?.url || tab.url || '';
  try {
    const freshTab = await chrome.tabs.get(tab.id);
    if (freshTab?.url) currentTabUrl = freshTab.url;
  } catch {}
  if (S.normalizePostUrl(currentTabUrl) !== S.normalizePostUrl(destUrl)) {
    await patchState({ statusMessage: `🌐 Đang mở đích (${task.actionType}) bằng "${identity.name}"...` });
    await navigateTabAndWait(tab.id, destUrl);
  }

  let liveTask = Object.assign({}, task);
  if (task.actionType === 'comment') {
    const ins = await sendToTab(tab.id, { type: 'INSPECT_CURRENT_POST' }, 20000);
    if (ins?.risk) {
      await triggerCircuitBreaker(pageKey, ins.risk.code, `Cảnh báo FB: ${ins.risk.matched}`);
      return { ok: false, circuitBroken: true, error: ins.risk.matched };
    }
    if (!ins?.ok) {
      await recordTaskOutcome(pageKey, identity.name, liveTask, '', 'skipped', ins?.reason || 'Bài không khả dụng');
      return { ok: false, skipped: true, error: ins?.reason || 'Bài không khả dụng' };
    }
    liveTask.snippet = ins.snippet || liveTask.snippet;
    liveTask.author = ins.author || liveTask.author;
    liveTask.commentCount = typeof ins.commentCount === 'number' ? ins.commentCount : liveTask.commentCount;

    const elig = S.checkPostEligibility(liveTask, settings, st.seenPosts);
    if (!elig.ok) {
      await recordTaskOutcome(pageKey, identity.name, liveTask, '', 'skipped', elig.reason);
      return { ok: false, skipped: true, error: elig.reason };
    }
  }

  // 3. Sinh hoặc kiểm định văn bản
  let finalText = String(overrideText || liveTask.draftText || '').trim();
  const textKind = statKind === 'share' ? 'share' : statKind === 'post' ? 'post' : statKind === 'bump' ? 'bump' : 'comment';
  if (finalText) {
    const v = S.validateCommentText(finalText, settings, recentTextsByType(st.history, [textKind], 60), { kind: textKind });
    if (!v.ok) {
      if (overrideText) return { ok: false, error: v.reason };
      finalText = '';
    } else {
      finalText = v.text;
    }
  }
  if (!finalText) {
    const gen = await generateTextForTask(liveTask, settings, st.history);
    if (!gen.ok) {
      if (submit) await recordTaskOutcome(pageKey, identity.name, liveTask, '', 'failed', gen.error);
      return { ok: false, error: gen.error };
    }
    finalText = gen.text;
  }

  // 4. Thực thi trên DOM Facebook (lấy ảnh từ mediaStore chung để không nhân bản tốn dung lượng storage!)
  const resolvedImages = (liveTask.mediaSetId && st.mediaStore[liveTask.mediaSetId])
    ? st.mediaStore[liveTask.mediaSetId]
    : (liveTask.images || []);
  let execRes = null;
  if (task.actionType === 'comment' || task.actionType === 'bump') {
    const doLike = shouldLike !== null ? Boolean(shouldLike) : (task.actionType === 'comment' && Math.random() < settings.likeProbability);
    execRes = await sendToTab(
      tab.id,
      {
        type: 'EXECUTE_COMMENT',
        payload: {
          comment: finalText,
          submit,
          readSecs,
          shouldLike: doLike,
          minPostComments: task.actionType === 'comment' ? settings.minPostComments : 0,
          images: resolvedImages,
        },
      },
      (readSecs + 45) * 1000
    );
  } else if (task.actionType === 'share_feed' || task.actionType === 'share_group') {
    execRes = await sendToTab(
      tab.id,
      {
        type: 'EXECUTE_SHARE',
        payload: {
          target: task.actionType === 'share_group' ? 'group' : 'feed',
          groupName: task.targetGroupName || '',
          caption: finalText,
          submit,
          readSecs,
        },
      },
      (readSecs + 50) * 1000
    );
  } else if (task.actionType === 'group_post') {
    execRes = await sendToTab(
      tab.id,
      {
        type: 'EXECUTE_GROUP_POST',
        payload: {
          content: finalText,
          images: resolvedImages,
          submit,
          readSecs,
        },
      },
      (readSecs + 55) * 1000
    );
  }

  if (execRes?.risk) {
    await triggerCircuitBreaker(pageKey, execRes.risk.code, `Cảnh báo FB sau thao tác: ${execRes.risk.matched}`);
    return { ok: false, circuitBroken: true, error: execRes.risk.matched };
  }

  if (execRes?.ok) {
    if (execRes.publishedUrl) {
      liveTask.postUrl = execRes.publishedUrl;
      liveTask.postId = S.extractPostId(execRes.publishedUrl);
    }
    if (submit) {
      await recordTaskOutcome(pageKey, identity.name, liveTask, finalText, 'sent', execRes.note || 'Hoàn thành');
    } else {
      await patchState({ statusMessage: `📝 ${execRes.note}` });
    }
    return { ok: true, submitted: submit, pageKey, pageName: identity.name, note: execRes.note, text: finalText };
  }

  if (execRes?.skipped) {
    await recordTaskOutcome(pageKey, identity.name, liveTask, finalText, 'skipped', execRes.reason || 'Bỏ qua an toàn');
    return { ok: false, skipped: true, error: execRes.reason };
  }

  await recordTaskOutcome(pageKey, identity.name, liveTask, finalText, 'failed', execRes?.reason || 'Không thao tác được');
  return { ok: false, error: execRes?.reason || 'Không thao tác được.' };
}

function pickNextDispatchableTask(st, nowMs) {
  const pending = (st.taskQueue || []).filter((q) => q.status === 'pending' || q.status === 'drafted');
  if (!pending.length) return { task: null, earliestWait: null };
  let earliestWait = null;
  for (const q of pending) {
    const pKey = q.targetPage?.name ? pageKeyFromName(q.targetPage.name) : pageKeyFromName(st.lastIdentity?.name);
    const kind = statKindForTask(q.actionType);
    const postId = q.postId || S.extractPostId(q.postUrl || '');
    const chk = S.canDispatchAction(kind, pKey, st.pageStats[pKey], st.locks[pKey], st.settings, nowMs, {
      lastSameUrlShareAt: kind === 'share' && postId ? st.shareUrlLastAt[postId] : 0,
    });
    if (chk.ok) return { task: q, earliestWait: null };
    if (!earliestWait || (chk.waitMs > 0 && chk.waitMs < earliestWait.waitMs)) {
      earliestWait = { waitMs: chk.waitMs, code: chk.code, reason: chk.reason };
    }
  }
  return { task: null, earliestWait };
}

function pruneUnusedMedia(taskQueue, mediaStore) {
  const activeIds = new Set((taskQueue || []).filter((q) => q.status !== 'done' && q.mediaSetId).map((q) => q.mediaSetId));
  const out = {};
  for (const [k, v] of Object.entries(mediaStore || {})) {
    if (activeIds.has(k)) out[k] = v;
  }
  return out;
}

async function runOneAutoQueueStep() {
  if (busyRunningStep) return;
  busyRunningStep = true;
  try {
    const st = await getState();
    if (!st.autoRunning) return;

    const pendingAll = st.taskQueue.filter((q) => q.status === 'pending' || q.status === 'drafted');
    if (!pendingAll.length) {
      await patchState({ autoRunning: false, statusMessage: '✅ Đã hoàn thành toàn bộ hàng đợi chiến dịch!' });
      return;
    }

    const picked = pickNextDispatchableTask(st, Date.now());
    if (!picked.task) {
      const w = picked.earliestWait || { waitMs: 60000, code: 'waiting', reason: 'Đang chờ giãn nhịp an toàn.' };
      await patchState({ statusMessage: `⏳ ${w.reason}` });
      if (w.code === 'circuit_breaker_locked' || w.code === 'daily_cap_reached') {
        await patchState({ autoRunning: false });
        return;
      }
      await scheduleNextAutoTick(Math.min((w.waitMs || 60000) + 5000, 20 * 60 * 1000));
      return;
    }

    const nextTask = picked.task;
    const res = await executeSingleTask(nextTask, { submit: true });
    if (res.circuitBroken) return;

    if (res.ok) {
      const stAfter = await getState();
      const cleanedMedia = pruneUnusedMedia(stAfter.taskQueue, stAfter.mediaStore);
      const pendingLeft = stAfter.taskQueue.filter((q) => q.status === 'pending' || q.status === 'drafted');
      if (!pendingLeft.length) {
        await chrome.alarms.clear(ALARM_QUEUE);
        await patchState({
          mediaStore: cleanedMedia,
          autoRunning: false,
          statusMessage: `✅ Hoàn tất [${nextTask.actionType}] · Đã xong toàn bộ hàng đợi chiến dịch!`,
        });
        return;
      }
      const nextPick = pickNextDispatchableTask(stAfter, Date.now());
      const interPageGapMs = Math.round(65000 + Math.random() * 45000); // Giãn nhịp Via 65–110s giữa 2 Page khác nhau
      const fallbackNext = stAfter.pageStats[res.pageKey]?.nextAllowedAt
        ? Math.max(60000, stAfter.pageStats[res.pageKey].nextAllowedAt - Date.now())
        : 210000;
      const waitMs = nextPick.task
        ? interPageGapMs
        : Math.max(60000, nextPick.earliestWait?.waitMs || fallbackNext);
      await patchState({
        mediaStore: cleanedMedia,
        statusMessage: `✅ [${nextTask.actionType}] ${res.note} · còn ${pendingLeft.length} lệnh · nhịp kế sau ~${Math.max(1, Math.ceil(waitMs / 60000))} phút.`,
      });
      if (stAfter.autoRunning) await scheduleNextAutoTick(waitMs);
    } else if (res.waitMs) {
      await patchState({ statusMessage: `⏳ ${res.error}` });
      await scheduleNextAutoTick(Math.min(res.waitMs + 5000, 20 * 60 * 1000));
    } else if (res.skipped) {
      await patchState({ statusMessage: `⏭️ Bỏ qua: ${res.error}` });
      await scheduleNextAutoTick(20000);
    } else {
      const stFail = await getState();
      await patchState({ statusMessage: `⚠️ ${res.error}` });
      if (stFail.autoRunning) await scheduleNextAutoTick(90000);
    }
  } catch (err) {
    await patchState({ statusMessage: `⚠️ Lỗi luồng tự động: ${err.message}` });
    await scheduleNextAutoTick(120000);
  } finally {
    busyRunningStep = false;
  }
}

async function runDueSelfChecks(options = {}) {
  const manual = Boolean(options.manual);
  if (busyRunningStep) {
    if (manual) await patchState({ statusMessage: '⏳ Hệ thống đang chạy tác vụ khác, thử lại sau vài giây.' });
    return { ok: false, checked: 0 };
  }
  const st = await getState();
  if (!st.settings.enableSelfCheck30m && !manual) return { ok: true, checked: 0 };
  const now = Date.now();
  const due = st.history.filter(
    (h) => h.actionType === 'comment' && h.status === 'sent' && h.selfCheckStatus === 'pending_30m' && now - h.ts >= S.HARD_LIMITS.SELF_CHECK_DELAY_MS
  );
  if (!due.length) {
    if (manual) await patchState({ statusMessage: 'ℹ️ Chưa có bình luận nào đủ 30 phút để kiểm tra.' });
    return { ok: true, checked: 0 };
  }

  const tab = await getActiveFacebookTab(st.activeTabId);
  if (!tab) {
    if (manual) await patchState({ statusMessage: '⚠️ Hãy mở tab facebook.com trước khi chạy Check 30p.' });
    return { ok: false, checked: 0 };
  }
  busyRunningStep = true;
  try {
    const idResp = await sendToTab(tab.id, { type: 'DETECT_IDENTITY' }, 15000);
    if (!idResp?.loggedIn || idResp?.risk) return { ok: false, checked: 0 };
    const curKey = pageKeyFromName(idResp.name);
    const mineDue = due.filter((h) => h.pageKey === curKey).slice(0, 3);
    if (!mineDue.length) {
      if (manual) {
        await patchState({
          statusMessage: `ℹ️ Có ${due.length} CMT đủ 30p nhưng thuộc Page khác (đang mở "${idResp.name}"). Chuyển đúng Page để check.`,
        });
      }
      return { ok: true, checked: 0 };
    }

    const history = [...st.history];
    const pageStats = Object.assign({}, st.pageStats);
    const ps = Object.assign({ timestamps: [], timestampsByType: {}, nextAllowedAt: 0, consecutiveErrors: 0, lostStreak: 0 }, pageStats[curKey]);
    let passCnt = 0;
    let lostCnt = 0;

    for (const item of mineDue) {
      await navigateTabAndWait(tab.id, item.postUrl);
      const chk = await sendToTab(
        tab.id,
        { type: 'CHECK_COMMENT_ALIVE', payload: { authorName: item.pageName, expectedComment: item.text } },
        25000
      );
      if (chk?.risk) {
        await triggerCircuitBreaker(curKey, chk.risk.code, `Cảnh báo FB khi check 30p: ${chk.risk.matched}`);
        return { ok: false, checked: passCnt + lostCnt };
      }
      const idx = history.findIndex((h) => h.id === item.id);
      if (idx !== -1) {
        history[idx] = Object.assign({}, history[idx], {
          selfCheckStatus: chk?.status || 'not_found',
          selfCheckAt: Date.now(),
          note: chk?.label || history[idx].note,
        });
      }
      if (chk?.status === 'live_verified') {
        ps.lostStreak = 0;
        passCnt += 1;
      } else if (chk?.status === 'not_found') {
        ps.lostStreak = (ps.lostStreak || 0) + 1;
        lostCnt += 1;
      }
    }
    pageStats[curKey] = ps;
    const patch = { history, pageStats };
    if (ps.lostStreak >= S.HARD_LIMITS.SELF_CHECK_MAX_LOST_STREAK) {
      patch.autoRunning = false;
      patch.statusMessage = `⚠️ CẢNH BÁO: ${ps.lostStreak} bình luận liên tiếp bị ẩn/mất sau 30p trên "${idResp.name}" → Tự dừng Auto bảo vệ Page!`;
      await chrome.alarms.clear(ALARM_QUEUE);
    } else if (manual) {
      patch.statusMessage = `🔍 Check 30p xong (${mineDue.length} bài): ${passCnt} Pass · ${lostCnt} Mất.`;
    }
    await patchState(patch);
    return { ok: true, checked: mineDue.length, passCnt, lostCnt };
  } catch {
    return { ok: false, checked: 0 };
  } finally {
    busyRunningStep = false;
  }
}

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === ALARM_QUEUE) runOneAutoQueueStep();
  else if (alarm.name === ALARM_SELF_CHECK) runDueSelfChecks();
});

/* ==================== MESSAGE HANDLERS (SIDEPANEL <-> BACKGROUND) ==================== */

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    try {
      const st = await getState();
      switch (msg?.type) {
        case 'GET_STATE': {
          sendResponse({ ok: true, state: st, limits: S.HARD_LIMITS });
          return;
        }
        case 'SAVE_SETTINGS': {
          const clean = S.sanitizeSettings(Object.assign({}, st.settings, msg.settings || {}));
          await applyIconBehavior(clean.iconOpenMode);
          // Re-check protected flags on managedPages
          const managedPages = st.managedPages.map((p) => {
            const prot = S.isProtectedPageName(p.name, clean).protected;
            return Object.assign({}, p, { isProtected: prot, selected: prot ? false : Boolean(p.selected) });
          });
          await patchState({ settings: clean, managedPages, statusMessage: '💾 Đã lưu cấu hình an toàn.' });
          sendResponse({ ok: true, settings: clean });
          return;
        }
        case 'OPEN_FULL_PANEL': {
          const r = await openFullPanel(msg.mode === 'window' ? 'window' : 'tab');
          sendResponse(r);
          return;
        }
        case 'LIST_FB_TABS': {
          const fbTabs = await chrome.tabs.query({
            url: ['https://www.facebook.com/*', 'https://facebook.com/*', 'https://m.facebook.com/*'],
          });
          sendResponse({
            ok: true,
            activeTabId: st.activeTabId,
            tabs: (fbTabs || []).map((t) => ({
              id: t.id,
              title: t.title || t.url || 'Facebook',
              url: t.url || '',
              windowId: t.windowId,
            })),
          });
          return;
        }
        case 'SELECT_FB_TAB': {
          const tabId = Number(msg.tabId || 0);
          if (!tabId) { sendResponse({ ok: false, error: 'Chưa chọn tab Facebook.' }); return; }
          try {
            const t = await chrome.tabs.get(tabId);
            if (!t || !/^https:\/\/(?:www\.|m\.)?facebook\.com/i.test(t.url || '')) {
              sendResponse({ ok: false, error: 'Tab đã chọn không phải facebook.com.' });
              return;
            }
            if (msg.focus) {
              await chrome.tabs.update(tabId, { active: true });
              if (t.windowId && chrome.windows?.update) {
                try { await chrome.windows.update(t.windowId, { focused: true }); } catch {}
              }
            }
            const idResp = await sendToTab(tabId, { type: 'DETECT_IDENTITY' }, 12000).catch(() => null);
            await patchState({ activeTabId: tabId, ...(idResp ? { lastIdentity: idResp } : {}) });
            sendResponse({ ok: true, tabId, identity: idResp });
          } catch {
            sendResponse({ ok: false, error: 'Tab Facebook này đã đóng.' });
          }
          return;
        }
        case 'REFRESH_IDENTITY': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Chưa mở tab facebook.com.' }); return; }
          const idResp = await sendToTab(tab.id, { type: 'DETECT_IDENTITY' }, 12000);
          await patchState({ lastIdentity: idResp, activeTabId: tab.id });
          sendResponse({ ok: true, identity: idResp, guard: S.checkIdentityGuard(idResp, st.settings) });
          return;
        }

        /* --- MODULE 1: QUẢN LÝ & CHUYỂN NHIỀU FANPAGE + TẠO PAGE --- */
        case 'SCAN_MY_PAGES': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Hãy mở facebook.com trước khi quét Fanpage.' }); return; }
          await patchState({ statusMessage: '🔎 Đang mở danh sách Trang bạn quản trị...' });
          await navigateTabAndWait(tab.id, 'https://www.facebook.com/pages/?category=your_pages');
          const res = await sendToTab(tab.id, { type: 'SCAN_MANAGED_PAGES' }, 20000);
          if (res?.risk) {
            await triggerCircuitBreaker('via_pages', res.risk.code, res.risk.matched);
            sendResponse({ ok: false, error: `Cầu dao ngắt: ${res.risk.matched}` });
            return;
          }
          const byUrl = new Map(st.managedPages.map((p) => [p.pageUrl, p]));
          let added = 0;
          for (const p of res?.pages || []) {
            const prot = S.isProtectedPageName(p.name, st.settings).protected;
            if (!byUrl.has(p.pageUrl)) {
              byUrl.set(p.pageUrl, {
                pageId: p.pageId,
                name: p.name,
                pageUrl: p.pageUrl,
                isProtected: prot,
                selected: !prot,
                addedAt: Date.now(),
              });
              added += 1;
            } else {
              const ex = byUrl.get(p.pageUrl);
              byUrl.set(p.pageUrl, Object.assign({}, ex, { name: p.name, isProtected: prot, selected: prot ? false : ex.selected }));
            }
          }
          const managedPages = [...byUrl.values()];
          await patchState({
            managedPages,
            activeTabId: tab.id,
            statusMessage: `✅ Quét thấy ${(res?.pages || []).length} Fanpage · thêm mới ${added} Page (đã tự khóa Page chính).`,
          });
          sendResponse({ ok: true, total: managedPages.length, added });
          return;
        }
        case 'ADD_MANUAL_PAGES': {
          const lines = String(msg.text || '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
          const byUrl = new Map(st.managedPages.map((p) => [p.pageUrl, p]));
          let added = 0;
          for (const line of lines) {
            const parts = line.split('|').map((x) => x.trim());
            const rawUrl = parts.length >= 2 ? parts[1] : parts[0];
            const cleanUrl = S.normalizePostUrl(rawUrl);
            if (!cleanUrl) continue;
            const name = parts.length >= 2 ? parts[0] : cleanUrl.split('/').pop();
            const prot = S.isProtectedPageName(name, st.settings).protected;
            if (!byUrl.has(cleanUrl)) {
              byUrl.set(cleanUrl, {
                pageId: cleanUrl.split('/').pop(),
                name,
                pageUrl: cleanUrl,
                isProtected: prot,
                selected: !prot,
                addedAt: Date.now(),
              });
              added += 1;
            }
          }
          const managedPages = [...byUrl.values()];
          await patchState({ managedPages, statusMessage: `➕ Đã thêm ${added} Fanpage vào danh sách.` });
          sendResponse({ ok: true, added });
          return;
        }
        case 'TOGGLE_PAGE_SELECT': {
          const managedPages = st.managedPages.map((p) => {
            if (p.pageUrl !== msg.pageUrl) return p;
            if (p.isProtected) return Object.assign({}, p, { selected: false });
            return Object.assign({}, p, { selected: Boolean(msg.selected) });
          });
          await patchState({ managedPages });
          sendResponse({ ok: true });
          return;
        }
        case 'SELECT_ALL_PAGES': {
          const sel = Boolean(msg.selected);
          const managedPages = st.managedPages.map((p) =>
            p.isProtected ? Object.assign({}, p, { selected: false }) : Object.assign({}, p, { selected: sel })
          );
          await patchState({ managedPages });
          sendResponse({ ok: true });
          return;
        }
        case 'REMOVE_PAGE': {
          await patchState({ managedPages: st.managedPages.filter((p) => p.pageUrl !== msg.pageUrl) });
          sendResponse({ ok: true });
          return;
        }
        case 'SWITCH_TO_PAGE': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Chưa mở tab Facebook.' }); return; }
          const page = st.managedPages.find((p) => p.pageUrl === msg.pageUrl);
          if (!page) { sendResponse({ ok: false, error: 'Không thấy Fanpage.' }); return; }
          const sw = await ensureTargetPageActive(tab.id, page, st.settings);
          if (!sw.ok) { sendResponse({ ok: false, error: sw.error }); return; }
          await patchState({ statusMessage: `✅ Đã chuyển sang Fanpage "${page.name}".` });
          sendResponse({ ok: true, identity: sw.identity });
          return;
        }
        case 'ADD_PAGE_CREATE_ITEMS': {
          const lines = String(msg.text || '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
          const added = [];
          for (const line of lines) {
            const [name, category, bio] = line.split('|').map((x) => (x || '').trim());
            if (!name || name.length < 3) continue;
            if (S.isProtectedPageName(name, st.settings).protected) continue;
            added.push({
              id: `pc_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
              name,
              category: category || 'Công ty du lịch',
              bio: bio || '',
              status: 'pending',
              note: '',
            });
          }
          await patchState({
            pageCreateQueue: [...st.pageCreateQueue, ...added],
            statusMessage: `➕ Đã thêm ${added.length} mẫu Tạo Fanpage (khóa cứng tối đa 2 Page/ngày/Via).`,
          });
          sendResponse({ ok: true, added: added.length });
          return;
        }
        case 'FILL_NEXT_CREATE_PAGE': {
          const viaKey = 'via_page_creator';
          const chk = S.canDispatchAction('create_page', viaKey, st.pageStats[viaKey], st.locks[viaKey], st.settings, Date.now());
          if (!chk.ok) { sendResponse({ ok: false, error: chk.reason }); return; }
          const item = st.pageCreateQueue.find((x) => x.id === msg.id) || st.pageCreateQueue.find((x) => x.status === 'pending');
          if (!item) { sendResponse({ ok: false, error: 'Hết danh sách Tạo Fanpage.' }); return; }
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Chưa mở tab facebook.com.' }); return; }
          await navigateTabAndWait(tab.id, 'https://www.facebook.com/pages/creation/');
          const fillRes = await sendToTab(tab.id, { type: 'FILL_CREATE_PAGE_FORM', payload: item }, 20000);
          if (fillRes?.risk) {
            await triggerCircuitBreaker(viaKey, fillRes.risk.code, fillRes.risk.matched);
            sendResponse({ ok: false, error: `Cầu dao ngắt: ${fillRes.risk.matched}` });
            return;
          }
          if (!fillRes?.ok) { sendResponse({ ok: false, error: fillRes?.reason || 'Không điền được form.' }); return; }

          // Ghi nhận 1 suất tạo Page trong ngày để giữ trần cứng 2/ngày!
          const now = Date.now();
          const todayKey = S.getDayKey(now);
          const pageStats = Object.assign({}, st.pageStats);
          const ps = Object.assign({ timestamps: [], timestampsByType: {} }, pageStats[viaKey]);
          ps.timestampsByType = Object.assign({}, ps.timestampsByType);
          ps.timestampsByType.create_page = [...(ps.timestampsByType.create_page || []).filter((t) => S.getDayKey(t) === todayKey), now];
          pageStats[viaKey] = ps;
          const pageCreateQueue = st.pageCreateQueue.map((x) =>
            x.id === item.id ? Object.assign({}, x, { status: 'filled', note: fillRes.note }) : x
          );
          await patchState({ pageCreateQueue, pageStats, statusMessage: `✨ ${fillRes.note}` });
          sendResponse({ ok: true, note: fillRes.note });
          return;
        }
        case 'REMOVE_PAGE_CREATE': {
          await patchState({ pageCreateQueue: st.pageCreateQueue.filter((x) => x.id !== msg.id) });
          sendResponse({ ok: true });
          return;
        }

        /* --- MODULE 2: QUÉT & QUẢN LÝ NHÓM (ZOO NHÓM) --- */
        case 'SCAN_MY_GROUPS': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Chưa mở tab facebook.com.' }); return; }
          await patchState({ statusMessage: '🔎 Đang mở danh sách Nhóm đã tham gia...' });
          await navigateTabAndWait(tab.id, 'https://www.facebook.com/groups/joins/');
          const res = await sendToTab(tab.id, { type: 'SCAN_JOINED_GROUPS' }, 20000);
          if (res?.risk) {
            await triggerCircuitBreaker('via_groups', res.risk.code, res.risk.matched);
            sendResponse({ ok: false, error: res.risk.matched });
            return;
          }
          const bySlug = new Map(st.managedGroups.map((g) => [g.slug, g]));
          let added = 0;
          const cat = String(msg.category || 'Chung').trim() || 'Chung';
          for (const g of res?.groups || []) {
            if (!bySlug.has(g.slug)) {
              bySlug.set(g.slug, { slug: g.slug, name: g.name, groupUrl: g.groupUrl, category: cat, selected: true, addedAt: Date.now() });
              added += 1;
            }
          }
          const managedGroups = [...bySlug.values()];
          await patchState({
            managedGroups,
            activeTabId: tab.id,
            statusMessage: `✅ Quét thấy ${(res?.groups || []).length} nhóm · thêm mới ${added} nhóm.`,
          });
          sendResponse({ ok: true, total: managedGroups.length, added });
          return;
        }
        case 'ADD_MANUAL_GROUPS': {
          const lines = String(msg.text || '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
          const cat = String(msg.category || 'Chung').trim() || 'Chung';
          const bySlug = new Map(st.managedGroups.map((g) => [g.slug, g]));
          let added = 0;
          for (const line of lines) {
            const parts = line.split('|').map((x) => x.trim());
            const gUrl = S.normalizeGroupUrl(parts.length >= 2 ? parts[1] : parts[0]);
            if (!gUrl) continue;
            const slug = gUrl.split('/').pop().toLowerCase();
            const name = parts.length >= 2 ? parts[0] : slug;
            if (!bySlug.has(slug)) {
              bySlug.set(slug, { slug, name, groupUrl: gUrl, category: cat, selected: true, addedAt: Date.now() });
              added += 1;
            }
          }
          await patchState({ managedGroups: [...bySlug.values()], statusMessage: `➕ Đã thêm ${added} nhóm mới.` });
          sendResponse({ ok: true, added });
          return;
        }
        case 'TOGGLE_GROUP_SELECT': {
          const managedGroups = st.managedGroups.map((g) =>
            g.slug === msg.slug ? Object.assign({}, g, { selected: Boolean(msg.selected) }) : g
          );
          await patchState({ managedGroups });
          sendResponse({ ok: true });
          return;
        }
        case 'SELECT_GROUPS_BY_CATEGORY': {
          const cat = String(msg.category || 'all').trim();
          const sel = Boolean(msg.selected);
          const managedGroups = st.managedGroups.map((g) => {
            const gCat = g.category || 'Chung';
            if (cat === 'all' || gCat === cat) return Object.assign({}, g, { selected: sel });
            return g;
          });
          await patchState({ managedGroups });
          sendResponse({ ok: true });
          return;
        }
        case 'REMOVE_GROUP': {
          await patchState({ managedGroups: st.managedGroups.filter((g) => g.slug !== msg.slug) });
          sendResponse({ ok: true });
          return;
        }

        /* --- MODULE 3: TẠO CHIẾN DỊCH SHARE / ĐĂNG BÀI / UP TIN / CMT --- */
        case 'BUILD_SHARE_CAMPAIGN': {
          const urls = String(msg.urlsText || '').split(/\r?\n/).map((u) => S.normalizePostUrl(u)).filter(Boolean);
          if (!urls.length) { sendResponse({ ok: false, error: 'Hãy dán ít nhất 1 link bài viết / Reels cần Share.' }); return; }
          const targetMode = msg.targetMode === 'group' ? 'group' : 'feed';
          const captionTemplate = String(msg.captionTemplate || '').trim();
          const useAiRewrite = Boolean(msg.useAiRewrite);
          const tasks = [];

          if (targetMode === 'feed') {
            const pages = st.managedPages.filter((p) => p.selected && !p.isProtected);
            const targetPages = pages.length ? pages : [null]; // null = dùng Page đang mở hiện tại
            for (const u of urls) {
              const pid = S.extractPostId(u);
              for (const pg of targetPages) {
                const dedupKey = `feed::${pg ? pg.pageId : 'current'}::${pid}`;
                if (st.seenShares[dedupKey]) continue;
                tasks.push({
                  id: `t_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
                  actionType: 'share_feed',
                  postUrl: u,
                  postId: pid,
                  targetPage: pg,
                  targetLabel: pg ? `Tường: ${pg.name}` : 'Tường Page hiện tại',
                  templateText: captionTemplate,
                  useAiRewrite,
                  dedupKey,
                  status: 'pending',
                  draftText: '',
                  note: '',
                  addedAt: Date.now(),
                });
              }
            }
          } else {
            const groups = st.managedGroups.filter((g) => g.selected);
            if (!groups.length) { sendResponse({ ok: false, error: 'Hãy tích chọn ít nhất 1 Group ở tab Nhóm trước khi tạo chiến dịch Share Group.' }); return; }
            const pages = st.managedPages.filter((p) => p.selected && !p.isProtected);
            let idx = 0;
            for (const u of urls) {
              const pid = S.extractPostId(u);
              for (const grp of groups) {
                const pg = pages.length ? pages[idx % pages.length] : null;
                idx += 1;
                const dedupKey = `group::${grp.slug}::${pid}`;
                if (st.seenShares[dedupKey]) continue;
                tasks.push({
                  id: `t_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
                  actionType: 'share_group',
                  postUrl: u,
                  postId: pid,
                  targetPage: pg,
                  targetGroupName: grp.name,
                  targetLabel: `Share nhóm: ${grp.name}` + (pg ? ` (${pg.name})` : ''),
                  templateText: captionTemplate,
                  useAiRewrite,
                  dedupKey,
                  status: 'pending',
                  draftText: '',
                  note: '',
                  addedAt: Date.now(),
                });
              }
            }
          }
          await patchState({
            taskQueue: [...st.taskQueue, ...tasks],
            statusMessage: `📣 Đã tạo ${tasks.length} lệnh Share an toàn (chống spam phối hợp cách nhau ≥ ${Math.round(st.settings.shareSameUrlGapSecs / 60)}p/bài gốc).`,
          });
          sendResponse({ ok: true, added: tasks.length });
          return;
        }

        case 'BUILD_GROUP_POST_CAMPAIGN': {
          const content = String(msg.content || '').trim();
          if (content.length < 15) { sendResponse({ ok: false, error: 'Nội dung bài đăng quá ngắn (< 15 ký tự).' }); return; }
          const destMode = msg.destMode === 'pages' ? 'pages' : 'groups';
          const useAiRewrite = Boolean(msg.useAiRewrite);
          const images = Array.isArray(msg.images) ? msg.images.slice(0, 4) : [];
          let mediaSetId = '';
          const mediaStore = Object.assign({}, st.mediaStore);
          if (images.length) {
            mediaSetId = `ms_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
            mediaStore[mediaSetId] = images;
          }
          const tasks = [];

          if (destMode === 'pages') {
            const pages = st.managedPages.filter((p) => p.selected && !p.isProtected);
            if (!pages.length) { sendResponse({ ok: false, error: 'Hãy tích chọn ít nhất 1 Fanpage vệ tinh ở tab Fanpage.' }); return; }
            for (const pg of pages) {
              tasks.push({
                id: `t_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
                actionType: 'group_post',
                targetUrl: pg.pageUrl,
                targetPage: pg,
                targetLabel: `Đăng Tường Page: ${pg.name}`,
                templateText: content,
                useAiRewrite,
                mediaSetId,
                status: 'pending',
                draftText: '',
                note: images.length ? `Kèm ${images.length} ảnh unique SHA-256` : '',
                addedAt: Date.now(),
              });
            }
          } else {
            const groups = st.managedGroups.filter((g) => g.selected);
            if (!groups.length) { sendResponse({ ok: false, error: 'Hãy tích chọn ít nhất 1 Group ở tab Nhóm.' }); return; }
            const pages = st.managedPages.filter((p) => p.selected && !p.isProtected);
            groups.forEach((grp, i) => {
              const pg = pages.length ? pages[i % pages.length] : null;
              tasks.push({
                id: `t_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
                actionType: 'group_post',
                targetUrl: grp.groupUrl,
                targetPage: pg,
                targetLabel: `Đăng nhóm: ${grp.name}` + (pg ? ` (${pg.name})` : ''),
                templateText: content,
                useAiRewrite,
                mediaSetId,
                status: 'pending',
                draftText: '',
                note: images.length ? `Kèm ${images.length} ảnh unique SHA-256` : '',
                addedAt: Date.now(),
              });
            });
          }
          await patchState({
            mediaStore,
            taskQueue: [...st.taskQueue, ...tasks],
            statusMessage: `📝 Đã nạp ${tasks.length} lệnh Đăng bài${images.length ? ` (+ ${images.length} ảnh tự đổi mã hash)` : ''}.`,
          });
          sendResponse({ ok: true, added: tasks.length });
          return;
        }

        case 'BUILD_BUMP_CAMPAIGN': {
          const urls = String(msg.urlsText || '').split(/\r?\n/).map((u) => S.normalizePostUrl(u)).filter(Boolean);
          if (!urls.length) { sendResponse({ ok: false, error: 'Hãy dán ít nhất 1 link bài viết cần Up tin.' }); return; }
          const bumpTpl = String(msg.templateText || '').trim();
          const useAiRewrite = Boolean(msg.useAiRewrite);
          const rotatePages = Boolean(msg.rotatePages);
          const selPages = rotatePages ? st.managedPages.filter((p) => p.selected && !p.isProtected) : [];
          const tasks = urls.map((u, idx) => {
            const pg = selPages.length ? selPages[idx % selPages.length] : null;
            return {
              id: `t_${Date.now()}_${idx}_${Math.random().toString(36).slice(2, 6)}`,
              actionType: 'bump',
              postUrl: u,
              postId: S.extractPostId(u),
              targetPage: pg,
              targetLabel: `Up tin: ${S.extractPostId(u)}` + (pg ? ` (${pg.name})` : ''),
              templateText: bumpTpl,
              useAiRewrite,
              status: 'pending',
              draftText: '',
              note: '',
              addedAt: Date.now(),
            };
          });
          await patchState({
            taskQueue: [...st.taskQueue, ...tasks],
            statusMessage: `⬆️ Đã nạp ${tasks.length} lệnh Up tin (Bump) tự nhiên${selPages.length ? ` (luân phiên ${selPages.length} Page)` : ''}.`,
          });
          sendResponse({ ok: true, added: tasks.length });
          return;
        }
        case 'REQUEUE_DONE_BUMPS': {
          const doneUrls = [
            ...new Set(
              st.history
                .filter((h) => h.actionType === 'bump' && h.status === 'sent' && h.postUrl)
                .map((h) => S.normalizePostUrl(h.postUrl))
                .filter(Boolean)
            ),
          ].slice(0, 15);
          if (!doneUrls.length) {
            sendResponse({ ok: false, error: 'Chưa có bài Up tin nào trong Nhật ký để chạy vòng mới.' });
            return;
          }
          const rotatePages = Boolean(msg.rotatePages);
          const selPages = rotatePages ? st.managedPages.filter((p) => p.selected && !p.isProtected) : [];
          const tasks = doneUrls.map((u, idx) => {
            const pg = selPages.length ? selPages[idx % selPages.length] : null;
            return {
              id: `t_${Date.now()}_${idx}_${Math.random().toString(36).slice(2, 6)}`,
              actionType: 'bump',
              postUrl: u,
              postId: S.extractPostId(u),
              targetPage: pg,
              targetLabel: `Up tin lại: ${S.extractPostId(u)}` + (pg ? ` (${pg.name})` : ''),
              templateText: '',
              useAiRewrite: false,
              status: 'pending',
              draftText: '',
              note: 'Vòng Up tin lặp lại',
              addedAt: Date.now(),
            };
          });
          await patchState({
            taskQueue: [...st.taskQueue, ...tasks],
            statusMessage: `🔁 Đã nạp lại ${tasks.length} bài Up tin cho vòng mới.`,
          });
          sendResponse({ ok: true, added: tasks.length });
          return;
        }

        /* --- MODULE 4: SEEDING CMT DẠO > 5 CMT --- */
        case 'SCAN_ACTIVE_TAB': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Hãy mở tab Facebook (Page lớn / Reels / Group mở) trước khi quét.' }); return; }
          const idResp = await sendToTab(tab.id, { type: 'DETECT_IDENTITY' }, 12000);
          await patchState({ lastIdentity: idResp, activeTabId: tab.id });
          const res = await sendToTab(tab.id, { type: 'SCAN_FEED_POSTS' }, 20000);
          const posts = Array.isArray(res?.posts) ? res.posts : [];
          const existingIds = new Set(st.taskQueue.filter((q) => q.actionType === 'comment').map((q) => q.postId));
          const selPages = msg.rotatePages ? st.managedPages.filter((p) => p.selected && !p.isProtected) : [];
          const added = [];
          let skipped = 0;
          for (const p of posts) {
            const postUrl = S.normalizePostUrl(p.postUrl);
            const postId = S.extractPostId(postUrl);
            if (!postUrl || !postId || existingIds.has(postId)) continue;
            const elig = S.checkPostEligibility(Object.assign({}, p, { postUrl, postId }), st.settings, st.seenPosts);
            if (!elig.ok) { skipped += 1; continue; }
            existingIds.add(postId);
            const pg = selPages.length ? selPages[added.length % selPages.length] : null;
            added.push({
              id: `t_${Date.now()}_${added.length}_${Math.random().toString(36).slice(2, 6)}`,
              actionType: 'comment',
              postUrl,
              postId,
              author: p.author || '',
              snippet: p.snippet || '',
              commentCount: typeof p.commentCount === 'number' ? p.commentCount : -1,
              targetPage: pg,
              targetLabel: `CMT bài: ${p.author || postId}` + (pg ? ` (${pg.name})` : ''),
              status: 'pending',
              draftText: '',
              note: '',
              addedAt: Date.now(),
            });
          }
          await patchState({
            taskQueue: [...st.taskQueue, ...added],
            statusMessage: `🔎 Quét thấy ${posts.length} bài · nạp ${added.length} bài đạt lọc (> ${st.settings.minPostComments} CMT), bỏ qua ${skipped} bài.`,
          });
          sendResponse({ ok: true, found: posts.length, added: added.length, skipped });
          return;
        }
        case 'ADD_CMT_LINKS': {
          const lines = String(msg.text || '').split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
          const existingIds = new Set(st.taskQueue.filter((q) => q.actionType === 'comment').map((q) => q.postId));
          const selPages = msg.rotatePages ? st.managedPages.filter((p) => p.selected && !p.isProtected) : [];
          const added = [];
          for (const raw of lines) {
            const postUrl = S.normalizePostUrl(raw);
            const postId = S.extractPostId(postUrl);
            if (!postUrl || !postId || existingIds.has(postId) || st.seenPosts[postId]) continue;
            existingIds.add(postId);
            const pg = selPages.length ? selPages[added.length % selPages.length] : null;
            added.push({
              id: `t_${Date.now()}_${added.length}_${Math.random().toString(36).slice(2, 6)}`,
              actionType: 'comment',
              postUrl,
              postId,
              author: '',
              snippet: '',
              commentCount: -1,
              targetPage: pg,
              targetLabel: `CMT link: ${postId}` + (pg ? ` (${pg.name})` : ''),
              status: 'pending',
              draftText: '',
              note: `Kiểm tra > ${st.settings.minPostComments} CMT khi mở bài`,
              addedAt: Date.now(),
            });
          }
          await patchState({ taskQueue: [...st.taskQueue, ...added], statusMessage: `➕ Đã nạp ${added.length} link bài CMT.` });
          sendResponse({ ok: true, added: added.length });
          return;
        }

        /* --- MODULE 5: QUÉT KHÁCH TƯƠNG TÁC TỪ BÌNH LUẬN (READ-ONLY) --- */
        case 'SCAN_COMMENT_LEADS': {
          const tab = await getActiveFacebookTab(st.activeTabId);
          if (!tab) { sendResponse({ ok: false, error: 'Hãy mở đúng bài viết Facebook muốn quét khách tương tác.' }); return; }
          await patchState({ statusMessage: '🧲 Đang đọc danh sách khách bình luận trên bài đang mở (0 thao tác ghi)...' });
          const res = await sendToTab(tab.id, { type: 'SCAN_COMMENT_LEADS', payload: { maxExpand: Number(msg.maxExpand || 4) } }, 45000);
          if (res?.risk) {
            await triggerCircuitBreaker('lead_scan', res.risk.code, res.risk.matched);
            sendResponse({ ok: false, error: res.risk.matched });
            return;
          }
          const incoming = Array.isArray(res?.leads) ? res.leads : [];
          const existingKeys = new Set(st.commentLeads.map((l) => `${l.profileUrl || l.author}::${(l.comment || '').slice(0, 60)}`));
          const merged = [...st.commentLeads];
          let added = 0;
          for (const l of incoming) {
            const k = `${l.profileUrl || l.author}::${(l.comment || '').slice(0, 60)}`;
            if (existingKeys.has(k)) continue;
            existingKeys.add(k);
            merged.unshift(Object.assign({}, l, { scannedAt: Date.now() }));
            added += 1;
          }
          if (merged.length > 2000) merged.length = 2000;
          await patchState({
            commentLeads: merged,
            statusMessage: `🧲 Quét xong: thấy ${incoming.length} bình luận · thêm mới ${added} khách (tổng kho ${merged.length} khách).`,
          });
          sendResponse({ ok: true, found: incoming.length, added, total: merged.length });
          return;
        }
        case 'CLEAR_LEADS': {
          await patchState({ commentLeads: [], statusMessage: '🧹 Đã xóa kho khách quét tạm.' });
          sendResponse({ ok: true });
          return;
        }

        /* --- ĐIỀU KHIỂN HÀNG ĐỢI & BÁN TỰ ĐỘNG --- */
        case 'DRAFT_TASK': {
          const task = st.taskQueue.find((q) => q.id === msg.id);
          if (!task) { sendResponse({ ok: false, error: 'Không tìm thấy lệnh.' }); return; }
          let targetTask = Object.assign({}, task);
          if (targetTask.actionType === 'comment' && (!targetTask.snippet || targetTask.commentCount < 0)) {
            const tab = await getActiveFacebookTab(st.activeTabId);
            if (tab) {
              await navigateTabAndWait(tab.id, targetTask.postUrl);
              const ins = await sendToTab(tab.id, { type: 'INSPECT_CURRENT_POST' }, 20000);
              if (ins?.risk) {
                await triggerCircuitBreaker('draft', ins.risk.code, ins.risk.matched);
                sendResponse({ ok: false, error: ins.risk.matched });
                return;
              }
              if (ins?.ok) {
                targetTask.snippet = ins.snippet || targetTask.snippet;
                targetTask.author = ins.author || targetTask.author;
                targetTask.commentCount = typeof ins.commentCount === 'number' ? ins.commentCount : targetTask.commentCount;
              }
            }
          }
          if (targetTask.actionType === 'comment') {
            const elig = S.checkPostEligibility(targetTask, st.settings, st.seenPosts);
            if (!elig.ok) {
              const taskQueue = st.taskQueue.map((q) => (q.id === task.id ? Object.assign({}, targetTask, { status: 'skipped', note: elig.reason }) : q));
              await patchState({ taskQueue, statusMessage: `⏭️ ${elig.reason}` });
              sendResponse({ ok: false, error: elig.reason });
              return;
            }
          }
          const gen = await generateTextForTask(targetTask, st.settings, st.history);
          if (!gen.ok) { sendResponse({ ok: false, error: gen.error }); return; }
          const taskQueue = st.taskQueue.map((q) =>
            q.id === task.id ? Object.assign({}, targetTask, { status: 'drafted', draftText: gen.text, note: `Soạn bởi ${gen.provider}` }) : q
          );
          await patchState({ taskQueue, statusMessage: `✍️ Đã soạn xong nháp (${gen.provider}).` });
          sendResponse({ ok: true, text: gen.text, provider: gen.provider, task: Object.assign({}, targetTask, { draftText: gen.text }) });
          return;
        }
        case 'RUN_TASK_SEMI': {
          const task = st.taskQueue.find((q) => q.id === msg.id);
          if (!task) { sendResponse({ ok: false, error: 'Không tìm thấy lệnh.' }); return; }
          const res = await executeSingleTask(task, {
            submit: Boolean(msg.submit),
            overrideText: msg.text || '',
            shouldLike: msg.shouldLike,
          });
          if (res.ok && res.submitted) {
            await patchState({ statusMessage: `✅ Hoàn tất [${task.actionType}]: ${res.note}` });
          }
          sendResponse(res);
          return;
        }
        case 'REMOVE_TASK': {
          const taskQueue = st.taskQueue.filter((q) => q.id !== msg.id);
          const mediaStore = pruneUnusedMedia(taskQueue, st.mediaStore);
          await patchState({ taskQueue, mediaStore });
          sendResponse({ ok: true });
          return;
        }
        case 'CLEAR_TASKS': {
          await patchState({ taskQueue: [], mediaStore: {}, statusMessage: '🧹 Đã xóa hàng đợi tác vụ.' });
          sendResponse({ ok: true });
          return;
        }
        case 'TEST_AI_CONNECTION': {
          const testSettings = S.sanitizeSettings(Object.assign({}, st.settings, msg.settings || {}));
          if (testSettings.aiProvider === 'spintax') {
            const sp = await generateFromSpintax(testSettings.spintaxTemplates, 'comment', testSettings, []);
            await patchState({ statusMessage: sp.ok ? `✅ Spin-text OK: "${sp.text.slice(0, 70)}..."` : `⚠️ ${sp.error}` });
            sendResponse(sp);
            return;
          }
          const t0 = Date.now();
          try {
            const sample = await callAiModel(
              'Bạn là trợ lý ngắn gọn. Trả về đúng 1 câu chào tiếng Việt tự nhiên dưới 80 ký tự.',
              'Viết 1 câu góp ý kinh nghiệm bay ngắn gọn.',
              testSettings
            );
            const ms = Date.now() - t0;
            const txt = String(sample || '').trim();
            if (!txt) throw new Error('AI trả về rỗng');
            await patchState({ statusMessage: `✅ Kết nối AI (${testSettings.aiProvider}) OK trong ${ms}ms: "${txt.slice(0, 75)}"` });
            sendResponse({ ok: true, ms, text: txt });
          } catch (err) {
            await patchState({ statusMessage: `⚠️ Lỗi kết nối AI (${testSettings.aiProvider}): ${err.message} — Extension sẽ tự dự phòng Spin-text.` });
            sendResponse({ ok: false, error: err.message });
          }
          return;
        }
        case 'START_AUTO': {
          const s = Object.assign({}, st.settings, { mode: 'auto' });
          await patchState({
            settings: s,
            autoRunning: true,
            statusMessage: '🚀 Đã bật hàng đợi Tự động an toàn (tự chuyển Page · giãn nhịp 3.5–7p · tự khóa khi có cảnh báo FB)...',
          });
          setTimeout(() => runOneAutoQueueStep(), 400);
          sendResponse({ ok: true });
          return;
        }
        case 'STOP_ALL': {
          await chrome.alarms.clear(ALARM_QUEUE);
          await patchState({ autoRunning: false, statusMessage: '⏹️ Đã dừng khẩn cấp toàn bộ hàng đợi.' });
          sendResponse({ ok: true });
          return;
        }
        case 'UNLOCK_PAGE': {
          const locks = Object.assign({}, st.locks);
          if (msg.pageKey) delete locks[msg.pageKey];
          else for (const k of Object.keys(locks)) delete locks[k];
          await patchState({ locks, statusMessage: '🔓 Đã gỡ khóa cầu dao.' });
          sendResponse({ ok: true });
          return;
        }
        case 'RUN_SELF_CHECK_NOW': {
          const r = await runDueSelfChecks({ manual: true });
          sendResponse(r);
          return;
        }
        case 'EXPORT_BACKUP': {
          sendResponse({
            ok: true,
            backup: {
              version: '2.0.0',
              exportedAt: new Date().toISOString(),
              settings: st.settings,
              managedPages: st.managedPages,
              managedGroups: st.managedGroups,
            },
          });
          return;
        }
        case 'IMPORT_BACKUP': {
          const b = msg.backup || {};
          const patch = {};
          const nextSettings = b.settings ? S.sanitizeSettings(b.settings) : st.settings;
          if (b.settings) patch.settings = nextSettings;
          if (Array.isArray(b.managedPages)) {
            patch.managedPages = b.managedPages
              .filter((p) => p && typeof p.pageUrl === 'string' && S.normalizePostUrl(p.pageUrl))
              .map((p) => {
                const prot = S.isProtectedPageName(p.name, nextSettings).protected;
                return Object.assign({}, p, {
                  pageUrl: S.normalizePostUrl(p.pageUrl),
                  isProtected: prot,
                  selected: prot ? false : Boolean(p.selected),
                });
              });
          }
          if (Array.isArray(b.managedGroups)) {
            patch.managedGroups = b.managedGroups
              .filter((g) => g && typeof g.groupUrl === 'string' && S.normalizeGroupUrl(g.groupUrl))
              .map((g) => Object.assign({}, g, { groupUrl: S.normalizeGroupUrl(g.groupUrl) }));
          }
          patch.statusMessage = '📥 Đã khôi phục bản sao lưu cấu hình, Fanpage & Nhóm (đã khóa lại Page chính)!';
          await patchState(patch);
          sendResponse({ ok: true });
          return;
        }
        default:
          sendResponse({ ok: false, error: 'unknown_message' });
      }
    } catch (err) {
      sendResponse({ ok: false, error: err?.message || String(err) });
    }
  })();
  return true;
});
