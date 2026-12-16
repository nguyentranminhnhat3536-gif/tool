/* genlogin-suite.js — Giao diện quản trị chuẩn GenLogin 4.5.6 (Account Manager · Proxy Manager · Antidetect/Cache/Bookmarks/Extensions · Nội quy nhóm) */
(function () {
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const notify = (msg, kind) => {
    if (typeof window.toast === 'function') window.toast(msg, kind || '');
  };
  const $id = (id) => document.getElementById(id);

  let GL_DATA = null;
  let GL_TAB = 'accounts';
  let GL_LOADING = false;

  async function apiJson(url, opts) {
    const res = await fetch(url, opts || {});
    const txt = await res.text();
    try { return JSON.parse(txt); } catch { return { ok: false, error: txt.slice(0, 200) || ('HTTP ' + res.status) }; }
  }

  function switchGlTab(tab) {
    GL_TAB = tab;
    document.querySelectorAll('#gl-subtabs [data-gl-tab]').forEach((btn) => {
      btn.classList.toggle('on', btn.dataset.glTab === tab);
    });
    const panes = {
      accounts: ['gl-pane-accounts', 'cpl-card', 'acc-center-card'],
      proxies: ['gl-pane-proxies', 'acc-legacy-proxy-grid'],
      antidetect: ['gl-pane-antidetect'],
      rules: ['gl-pane-rules'],
    };
    const allIds = new Set(Object.values(panes).flat());
    const showIds = new Set(panes[tab] || panes.accounts);
    allIds.forEach((id) => {
      const el = $id(id);
      if (el) el.style.display = showIds.has(id) ? '' : 'none';
    });
  }

  function renderKpis(d) {
    const as = d.account_summary || {};
    const ps = d.proxy_summary || {};
    const gr = d.group_rules || [];
    const el = $id('gl-kpi-bar');
    if (!el) return;
    el.innerHTML = `
      <div class="stat"><div class="num">${as.total || 0}</div><div class="lbl">Hồ sơ FB (${as.active || 0} active · ${as.warming || 0} đang nuôi)</div></div>
      <div class="stat"><div class="num">${ps.total || 0}</div><div class="lbl">Proxy (${ps.live || 0} sống · ${ps.dead || 0} chết${ps.overloaded ? ' · ⚠️ ' + ps.overloaded + ' quá tải' : ''})</div></div>
      <div class="stat"><div class="num">${(as.total_cache_mb || 0).toFixed(1)} MB</div><div class="lbl">Cache dọn được / ${(as.total_profile_mb || 0).toFixed(0)} MB hồ sơ</div></div>
      <div class="stat"><div class="num">${gr.length}</div><div class="lbl">Nhóm FB đã đọc &amp; lưu nội quy</div></div>
    `;
  }

  function renderAccountsTable(d) {
    const tbody = $id('gl-acc-rows');
    if (!tbody) return;
    const q = ($id('gl-acc-search')?.value || '').trim().toLowerCase();
    const stFilter = $id('gl-acc-status-filter')?.value || 'all';
    const rows = (d.accounts || []).filter((r) => {
      if (stFilter !== 'all' && r.status !== stFilter) return false;
      if (q) {
        const hay = `${r.id} ${r.name} ${r.uid} ${r.tag} ${r.note} ${r.proxy_endpoint} ${r.proxy_ip} ${r.warming_stage}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
    if (!rows.length) {
      tbody.innerHTML = '<tr><td colspan="7" class="mut" style="text-align:center;padding:16px">Không có hồ sơ khớp bộ lọc.</td></tr>';
      return;
    }
    tbody.innerHTML = rows.map((r) => {
      const stBadge = r.status === 'blocked'
        ? `<span class="badge st-err" title="${esc(r.block_reason)}">🛑 Khóa</span>`
        : r.status === 'warming'
          ? `<span class="badge st-stopped">🌱 ${esc(r.warming_stage)}</span>`
          : `<span class="badge st-ok">✅ ${esc(r.warming_stage)}</span>`;
      const secBadges = [
        r.has_cookies ? '<span class="badge st-ok">Cookie</span>' : '<span class="badge b-mut">Chưa cookie</span>',
        r.has_2fa ? '<span class="badge b-acc">2FA</span>' : '',
        r.has_mail_oauth ? '<span class="badge b-mut">Mail</span>' : '',
        r.bookmarks_seeded ? '<span class="badge b-mut" title="Đã nạp Bookmarks tự nhiên">🔖</span>' : '',
      ].filter(Boolean).join(' ');
      const pxLive = r.proxy_live === true
        ? `<span class="badge st-ok">${esc(r.proxy_country || 'LIVE')} ${esc(r.proxy_ip)}</span>`
        : r.proxy_live === false
          ? '<span class="badge st-err">❌ Proxy chết</span>'
          : '<span class="badge b-mut">Chưa check</span>';
      const crowd = r.accounts_on_ip > 2
        ? `<span class="badge st-err" title="Nên giữ tối đa 2 nick / 1 IP dân cư">⚠️ ${r.accounts_on_ip} acc/IP</span>`
        : (r.accounts_on_ip ? `<span class="small mut">${r.accounts_on_ip} acc/IP</span>` : '');
      const tagHtml = r.tag ? `<span class="badge b-acc">${esc(r.tag)}</span> ` : '';
      return `<tr>
        <td>
          <b>${esc(r.name)}</b> <code class="small">${esc(r.id)}</code>
          <div class="small mut">${r.uid ? 'UID: ' + esc(r.uid) + ' · ' : ''}${tagHtml}${esc(r.note || '')}</div>
          <div class="small mut" style="font-size:11px;opacity:.85" title="Dấu vân tay Antidetect lớp 2">${esc(r.fp_summary || '')}</div>
        </td>
        <td>${stBadge}<div class="small mut" style="margin-top:3px">Nhóm đã vào: <b>${r.joined_groups || 0}</b></div></td>
        <td>${secBadges}</td>
        <td>
          <div class="small">${r.proxy_endpoint ? '<code>' + esc(r.proxy_endpoint) + '</code>' : '<span class="mut">Chưa gắn</span>'}</div>
          <div style="margin-top:3px">${r.proxy_endpoint ? pxLive + ' ' + crowd : ''}</div>
        </td>
        <td class="small"><b>${(r.profile_mb || 0).toFixed(1)} MB</b><div class="mut">Cache: ${(r.cache_mb || 0).toFixed(1)} MB</div></td>
        <td style="white-space:nowrap">
          <button type="button" class="ghost sm" data-gl-act="clear-cache" data-id="${esc(r.id)}" title="Dọn Cache giữ nguyên 100% Cookie &amp; IndexedDB">🧹 Cache</button>
          <button type="button" class="ghost sm" data-gl-act="seed-bm" data-id="${esc(r.id)}" title="Nạp Bookmarks tự nhiên cho hồ sơ này">🔖</button>
          <button type="button" class="ghost sm" data-gl-act="edit-acc-meta" data-id="${esc(r.id)}" data-tag="${esc(r.tag)}" data-note="${esc(r.note)}" title="Gắn Tag / Ghi chú">✏️</button>
        </td>
      </tr>`;
    }).join('');
  }

  function renderProxyTable(d) {
    const tbody = $id('gl-px-rows');
    if (!tbody) return;
    const tagSel = $id('gl-px-tag-filter');
    const curTag = tagSel ? tagSel.value : 'all';
    const tags = Array.from(new Set((d.proxies || []).map((p) => p.tag).filter(Boolean))).sort();
    if (tagSel) {
      tagSel.innerHTML = '<option value="all">Tất cả Tag (' + (d.proxies || []).length + ')</option>' +
        tags.map((t) => `<option value="${esc(t)}"${t === curTag ? ' selected' : ''}>${esc(t)}</option>`).join('');
    }
    const rows = (d.proxies || []).filter((p) => curTag === 'all' || p.tag === curTag);
    if (!rows.length) {
      tbody.innerHTML = '<tr><td colspan="7" class="mut" style="text-align:center;padding:16px">Chưa có Proxy nào trong kho.</td></tr>';
      return;
    }
    tbody.innerHTML = rows.map((p, idx) => {
      const h = p.health || {};
      const st = !h.checked
        ? '<span class="badge b-mut">Chưa kiểm tra</span>'
        : h.ok
          ? `<span class="badge st-ok">✅ LIVE · ${h.latency_ms}ms</span><div class="small mut">${esc(h.country || '')}${h.city ? ' · ' + esc(h.city) : ''}${h.timezone ? ' · ' + esc(h.timezone) : ''}</div><div class="small mut" style="font-size:11px">${esc(h.ip || '')}${h.isp ? ' · ' + esc(h.isp).slice(0, 32) : ''}</div>`
          : `<span class="badge st-err">❌ CHẾT</span><div class="small mut">${esc((h.error || '').slice(0, 60))}</div>`;
      const exp = p.expires_at
        ? (p.days_left !== null && p.days_left <= 5
            ? `<span class="badge st-err">${esc(p.expires_at)} (còn ${p.days_left}d)</span>`
            : `<span class="small">${esc(p.expires_at)}${p.days_left !== null ? ' (' + p.days_left + 'd)' : ''}</span>`)
        : '<span class="small mut">Không giới hạn</span>';
      const accPills = (p.accounts || []).length
        ? `<span class="badge ${p.overloaded ? 'st-err' : 'b-acc'}">${p.accounts_count} acc</span> <span class="small mut">${esc(p.accounts.join(', '))}</span>`
        : '<span class="badge b-mut">0 acc (Rảnh)</span>';
      return `<tr>
        <td class="small mut">${idx + 1}</td>
        <td><b><code>${esc(p.endpoint)}</code></b><div class="small mut">${esc(p.protocol)} · ${esc(p.masked)}</div></td>
        <td>${p.tag ? '<span class="badge b-mut">' + esc(p.tag) + '</span>' : '<span class="mut">—</span>'}${p.note ? '<div class="small mut">' + esc(p.note) + '</div>' : ''}</td>
        <td>${exp}</td>
        <td>${accPills}</td>
        <td>${st}</td>
        <td style="white-space:nowrap">
          <button type="button" class="ghost sm" data-gl-act="check-px" data-ep="${esc(p.endpoint)}">🔌 Check</button>
          <button type="button" class="ghost sm" data-gl-act="assign-px" data-ep="${esc(p.endpoint)}">🔗 Gán acc</button>
          <button type="button" class="ghost sm" data-gl-act="edit-px" data-ep="${esc(p.endpoint)}" data-tag="${esc(p.tag)}" data-exp="${esc(p.expires_at)}" data-note="${esc(p.note)}">✏️</button>
          ${p.accounts_count === 0 ? `<button type="button" class="danger sm" data-gl-act="del-px" data-ep="${esc(p.endpoint)}">🗑</button>` : ''}
        </td>
      </tr>`;
    }).join('');
  }

  function renderSettingsAndExtensions(d) {
    const s = d.settings || {};
    const setChk = (id, val) => { const el = $id(id); if (el) el.checked = !!val; };
    const setVal = (id, val) => { const el = $id(id); if (el) el.value = val == null ? '' : String(val); };
    setChk('gl-set-check-px', s.check_proxy_before_open !== false);
    setChk('gl-set-auto-cache', s.auto_clear_cache_on_close !== false);
    setChk('gl-set-auto-tz', s.auto_timezone_from_ip !== false);
    setChk('gl-set-auto-geo', s.auto_geolocation_from_ip !== false);
    setChk('gl-set-rects', s.client_rects_noise !== false);
    setChk('gl-set-audio', s.audio_noise !== false);
    setChk('gl-set-fonts', s.fonts_noise !== false);
    setChk('gl-set-auto-bm', s.auto_seed_bookmarks !== false);
    setVal('gl-set-canvas', s.canvas_mode || 'off');
    setVal('gl-set-webrtc', s.webrtc_mode || 'altered');
    setVal('gl-set-args', s.common_chrome_args || '');
    setVal('gl-set-bookmarks', s.bookmarks_text || '');

    const extBox = $id('gl-ext-rows');
    if (extBox) {
      const exts = s.extensions || [];
      if (!exts.length) {
        extBox.innerHTML = '<tr><td colspan="4" class="mut" style="text-align:center;padding:12px">Chưa thêm Extension chung nào (nhập đường dẫn thư mục chứa <code>manifest.json</code> ở trên).</td></tr>';
      } else {
        extBox.innerHTML = exts.map((e) => `<tr>
          <td><b>${esc(e.name)}</b> <span class="badge b-mut">v${esc(e.version || '1.0')} · MV${e.manifest_version || 3}</span><div class="small mut"><code>${esc(e.path)}</code></div></td>
          <td>${e.enabled ? '<span class="badge st-ok">Đang BẬT</span>' : '<span class="badge b-mut">Đang TẮT</span>'}</td>
          <td class="small mut">${(e.disabled_profiles || []).length ? 'Loại trừ: ' + esc(e.disabled_profiles.join(', ')) : 'Áp dụng tất cả'}</td>
          <td style="white-space:nowrap">
            <button type="button" class="ghost sm" data-gl-act="ext-toggle" data-id="${esc(e.id)}" data-en="${e.enabled ? '0' : '1'}">${e.enabled ? '⏸ Tắt' : '▶ Bật'}</button>
            <button type="button" class="ghost sm" data-gl-act="ext-restrict" data-id="${esc(e.id)}" data-dis="${esc((e.disabled_profiles || []).join(','))}">🚫 Loại trừ acc</button>
            <button type="button" class="danger sm" data-gl-act="ext-del" data-id="${esc(e.id)}">🗑</button>
          </td>
        </tr>`).join('');
      }
    }
  }

  function renderGroupRules(d) {
    const tbody = $id('gl-rules-rows');
    if (!tbody) return;
    const rows = d.group_rules || [];
    if (!rows.length) {
      tbody.innerHTML = '<tr><td colspan="5" class="mut" style="text-align:center;padding:16px">Chưa có nhóm nào trong cache nội quy (tự động cập nhật khi acc đi quét / tham gia / share / bình luận).</td></tr>';
      return;
    }
    tbody.innerHTML = rows.map((r) => {
      const modeBadge = r.comment_mode === 'blocked_commercial'
        ? '<span class="badge st-err">🛑 Chặn dịch vụ</span>'
        : r.comment_mode === 'helpful_only_no_promo'
          ? '<span class="badge st-stopped">🛡️ Hữu ích thuần (0 tag/link/SĐT)</span>'
          : r.comment_mode === 'no_link_no_phone'
            ? '<span class="badge b-acc">⚠️ 0 Link / 0 SĐT</span>'
            : '<span class="badge st-ok">✅ Mở</span>';
      const perms = [
        r.allow_share ? '<span class="badge st-ok">Share: OK</span>' : '<span class="badge st-err">Share: Cấm</span>',
        r.allow_tag ? '<span class="badge st-ok">Tag: OK</span>' : '<span class="badge st-err">Tag: Cấm</span>',
        r.allow_phone ? '<span class="badge st-ok">SĐT: OK</span>' : '<span class="badge b-mut">SĐT: Cấm</span>',
      ].join(' ');
      const detail = (r.rules || []).length
        ? `<details style="margin-top:4px"><summary class="small" style="cursor:pointer;color:var(--acc)">Xem ${r.rules_count} điều khoản thật</summary><ul class="small mut" style="margin:4px 0 0 16px;padding:0">${r.rules.map((x) => '<li>' + esc(x) + '</li>').join('')}</ul></details>`
        : '';
      return `<tr>
        <td><b><a href="${esc(r.group_url)}" target="_blank" rel="noopener">${esc(r.group_name)}</a></b><div class="small mut"><code>${esc(r.group)}</code></div></td>
        <td>${modeBadge}</td>
        <td>${perms}</td>
        <td class="small">${esc(r.summary)}${detail}</td>
      </tr>`;
    }).join('');
  }

  async function refreshGenLoginSuite() {
    if (GL_LOADING) return;
    GL_LOADING = true;
    try {
      const d = await apiJson('api/genlogin/overview');
      if (!d || !d.ok) return;
      GL_DATA = d;
      renderKpis(d);
      renderAccountsTable(d);
      renderProxyTable(d);
      renderSettingsAndExtensions(d);
      renderGroupRules(d);
    } finally {
      GL_LOADING = false;
    }
  }

  function bindEvents() {
    const subtabs = $id('gl-subtabs');
    if (subtabs) {
      subtabs.addEventListener('click', (e) => {
        const btn = e.target.closest('[data-gl-tab]');
        if (btn) {
          switchGlTab(btn.dataset.glTab);
          if (!GL_DATA) refreshGenLoginSuite();
        }
      });
    }
    $id('gl-refresh-all')?.addEventListener('click', () => refreshGenLoginSuite());
    $id('gl-acc-search')?.addEventListener('input', () => GL_DATA && renderAccountsTable(GL_DATA));
    $id('gl-acc-status-filter')?.addEventListener('change', () => GL_DATA && renderAccountsTable(GL_DATA));
    $id('gl-px-tag-filter')?.addEventListener('change', () => GL_DATA && renderProxyTable(GL_DATA));

    // Bulk cache clear
    const doClearAllCache = async () => {
      notify('Đang dọn Cache an toàn (giữ 100% Cookie & IndexedDB)...');
      const r = await apiJson('api/genlogin/cache/clear', {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}',
      });
      if (r.ok) {
        notify(`✅ Đã dọn ${r.freed_mb} MB Cache (${r.cleaned_profiles} hồ sơ${r.skipped_busy ? ', bỏ qua ' + r.skipped_busy + ' đang mở' : ''})`);
        refreshGenLoginSuite();
      } else {
        notify('❌ Lỗi dọn cache: ' + (r.error || ''), 'err');
      }
    };
    $id('gl-clear-all-cache')?.addEventListener('click', doClearAllCache);
    $id('gl-storage-clear-all')?.addEventListener('click', doClearAllCache);

    // Bulk seed bookmarks
    const doSeedAllBm = async () => {
      notify('Đang nạp Bookmarks tự nhiên cho toàn bộ hồ sơ rảnh...');
      const r = await apiJson('api/genlogin/bookmarks/seed', {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ force: false }),
      });
      if (r.ok) {
        notify(`✅ Đã nạp Bookmarks cho ${r.seeded} hồ sơ (bỏ qua ${r.skipped} hồ sơ đã có/đang mở)`);
        refreshGenLoginSuite();
      } else {
        notify('❌ Lỗi nạp Bookmarks: ' + (r.error || ''), 'err');
      }
    };
    $id('gl-seed-all-bm')?.addEventListener('click', doSeedAllBm);
    $id('gl-bm-seed-all')?.addEventListener('click', doSeedAllBm);

    // Bulk add proxies
    $id('gl-px-add-submit')?.addEventListener('click', async () => {
      const txt = ($id('gl-px-add-text')?.value || '').trim();
      if (!txt) { notify('Chưa dán danh sách Proxy.', 'warn'); return; }
      const r = await apiJson('api/genlogin/proxies/bulk-add', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          proxies_text: txt,
          tag: ($id('gl-px-add-tag')?.value || '').trim(),
          expires_at: ($id('gl-px-add-exp')?.value || '').trim(),
          note: ($id('gl-px-add-note')?.value || '').trim(),
        }),
      });
      if (r.ok) {
        if ($id('gl-px-add-text')) $id('gl-px-add-text').value = '';
        notify(`✅ Đã thêm ${r.added} Proxy mới, cập nhật ${r.updated}${r.invalid ? ' (' + r.invalid + ' dòng lỗi)' : ''}`);
        refreshGenLoginSuite();
      } else {
        notify('❌ ' + (r.error || 'Lỗi thêm proxy'), 'err');
      }
    });

    // Check all proxies
    $id('gl-px-check-all')?.addEventListener('click', async () => {
      notify('🔌 Đang kiểm tra sống/chết & vị trí toàn bộ Proxy (6 nguồn dự phòng)...');
      const r = await apiJson('api/genlogin/proxies/check-all', {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}',
      });
      if (r.ok) {
        notify(`✅ Kiểm tra xong ${r.checked} Proxy: ${r.live} sống · ${r.dead} chết`);
        refreshGenLoginSuite();
      } else {
        notify('❌ ' + (r.error || 'Lỗi check proxy'), 'err');
      }
    });

    // Save browser / antidetect settings
    $id('gl-set-save')?.addEventListener('click', async () => {
      const body = {
        check_proxy_before_open: !!$id('gl-set-check-px')?.checked,
        auto_clear_cache_on_close: !!$id('gl-set-auto-cache')?.checked,
        auto_timezone_from_ip: !!$id('gl-set-auto-tz')?.checked,
        auto_geolocation_from_ip: !!$id('gl-set-auto-geo')?.checked,
        canvas_mode: $id('gl-set-canvas')?.value || 'off',
        client_rects_noise: !!$id('gl-set-rects')?.checked,
        audio_noise: !!$id('gl-set-audio')?.checked,
        fonts_noise: !!$id('gl-set-fonts')?.checked,
        webrtc_mode: $id('gl-set-webrtc')?.value || 'altered',
        auto_seed_bookmarks: !!$id('gl-set-auto-bm')?.checked,
        common_chrome_args: ($id('gl-set-args')?.value || '').trim(),
        bookmarks_text: ($id('gl-set-bookmarks')?.value || '').trim(),
      };
      const r = await apiJson('api/genlogin/settings', {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body),
      });
      if (r.ok) {
        notify('✅ Đã lưu cấu hình Antidetect lớp 2 & Trình duyệt');
        refreshGenLoginSuite();
      } else {
        notify('❌ ' + (r.error || 'Lỗi lưu cấu hình'), 'err');
      }
    });

    // Add extension
    $id('gl-ext-add-btn')?.addEventListener('click', async () => {
      const p = ($id('gl-ext-path')?.value || '').trim();
      const name = ($id('gl-ext-name')?.value || '').trim();
      if (!p) { notify('Nhập đường dẫn thư mục Extension trên WSL/Linux trước.', 'warn'); return; }
      const r = await apiJson('api/genlogin/extensions', {
        method: 'POST', headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ action: 'add', path: p, name }),
      });
      if (r.ok) {
        if ($id('gl-ext-path')) $id('gl-ext-path').value = '';
        if ($id('gl-ext-name')) $id('gl-ext-name').value = '';
        notify('✅ Đã thêm Extension dùng chung');
        refreshGenLoginSuite();
      } else {
        notify('❌ ' + (r.error || 'Không thêm được Extension'), 'err');
      }
    });

    // Delegated row actions across all GenLogin panes
    $id('sec-accounts')?.addEventListener('click', async (e) => {
      const btn = e.target.closest('[data-gl-act]');
      if (!btn) return;
      const act = btn.dataset.glAct;
      if (act === 'clear-cache') {
        const pid = btn.dataset.id;
        const r = await apiJson('api/genlogin/cache/clear', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ profiles: [pid] }),
        });
        notify(r.ok ? `✅ ${pid}: đã dọn ${r.freed_mb} MB Cache` : `⚠️ ${pid}: ${r.error || 'đang bận'}`, r.ok ? '' : 'warn');
        refreshGenLoginSuite();
      } else if (act === 'seed-bm') {
        const pid = btn.dataset.id;
        const r = await apiJson('api/genlogin/bookmarks/seed', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ profiles: [pid], force: true }),
        });
        notify(r.ok ? `✅ Đã nạp Bookmarks cho ${pid}` : `❌ ${r.error || 'Lỗi'}`, r.ok ? '' : 'err');
        refreshGenLoginSuite();
      } else if (act === 'edit-acc-meta') {
        const pid = btn.dataset.id;
        const tag = prompt(`Tag cho ${pid} (VD: HeyBay-CMT, Nuôi mới):`, btn.dataset.tag || '');
        if (tag === null) return;
        const note = prompt(`Ghi chú cho ${pid}:`, btn.dataset.note || '');
        if (note === null) return;
        const r = await apiJson('api/genlogin/accounts/meta', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ profile: pid, tag, note }),
        });
        if (r.ok) { notify(`✅ Đã cập nhật thông tin ${pid}`); refreshGenLoginSuite(); }
      } else if (act === 'check-px') {
        const ep = btn.dataset.ep;
        notify(`🔌 Đang kiểm tra ${ep}...`);
        const r = await apiJson('api/genlogin/proxies/check-all', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ endpoints: [ep] }),
        });
        const first = (r.results || [])[0] || {};
        notify(first.ok ? `✅ ${ep} LIVE · IP ${first.ip} (${first.country || '?'} · ${first.latency_ms}ms)` : `❌ ${ep}: ${first.error || 'Chết'}`, first.ok ? '' : 'err');
        refreshGenLoginSuite();
      } else if (act === 'assign-px') {
        const ep = btn.dataset.ep;
        const raw = prompt(`Nhập mã acc muốn gắn Proxy ${ep} (cách nhau dấu phẩy, VD: acc02,acc81):`, '');
        if (!raw) return;
        const pids = raw.split(/[\s,;]+/).map((s) => s.trim()).filter(Boolean);
        const r = await apiJson('api/genlogin/proxies/assign', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ endpoint: ep, profiles: pids }),
        });
        if (r.ok) {
          notify(`✅ Đã gắn ${ep} cho ${r.updated} acc`);
          refreshGenLoginSuite();
          if (typeof window.loadProfiles === 'function') window.loadProfiles();
        } else {
          notify('❌ ' + (r.error || 'Lỗi gán proxy'), 'err');
        }
      } else if (act === 'edit-px') {
        const ep = btn.dataset.ep;
        const tag = prompt(`Tag cho Proxy ${ep}:`, btn.dataset.tag || '');
        if (tag === null) return;
        const exp = prompt(`Ngày hết hạn YYYY-MM-DD cho ${ep} (để trống = không giới hạn):`, btn.dataset.exp || '');
        if (exp === null) return;
        const note = prompt(`Ghi chú cho ${ep}:`, btn.dataset.note || '');
        if (note === null) return;
        const r = await apiJson('api/genlogin/proxies/meta', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ endpoint: ep, tag, expires_at: exp, note }),
        });
        if (r.ok) { notify(`✅ Đã cập nhật Proxy ${ep}`); refreshGenLoginSuite(); }
      } else if (act === 'del-px') {
        const ep = btn.dataset.ep;
        if (!confirm(`Xóa Proxy rảnh ${ep} khỏi kho?`)) return;
        const r = await apiJson('api/genlogin/proxies/meta', {
          method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ endpoint: ep, delete: true }),
        });
        if (r.ok) { notify(`🗑 Đã xóa ${ep}`, 'warn'); refreshGenLoginSuite(); }
      } else if (act === 'ext-toggle') {
        const r = await apiJson('api/genlogin/extensions', {
          method: 'POST', headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ action: 'toggle', id: btn.dataset.id, enabled: btn.dataset.en === '1' }),
        });
        if (r.ok) { notify('✅ Đã đổi trạng thái Extension'); refreshGenLoginSuite(); }
      } else if (act === 'ext-restrict') {
        const raw = prompt('Danh sách acc KHÔNG nạp Extension này (cách nhau dấu phẩy, để trống = áp dụng tất cả):', btn.dataset.dis || '');
        if (raw === null) return;
        const dis = raw.split(/[\s,;]+/).map((s) => s.trim()).filter(Boolean);
        const r = await apiJson('api/genlogin/extensions', {
          method: 'POST', headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ action: 'restrict', id: btn.dataset.id, disabled_profiles: dis }),
        });
        if (r.ok) { notify('✅ Đã lưu danh sách loại trừ Extension'); refreshGenLoginSuite(); }
      } else if (act === 'ext-del') {
        if (!confirm('Xóa Extension này khỏi danh sách chung?')) return;
        const r = await apiJson('api/genlogin/extensions', {
          method: 'POST', headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ action: 'delete', id: btn.dataset.id }),
        });
        if (r.ok) { notify('🗑 Đã xóa Extension', 'warn'); refreshGenLoginSuite(); }
      }
    });
  }

  window.refreshGenLoginSuite = refreshGenLoginSuite;
  document.addEventListener('DOMContentLoaded', () => {
    bindEvents();
    switchGlTab('accounts');
    // Tự tải ngay khi mở tab Tài khoản & proxy
    document.querySelectorAll('[data-t="accounts"]').forEach((b) => {
      b.addEventListener('click', () => refreshGenLoginSuite());
    });
  });
})();
