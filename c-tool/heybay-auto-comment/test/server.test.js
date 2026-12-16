'use strict';
// Test: HTTP server thật (cổng ngẫu nhiên) — verify GET, POST ký đúng/sai, ACK nhanh, giới hạn body, lọc bài.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const http = require('node:http');
const path = require('node:path');
const { createWebhookServer } = require('../src/webhook');
const { createWorker } = require('../src/worker');
const { createGraph } = require('../src/graph');
const { Store } = require('../src/store');
const {
  PAGE_ID, APP_SECRET, VERIFY, TOKEN, VARS, baseCfg, silentLog, fakeFetch, jsonRes, sign, feedPayload,
  waitFor, delay, deferred, tmpDir, rmDir,
} = require('./_fakes');

async function start(opts = {}) {
  const cfg = baseCfg(opts.cfg);
  const log = opts.log || silentLog();
  const posts = [];
  const server = createWebhookServer({ cfg, log, onPosts: opts.onPosts || ((p) => posts.push(...p)), getHealth: opts.getHealth });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const base = `http://127.0.0.1:${server.address().port}`;
  const stop = () => new Promise((resolve) => {
    if (typeof server.closeAllConnections === 'function') server.closeAllConnections();
    server.close(() => resolve());
  });
  return { server, base, log, posts, cfg, stop };
}

const signedPost = (base, body, headers = {}) => fetch(`${base}/webhook`, {
  method: 'POST',
  headers: { 'content-type': 'application/json', 'x-hub-signature-256': sign(body), ...headers },
  body,
});
const payloadOf = (value) => JSON.stringify(feedPayload({ value }));

// ---------- GET /webhook (xác minh) ----------

test('GET verify: đúng mode + token -> trả nguyên challenge (text/plain, nosniff)', async () => {
  const t = await start();
  try {
    const q = new URLSearchParams({ 'hub.mode': 'subscribe', 'hub.verify_token': VERIFY, 'hub.challenge': '1158201444' });
    const r = await fetch(`${t.base}/webhook?${q}`);
    assert.equal(r.status, 200);
    assert.equal(await r.text(), '1158201444');
    assert.match(r.headers.get('content-type'), /^text\/plain/);
    assert.equal(r.headers.get('x-content-type-options'), 'nosniff');
  } finally { await t.stop(); }
});

test('GET verify: sai token / sai mode / thiếu tham số / challenge độc hại -> 403', async () => {
  const t = await start();
  try {
    const good = { 'hub.mode': 'subscribe', 'hub.verify_token': VERIFY, 'hub.challenge': '123' };
    const variants = [
      { ...good, 'hub.verify_token': 'sai-token-sai-token' },
      { ...good, 'hub.verify_token': `${VERIFY}x` },
      { ...good, 'hub.verify_token': VERIFY.slice(0, -1) },
      { ...good, 'hub.verify_token': '' },
      { ...good, 'hub.mode': 'unsubscribe' },
      { ...good, 'hub.challenge': '<script>alert(1)</script>' },
      { ...good, 'hub.challenge': 'x'.repeat(200) },
      { 'hub.verify_token': VERIFY, 'hub.challenge': '123' },
      { 'hub.mode': 'subscribe', 'hub.verify_token': VERIFY },
      {},
    ];
    for (const v of variants) {
      const r = await fetch(`${t.base}/webhook?${new URLSearchParams(v)}`);
      assert.equal(r.status, 403, JSON.stringify(v));
      assert.equal(await r.text(), 'forbidden');
    }
    assert.ok(t.log.find('webhook.verify_failed').length >= variants.length);
  } finally { await t.stop(); }
});

// ---------- POST /webhook ----------

test('POST ký đúng -> 200 EVENT_RECEIVED và onPosts nhận đúng bài mới', async () => {
  const t = await start();
  try {
    const r = await signedPost(t.base, payloadOf({ post_id: `${PAGE_ID}_555` }));
    assert.equal(r.status, 200);
    assert.equal(await r.text(), 'EVENT_RECEIVED');
    await waitFor(() => t.posts.length === 1, { what: 'onPosts' });
    assert.equal(t.posts[0].postId, `${PAGE_ID}_555`);
    assert.equal(t.posts[0].item, 'status');
    assert.equal(t.log.find('webhook.received')[0].new_posts, 1);
  } finally { await t.stop(); }
});

test('POST chữ ký sai / thiếu / body bị sửa / sai secret -> 401 và không có bài nào được xử lý', async () => {
  const t = await start();
  try {
    const body = payloadOf({});
    const wrong = [
      { 'x-hub-signature-256': `sha256=${'0'.repeat(64)}` },
      { 'x-hub-signature-256': sign(body, 'sai-secret-sai-secret-sai-sai') },
      { 'x-hub-signature-256': 'rac-ruoi' },
      { 'x-hub-signature-256': sign(body).replace('sha256=', 'sha1=') },
    ];
    for (const headers of wrong) assert.equal((await signedPost(t.base, body, headers)).status, 401);

    const noHeader = await fetch(`${t.base}/webhook`, { method: 'POST', body, headers: { 'content-type': 'application/json' } });
    assert.equal(noHeader.status, 401);

    const tampered = await fetch(`${t.base}/webhook`, {
      method: 'POST',
      body: body.replace(PAGE_ID, '999999999999'),
      headers: { 'content-type': 'application/json', 'x-hub-signature-256': sign(body) },
    });
    assert.equal(tampered.status, 401);

    await delay(80);
    assert.equal(t.posts.length, 0);
    assert.ok(t.log.find('webhook.bad_signature').length >= 1);
  } finally { await t.stop(); }
});

test('POST body quá lớn -> 413 (không đọc hết), không xử lý', async () => {
  const t = await start({ cfg: { maxBodyBytes: 100 } });
  try {
    const body = JSON.stringify({ rac: 'x'.repeat(500) });
    const r = await signedPost(t.base, body);
    assert.equal(r.status, 413);
    await delay(50);
    assert.equal(t.posts.length, 0);
  } finally { await t.stop(); }
});

test('POST: ký tự đa byte bị cắt ngang giữa 2 chunk TCP vẫn đúng chữ ký (lỗi của bản v1)', async () => {
  const t = await start();
  try {
    const body = Buffer.from(JSON.stringify(feedPayload({ value: { post_id: `${PAGE_ID}_777`, message: 'Tết này đi Đà Nẵng 🎉' } })));
    const cut = body.indexOf(Buffer.from('ế')) + 1;
    assert.ok(cut > 0 && cut < body.length);
    const status = await new Promise((resolve, reject) => {
      const req = http.request(`${t.base}/webhook`, {
        method: 'POST',
        agent: false,
        headers: { 'content-type': 'application/json', 'content-length': body.length, 'x-hub-signature-256': sign(body) },
      }, (res) => { res.resume(); res.on('end', () => resolve(res.statusCode)); });
      req.on('error', reject);
      req.write(body.subarray(0, cut));
      setTimeout(() => req.end(body.subarray(cut)), 40);
    });
    assert.equal(status, 200);
    await waitFor(() => t.posts.length === 1, { what: 'onPosts' });
  } finally { await t.stop(); }
});

test('POST ký đúng nhưng JSON hỏng -> vẫn 200 (đã ACK), ghi log lỗi, không xử lý', async () => {
  const t = await start();
  try {
    const r = await signedPost(t.base, '{"object":"page", hỏng');
    assert.equal(r.status, 200);
    await waitFor(() => t.log.find('webhook.bad_json').length === 1, { what: 'log bad_json' });
    assert.equal(t.posts.length, 0);
  } finally { await t.stop(); }
});

test('POST: bài của Page khác / cmt do chính Page đăng / bài chưa publish -> 200 nhưng KHÔNG xử lý', async () => {
  const t = await start();
  try {
    const events = [
      payloadOf({ from: { id: '888000999' } }),
      payloadOf({ item: 'comment', verb: 'add', comment_id: `${PAGE_ID}_9_1` }),
      payloadOf({ published: 0 }),
      payloadOf({ verb: 'edited' }),
    ];
    for (const e of events) assert.equal((await signedPost(t.base, e)).status, 200);
    await waitFor(() => t.log.find('webhook.skip').length === 4, { what: 'log skip' });
    assert.equal(t.posts.length, 0);
    assert.deepEqual(t.log.find('webhook.skip').map((s) => s.reason), ['not_from_page', 'item', 'unpublished', 'verb']);
  } finally { await t.stop(); }
});

test('POST nhiều bài trong 1 payload -> onPosts nhận một lần với đủ các bài', async () => {
  const calls = [];
  const t = await start({ onPosts: (p) => calls.push(p) });
  try {
    const body = JSON.stringify(feedPayload({ entries: [{ post_id: `${PAGE_ID}_1` }, { post_id: `${PAGE_ID}_2`, item: 'video' }, { item: 'comment' }] }));
    assert.equal((await signedPost(t.base, body)).status, 200);
    await waitFor(() => calls.length === 1, { what: 'onPosts' });
    assert.deepEqual(calls[0].map((p) => p.postId), [`${PAGE_ID}_1`, `${PAGE_ID}_2`]);
  } finally { await t.stop(); }
});

test('onPosts ném lỗi -> server vẫn sống và ghi log', async () => {
  const t = await start({ onPosts: () => { throw new Error('lỗi giả lập'); } });
  try {
    assert.equal((await signedPost(t.base, payloadOf({}))).status, 200);
    await waitFor(() => t.log.find('webhook.deliver_error').length === 1, { what: 'log deliver_error' });
    assert.equal((await fetch(`${t.base}/healthz`)).status, 200);
  } finally { await t.stop(); }
});

// ---------- Routing ----------

test('đường dẫn lạ -> 404; phương thức lạ -> 405 kèm Allow', async () => {
  const t = await start();
  try {
    assert.equal((await fetch(`${t.base}/`)).status, 404);
    assert.equal((await fetch(`${t.base}/webhook/extra`)).status, 404);
    assert.equal((await fetch(`${t.base}/.env`)).status, 404);
    for (const method of ['PUT', 'DELETE', 'PATCH']) {
      const r = await fetch(`${t.base}/webhook`, { method });
      assert.equal(r.status, 405, method);
      assert.equal(r.headers.get('allow'), 'GET, POST');
    }
  } finally { await t.stop(); }
});

test('/healthz: JSON trạng thái vận hành, KHÔNG chứa token/secret', async () => {
  const t = await start({ getHealth: () => ({ queued: 0, running: 1, token_status: 'ok' }) });
  try {
    const r = await fetch(`${t.base}/healthz`);
    assert.equal(r.status, 200);
    assert.match(r.headers.get('content-type'), /application\/json/);
    const text = await r.text();
    assert.deepEqual(JSON.parse(text), { ok: true, queued: 0, running: 1, token_status: 'ok' });
    for (const secret of [TOKEN, APP_SECRET, VERIFY]) assert.ok(!text.includes(secret));
  } finally { await t.stop(); }
});

// ---------- Ghép với worker thật ----------

function withWorker(script) {
  const dir = tmpDir();
  const cfg = baseCfg();
  const log = silentLog();
  const fetchImpl = fakeFetch(script);
  const graph = createGraph(cfg, { log, fetchImpl });
  const store = new Store(path.join(dir, 'p.jsonl'));
  const worker = createWorker({ cfg, log, graph, store, templates: ['@[PAGE_ID] {{SĐT}}'], vars: VARS });
  return { dir, cfg, log, fetchImpl, store, worker, cleanup: () => { store.close(); rmDir(dir); } };
}

test('ACK < 1s dù Graph đang treo: trả 200 ngay, cmt chạy nền và hoàn tất sau khi Graph trả lời', async () => {
  const release = deferred();
  const w = withWorker(async (call) => {
    if (call.method === 'POST' && call.path.endsWith('/comments')) await release.promise;
    return jsonRes({ id: 'c1' });
  });
  const t = await start({ cfg: w.cfg, log: w.log, onPosts: (ps) => ps.forEach((p) => w.worker.enqueue(p)) });
  try {
    const postId = `${PAGE_ID}_4242`;
    const t0 = Date.now();
    const r = await signedPost(t.base, payloadOf({ post_id: postId }));
    const ackMs = Date.now() - t0;
    assert.equal(r.status, 200);
    assert.ok(ackMs < 1000, `ACK mất ${ackMs}ms`);

    await waitFor(() => w.fetchImpl.calls.length === 1, { what: 'worker gọi Graph' });
    assert.equal(w.store.get(postId).status, 'claimed', 'ACK đã trả trong khi cmt chưa xong');
    release.resolve();
    assert.equal(await w.worker.drain(3000), true);
    assert.equal(w.store.get(postId).status, 'done');
  } finally { release.resolve(); await t.stop(); w.cleanup(); }
});

test('Facebook gửi lại cùng một sự kiện nhiều lần (retry) -> chỉ đúng 1 bình luận', async () => {
  const w = withWorker((call) => jsonRes(call.method === 'POST' && call.path.endsWith('/comments') ? { id: 'c1' } : { success: true }));
  const t = await start({ cfg: w.cfg, log: w.log, onPosts: (ps) => ps.forEach((p) => w.worker.enqueue(p)) });
  try {
    const body = payloadOf({ post_id: `${PAGE_ID}_4343` });
    for (let i = 0; i < 3; i += 1) assert.equal((await signedPost(t.base, body)).status, 200);
    await waitFor(() => w.log.find('post.duplicate').length === 2, { what: 'log duplicate' });
    await w.worker.drain(3000);
    assert.equal(w.fetchImpl.calls.filter((c) => c.path.endsWith('/comments')).length, 1);
  } finally { await t.stop(); w.cleanup(); }
});
