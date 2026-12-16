(() => {
  const draftEditor = $('#fp-personal-editor');
  const draftForm = $('#fp-personal-form');
  const agentDialog = $('#fp-personal-agent');
  const agentForm = $('#fp-personal-agent-form');
  const inviteEditor = $('#fp-invite-editor');
  const inviteForm = $('#fp-invite-form');
  const confirmDialog = $('#fp-personal-confirm');
  const confirmForm = $('#fp-personal-confirm-form');
  const vietnamDay = new Intl.DateTimeFormat('sv-SE', {timeZone: 'Asia/Ho_Chi_Minh'});
  const dayLabel = new Intl.DateTimeFormat('vi-VN', {timeZone: 'UTC', dateStyle: 'short'});
  const dayMs = 86400000;
  const inviteLabels = {
    pending: 'Chờ mở Facebook', in_progress: 'Đang xử lý',
    done: 'Đã gửi lời mời', unavailable: 'Facebook không hiện nút mời',
  };
  const inviteKinds = {
    page: 'Mời theo dõi Fanpage HeyBay', group: 'Mời vào nhóm', friend: 'Kết bạn với người quen',
  };
  const draftStatus = '#fp-personal-list-status';
  const inviteStatus = '#fp-invite-list-status';
  let drafts;
  let tasks;
  let editing;
  let confirming;
  let weekOffset = 0;
  let inviteHistory = false;

  async function call(resource, body) {
    const request = body ? {
      method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
    } : undefined;
    const response = await fetch('api/fanpage/personal/' + resource, request);
    if (!response.ok) {
      const message = await response.text();
      throw new Error(message || 'Không tải được dữ liệu. Vui lòng thử lại.');
    }
    return response.json();
  }

  function feedback(id, message, isError = false) {
    const node = $(id);
    node.textContent = message;
    node.dataset.error = String(isError);
  }

  function button(scope, action, id, title, primary = false) {
    const style = primary ? 'task-primary sm' : 'ghost sm';
    return `<button type="button" class="${style}" data-${scope}="${action}" data-id="${Number(id)}">${title}</button>`;
  }

  function facebookLink(url, title) {
    return `<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${esc(title)}</a>`;
  }

  function setMarkup(id, html) {
    const node = $(id);
    if (node.renderedMarkup === html) return;
    node.innerHTML = html;
    node.renderedMarkup = html;
  }

  function draftLine(draft, isDue) {
    const action = (key, title, primary) => button('personal-action', key, draft.id, title, primary);
    const time = draft.scheduled_at.slice(11, 16);
    const day = dayLabel.format(new Date(draft.scheduled_at.slice(0, 10) + 'T00:00:00Z'));
    let status = 'Chờ duyệt', tone = 'attention';
    let actions = action('approve', 'Duyệt bài', true) + action('edit', 'Sửa');
    if (draft.status === 'approved') {
      status = isDue ? 'Đến giờ đăng' : 'Đã duyệt · chờ đến giờ';
      tone = isDue ? 'attention' : '';
      actions = action('autopost', '🚀 Đăng tự động lên tường', true) +
        action('copy', 'Sao chép nội dung') +
        facebookLink(draft.profile_url, 'Mở trang cá nhân') + action('confirm', 'Xác nhận đã đăng') +
        action('edit', 'Sửa');
    }
    if (draft.status === 'published') {
      status = 'Đã đăng';
      tone = 'complete';
      actions = facebookLink(draft.permalink, 'Mở bài đã đăng');
    }
    const caption = draft.caption.length > 110 || draft.caption.includes('\n')
      ? `<details class="task-caption"><summary>${esc(draft.caption.slice(0, 110))}</summary><p>${esc(draft.caption)}</p></details>`
      : `<div class="task-caption"><p>${esc(draft.caption)}</p></div>`;
    return `<li class="task-line"><div>
      <div class="task-line-head"><strong>${esc(draft.owner)}</strong><span class="task-status" data-tone="${tone}">${status}</span></div>
      <p class="task-meta"><time datetime="${esc(draft.scheduled_at)}">${time} · ${day}</time></p>
      ${caption}
      </div><div class="task-actions">${actions}</div></li>`;
  }

  function isDue(draft, now) {
    return draft.status === 'approved' && Date.parse(draft.scheduled_at) <= now;
  }

  function renderDrafts() {
    if (!drafts) return;
    const now = Date.now();
    const today = new Date(vietnamDay.format(now) + 'T00:00:00Z');
    const monday = new Date(today.getTime() + (weekOffset * 7 - (today.getUTCDay() + 6) % 7) * dayMs);
    const sunday = new Date(monday.getTime() + 6 * dayMs);
    const start = monday.toISOString().slice(0, 10);
    const end = sunday.toISOString().slice(0, 10);
    const week = drafts.filter(draft => {
      const day = draft.scheduled_at.slice(0, 10);
      return day >= start && day <= end;
    });
    $('#fp-personal-week-label').textContent = dayLabel.format(monday) + ' – ' + dayLabel.format(sunday);
    setMarkup('#fp-personal-list', week.map(draft => draftLine(draft, isDue(draft, now))).join('') ||
      '<li class="task-empty">Tuần này chưa có bài. Chọn tuần khác hoặc bấm Soạn bài.</li>');

    const due = drafts.filter(draft => isDue(draft, now));
    const review = drafts.filter(draft => draft.status === 'draft');
    const section = (label, rows, due) => rows.length ? `<h3 class="task-group-title">${label} (${rows.length})</h3>
      <ul class="task-list" aria-label="${label}">${rows.map(draft => draftLine(draft, due)).join('')}</ul>` : '';
    setMarkup('#fp-personal-work', section('Đến giờ đăng', due, true) +
      section('Chờ duyệt', review, false) ||
      '<p class="task-empty">Chưa có bài cần xử lý. Bạn có thể soạn bài mới hoặc xem lịch tuần.</p>');
  }

  function renderInvites() {
    if (!tasks) return;
    const active = tasks.filter(task => task.status === 'pending' || task.status === 'in_progress');
    $('#fp-invite-active').textContent = 'Cần xử lý (' + active.length + ')';
    const rows = inviteHistory ? tasks.filter(task => !active.includes(task)) :
      [...active.filter(task => task.status === 'in_progress'), ...active.filter(task => task.status === 'pending')];
    setMarkup('#fp-invite-list', rows.map(task => {
      const action = (key, title, primary) => button('invite-action', key, task.id, title, primary);
      let actions = '';
      if (task.status === 'pending') actions = action('open', 'Mở Facebook', true);
      if (task.status === 'in_progress') {
        actions = action('done', 'Đã gửi lời mời', true) +
          action('unavailable', 'Không có nút mời') + action('open', 'Mở lại Facebook');
      }
      const tone = task.status === 'done' ? 'complete' : task.status === 'in_progress' ? 'attention' : '';
      const target = new URL(task.destination_url);
      return `<li class="task-line"><div>
        <div class="task-line-head"><strong>${esc(inviteKinds[task.kind])}</strong><span class="task-status" data-tone="${tone}">${esc(inviteLabels[task.status])}</span></div>
        <p class="task-meta">${esc(task.owner)} · ${esc(target.pathname + target.search)}</p>
        </div><div class="task-actions">${actions}</div></li>`;
    }).join('') || (inviteHistory
      ? '<li class="task-empty">Chưa có lời mời nào được ghi kết quả.</li>'
      : '<li class="task-empty">Chưa có lời mời cần xử lý. Bấm Tạo việc mời để bắt đầu.</li>'));
  }

  let draftRead = 0;
  async function loadDrafts(message = '') {
    const sequence = ++draftRead;
    try {
      const data = await call('profile-drafts');
      if (sequence !== draftRead) return;
      drafts = data.drafts;
      feedback(draftStatus, message);
      renderDrafts();
    } catch (error) {
      if (sequence === draftRead) feedback(draftStatus, error.message, true);
    }
  }

  let inviteRead = 0;
  async function loadInvites(message = '') {
    const sequence = ++inviteRead;
    try {
      const data = await call('invite-tasks');
      if (sequence !== inviteRead) return;
      tasks = data.tasks;
      feedback(inviteStatus, message);
      renderInvites();
    } catch (error) {
      if (sequence === inviteRead) feedback(inviteStatus, error.message, true);
    }
  }

  async function runButton(control, statusId, operation) {
    const dialog = control.closest('dialog');
    control.disabled = true;
    if (dialog) dialog.setAttribute('aria-busy', 'true');
    feedback(statusId, '');
    try {
      await operation();
    } catch (error) {
      feedback(statusId, error.message, true);
    } finally {
      control.disabled = false;
      if (dialog) dialog.removeAttribute('aria-busy');
    }
  }

  function bindClose(dialog, buttonId) {
    const busy = () => dialog.hasAttribute('aria-busy');
    $(buttonId).onclick = () => { if (!busy()) dialog.close(); };
    dialog.addEventListener('cancel', event => { if (busy()) event.preventDefault(); });
  }

  function openDraft(draft) {
    editing = draft;
    draftForm.reset();
    feedback('#fp-personal-form-status', '');
    $('#fp-personal-title').textContent = draft ? 'Sửa bài cá nhân' : 'Soạn bài cá nhân';
    if (draft) {
      for (const field of ['owner', 'profile_url', 'caption', 'scheduled_at']) {
        draftForm.elements[field].value = field === 'scheduled_at' ? draft[field].slice(0, 16) : draft[field];
      }
    }
    draftEditor.showModal();
  }

  $('#fp-personal-new').onclick = () => openDraft();
  bindClose(draftEditor, '#fp-personal-cancel');
  bindClose(agentDialog, '#fp-agent-close');
  bindClose(confirmDialog, '#fp-personal-confirm-cancel');
  bindClose(inviteEditor, '#fp-invite-cancel');

  function requireAgentProfile() {
    const required = agentForm.elements.enabled.checked;
    agentForm.elements.owner.required = required;
    agentForm.elements.profile_url.required = required;
  }
  agentForm.elements.enabled.onchange = requireAgentProfile;
  $('#fp-personal-agent-open').onclick = event => {
    runButton(event.currentTarget, draftStatus, async () => {
      const config = await call('draft-agent');
      for (const field of ['owner', 'profile_url', 'topic', 'reminder_time']) {
        agentForm.elements[field].value = config[field];
      }
      agentForm.elements.enabled.checked = config.enabled;
      requireAgentProfile();
      feedback('#fp-agent-status', config.prepared ? 'Hôm nay đã có một bài soạn tự động.' : '');
      agentDialog.showModal();
    });
  };
  agentForm.onsubmit = event => {
    event.preventDefault();
    if (agentDialog.hasAttribute('aria-busy')) return;
    const settings = Object.fromEntries(new FormData(agentForm));
    runButton(event.submitter, '#fp-agent-status', async () => {
      const result = await call('draft-agent', {
        ...settings, action: 'configure', enabled: agentForm.elements.enabled.checked,
      });
      agentDialog.close();
      feedback(draftStatus, result.enabled ? 'Soạn tự động đã bật. Kiểm tra bài mới sau 16:00.' : 'Đã tắt soạn tự động.');
    });
  };

  draftForm.onsubmit = event => {
    event.preventDefault();
    if (draftEditor.hasAttribute('aria-busy')) return;
    const body = Object.fromEntries(new FormData(draftForm));
    if (editing) Object.assign(body, {action: 'edit', id: editing.id, revision: editing.revision});
    else body.action = 'create';
    runButton(event.submitter, '#fp-personal-form-status', async () => {
      await call('profile-drafts', body);
      draftEditor.close();
      showWeek(false);
      await loadDrafts('Đã lưu bài. Bài đang chờ duyệt.');
      $('#fp-personal-show-work').focus();
    });
  };
  $('#fp-personal-polish').onclick = event => {
    if (draftEditor.hasAttribute('aria-busy')) return;
    runButton(event.currentTarget, '#fp-personal-form-status', async () => {
      const field = draftForm.elements.caption;
      const before = field.value;
      const polished = await call('caption', {caption: before});
      if (field.value !== before) return;
      field.value = polished.caption;
      feedback('#fp-personal-form-status', polished.caption === before ? 'Câu chữ đã gọn.' : 'Đã chỉnh câu chữ. Đọc lại trước khi lưu.');
    });
  };

  $('#facebook-tasks-personal').addEventListener('click', event => {
    const control = event.target.closest('[data-personal-action]');
    if (!control) return;
    const draft = drafts.find(item => item.id === Number(control.dataset.id));
    if (!draft) return;
    const action = control.dataset.personalAction;
    if (action === 'edit') openDraft(draft);
    if (action === 'copy') {
      runButton(control, draftStatus, async () => {
        await navigator.clipboard.writeText(draft.caption);
        feedback(draftStatus, 'Đã sao chép. Mở trang cá nhân để dán và đăng.');
      });
    }
    if (action === 'autopost') {
      runButton(control, draftStatus, async () => {
        const picked = $('#fp-personal-autopost-acc')?.value || 'main';
        feedback(draftStatus, `⏳ Đang mở phiên ${picked} để đăng tự động lên tường cá nhân...`);
        const resp = await fetch('api/fanpage/personal-auto-publish', {
          method: 'POST',
          headers: {'Content-Type': 'application/json'},
          body: JSON.stringify({profile: picked, content: draft.caption}),
        });
        const res = await resp.json().catch(() => ({ok: false, error: 'Lỗi phản hồi máy chủ'}));
        if (!res.ok) throw new Error(res.error || 'Chưa đăng tự động được.');
        const autoUrl = draft.profile_url && draft.profile_url.startsWith('http') ? draft.profile_url : 'https://www.facebook.com/me';
        await call('profile-drafts', {
          action: 'confirm', id: draft.id, revision: draft.revision,
          permalink: autoUrl, posted_by_owner: true,
        }).catch(() => {});
        await loadDrafts(`✅ Đã đăng tự động lên tường cá nhân bằng ${picked}!`);
      });
    }
    if (action === 'approve') {
      runButton(control, draftStatus, async () => {
        await call('profile-drafts', {action, id: draft.id, revision: draft.revision});
        const message = Date.parse(draft.scheduled_at) <= Date.now()
          ? 'Đã duyệt. Bài đến giờ đăng.' : 'Đã duyệt. Xem giờ nhắc trong Lịch tuần.';
        await loadDrafts(message);
        if (!control.isConnected) {
          const activeView = $('#fp-personal-week').hidden ? '#fp-personal-show-work' : '#fp-personal-show-week';
          $(activeView).focus();
        }
      });
    }
    if (action === 'confirm') {
      confirming = draft;
      confirmForm.reset();
      $('#fp-personal-confirm-owner').textContent = 'Người đăng · ' + draft.owner;
      feedback('#fp-personal-confirm-status', '');
      confirmDialog.showModal();
    }
  });
  confirmForm.onsubmit = event => {
    event.preventDefault();
    if (confirmDialog.hasAttribute('aria-busy')) return;
    runButton(event.submitter, '#fp-personal-confirm-status', async () => {
      await call('profile-drafts', {
        action: 'confirm', id: confirming.id, revision: confirming.revision,
        permalink: confirmForm.elements.permalink.value,
        posted_by_owner: confirmForm.elements.posted_by_owner.checked,
      });
      confirmDialog.close();
      await loadDrafts('Đã lưu link bài đăng. Bạn có thể mở lại từ Lịch tuần.');
      const activeView = $('#fp-personal-week').hidden ? '#fp-personal-show-work' : '#fp-personal-show-week';
      $(activeView).focus();
    });
  };

  function showWeek(show) {
    $('#fp-personal-show-work').setAttribute('aria-pressed', String(!show));
    $('#fp-personal-show-week').setAttribute('aria-pressed', String(show));
    $('#fp-personal-work').hidden = show;
    $('#fp-personal-week').hidden = !show;
  }
  $('#fp-personal-show-work').onclick = () => showWeek(false);
  $('#fp-personal-show-week').onclick = () => showWeek(true);
  $('#fp-personal-prev').onclick = () => { weekOffset -= 1; renderDrafts(); };
  $('#fp-personal-today').onclick = () => { weekOffset = 0; renderDrafts(); };
  $('#fp-personal-next').onclick = () => { weekOffset += 1; renderDrafts(); };

  function inviteField() {
    const kind = inviteForm.elements.kind.value;
    const destination = inviteForm.elements.destination_url;
    destination.required = kind !== 'page';
    destination.disabled = kind === 'page';
    $('#fp-invite-destination-field').hidden = kind === 'page';
    $('#fp-invite-destination-label').textContent = kind === 'group' ? 'Link nhóm đã chọn' : 'Link trang cá nhân của người quen';
  }
  inviteForm.elements.kind.onchange = inviteField;
  $('#fp-invite-new').onclick = () => {
    inviteForm.reset();
    inviteField();
    feedback('#fp-invite-form-status', '');
    inviteEditor.showModal();
  };
  inviteForm.onsubmit = event => {
    event.preventDefault();
    if (inviteEditor.hasAttribute('aria-busy')) return;
    const payload = {action: 'create', ...Object.fromEntries(new FormData(inviteForm))};
    runButton(event.submitter, '#fp-invite-form-status', async () => {
      await call('invite-tasks', payload);
      inviteEditor.close();
      showInviteHistory(false);
      await loadInvites('Đã tạo việc. Bấm Mở Facebook để bắt đầu.');
      $('#fp-invite-active').focus();
    });
  };

  function showInviteHistory(show) {
    inviteHistory = show;
    $('#fp-invite-active').setAttribute('aria-pressed', String(!show));
    $('#fp-invite-history').setAttribute('aria-pressed', String(show));
    renderInvites();
  }
  $('#fp-invite-active').onclick = () => showInviteHistory(false);
  $('#fp-invite-history').onclick = () => showInviteHistory(true);

  $('#fp-invite-list').addEventListener('click', event => {
    const control = event.target.closest('[data-invite-action]');
    if (!control) return;
    const action = control.dataset.inviteAction;
    const id = Number(control.dataset.id);
    runButton(control, inviteStatus, async () => {
      const tab = action === 'open' ? window.open('', '_blank') : null;
      if (action === 'open' && !tab) throw new Error('Cho phép mở tab Facebook rồi thử lại.');
      if (tab) tab.opener = null;
      try {
        const {task} = await call('invite-tasks', {action, id});
        if (tab) tab.location.replace(task.destination_url);
      } catch (error) {
        if (tab) tab.close();
        throw error;
      }
      await loadInvites(action === 'open'
        ? 'Đang xử lý. Quay lại đây để ghi kết quả sau khi thao tác trên Facebook.'
        : 'Đã ghi kết quả. Bạn có thể xem lại trong Đã ghi kết quả.');
      if (!control.isConnected) {
        const next = action === 'open' ? $(`[data-invite-action="done"][data-id="${id}"]`) : null;
        (next || $('#fp-invite-active')).focus();
      }
    });
  });

  const accPick = $('#fp-personal-acc-pick');
  if (accPick) {
    accPick.addEventListener('change', () => {
      const opt = accPick.selectedOptions[0];
      if (!opt || !opt.value) return;
      draftForm.elements.owner.value = opt.dataset.name || opt.value;
      draftForm.elements.profile_url.value = 'https://www.facebook.com/me';
    });
  }

  async function loadShareCoord() {
    const msgEl = $('#shc-msg');
    if (!msgEl) return;
    msgEl.textContent = '⏳ Đang đồng bộ Trưởng Điều Phối Share & Google Sheet…';
    try {
      const d = await (await fetch('api/share/coordinator')).json();
      if (!d || !d.ok) { msgEl.textContent = '⚠️ ' + (d?.error || 'Chưa đọc được dữ liệu điều phối'); return; }
      const c = d.counts || {};
      $('#shc-kpi-sheet').textContent = c.verified_on_sheet || 0;
      $('#shc-kpi-12m').textContent = c.awaiting_12m || 0;
      $('#shc-kpi-pending').textContent = c.pending_approval || 0;
      $('#shc-kpi-queued').textContent = c.queued_coordinator || 0;
      $('#shc-kpi-blocked').textContent = c.declined_or_blocked || 0;
      if (d.sheet_url && $('#shc-sheet-link')) $('#shc-sheet-link').href = d.sheet_url;
      const syncDetail = d.sheet_sync?.detail ? ` · Sheet: ${d.sheet_sync.detail}` : '';
      msgEl.textContent = `Cập nhật lúc ${new Date().toLocaleTimeString('vi-VN')} · Chỉ những bài đã xác minh LIVE mới được đẩy lên Google Sheet${syncDetail}`;
      const stBadge = st => {
        if (st === 'verified_posted' || st === 'posted') return '<span class="badge b-ok">✅ LIVE · Đã lên Sheet</span>';
        if (st === 'awaiting_confirm_posted') return '<span class="badge b-blue">🔍 Chờ 12p qua Admin Assist</span>';
        if (st === 'pending_approval') return '<span class="badge b-warn">⏳ Chờ QTV duyệt (45p→24h)</span>';
        if (st === 'queued_coordinator') return '<span class="badge">🎯 Đã giao Clone · chờ bắn</span>';
        if (st === 'declined_or_removed' || st === 'blocked_by_group_rules') return '<span class="badge b-warn">🛡️ QTV từ chối / Luật cấm</span>';
        return `<span class="badge">${esc(st || '—')}</span>`;
      };
      $('#shc-rows').innerHTML = (d.rows || []).map(r => {
        const rulesTag = r.rules_checked
          ? `<span class="badge ${r.allow_share ? 'b-ok' : 'b-warn'}">${r.allow_share ? '📜 Đã đọc luật' : '🚫 Cấm Share'}</span>`
          : '<span class="badge">📜 Đọc /about trước khi bấm</span>';
        const srcLink = r.source_post_url ? `<a href="${esc(r.source_post_url)}" target="_blank" rel="noopener"><b>${esc((r.brand||'').toUpperCase())}</b> #${esc((r.post_id||'').slice(-6))}</a>` : esc(r.post_id || '—');
        const liveLink = r.group_post_url ? `<a href="${esc(r.group_post_url)}" target="_blank" rel="noopener">🔗 Mở bài nhóm</a>` : '<span class="small mut">Chưa đẩy Sheet</span>';
        return `<tr>
          <td class="small mut">${esc(r.verified_at_ict || r.at_ict || '—')}</td>
          <td class="small">${srcLink}<div class="mut">${esc(r.cluster || '')}</div></td>
          <td class="small"><b><a href="https://www.facebook.com/groups/${esc(r.group)}" target="_blank" rel="noopener">${esc(r.group_name || r.group)}</a></b><div style="margin-top:3px">${rulesTag} <span class="mut">${esc((r.rules_summary || '').slice(0, 70))}</span></div></td>
          <td class="small"><b>${esc(r.profile_display || r.profile || '—')}</b><div class="mut">${esc(r.niche_label || '')}</div></td>
          <td class="small">${stBadge(r.status)}${r.note ? `<div class="mut" style="margin-top:3px">${esc(r.note.slice(0, 90))}</div>` : ''}</td>
          <td class="small">${liveLink}</td>
        </tr>`;
      }).join('') || '<tr><td colspan="6" class="mut">Chưa có bản ghi điều phối Share nào.</td></tr>';
    } catch (e) {
      msgEl.textContent = '⚠️ Không tải được bảng điều phối Share.';
    }
  }
  if ($('#shc-refresh')) $('#shc-refresh').onclick = loadShareCoord;
  if ($('#shc-verify-now')) $('#shc-verify-now').onclick = async () => {
    await fetch('api/share/verify-now', {method: 'POST'});
    if (typeof toast === 'function') toast('🔍 Đã kích hoạt quét xác nhận các bài Share đang chờ!');
    setTimeout(loadShareCoord, 2500);
  };

  $('[data-st="facebook-tasks"] [data-p="personal"]').addEventListener('click', () => loadDrafts());
  $('[data-st="facebook-tasks"] [data-p="share-coord"]')?.addEventListener('click', () => loadShareCoord());
  $('[data-st="facebook-tasks"] [data-p="invites"]').addEventListener('click', () => loadInvites());
  $('.nav-btn[data-t="facebook-tasks"]').addEventListener('click', () => {
    if ($('#facebook-tasks-personal').classList.contains('on')) loadDrafts();
    else if ($('#facebook-tasks-share-coord')?.classList.contains('on')) loadShareCoord();
    else loadInvites();
  });
  setInterval(() => {
    if ($('#sec-facebook-tasks').classList.contains('on') &&
        $('#facebook-tasks-personal').classList.contains('on') && !$('#sec-facebook-tasks dialog[open]')) renderDrafts();
  }, 15000);
})();

