'use strict';
// Đồ giả dùng chung cho test: log câm có ghi lại, fetch giả, cấu hình mẫu, payload feed, ký HMAC, thư mục tạm.
// KHÔNG có token/secret thật ở đây — mọi giá trị đều là giả.

const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const PAGE_ID = '111222333444555';
const APP_SECRET = '0123456789abcdef0123456789abcdef';
const TOKEN = 'EAAFAKE_page_token_for_tests_1234567890';
const VERIFY = 'verify-token-for-tests';
const VARS = { PAGE_ID, PHONE: '0901234567', ZALO: 'https://zalo.me/0901234567' };

/** Log giả: không in gì, chỉ ghi lại các lời gọi để test kiểm tra. */
function silentLog() {
  const calls = [];
  const rec = (level) => (event, fields) => { calls.push({ level, event, ...(fields || {}) }); };
  return {
    calls,
    debug: rec('debug'),
    info: rec('info'),
    warn: rec('warn'),
    error: rec('error'),
    warnEvery: rec('warn'),
    find: (event) => calls.filter((c) => c.event === event),
  };
}

/** Cấu hình đầy đủ như config.js trả về, nhưng thời gian chờ rất ngắn để test nhanh. */
function baseCfg(over = {}) {
  return {
    port: 0,
    host: '127.0.0.1',
    pageId: PAGE_ID,
    token: TOKEN,
    appSecret: APP_SECRET,
    verifyToken: VERIFY,
    phone: VARS.PHONE,
    zalo: VARS.ZALO,
    likePost: true,
    dryRun: false,
    skipStartupCheck: false,
    useAppSecretProof: true,
    graphVer: 'v25.0',
    graphBase: 'https://graph.facebook.com',
    commentDelayMs: 0,
    maxPostAgeMin: 360,
    maxCommentsPerHour: 20,
    logLevel: 'debug',
    maxAttempts: 5,
    retryBaseMs: 10,
    rateLimitBaseMs: 50,
    retryMaxMs: 1000,
    concurrency: 1,
    maxQueue: 200,
    httpTimeoutMs: 5000,
    maxBodyBytes: 1048576,
    dedupTtlDays: 90,
    shutdownGraceMs: 1000,
    ...over,
  };
}

function jsonRes(body, status = 200, headers = {}) {
  return new Response(typeof body === 'string' ? body : JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json', ...headers },
  });
}

/** Phản hồi lỗi Graph chuẩn: { error: { code, message, error_subcode, fbtrace_id } } */
function graphError(code, message = 'lỗi giả lập', { status = 400, sub, headers } = {}) {
  return jsonRes({
    error: { message, type: 'OAuthException', code, ...(sub ? { error_subcode: sub } : {}), fbtrace_id: 'TRACE123' },
  }, status, headers);
}

/**
 * fetch giả. `script` là mảng (phần tử thứ i trả lời lời gọi thứ i; hết mảng thì lặp phần tử cuối)
 * hoặc hàm (call, index) => Response | Promise<Response> | Error.
 * Phần tử có thể là Response, hàm trả Response, hoặc Error (sẽ bị ném như lỗi mạng).
 * Mỗi lời gọi được ghi lại trong fn.calls: { method, path, url, headers, body, q, signal }.
 */
function fakeFetch(script) {
  const calls = [];
  const fn = async (url, init = {}) => {
    const method = init.method || 'GET';
    const u = new URL(url);
    const body = init.body === undefined ? '' : String(init.body);
    const q = Object.fromEntries(method === 'GET' ? u.searchParams : new URLSearchParams(body));
    const call = { url: String(url), path: u.pathname, method, headers: init.headers || {}, body, q, signal: init.signal };
    calls.push(call);
    const index = calls.length - 1;
    const step = typeof script === 'function' ? script(call, index) : script[Math.min(index, script.length - 1)];
    const out = typeof step === 'function' ? await step(call) : await step;
    if (out instanceof Error) throw out;
    return out instanceof Response ? out.clone() : out; // clone: cùng 1 Response dùng lại được nhiều lần
  };
  fn.calls = calls;
  fn.sig = () => calls.map((c) => `${c.method} ${c.path}`);
  return fn;
}

/** X-Hub-Signature-256 đúng chuẩn Facebook. */
function sign(raw, secret = APP_SECRET) {
  return `sha256=${crypto.createHmac('sha256', secret).update(raw).digest('hex')}`;
}

/**
 * Payload `feed` theo mẫu Meta. `value` ghi đè từng trường của 1 thay đổi;
 * hoặc truyền `entries` (mảng value) để tạo nhiều thay đổi trong 1 payload.
 */
function feedPayload({ pageId = PAGE_ID, value = {}, entries } = {}) {
  const now = Math.floor(Date.now() / 1000);
  const base = {
    item: 'status',
    verb: 'add',
    post_id: `${pageId}_900000001`,
    created_time: now,
    from: { id: pageId, name: 'HeyBay' },
    published: 1,
  };
  const change = (v) => ({ field: 'feed', value: { ...base, ...v } });
  return {
    object: 'page',
    entry: [{ id: pageId, time: now, changes: entries ? entries.map(change) : [change(value)] }],
  };
}

function tmpDir(prefix = 'hbac-') {
  return fs.mkdtempSync(path.join(os.tmpdir(), prefix));
}

function rmDir(dir) {
  try { fs.rmSync(dir, { recursive: true, force: true }); } catch { /* Windows có thể còn giữ handle — bỏ qua */ }
}

/** Chờ tới khi cond() trả giá trị truthy (hoặc quá hạn thì ném lỗi). */
async function waitFor(cond, { timeout = 5000, step = 10, what = 'điều kiện' } = {}) {
  const end = Date.now() + timeout;
  for (;;) {
    const v = await cond();
    if (v) return v;
    if (Date.now() > end) throw new Error(`Quá thời gian chờ ${what}`);
    await new Promise((r) => setTimeout(r, step));
  }
}

const delay = (ms) => new Promise((r) => setTimeout(r, ms));

function deferred() {
  let resolve;
  const promise = new Promise((r) => { resolve = r; });
  return { promise, resolve };
}

module.exports = {
  PAGE_ID, APP_SECRET, TOKEN, VERIFY, VARS,
  silentLog, baseCfg, jsonRes, graphError, fakeFetch, sign, feedPayload, tmpDir, rmDir, waitFor, delay, deferred,
};
