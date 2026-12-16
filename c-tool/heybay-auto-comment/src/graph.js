'use strict';
// Client Graph API tối giản (dùng fetch có sẵn của Node 18+):
//  - timeout; phân loại lỗi theo mã lỗi của Meta; retry/backoff có jitter; tôn trọng Retry-After
//  - "cầu dao": token hỏng (190) / Page bị chặn tạm thời (368) -> ngừng gọi một lúc thay vì đập liên tục
//  - appsecret_proof; token nằm trong BODY (lệnh POST) hoặc query (GET) gửi qua HTTPS — không bao giờ log

const crypto = require('crypto');

const AUTH_COOLDOWN_MS = 10 * 60 * 1000;
const BLOCKED_COOLDOWN_MS = 30 * 60 * 1000;
const MAX_RETRY_AFTER_MS = 15 * 60 * 1000;
const THROTTLE_CODES = new Set([4, 17, 32, 341, 613]); // 80000-80099 (Business Use Case, vd 80001 = Page) xử lý riêng
const defaultSleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const noop = () => {};
const silentLog = { debug: noop, info: noop, warn: noop, error: noop, warnEvery: noop };

class GraphError extends Error {
  constructor(message, props = {}) {
    super(message);
    this.name = 'GraphError';
    Object.assign(this, props);
  }
}

/**
 * Phân loại lỗi theo bảng mã lỗi của Meta.
 *  kind:      rate | auth | blocked | permission | duplicate | not_found | transient | network | rejected
 *  retryable: có nên thử lại không
 *  ambiguous: yêu cầu có thể ĐÃ được xử lý phía Facebook dù ta nhận lỗi (lỗi mạng / 5xx) -> cần "guard" chống trùng
 */
function classify({ status = 0, error = null, networkError = false } = {}) {
  if (networkError) return { kind: 'network', retryable: true, ambiguous: true };
  const code = error && error.code !== undefined && Number.isFinite(Number(error.code)) ? Number(error.code) : undefined;
  const sub = error && error.error_subcode !== undefined ? Number(error.error_subcode) : undefined;
  if (status === 429 || THROTTLE_CODES.has(code) || (code >= 80000 && code <= 80099)) return { kind: 'rate', retryable: true, ambiguous: false };
  if (code === 190 || code === 102) return { kind: 'auth', retryable: false, ambiguous: false };
  if (code === 368) return { kind: 'blocked', retryable: false, ambiguous: false };
  if (code === 3 || code === 10 || (code >= 200 && code <= 299)) return { kind: 'permission', retryable: false, ambiguous: false };
  if (code === 506) return { kind: 'duplicate', retryable: false, ambiguous: false };
  if (code === 100 && sub === 33) return { kind: 'not_found', retryable: true, ambiguous: false };
  if (code === 1 || code === 2 || (error && error.is_transient === true) || status >= 500) return { kind: 'transient', retryable: true, ambiguous: true };
  return { kind: 'rejected', retryable: false, ambiguous: false };
}

const HINTS = {
  auth: 'Token hết hạn/bị thu hồi hoặc không phải của Page này — tạo lại PAGE_ACCESS_TOKEN rồi khởi động lại server.',
  permission: 'Thiếu quyền pages_manage_engagement, hoặc người cấp token không có task MODERATE trên Page.',
  rate: 'Chạm giới hạn gọi API — đã thử lại hết số lần cho phép.',
  blocked: 'Facebook đang chặn tạm thời hành động của Page — dừng thao tác, kiểm tra thông báo/chất lượng Page.',
  duplicate: 'Facebook coi là nội dung trùng — thêm biến thể vào templates.txt.',
  not_found: 'Facebook báo không thấy bài (chưa đăng xong / ảnh chưa publish / thiếu quyền).',
};
const hintFor = (kind) => HINTS[kind];

/** Retry-After (giây hoặc ngày giờ HTTP) + x-business-use-case-usage.estimated_time_to_regain_access (phút) -> ms. */
function retryAfterFromHeaders(headers, nowMs = Date.now()) {
  if (!headers || typeof headers.get !== 'function') return 0;
  let ms = 0;
  const ra = headers.get('retry-after');
  if (ra) {
    const n = Number(ra);
    ms = Number.isFinite(n) ? n * 1000 : Math.max(0, Date.parse(ra) - nowMs) || 0;
  }
  const buc = headers.get('x-business-use-case-usage');
  if (buc) {
    try {
      for (const arr of Object.values(JSON.parse(buc))) {
        for (const u of [].concat(arr)) {
          const minutes = Number(u && u.estimated_time_to_regain_access);
          if (minutes > 0) ms = Math.max(ms, minutes * 60000);
        }
      }
    } catch { /* header lạ -> bỏ qua */ }
  }
  return Math.min(ms, MAX_RETRY_AFTER_MS);
}

/** Exponential backoff + "equal jitter" (nằm trong [exp/2, exp]); rate-limit dùng mốc đầu lớn hơn; Retry-After là sàn. */
function backoffDelay({ attempt, kind, retryAfterMs = 0, cfg, rng = Math.random }) {
  const rate = kind === 'rate';
  const base = rate ? cfg.rateLimitBaseMs : cfg.retryBaseMs;
  const cap = rate ? cfg.retryMaxMs : Math.min(cfg.retryMaxMs, 30000);
  const exp = Math.min(cap, base * 2 ** (attempt - 1));
  const jittered = Math.round(exp / 2 + rng() * (exp / 2));
  return Math.max(jittered, Math.min(retryAfterMs || 0, MAX_RETRY_AFTER_MS));
}

function networkError(e, path) {
  const code = e && e.cause && e.cause.code ? `:${e.cause.code}` : '';
  return new GraphError(`Lỗi mạng khi gọi Graph (${(e && e.name) || 'Error'}${code})`, { ...classify({ networkError: true }), path });
}

/**
 * @param {object} cfg   cấu hình (xem config.js)
 * @param {object} deps  { log, fetchImpl, sleep, now, rng } — để test thay thế
 */
function createGraph(cfg, { log = silentLog, fetchImpl = globalThis.fetch, sleep = defaultSleep, now = Date.now, rng = Math.random } = {}) {
  const proof = cfg.useAppSecretProof
    ? crypto.createHmac('sha256', cfg.appSecret).update(cfg.token).digest('hex')
    : null;
  const gate = { kind: null, until: 0 };
  const state = { tokenStatus: 'unknown' }; // unknown | ok | invalid

  function trip(kind, ms) {
    const until = now() + ms;
    if (until > gate.until) { gate.until = until; gate.kind = kind; }
  }

  async function preflight() {
    const left = gate.until - now();
    if (left <= 0) return;
    if (gate.kind === 'rate') { await sleep(left); return; }
    throw new GraphError(`Graph đang tạm ngưng (${gate.kind}), còn ~${Math.ceil(left / 1000)}s`, { kind: gate.kind, retryable: false, ambiguous: false, circuit: true });
  }

  /** Một lần gọi (không retry). Trả JSON hoặc ném GraphError đã phân loại. */
  async function request(method, path, params = {}) {
    if (!/^[A-Za-z0-9_./-]+$/.test(path) || path.includes('..')) {
      throw new GraphError(`path không hợp lệ: ${path}`, { kind: 'internal', retryable: false, ambiguous: false });
    }
    await preflight();
    const q = new URLSearchParams();
    for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) q.set(k, String(v));
    q.set('access_token', cfg.token);
    if (proof) q.set('appsecret_proof', proof);

    let url = `${cfg.graphBase}/${cfg.graphVer}/${path}`;
    const init = { method, headers: { Accept: 'application/json' }, signal: AbortSignal.timeout(cfg.httpTimeoutMs) };
    if (method === 'GET') url += `?${q}`;
    else { init.headers['Content-Type'] = 'application/x-www-form-urlencoded'; init.body = q.toString(); }

    let res;
    let text;
    try { res = await fetchImpl(url, init); text = await res.text(); } catch (e) { throw networkError(e, path); }

    let body = null;
    try { body = text ? JSON.parse(text) : null; } catch { /* không phải JSON */ }
    if (res.ok && !(body && typeof body === 'object' && body.error)) { state.tokenStatus = 'ok'; return body; }

    const err = body && body.error && typeof body.error === 'object' ? body.error : {};
    throw new GraphError(
      `Graph ${res.status} #${err.code ?? '-'}${err.error_subcode ? `/${err.error_subcode}` : ''}: ${String(err.message || text || '').slice(0, 300)}`,
      {
        ...classify({ status: res.status, error: err }),
        status: res.status,
        code: err.code,
        subcode: err.error_subcode,
        fbtrace_id: err.fbtrace_id,
        retryAfterMs: retryAfterFromHeaders(res.headers, now()),
        path,
      },
    );
  }

  /**
   * Chạy `fn` với retry/backoff.
   * Với lỗi MƠ HỒ (mạng/5xx) mà ta đã chờ xong, gọi `guard()` trước khi thử lại: nếu guard tìm thấy việc đã xảy ra
   * (vd cmt của Page đã tồn tại) thì trả { id, recovered: true } thay vì gửi lần nữa -> không đăng cmt trùng.
   */
  async function retrying(op, fn, { guard = null, maxAttempts = cfg.maxAttempts, ctx = {} } = {}) {
    for (let attempt = 1; ; attempt += 1) {
      try {
        return await fn();
      } catch (err) {
        const e = err instanceof GraphError ? err : new GraphError(String((err && err.message) || err), { kind: 'internal', retryable: false, ambiguous: false });
        if (!e.circuit) {
          if (e.kind === 'auth') { state.tokenStatus = 'invalid'; trip('auth', AUTH_COOLDOWN_MS); }
          else if (e.kind === 'blocked') trip('blocked', BLOCKED_COOLDOWN_MS);
        }
        e.attempts = attempt;
        if (!e.retryable || attempt >= maxAttempts) throw e;

        const delay = backoffDelay({ attempt, kind: e.kind, retryAfterMs: e.retryAfterMs, cfg, rng });
        if (e.kind === 'rate') trip('rate', delay); // các job khác cũng phải đợi, không đập tiếp
        log.warn(`${op}.retry`, { ...ctx, attempt, of: maxAttempts, kind: e.kind, code: e.code, status: e.status, wait_ms: delay });
        await sleep(delay);

        if (e.ambiguous && guard) {
          let found = null;
          try { found = await guard(); } catch (ge) { log.debug(`${op}.guard_failed`, { ...ctx, err: ge }); }
          if (found) return { id: found, recovered: true };
        }
      }
    }
  }

  /** Tìm cmt cấp 1 do chính Page đăng dưới bài -> id, hoặc null. (Cần pages_read_engagement.) */
  async function findOwnComment(postId) {
    const r = await request('GET', `${postId}/comments`, { fields: 'id,from{id}', filter: 'toplevel', order: 'chronological', limit: 50 });
    const hit = ((r && r.data) || []).find((c) => c && c.from && String(c.from.id) === String(cfg.pageId));
    return hit ? hit.id : null;
  }

  return {
    get: (path, params) => request('GET', path, params),
    post: (path, params) => request('POST', path, params),
    retrying,
    whoami: () => request('GET', 'me', { fields: 'id,name' }),
    findOwnComment,
    state,
    gateInfo: () => {
      const left = gate.until - now();
      return left > 0 ? { kind: gate.kind, remaining_s: Math.ceil(left / 1000) } : null;
    },
  };
}

module.exports = { GraphError, classify, hintFor, retryAfterFromHeaders, backoffDelay, createGraph };
