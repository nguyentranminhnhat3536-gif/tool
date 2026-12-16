/* sidepanel.js V2.0 — Điều khiển toàn bộ 6 tab thay thế 1:1 Zoo Page Marketing + Zoo Nhóm (Chống Die). */
(() => {
  let state = null;
  let activeDraftTaskId = null;
  let pendingPostImages = []; // [{ name, dataUrl }]

  const $ = (id) => document.getElementById(id);

  function bg(msg) {
    return new Promise((resolve) => {
      chrome.runtime.sendMessage(msg, (resp) => {
        if (chrome.runtime.lastError) resolve({ ok: false, error: chrome.runtime.lastError.message });
        else resolve(resp || { ok: false });
      });
    });
  }

  function esc(str) {
    return String(str || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function safeHref(url) {
    const s = String(url || '').trim();
    return /^https:\/\//i.test(s) ? esc(s) : '#';
  }

  function fmtTime(ts) {
    if (!ts) return '';
    const d = new Date(ts);
    const pad = (n) => String(n).padStart(2, '0');
    return `${pad(d.getDate())}/${pad(d.getMonth() + 1)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function localDayKey(ts) {
    const d = new Date(ts || Date.now());
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  }

  function pageKey(identity) {
    const raw = String(identity?.name || '')
      .trim()
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s]/gu, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    return raw || 'unknown_page';
  }

  function actionLabel(type) {
    switch (type) {
      case 'share_feed': return 'SHARE PAGE';
      case 'share_group': return 'SHARE NHÓM';
      case 'group_post': return 'ĐĂNG BÀI';
      case 'bump': return 'UP TIN';
      default: return 'CMT';
    }
  }

  function downloadCsv(filename, headers, rowsData) {
    const escCsv = (v) => `"${String(v ?? '').replace(/"/g, '""')}"`;
    const lines = [headers.join(',')];
    for (const r of rowsData) lines.push(r.map(escCsv).join(','));
    const blob = new Blob(['\uFEFF' + lines.join('\r\n')], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  async function compressImageFile(file) {
    return new Promise((resolve) => {
      const reader = new FileReader();
      reader.onload = () => {
        const img = new Image();
        img.onload = () => {
          const maxDim = 1280;
          let w = img.naturalWidth || img.width;
          let h = img.naturalHeight || img.height;
          if (w > maxDim || h > maxDim) {
            const ratio = Math.min(maxDim / w, maxDim / h);
            w = Math.round(w * ratio);
            h = Math.round(h * ratio);
          }
          const canvas = document.createElement('canvas');
          canvas.width = w;
          canvas.height = h;
          canvas.getContext('2d').drawImage(img, 0, 0, w, h);
          resolve({ name: file.name, dataUrl: canvas.toDataURL('image/jpeg', 0.86) });
        };
        img.onerror = () => resolve(null);
        img.src = reader.result;
      };
      reader.onerror = () => resolve(null);
      reader.readAsDataURL(file);
    });
  }

  /* ==================== RENDERERS ==================== */

  function renderIdentity(id, settings) {
    const card = $('identityCard');
    card.classList.remove('safe', 'danger', 'warn', 'neutral');
    if (!id || !id.loggedIn) {
      card.classList.add('warn');
      $('identityBadge').textContent = '⚠️ Chưa kết nối tab Facebook';
      $('identityName').textContent = 'Mở facebook.com rồi bấm "Kiểm tra"';
      $('identityHint').textContent = 'Chỉ đăng nhập bằng Via phụ & chuyển sang Fanpage vệ tinh.';
      return;
    }
    if (id.siteWarning === 'mobile_site') {
      card.classList.add('warn');
      $('identityBadge').textContent = '⚠️ Đang ở giao diện điện thoại (m.facebook)';
      $('identityName').textContent = id.name || '—';
      $('identityHint').textContent = 'Hãy mở www.facebook.com (bản máy tính) rồi bấm "Kiểm tra". Tool chỉ chạy đúng trên bản máy tính.';
      return;
    }
    const nameLow = String(id.name || '').toLowerCase();
    const hitProt = (settings.protectedPageKeywords || []).find((k) => k && nameLow.includes(String(k).toLowerCase()));
    if (id.risk) {
      card.classList.add('danger');
      $('identityBadge').textContent = `🛑 CẢNH BÁO RỦI RO (${id.risk.code})`;
      $('identityName').textContent = id.name || '—';
      $('identityHint').textContent = `Phát hiện dấu hiệu bất thường trên FB: ${id.risk.matched}. Dừng ngay!`;
    } else if (hitProt) {
      card.classList.add('danger');
      $('identityBadge').textContent = '🛑 CHẶN FANPAGE CHÍNH';
      $('identityName').textContent = id.name;
      $('identityHint').textContent = `Tên khớp mục bảo vệ "${hitProt}". Hãy chuyển sang Fanpage vệ tinh!`;
    } else if (settings.requirePageProfile && !id.isPageProfile) {
      card.classList.add('warn');
      $('identityBadge').textContent = '⚠️ Đang ở Nick cá nhân';
      $('identityName').textContent = id.name;
      $('identityHint').textContent = 'Vào tab "2. Fanpage" bấm Chuyển sang Fanpage vệ tinh.';
    } else {
      card.classList.add('safe');
      $('identityBadge').textContent = id.isPageProfile ? '✅ Fanpage vệ tinh sẵn sàng' : '✅ Đã kết nối Facebook';
      $('identityName').textContent = id.name;
      $('identityHint').textContent = '7 lớp chống die đang bật · tự đổi hash ảnh · chống spam phối hợp.';
    }
  }

  function renderStats(st) {
    const s = st.settings;
    const pk = pageKey(st.lastIdentity);
    const ps = (st.pageStats || {})[pk] || {};
    const now = Date.now();
    const todayStr = localDayKey(now);
    const bt = ps.timestampsByType || {};
    const cntToday = (k) => (Array.isArray(bt[k]) ? bt[k].filter((t) => localDayKey(t) === todayStr).length : 0);
    const cmtDay = cntToday('comment');
    const shDay = cntToday('share');
    const postDay = cntToday('post');
    const bumpDay = cntToday('bump');
    const totalDay = (ps.timestamps || []).filter((t) => localDayKey(t) === todayStr).length;
    const hourCount = (ps.timestamps || []).filter((t) => now - t < 3600 * 1000).length;
    const pendingQ = (st.taskQueue || []).filter((q) => q.status === 'pending' || q.status === 'drafted').length;

    $('statToday').textContent = `${totalDay} (C${cmtDay}/S${shDay}/Đ${postDay})`;
    $('statToday').title = `Hôm nay — CMT: ${cmtDay}/${s.maxPerDay} | Share: ${shDay}/${s.maxSharePerDay} | Đăng: ${postDay}/${s.maxPostPerDay} | Up tin: ${bumpDay}/${s.maxBumpPerDay}`;
    $('statHour').textContent = `${hourCount} / ${s.maxPerHour}`;
    $('statQueue').textContent = String(pendingQ);
    $('lblMinCmt').textContent = String(s.minPostComments);
    $('queueCountLbl').textContent = String(pendingQ);
    $('cntPages').textContent = String((st.managedPages || []).length);
    $('cntGroups').textContent = String((st.managedGroups || []).length);
    $('cntLeads').textContent = String((st.commentLeads || []).length);

    const lock = (st.locks || {})[pk];
    if (lock && lock.lockedUntil > now) {
      $('statCooldown').textContent = `Khóa ${Math.ceil((lock.lockedUntil - now) / 60000)}p`;
    } else if (ps.nextAllowedAt && ps.nextAllowedAt > now) {
      $('statCooldown').textContent = `${Math.ceil((ps.nextAllowedAt - now) / 1000)}s`;
    } else {
      $('statCooldown').textContent = 'Sẵn sàng';
    }
  }

  function renderQueue(st) {
    const box = $('queueList');
    const items = (st.taskQueue || []).filter((q) => q.status !== 'done').slice(0, 40);
    if (!items.length) {
      box.innerHTML = '<div class="tiny">Hàng đợi trống. Bạn có thể quét bài CMT ở trên hoặc tạo lệnh Share / Đăng bài / Up tin ở tab 3.</div>';
      return;
    }
    box.innerHTML = items
      .map((q) => {
        const pillCls = q.status === 'drafted' ? 'ok' : q.status === 'failed' ? 'err' : q.status === 'skipped' ? 'warn' : 'info';
        const cmtTag = q.actionType === 'comment' && typeof q.commentCount === 'number' && q.commentCount >= 0 ? ` · ${q.commentCount} CMT` : '';
        const href = q.postUrl || q.targetUrl || '#';
        return `
          <div class="item">
            <div class="row-between">
              <span class="item-title">[${esc(actionLabel(q.actionType))}] ${esc(q.targetLabel || q.postId || '')}</span>
              <span class="pill ${pillCls}">${esc(q.status)}${esc(cmtTag)}</span>
            </div>
            <div class="item-meta">${esc((q.snippet || q.templateText || href).slice(0, 115))}</div>
            ${q.note ? `<div class="item-meta">↳ ${esc(q.note)}</div>` : ''}
            <div class="item-actions">
              <button class="btn btn-primary btn-xs act-draft" data-id="${esc(q.id)}">✍️ Soạn &amp; Chạy</button>
              <a class="btn btn-ghost btn-xs" href="${safeHref(href)}" target="_blank">Mở đích</a>
              <button class="btn btn-ghost btn-xs act-del" data-id="${esc(q.id)}">✕</button>
            </div>
          </div>`;
      })
      .join('');

    box.querySelectorAll('.act-draft').forEach((b) => b.addEventListener('click', () => openDraftFor(b.dataset.id)));
    box.querySelectorAll('.act-del').forEach((b) =>
      b.addEventListener('click', async () => {
        await bg({ type: 'REMOVE_TASK', id: b.dataset.id });
        if (activeDraftTaskId === b.dataset.id) {
          activeDraftTaskId = null;
          $('draftBox').classList.add('hidden');
        }
        await reloadState();
      })
    );
  }

  function renderPages(st) {
    const box = $('pagesList');
    const pages = st.managedPages || [];
    if (!pages.length) {
      box.innerHTML = '<div class="tiny">Chưa có Fanpage nào. Bấm "🔎 Quét Fanpage" để tự lấy danh sách Page của Via.</div>';
    } else {
      box.innerHTML = pages
        .map((p) => `
          <div class="item">
            <div class="row-between">
              <label class="chk" style="flex:1;">
                <input type="checkbox" class="chk-page" data-url="${esc(p.pageUrl)}" ${p.selected ? 'checked' : ''} ${p.isProtected ? 'disabled' : ''} />
                <span class="item-title">${esc(p.name)}</span>
              </label>
              ${p.isProtected ? '<span class="pill err">🔒 BẢO VỆ</span>' : '<span class="pill ok">Vệ tinh</span>'}
            </div>
            <div class="item-actions">
              ${p.isProtected ? '' : `<button class="btn btn-secondary btn-xs act-switch" data-url="${esc(p.pageUrl)}">🔄 Chuyển ngay</button>`}
              <a class="btn btn-ghost btn-xs" href="${safeHref(p.pageUrl)}" target="_blank">Mở Page</a>
              <button class="btn btn-ghost btn-xs act-del-page" data-url="${esc(p.pageUrl)}">✕</button>
            </div>
          </div>`)
        .join('');

      box.querySelectorAll('.chk-page').forEach((c) =>
        c.addEventListener('change', async () => {
          await bg({ type: 'TOGGLE_PAGE_SELECT', pageUrl: c.dataset.url, selected: c.checked });
          await reloadState();
        })
      );
      box.querySelectorAll('.act-switch').forEach((b) =>
        b.addEventListener('click', async () => {
          $('statusLine').textContent = '🔄 Đang chuyển sang Fanpage...';
          const r = await bg({ type: 'SWITCH_TO_PAGE', pageUrl: b.dataset.url });
          if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
          await reloadState();
        })
      );
      box.querySelectorAll('.act-del-page').forEach((b) =>
        b.addEventListener('click', async () => {
          await bg({ type: 'REMOVE_PAGE', pageUrl: b.dataset.url });
          await reloadState();
        })
      );
    }

    const cBox = $('pageCreateList');
    const cList = st.pageCreateQueue || [];
    if (!cList.length) {
      cBox.innerHTML = '<div class="tiny">Chưa có mẫu Tạo Page nào trong hàng đợi.</div>';
    } else {
      cBox.innerHTML = cList
        .map((c) => `
          <div class="item">
            <div class="row-between">
              <span class="item-title">${esc(c.name)}</span>
              <span class="pill ${c.status === 'filled' ? 'ok' : 'info'}">${esc(c.status)}</span>
            </div>
            <div class="item-meta">${esc(c.category)}${c.bio ? ' · ' + esc(c.bio) : ''}</div>
            <div class="item-actions">
              <button class="btn btn-primary btn-xs act-fill-pc" data-id="${esc(c.id)}">✨ Điền form</button>
              <button class="btn btn-ghost btn-xs act-del-pc" data-id="${esc(c.id)}">✕</button>
            </div>
          </div>`)
        .join('');
      cBox.querySelectorAll('.act-fill-pc').forEach((b) =>
        b.addEventListener('click', async () => {
          const r = await bg({ type: 'FILL_NEXT_CREATE_PAGE', id: b.dataset.id });
          if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
          await reloadState();
        })
      );
      cBox.querySelectorAll('.act-del-pc').forEach((b) =>
        b.addEventListener('click', async () => {
          await bg({ type: 'REMOVE_PAGE_CREATE', id: b.dataset.id });
          await reloadState();
        })
      );
    }
  }

  function renderGroups(st) {
    const box = $('groupsList');
    const selFlt = $('selGroupFilter');
    const allGroups = st.managedGroups || [];
    const cats = [...new Set(allGroups.map((g) => g.category || 'Chung'))].sort();
    const prevCat = selFlt.value || 'all';
    selFlt.innerHTML =
      '<option value="all">Tất cả nhãn (' + allGroups.length + ')</option>' +
      cats.map((c) => `<option value="${esc(c)}">${esc(c)} (${allGroups.filter((g) => (g.category || 'Chung') === c).length})</option>`).join('');
    selFlt.value = cats.includes(prevCat) ? prevCat : 'all';

    const activeCat = selFlt.value || 'all';
    const groups = activeCat === 'all' ? allGroups : allGroups.filter((g) => (g.category || 'Chung') === activeCat);
    if (!groups.length) {
      box.innerHTML = '<div class="tiny">Chưa có Group nào phù hợp. Bấm "🔎 Quét nhóm đã join" hoặc dán link nhóm.</div>';
      return;
    }
    box.innerHTML = groups
      .map((g) => `
        <div class="item">
          <div class="row-between">
            <label class="chk" style="flex:1;">
              <input type="checkbox" class="chk-grp" data-slug="${esc(g.slug)}" ${g.selected ? 'checked' : ''} />
              <span class="item-title">${esc(g.name)}</span>
            </label>
            <span class="pill info">${esc(g.category || 'Chung')}</span>
            <button class="btn btn-ghost btn-xs act-del-grp" data-slug="${esc(g.slug)}">✕</button>
          </div>
        </div>`)
      .join('');

    box.querySelectorAll('.chk-grp').forEach((c) =>
      c.addEventListener('change', async () => {
        await bg({ type: 'TOGGLE_GROUP_SELECT', slug: c.dataset.slug, selected: c.checked });
        await reloadState();
      })
    );
    box.querySelectorAll('.act-del-grp').forEach((b) =>
      b.addEventListener('click', async () => {
        await bg({ type: 'REMOVE_GROUP', slug: b.dataset.slug });
        await reloadState();
      })
    );
  }

  function renderLeads(st) {
    const box = $('leadsList');
    const leads = (st.commentLeads || []).slice(0, 60);
    if (!leads.length) {
      box.innerHTML = '<div class="tiny">Chưa có dữ liệu khách. Mở 1 bài viết đông bình luận rồi bấm "🧲 Quét bài đang mở".</div>';
      return;
    }
    box.innerHTML = leads
      .map((l) => `
        <div class="item">
          <div class="row-between">
            <span class="item-title">${esc(l.author)}</span>
            ${l.phones || l.emails ? `<span class="pill ok">${esc(l.phones || l.emails)}</span>` : `<span class="pill">${esc(l.uid || 'UID')}</span>`}
          </div>
          <div class="item-meta">${esc(l.comment)}</div>
          <div class="item-actions">
            ${l.profileUrl ? `<a class="btn btn-ghost btn-xs" href="${safeHref(l.profileUrl)}" target="_blank">Mở FB khách</a>` : ''}
          </div>
        </div>`)
      .join('');
  }

  function renderHistory(st) {
    const box = $('historyList');
    const flt = $('selHistFilter').value || 'all';
    const items = (st.history || [])
      .filter((h) => {
        if (flt === 'all') return true;
        if (flt === 'share') return h.actionType === 'share_feed' || h.actionType === 'share_group';
        return h.actionType === flt;
      })
      .slice(0, 50);
    if (!items.length) {
      box.innerHTML = '<div class="tiny">Chưa có lịch sử phù hợp bộ lọc.</div>';
      return;
    }
    box.innerHTML = items
      .map((h) => {
        const cls = h.selfCheckStatus === 'live_verified' || h.status === 'sent' ? 'ok' : h.status === 'failed' || h.selfCheckStatus === 'not_found' ? 'err' : 'warn';
        const badge =
          h.selfCheckStatus === 'live_verified'
            ? '✅ Pass 30p'
            : h.selfCheckStatus === 'not_found'
            ? '❌ Mất 30p'
            : h.selfCheckStatus === 'pending_30m'
            ? '⏳ Chờ 30p'
            : h.status;
        return `
          <div class="item">
            <div class="row-between">
              <span class="item-title">[${esc(actionLabel(h.actionType))}] ${esc(h.pageName)} · ${esc(fmtTime(h.ts))}</span>
              <span class="pill ${cls}">${esc(badge)}</span>
            </div>
            <div class="item-meta">${esc(h.targetLabel ? h.targetLabel + ' — ' : '')}${esc(h.text || h.note)}</div>
            ${h.note ? `<div class="item-meta">↳ ${esc(h.note)}</div>` : ''}
            <div class="item-actions">
              ${h.postUrl ? `<a class="btn btn-ghost btn-xs" href="${safeHref(h.postUrl)}" target="_blank">Xem bài</a>` : ''}
            </div>
          </div>`;
      })
      .join('');
  }

  function renderForms(st) {
    const s = st.settings;
    $('modeSemi').classList.toggle('active', s.mode !== 'auto');
    $('modeAuto').classList.toggle('active', s.mode === 'auto');
    $('autoControls').classList.toggle('hidden', s.mode !== 'auto');
    $('btnStartAuto').textContent = st.autoRunning ? '🔄 Hàng đợi Tự động đang chạy...' : '🚀 Bật hàng đợi Tự động an toàn';
    $('btnStartAuto').disabled = st.autoRunning;

    if (document.activeElement?.closest('#tab-config') == null) {
      $('selProvider').value = s.aiProvider || 'ai_pool';
      $('inpEndpoint').value = s.aiEndpoint || '';
      $('inpModel').value = s.aiModel || '';
      $('inpApiKey').value = s.aiApiKey || '';
      $('txtPersona').value = s.pagePersona || '';
      $('txtSpintax').value = (s.spintaxTemplates || []).join('\n');
      $('inpIncludeKw').value = (s.includeKeywords || []).join(', ');
      $('txtExcludeKw').value = (s.excludeKeywords || []).join(', ');
      $('inpMinComments').value = s.minPostComments;
      $('inpMaxDay').value = s.maxPerDay;
      $('inpMaxShareDay').value = s.maxSharePerDay;
      $('inpMaxPostDay').value = s.maxPostPerDay;
      $('inpMaxBumpDay').value = s.maxBumpPerDay;
      $('inpMaxHour').value = s.maxPerHour;
      $('inpShareGap').value = s.shareSameUrlGapSecs;
      $('inpMinGap').value = s.minGapSecs;
      $('inpMaxGap').value = s.maxGapSecs;
      $('inpStartHour').value = s.activeStartHour;
      $('inpEndHour').value = s.activeEndHour;
      $('selIconOpenMode').value = s.iconOpenMode || 'full_panel';
      $('chkShowFloatingDock').checked = s.showFloatingDock !== false;
      $('chkRequirePage').checked = Boolean(s.requirePageProfile);
      $('chkSelfCheck').checked = Boolean(s.enableSelfCheck30m);
      $('chkAllowPhone').checked = Boolean(s.allowPhoneInComment);
      $('txtProtectedPages').value = (s.protectedPageKeywords || []).join(', ');
    }

    const activeLocks = Object.entries(st.locks || {}).filter(([, v]) => v && v.lockedUntil > Date.now());
    $('lockCard').classList.toggle('hidden', !activeLocks.length);
    if (activeLocks.length) {
      $('lockList').innerHTML = activeLocks
        .map(([k, v]) => `• <strong>${esc(k)}</strong>: ${esc(v.reason)} (hết khóa: ${fmtTime(v.lockedUntil)})`)
        .join('<br/>');
    }
  }

  async function openDraftFor(taskId) {
    activeDraftTaskId = taskId;
    $('statusLine').textContent = '⏳ Đang kiểm tra & soạn nội dung cho tác vụ...';
    const r = await bg({ type: 'DRAFT_TASK', id: taskId });
    await reloadState();
    if (!r.ok) {
      $('statusLine').textContent = `⚠️ ${r.error}`;
      return;
    }
    const t = r.task || (state?.taskQueue || []).find((q) => q.id === taskId);
    $('draftBox').classList.remove('hidden');
    $('draftTitle').textContent = `✍️ Duyệt [${actionLabel(t?.actionType)}]`;
    $('draftMeta').textContent = `${t?.commentCount >= 0 ? t.commentCount + ' CMT · ' : ''}${r.provider || ''}`;
    $('draftSnippet').textContent = t?.snippet || t?.targetLabel || t?.postUrl || '';
    $('txtDraft').value = r.text || '';
    $('wrapSemiLike').classList.toggle('hidden', t?.actionType !== 'comment');
  }

  async function reloadState() {
    const res = await bg({ type: 'GET_STATE' });
    if (!res.ok) return;
    state = res.state;
    $('statusLine').textContent = state.statusMessage || 'Sẵn sàng.';
    renderIdentity(state.lastIdentity, state.settings);
    renderStats(state);
    renderQueue(state);
    renderPages(state);
    renderGroups(state);
    renderLeads(state);
    renderHistory(state);
    renderForms(state);
  }

  /* ==================== EVENTS ==================== */

  document.querySelectorAll('.tab').forEach((t) => {
    t.addEventListener('click', () => {
      document.querySelectorAll('.tab').forEach((x) => x.classList.remove('active'));
      document.querySelectorAll('.tab-panel').forEach((x) => x.classList.remove('active'));
      t.classList.add('active');
      $(`tab-${t.dataset.tab}`).classList.add('active');
    });
  });

  $('modeSemi').addEventListener('click', async () => {
    await bg({ type: 'STOP_ALL' });
    await bg({ type: 'SAVE_SETTINGS', settings: { mode: 'semi_auto' } });
    await reloadState();
  });
  $('modeAuto').addEventListener('click', async () => {
    await bg({ type: 'SAVE_SETTINGS', settings: { mode: 'auto' } });
    await reloadState();
  });
  $('btnOpenFullPanel').addEventListener('click', () => bg({ type: 'OPEN_FULL_PANEL', mode: 'tab' }));
  $('btnOpenPopupWin').addEventListener('click', () => bg({ type: 'OPEN_FULL_PANEL', mode: 'window' }));
  $('btnStartAuto').addEventListener('click', async () => { await bg({ type: 'START_AUTO' }); await reloadState(); });
  $('btnStopAll').addEventListener('click', async () => { await bg({ type: 'STOP_ALL' }); await reloadState(); });
  $('btnRefreshId').addEventListener('click', async () => {
    const r = await bg({ type: 'REFRESH_IDENTITY' });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });

  // Tab 1: CMT & Queue
  $('btnScanTab').addEventListener('click', async () => {
    $('statusLine').textContent = '🔎 Đang quét bài trên tab Facebook...';
    const r = await bg({ type: 'SCAN_ACTIVE_TAB', rotatePages: $('chkRotateCmtPages').checked });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnAddCmtLinks').addEventListener('click', async () => {
    const text = $('txtCmtLinks').value.trim();
    if (!text) return;
    await bg({ type: 'ADD_CMT_LINKS', text, rotatePages: $('chkRotateCmtPages').checked });
    $('txtCmtLinks').value = '';
    await reloadState();
  });
  $('btnClearQueue').addEventListener('click', async () => {
    await bg({ type: 'CLEAR_TASKS' });
    activeDraftTaskId = null;
    $('draftBox').classList.add('hidden');
    await reloadState();
  });
  $('btnRedraft').addEventListener('click', () => { if (activeDraftTaskId) openDraftFor(activeDraftTaskId); });
  $('btnFillOnly').addEventListener('click', async () => {
    if (!activeDraftTaskId) return;
    const r = await bg({
      type: 'RUN_TASK_SEMI',
      id: activeDraftTaskId,
      text: $('txtDraft').value,
      submit: false,
      shouldLike: $('chkSemiLike').checked,
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnFillAndSend').addEventListener('click', async () => {
    if (!activeDraftTaskId) return;
    const r = await bg({
      type: 'RUN_TASK_SEMI',
      id: activeDraftTaskId,
      text: $('txtDraft').value,
      submit: true,
      shouldLike: $('chkSemiLike').checked,
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    else {
      activeDraftTaskId = null;
      $('draftBox').classList.add('hidden');
    }
    await reloadState();
  });

  // Tab 2: Pages
  $('btnScanPages').addEventListener('click', async () => {
    $('statusLine').textContent = '🔎 Đang quét danh sách Fanpage...';
    const r = await bg({ type: 'SCAN_MY_PAGES' });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnSelectAllPages').addEventListener('click', async () => {
    await bg({ type: 'SELECT_ALL_PAGES', selected: true });
    await reloadState();
  });
  $('btnDeselectAllPages').addEventListener('click', async () => {
    await bg({ type: 'SELECT_ALL_PAGES', selected: false });
    await reloadState();
  });
  $('btnAddManualPages').addEventListener('click', async () => {
    const text = $('txtManualPages').value.trim();
    if (!text) return;
    await bg({ type: 'ADD_MANUAL_PAGES', text });
    $('txtManualPages').value = '';
    await reloadState();
  });
  $('btnAddCreatePages').addEventListener('click', async () => {
    const text = $('txtCreatePages').value.trim();
    if (!text) return;
    await bg({ type: 'ADD_PAGE_CREATE_ITEMS', text });
    $('txtCreatePages').value = '';
    await reloadState();
  });
  $('btnFillNextPage').addEventListener('click', async () => {
    const r = await bg({ type: 'FILL_NEXT_CREATE_PAGE' });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });

  // Tab 3: Campaigns (Groups, Share, Post, Bump)
  $('selGroupFilter').addEventListener('change', () => { if (state) renderGroups(state); });
  $('btnSelectAllGroups').addEventListener('click', async () => {
    await bg({ type: 'SELECT_GROUPS_BY_CATEGORY', category: $('selGroupFilter').value || 'all', selected: true });
    await reloadState();
  });
  $('btnDeselectAllGroups').addEventListener('click', async () => {
    await bg({ type: 'SELECT_GROUPS_BY_CATEGORY', category: $('selGroupFilter').value || 'all', selected: false });
    await reloadState();
  });
  $('btnScanGroups').addEventListener('click', async () => {
    $('statusLine').textContent = '🔎 Đang quét danh sách Nhóm đã tham gia...';
    const r = await bg({ type: 'SCAN_MY_GROUPS', category: $('inpGroupCat').value.trim() });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnAddManualGroups').addEventListener('click', async () => {
    const text = $('txtManualGroups').value.trim();
    if (!text) return;
    await bg({ type: 'ADD_MANUAL_GROUPS', text, category: $('inpGroupCat').value.trim() });
    $('txtManualGroups').value = '';
    await reloadState();
  });
  $('btnBuildShare').addEventListener('click', async () => {
    const r = await bg({
      type: 'BUILD_SHARE_CAMPAIGN',
      urlsText: $('txtShareUrls').value,
      targetMode: $('selShareMode').value,
      captionTemplate: $('txtShareCaption').value,
      useAiRewrite: $('chkShareAi').checked,
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    else $('txtShareUrls').value = '';
    await reloadState();
  });
  $('inpPostImages').addEventListener('change', async (e) => {
    const files = [...(e.target.files || [])].slice(0, 4);
    pendingPostImages = [];
    for (const f of files) {
      const c = await compressImageFile(f);
      if (c) pendingPostImages.push(c);
    }
    $('imgPreviewCount').textContent = pendingPostImages.length
      ? `✅ Đã chọn ${pendingPostImages.length} ảnh (sẽ tự đổi mã hash SHA-256 riêng cho từng bài đăng).`
      : 'Chưa chọn ảnh.';
  });
  $('btnBuildPost').addEventListener('click', async () => {
    const r = await bg({
      type: 'BUILD_GROUP_POST_CAMPAIGN',
      destMode: $('selPostMode').value,
      content: $('txtPostContent').value,
      useAiRewrite: $('chkPostAi').checked,
      images: pendingPostImages,
    });
    if (!r.ok) {
      $('statusLine').textContent = `⚠️ ${r.error}`;
    } else {
      pendingPostImages = [];
      $('inpPostImages').value = '';
      $('imgPreviewCount').textContent = 'Chưa chọn ảnh.';
    }
    await reloadState();
  });
  $('btnPullBumpFromHist').addEventListener('click', () => {
    const isPostPermalink = (u) => /\/(?:posts|permalink|reel|videos)\/|[?&](?:story_fbid|fbid)=/i.test(String(u || ''));
    const postLinks = [...new Set(
      (state?.history || [])
        .filter((h) => (h.actionType === 'group_post' || h.actionType === 'bump') && h.status === 'sent' && isPostPermalink(h.postUrl))
        .map((h) => h.postUrl)
    )].slice(0, 15);
    if (!postLinks.length) {
      $('statusLine').textContent = '⚠️ Chưa có link bài viết cụ thể (/posts/...) trong Nhật ký — hãy dán trực tiếp link bài cần Up tin.';
      return;
    }
    $('txtBumpUrls').value = postLinks.join('\n');
    $('statusLine').textContent = `📥 Đã lấy ${postLinks.length} link bài viết từ Nhật ký vào ô Up tin.`;
  });
  $('btnBuildBump').addEventListener('click', async () => {
    const r = await bg({
      type: 'BUILD_BUMP_CAMPAIGN',
      urlsText: $('txtBumpUrls').value,
      templateText: $('inpBumpTpl').value,
      useAiRewrite: false,
      rotatePages: $('chkRotateBumpPages').checked,
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    else $('txtBumpUrls').value = '';
    await reloadState();
  });
  $('btnRequeueBumps').addEventListener('click', async () => {
    const r = await bg({
      type: 'REQUEUE_DONE_BUMPS',
      rotatePages: $('chkRotateBumpPages').checked,
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });

  // Tab 4: Leads
  $('btnScanLeads').addEventListener('click', async () => {
    $('statusLine').textContent = '🧲 Đang quét bình luận trên bài viết đang mở...';
    const r = await bg({ type: 'SCAN_COMMENT_LEADS', maxExpand: Number($('inpMaxExpand').value || 4) });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnExportLeadsCsv').addEventListener('click', () => {
    const leads = state?.commentLeads || [];
    downloadCsv(
      `khach-binh-luan-${localDayKey()}.csv`,
      ['Ten_FB', 'UID', 'Link_FB', 'SDT', 'Email', 'Noi_dung_CMT', 'Bai_nguon', 'Thoi_gian_quet'],
      leads.map((l) => [l.author, l.uid, l.profileUrl, l.phones, l.emails, l.comment, l.sourcePostUrl, fmtTime(l.scannedAt)])
    );
  });
  $('btnClearLeads').addEventListener('click', async () => { await bg({ type: 'CLEAR_LEADS' }); await reloadState(); });

  // Tab 5: Config & Backup
  $('btnTestAi').addEventListener('click', async () => {
    $('statusLine').textContent = '🔌 Đang kiểm tra kết nối AI...';
    const r = await bg({
      type: 'TEST_AI_CONNECTION',
      settings: {
        aiProvider: $('selProvider').value,
        aiEndpoint: $('inpEndpoint').value.trim(),
        aiModel: $('inpModel').value.trim(),
        aiApiKey: $('inpApiKey').value.trim(),
      },
    });
    if (!r.ok) $('statusLine').textContent = `⚠️ ${r.error}`;
    await reloadState();
  });
  $('btnSaveAllConfig').addEventListener('click', async () => {
    const parseList = (s) => String(s || '').split(/[,\n]/).map((x) => x.trim()).filter(Boolean);
    await bg({
      type: 'SAVE_SETTINGS',
      settings: {
        aiProvider: $('selProvider').value,
        aiEndpoint: $('inpEndpoint').value.trim(),
        aiModel: $('inpModel').value.trim(),
        aiApiKey: $('inpApiKey').value.trim(),
        pagePersona: $('txtPersona').value.trim(),
        spintaxTemplates: $('txtSpintax').value.split(/\r?\n/).map((x) => x.trim()).filter(Boolean),
        includeKeywords: parseList($('inpIncludeKw').value),
        excludeKeywords: parseList($('txtExcludeKw').value),
        minPostComments: Number($('inpMinComments').value),
        maxPerDay: Number($('inpMaxDay').value),
        maxSharePerDay: Number($('inpMaxShareDay').value),
        maxPostPerDay: Number($('inpMaxPostDay').value),
        maxBumpPerDay: Number($('inpMaxBumpDay').value),
        maxPerHour: Number($('inpMaxHour').value),
        shareSameUrlGapSecs: Number($('inpShareGap').value),
        minGapSecs: Number($('inpMinGap').value),
        maxGapSecs: Number($('inpMaxGap').value),
        activeStartHour: Number($('inpStartHour').value),
        activeEndHour: Number($('inpEndHour').value),
        iconOpenMode: $('selIconOpenMode').value,
        showFloatingDock: $('chkShowFloatingDock').checked,
        requirePageProfile: $('chkRequirePage').checked,
        enableSelfCheck30m: $('chkSelfCheck').checked,
        allowPhoneInComment: $('chkAllowPhone').checked,
        protectedPageKeywords: parseList($('txtProtectedPages').value),
      },
    });
    await reloadState();
  });
  $('btnUnlockAll').addEventListener('click', async () => { await bg({ type: 'UNLOCK_PAGE' }); await reloadState(); });
  $('btnExportBackup').addEventListener('click', async () => {
    const r = await bg({ type: 'EXPORT_BACKUP' });
    if (!r.ok) return;
    const blob = new Blob([JSON.stringify(r.backup, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `fanpage-safe-backup-${localDayKey()}.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });
  $('inpImportBackup').addEventListener('change', async (e) => {
    const f = e.target.files?.[0];
    if (!f) return;
    try {
      const parsed = JSON.parse(await f.text());
      await bg({ type: 'IMPORT_BACKUP', backup: parsed });
      await reloadState();
    } catch {
      $('statusLine').textContent = '⚠️ File Backup JSON không hợp lệ.';
    }
    e.target.value = '';
  });

  // Tab 6: History
  $('selHistFilter').addEventListener('change', () => { if (state) renderHistory(state); });
  $('btnCheckNow').addEventListener('click', async () => {
    $('statusLine').textContent = '🔍 Đang chạy tự check 30p...';
    await bg({ type: 'RUN_SELF_CHECK_NOW' });
    await reloadState();
  });
  $('btnExportCsv').addEventListener('click', () => {
    const hist = state?.history || [];
    downloadCsv(
      `nhat-ky-fanpage-safe-${localDayKey()}.csv`,
      ['Thoi_gian', 'Loai', 'Fanpage', 'Dich', 'Link', 'Noi_dung', 'Trang_thai', 'Check_30p', 'Ghi_chu'],
      hist.map((h) => [fmtTime(h.ts), actionLabel(h.actionType), h.pageName, h.targetLabel, h.postUrl, h.text, h.status, h.selfCheckStatus, h.note])
    );
  });

  chrome.runtime.onMessage.addListener((msg) => {
    if (msg?.type === 'STATE_UPDATED') reloadState();
  });

  reloadState().then(() => bg({ type: 'REFRESH_IDENTITY' }).then(() => reloadState()));
  setInterval(() => { if (state) renderStats(state); }, 5000);
})();
