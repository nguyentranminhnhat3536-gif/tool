// HeyBay auto first-comment webhook — Node 18+ (no deps: http/crypto/fetch).
// Khi Page có bài MỚI, Facebook bắn webhook `feed` -> server tự đăng 1 cmt brand (và like bài).
// Chạy: node index.js   |   Tự kiểm: node index.js --selftest
'use strict';
const http = require('http');
const crypto = require('crypto');

const CFG = {
  port: process.env.PORT || 3000,
  verifyToken: process.env.VERIFY_TOKEN,       // chuỗi tự đặt, nhập trùng khi cấu hình webhook trên FB
  appSecret: process.env.APP_SECRET,           // App Secret của Facebook App
  pageId: process.env.PAGE_ID,                 // ID Page HeyBay
  token: process.env.PAGE_ACCESS_TOKEN,        // Page access token (long-lived)
  phone: process.env.PHONE || '{{SĐT}}',
  zalo: process.env.ZALO || '{{ZALO}}',
  likePost: process.env.LIKE_POST !== '0',     // mặc định có like bài của chính Page
  graphVer: process.env.GRAPH_VER || 'v21.0',
};

// Mẫu cmt spintax. @[PAGE_ID] = tag Page HeyBay thật. {{SĐT}}/{{ZALO}} thay từ env.
const TEMPLATES = [
  '@[PAGE_ID] {bên mình canh vé & combo tuyến này cho cả nhà nha|lo vé khứ hồi + khách sạn tiết kiệm tới 30%}. {Cần báo giá nhanh|Muốn chốt vé} gọi/Zalo {{SĐT}} ({{ZALO}}) — hỗ trợ đổi/hoàn & check-in 24/7.',
  'Cần vé tuyến nào nhắn @[PAGE_ID] nhé — {có cảnh báo vé rẻ realtime|báo giá nhanh, xuất hoá đơn VAT đầy đủ}. Hotline/Zalo {{SĐT}} ({{ZALO}}).',
  '{Đi công tác cần hoá đơn VAT|Cần giữ chỗ sớm mùa cao điểm} thì @[PAGE_ID] lo trọn: vé + VAT + đổi hoàn cấp tốc 24/7. Gọi/Zalo {{SĐT}} ({{ZALO}}).',
];

// Loại post thật (không phản hồi comment/like/reaction để tránh tự lặp).
const POST_ITEMS = new Set(['status', 'photo', 'video', 'album', 'share', 'reel']);
const seen = new Set(); // dedup trong phiên chạy. shortcut: mất khi restart; nâng cấp = lưu file/Redis nếu Page đăng dày.

function pickSpintax(tpl) {
  let s = tpl, guard = 0;
  while (s.includes('{') && guard++ < 100) {
    s = s.replace(/\{([^{}]*)\}/g, (_, g) => {
      const opts = g.split('|');
      return opts[Math.floor(Math.random() * opts.length)];
    });
  }
  return s;
}

function renderComment() {
  const tpl = TEMPLATES[Math.floor(Math.random() * TEMPLATES.length)]
    .replace(/@\[PAGE_ID\]/g, `@[${CFG.pageId}]`)
    .replace(/\{\{SĐT\}\}/g, CFG.phone)
    .replace(/\{\{ZALO\}\}/g, CFG.zalo); // thay trước, vì pickSpintax ăn dấu {}
  return pickSpintax(tpl);
}

function validSignature(raw, header) {
  if (!CFG.appSecret || !header) return false;
  const expected = 'sha256=' + crypto.createHmac('sha256', CFG.appSecret).update(raw).digest('hex');
  const a = Buffer.from(expected), b = Buffer.from(header);
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

async function graph(path, body) {
  const res = await fetch(`https://graph.facebook.com/${CFG.graphVer}/${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ...body, access_token: CFG.token }),
  });
  const json = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(`${res.status} ${JSON.stringify(json)}`);
  return json;
}

async function handleNewPost(postId) {
  if (seen.has(postId)) return;
  seen.add(postId);
  const message = renderComment();
  const c = await graph(`${postId}/comments`, { message });
  console.log(`[cmt] ${postId} -> ${c.id}`);
  if (CFG.likePost) {
    try { await graph(`${postId}/likes`, {}); console.log(`[like] ${postId}`); }
    catch (e) { console.warn(`[like] bỏ qua: ${e.message}`); } // Page like bài mình có thể bị từ chối -> không chặn cmt
  }
}

function processBody(payload) {
  for (const entry of payload.entry || []) {
    for (const ch of entry.changes || []) {
      if (ch.field !== 'feed') { console.log(`[skip] field=${ch.field} (chỉ nhận feed)`); continue; }
      const v = ch.value || {};
      console.log(`[feed] item=${v.item} verb=${v.verb} post_id=${v.post_id} from=${v.from && v.from.id} published=${v.published}`);
      if (v.verb !== 'add') { console.log('  ↳ bỏ: verb ≠ add'); continue; }
      if (!POST_ITEMS.has(v.item)) { console.log(`  ↳ bỏ: item "${v.item}" không phải bài đăng`); continue; }
      if (!(v.published === undefined || v.published === 1)) { console.log('  ↳ bỏ: published ≠ 1'); continue; }
      if (v.from && CFG.pageId && String(v.from.id) !== String(CFG.pageId)) {
        console.log(`  ↳ bỏ: from ${v.from.id} ≠ PAGE_ID ${CFG.pageId}`); continue;
      }
      if (!v.post_id) { console.log('  ↳ bỏ: thiếu post_id'); continue; }
      handleNewPost(v.post_id).catch(e => console.error(`[err] ${v.post_id}: ${e.message}`));
    }
  }
}

function server() {
  return http.createServer((req, res) => {
    const u = new URL(req.url, 'http://x');
    if (req.method === 'GET' && u.pathname === '/webhook') { // FB verify
      if (u.searchParams.get('hub.verify_token') === CFG.verifyToken)
        return res.end(u.searchParams.get('hub.challenge') || '');
      res.statusCode = 403; return res.end('bad token');
    }
    if (req.method === 'POST' && u.pathname === '/webhook') {
      let raw = '';
      req.on('data', c => { raw += c; });
      req.on('end', () => {
        console.log(`[hook] POST webhook, ${raw.length} bytes`);
        if (!validSignature(raw, req.headers['x-hub-signature-256'])) {
          console.warn('[hook] CHỮ KÝ SAI -> kiểm APP_SECRET có đúng của App này không');
          res.statusCode = 401; return res.end('bad sig');
        }
        res.end('EVENT_RECEIVED'); // ack nhanh <2s rồi mới xử lý
        try { processBody(JSON.parse(raw)); } catch (e) { console.error('[parse]', e.message); }
      });
      return;
    }
    res.statusCode = 404; res.end('ok');
  });
}

function selftest() {
  const assert = require('assert');
  assert.strictEqual(pickSpintax('abc'), 'abc');
  assert.strictEqual(pickSpintax('{x|x}'), 'x');
  assert.strictEqual(pickSpintax('a{b|b}c{d|d}'), 'abcd');
  assert.ok(!pickSpintax('{a|b}{c|d}').includes('{'));            // hết dấu ngoặc
  CFG.pageId = '123'; CFG.phone = '090'; CFG.zalo = 'z.me/090';
  const out = renderComment();
  assert.ok(out.includes('@[123]') && out.includes('090') && !out.includes('{{'), out); // đủ tag + SĐT, không còn placeholder
  // chữ ký
  CFG.appSecret = 's';
  const sig = 'sha256=' + crypto.createHmac('sha256', 's').update('body').digest('hex');
  assert.ok(validSignature('body', sig) && !validSignature('body', 'sha256=deadbeef'));
  console.log('selftest: OK');
}

if (process.argv.includes('--selftest')) { selftest(); process.exit(0); }
if (!CFG.token || !CFG.pageId || !CFG.verifyToken || !CFG.appSecret)
  console.warn('⚠️  Thiếu env: cần PAGE_ACCESS_TOKEN, PAGE_ID, VERIFY_TOKEN, APP_SECRET (xem README).');
server().listen(CFG.port, () => console.log(`HeyBay auto-comment chạy tại :${CFG.port}/webhook`));
