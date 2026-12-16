'use strict';
// Phần HTTP: xác minh webhook (GET), nhận sự kiện (POST), kiểm chữ ký, lọc "bài mới của chính Page", ACK nhanh.

const http = require('http');
const crypto = require('crypto');

// `item` của sự kiện feed được coi là BÀI ĐĂNG (không phải comment/reaction/like...). Mẫu payload của Meta dùng "post".
const POST_ITEMS = new Set(['post', 'status', 'photo', 'video', 'share', 'link', 'album', 'photo-album', 'reel']);
// Lý do bỏ qua đáng để ý (ghi log mức info); còn lại (comment, reaction, edit...) là nhiễu thường ngày -> debug.
const NOTABLE_SKIPS = new Set(['unpublished', 'not_from_page', 'bad_post_id', 'too_old']);

/** So sánh chuỗi thời gian-hằng-số (băm SHA-256 trước để 2 vế luôn bằng độ dài). */
function safeEqual(a, b) {
  const ha = crypto.createHash('sha256').update(String(a)).digest();
  const hb = crypto.createHash('sha256').update(String(b)).digest();
  return crypto.timingSafeEqual(ha, hb);
}

/**
 * Kiểm X-Hub-Signature-256 = "sha256=" + HMAC-SHA256(APP_SECRET, body thô).
 * `raw` PHẢI là bytes gốc (Buffer) — không được parse/stringify lại JSON.
 */
function verifySignature(raw, header, appSecret) {
  if (!appSecret || typeof header !== 'string') return false;
  const m = /^sha256=([0-9a-fA-F]{64})$/.exec(header.trim());
  if (!m) return false;
  const given = Buffer.from(m[1], 'hex');
  const expected = crypto.createHmac('sha256', appSecret).update(raw).digest();
  return crypto.timingSafeEqual(given, expected);
}

/**
 * Lọc payload `feed` -> các bài MỚI do CHÍNH Page đăng.
 * Điều kiện: object=page, field=feed, verb=add, item là loại bài đăng, đã publish, from.id = PAGE_ID,
 * post_id hợp lệ, không quá cũ (maxAgeSec > 0). Thiếu `from` => bỏ (fail-closed). `published` vắng mặt => coi là đã đăng.
 * @returns {{posts: Array<{postId:string,item:string,createdTime:any}>, skipped: Array<object>}}
 */
function extractNewPosts(payload, { pageId, now = Date.now(), maxAgeSec = 0 } = {}) {
  const posts = [];
  const skipped = [];
  const page = String(pageId);
  const seen = new Set();
  const skip = (reason, v, extra) => skipped.push({
    reason,
    notable: NOTABLE_SKIPS.has(reason),
    item: v && v.item,
    verb: v && v.verb,
    post_id: v && v.post_id,
    ...extra,
  });

  if (!payload || typeof payload !== 'object' || payload.object !== 'page' || !Array.isArray(payload.entry)) {
    skip('bad_payload', null, { object: payload && payload.object });
    return { posts, skipped };
  }
  for (const entry of payload.entry) {
    for (const ch of (entry && Array.isArray(entry.changes) ? entry.changes : [])) {
      const v = ch && ch.value;
      if (!ch || ch.field !== 'feed' || !v || typeof v !== 'object') { skip('field', v, { field: ch && ch.field }); continue; }
      if (v.verb !== 'add') { skip('verb', v); continue; }
      if (!POST_ITEMS.has(v.item)) { skip('item', v); continue; }
      if (v.published === 0 || v.published === false || v.published === '0' || v.is_published === false) { skip('unpublished', v); continue; }
      // không ghi lại id người đăng khác: log chỉ cần biết "không phải của Page", không thu thập dữ liệu người dùng
      if (!v.from || String(v.from.id) !== page) { skip('not_from_page', v); continue; }
      const postId = v.post_id === undefined || v.post_id === null ? '' : String(v.post_id);
      if (!/^\d{1,30}(?:_\d{1,30})?$/.test(postId)) { skip('bad_post_id', v); continue; }
      if (maxAgeSec > 0 && v.created_time !== undefined && v.created_time !== null) {
        let created = Number(v.created_time);
        if (created > 1e12) created /= 1000; // phòng trường hợp mili-giây
        const age = now / 1000 - created;
        if (Number.isFinite(age) && age > maxAgeSec) { skip('too_old', v, { age_sec: Math.round(age) }); continue; }
      }
      if (seen.has(postId)) { skip('dup_in_batch', v); continue; }
      seen.add(postId);
      posts.push({ postId, item: v.item, createdTime: v.created_time });
    }
  }
  return { posts, skipped };
}

/** Đọc body thành Buffer (không decode từng chunk -> không hỏng ký tự đa byte), có giới hạn kích thước. */
function readBody(req, limit) {
  return new Promise((resolve, reject) => {
    const tooLarge = () => Object.assign(new Error('payload too large'), { code: 'TOO_LARGE' });
    const declared = Number(req.headers['content-length']);
    if (Number.isFinite(declared) && declared > limit) { reject(tooLarge()); return; }
    const chunks = [];
    let size = 0;
    let done = false;
    req.on('data', (c) => {
      if (done) return;
      size += c.length;
      if (size > limit) { done = true; chunks.length = 0; reject(tooLarge()); return; }
      chunks.push(c);
    });
    req.on('end', () => { if (!done) { done = true; resolve(Buffer.concat(chunks, size)); } });
    req.on('error', (e) => { if (!done) { done = true; reject(e); } });
  });
}

function send(res, status, body = '', headers = {}) {
  const buf = Buffer.from(body);
  res.writeHead(status, {
    'Content-Type': 'text/plain; charset=utf-8',
    'Content-Length': buf.length,
    'X-Content-Type-Options': 'nosniff',
    'Cache-Control': 'no-store',
    ...headers,
  });
  res.end(buf);
}

const clientIp = (req) => String(req.headers['x-forwarded-for'] || '').split(',')[0].trim() || (req.socket && req.socket.remoteAddress) || '';

/**
 * @param {object} o
 * @param {object} o.cfg
 * @param {object} o.log
 * @param {(posts: Array<{postId:string,item:string,createdTime:any}>) => void} o.onPosts  gọi SAU khi đã ACK
 * @param {() => object} [o.getHealth]
 */
function createWebhookServer({ cfg, log, onPosts, getHealth = () => ({}), now = Date.now }) {
  const server = http.createServer((req, res) => {
    handle(req, res).catch((err) => {
      log.error('http.handler_error', { err });
      if (!res.headersSent) send(res, 500, 'internal error'); else res.destroy();
    });
  });
  server.requestTimeout = 15000; // chống slowloris
  server.headersTimeout = 10000;
  server.on('clientError', (err, socket) => {
    if (socket.writable) socket.end('HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n'); else socket.destroy();
  });

  async function handle(req, res) {
    let url;
    try { url = new URL(req.url, 'http://localhost'); } catch { send(res, 400, 'bad request'); return; }
    if (url.pathname === '/healthz' && req.method === 'GET') {
      send(res, 200, JSON.stringify({ ok: true, ...getHealth() }), { 'Content-Type': 'application/json; charset=utf-8' });
      return;
    }
    if (url.pathname !== '/webhook') { send(res, 404, 'not found'); return; }
    if (req.method === 'GET') { verifyChallenge(url, res); return; }
    if (req.method === 'POST') { await receive(req, res); return; }
    send(res, 405, 'method not allowed', { Allow: 'GET, POST' });
  }

  function verifyChallenge(url, res) {
    const q = url.searchParams;
    const challenge = q.get('hub.challenge');
    const ok = q.get('hub.mode') === 'subscribe'
      && safeEqual(q.get('hub.verify_token') || '', cfg.verifyToken)
      && challenge !== null && /^[\w-]{1,128}$/.test(challenge);
    if (!ok) {
      log.warnEvery('webhook.verify_failed', { hint: 'Verify token trên Facebook phải trùng VERIFY_TOKEN trong .env' });
      send(res, 403, 'forbidden');
      return;
    }
    log.info('webhook.verified', {});
    send(res, 200, challenge);
  }

  async function receive(req, res) {
    let raw;
    try {
      raw = await readBody(req, cfg.maxBodyBytes);
    } catch (e) {
      if (e.code === 'TOO_LARGE') {
        log.warnEvery('webhook.too_large', { limit: cfg.maxBodyBytes });
        res.writeHead(413, { 'Content-Type': 'text/plain', Connection: 'close' });
        res.end('payload too large', () => req.destroy());
        return;
      }
      throw e;
    }
    if (!verifySignature(raw, req.headers['x-hub-signature-256'], cfg.appSecret)) {
      log.warnEvery('webhook.bad_signature', { bytes: raw.length, ip: clientIp(req), hint: 'Kiểm tra APP_SECRET có đúng của App này không' });
      send(res, 401, 'bad signature');
      return;
    }
    send(res, 200, 'EVENT_RECEIVED'); // ACK ngay (<< 2s). Phần còn lại chạy nền.
    setImmediate(() => deliver(raw));
  }

  function deliver(raw) {
    try {
      let payload;
      try { payload = JSON.parse(raw.toString('utf8')); } catch (e) { log.error('webhook.bad_json', { bytes: raw.length, err: e }); return; }
      const { posts, skipped } = extractNewPosts(payload, { pageId: cfg.pageId, now: now(), maxAgeSec: cfg.maxPostAgeMin * 60 });
      log[posts.length ? 'info' : 'debug']('webhook.received', { bytes: raw.length, new_posts: posts.length, skipped: skipped.length });
      for (const s of skipped) log[s.notable ? 'info' : 'debug']('webhook.skip', s);
      if (posts.length) onPosts(posts);
    } catch (e) {
      log.error('webhook.deliver_error', { err: e });
    }
  }

  return server;
}

module.exports = { POST_ITEMS, safeEqual, verifySignature, extractNewPosts, readBody, createWebhookServer };
