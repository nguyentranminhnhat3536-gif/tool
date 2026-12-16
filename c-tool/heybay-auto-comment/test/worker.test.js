'use strict';
// Test: hàng đợi nền — claim bền, đăng cmt, like best-effort, chống trùng, giới hạn, lỗi.
// Graph được giả bằng fetch giả; KHÔNG gọi Facebook thật.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { createGraph } = require('../src/graph');
const { createWorker } = require('../src/worker');
const { Store } = require('../src/store');
const {
  PAGE_ID, VARS, TOKEN, APP_SECRET, baseCfg, silentLog, fakeFetch, jsonRes, graphError, tmpDir, rmDir, deferred, delay,
} = require('./_fakes');

const TEMPLATES = ['@[PAGE_ID] ưu đãi {tốt|hay} gọi {{SĐT}}', '{Nhắn|Chat} @[PAGE_ID] nhé, Zalo {{ZALO}}'];
const postOf = (n, extra = {}) => ({ postId: `${PAGE_ID}_${9000 + n}`, item: 'status', createdTime: 1700000000, ...extra });
const isPost = (c, suffix) => c.method === 'POST' && c.path.endsWith(suffix);

/** Graph giả mặc định: đăng cmt / like thành công, danh sách cmt rỗng. */
function okGraph(call) {
  if (isPost(call, '/comments')) return jsonRes({ id: `${call.path.split('/')[2]}_c` });
  if (isPost(call, '/likes')) return jsonRes({ success: true });
  if (call.method === 'GET' && call.path.endsWith('/comments')) return jsonRes({ data: [] });
  return graphError(100, `không mong đợi: ${call.method} ${call.path}`);
}

function setup({ cfg: cfgOver = {}, script = okGraph, templates = TEMPLATES, seed, sleep: sleepOver } = {}) {
  const dir = tmpDir();
  const file = path.join(dir, 'p.jsonl');
  const clock = { t: 1_700_000_000_000 };
  if (seed) fs.writeFileSync(file, `${seed.map((r) => JSON.stringify({ ts: clock.t, ...r })).join('\n')}\n`);
  const cfg = baseCfg(cfgOver);
  const log = silentLog();
  const fetchImpl = fakeFetch(script);
  const sleep = sleepOver || (async (ms) => { clock.t += ms; });
  const now = () => clock.t;
  const graph = createGraph(cfg, { log, fetchImpl, sleep, now, rng: () => 0.5 });
  const store = new Store(file, { now });
  const worker = createWorker({ cfg, log, graph, store, templates, vars: VARS, rng: () => 0.1, sleep, now });
  return { dir, file, cfg, log, fetchImpl, graph, store, worker, clock, cleanup: () => { store.close(); rmDir(dir); } };
}
const callsTo = (s, suffix) => s.fetchImpl.calls.filter((c) => isPost(c, suffix));

test('luồng chuẩn: claim -> cmt (đúng nội dung) -> like -> done; log có post_id + comment_id', async () => {
  const s = setup();
  try {
    const p = postOf(1);
    assert.equal(s.worker.enqueue(p), 'queued');
    assert.equal(await s.worker.drain(2000), true);

    assert.deepEqual(s.fetchImpl.sig(), [`POST /v25.0/${p.postId}/comments`, `POST /v25.0/${p.postId}/likes`]);
    const msg = s.fetchImpl.calls[0].q.message;
    assert.ok(msg.includes(`@[${PAGE_ID}]`), 'có tag Page');
    assert.ok(msg.includes(VARS.PHONE) || msg.includes(VARS.ZALO), 'có SĐT/Zalo');
    assert.ok(!/[{}]|PAGE_ID/.test(msg), 'không sót placeholder/spintax');

    const rec = s.store.get(p.postId);
    assert.equal(rec.status, 'done');
    assert.equal(rec.comment_id, `${p.postId}_c`);
    assert.equal(rec.liked, true);
    const ok = s.log.find('comment.ok')[0];
    assert.equal(ok.post_id, p.postId);
    assert.equal(ok.comment_id, `${p.postId}_c`);
    assert.equal(ok.message, msg);
    assert.equal(s.log.find('like.ok').length, 1);
    assert.deepEqual(s.worker.stats(), { queued: 0, running: 0, comments_last_hour: 1 });
  } finally { s.cleanup(); }
});

test('hai bài liên tiếp dùng hai mẫu khác nhau (không lặp mẫu liền trước)', async () => {
  const s = setup();
  try {
    s.worker.enqueue(postOf(1));
    s.worker.enqueue(postOf(2));
    await s.worker.drain(2000);
    assert.notEqual(s.store.get(postOf(1).postId).template, s.store.get(postOf(2).postId).template);
  } finally { s.cleanup(); }
});

test('webhook trùng: lần 2 (cả khi đang chờ lẫn khi đã xong) trả "duplicate"; chỉ có đúng 1 cmt', async () => {
  const s = setup();
  try {
    const p = postOf(3);
    assert.equal(s.worker.enqueue(p), 'queued');
    assert.equal(s.worker.enqueue(p), 'duplicate');
    await s.worker.drain(2000);
    assert.equal(s.worker.enqueue(p), 'duplicate');
    assert.equal(callsTo(s, '/comments').length, 1);
    assert.equal(s.log.find('post.duplicate').length, 2);
  } finally { s.cleanup(); }
});

test('bền qua restart: dựng lại Store + worker trên cùng file -> bài cũ bị chặn, không gọi Graph', async () => {
  const s = setup();
  try {
    const p = postOf(4);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    s.store.close();

    const store2 = new Store(s.file, { now: () => s.clock.t }); // "restart" (cùng đồng hồ giả, nếu không TTL sẽ dọn bản ghi)
    const fetch2 = fakeFetch(okGraph);
    const graph2 = createGraph(s.cfg, { log: s.log, fetchImpl: fetch2, sleep: async () => {} });
    const w2 = createWorker({ cfg: s.cfg, log: s.log, graph: graph2, store: store2, templates: TEMPLATES, vars: VARS, sleep: async () => {} });
    assert.equal(w2.enqueue(p), 'duplicate');
    assert.equal(fetch2.calls.length, 0);
    store2.close();
  } finally { s.cleanup(); }
});

test('đã ghi "claimed" xuống ĐĨA trước khi gọi Graph (process chết giữa chừng cũng không đăng trùng)', async () => {
  let onDisk = null;
  let ctx = null;
  const s = setup({
    script: (call) => {
      if (isPost(call, '/comments')) onDisk = fs.readFileSync(ctx.file, 'utf8');
      return okGraph(call);
    },
  });
  ctx = s;
  try {
    const p = postOf(5);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.ok(onDisk && onDisk.includes(p.postId) && onDisk.includes('"status":"claimed"'));
  } finally { s.cleanup(); }
});

test('bài còn "claimed" từ lần chạy trước -> thành "interrupted" và KHÔNG bao giờ tự đăng lại', async () => {
  const p = postOf(6);
  const s = setup({ seed: [{ post_id: p.postId, status: 'claimed' }] });
  try {
    assert.deepEqual(s.store.interrupted, [p.postId]);
    assert.equal(s.worker.enqueue(p), 'duplicate');
    assert.equal(s.fetchImpl.calls.length, 0);
    assert.equal(s.store.get(p.postId).status, 'interrupted');
  } finally { s.cleanup(); }
});

test('token hỏng (190): failed, KHÔNG like; bài sau fail-nhanh không gọi mạng; log không lộ token/secret', async () => {
  const s = setup({ script: () => graphError(190, 'Error validating access token', { sub: 463 }) });
  try {
    const [p1, p2] = [postOf(7), postOf(8)];
    s.worker.enqueue(p1);
    s.worker.enqueue(p2);
    await s.worker.drain(2000);

    assert.equal(s.fetchImpl.calls.length, 1, 'chỉ bài đầu chạm mạng; bài sau bị cầu dao chặn');
    const r1 = s.store.get(p1.postId);
    assert.equal(r1.status, 'failed');
    assert.equal(r1.error, 'auth #190/463');
    assert.equal(s.store.get(p2.postId).error, 'auth');
    const failed = s.log.find('comment.failed');
    assert.equal(failed.length, 2);
    assert.match(failed[0].hint, /token/i);
    assert.equal(s.graph.state.tokenStatus, 'invalid');
    assert.equal(s.log.find('like.ok').length + s.log.find('like.skipped').length, 0, 'không like khi cmt thất bại');

    const dump = JSON.stringify(s.log.calls, (k, v) => (v instanceof Error ? { name: v.name, message: v.message, ...v } : v));
    assert.ok(!dump.includes(TOKEN) && !dump.includes(APP_SECRET), 'log không chứa token/secret');
  } finally { s.cleanup(); }
});

test('bị giới hạn tốc độ rồi thành công: chờ theo Retry-After, vẫn chỉ 1 cmt thành công', async () => {
  let n = 0;
  const s = setup({
    script: (call) => {
      if (isPost(call, '/comments')) { n += 1; return n === 1 ? graphError(613, 'rate', { headers: { 'retry-after': '1' } }) : okGraph(call); }
      return okGraph(call);
    },
  });
  try {
    const p = postOf(9);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(n, 2);
    assert.equal(s.store.get(p.postId).status, 'done');
    assert.equal(s.log.find('comment.retry')[0].wait_ms, 1000);
    assert.equal(s.log.find('comment.ok').length, 1);
  } finally { s.cleanup(); }
});

test('lỗi mạng mơ hồ (không biết cmt đã lên chưa): guard tìm thấy cmt của Page -> KHÔNG đăng lần 2', async () => {
  const s = setup({
    script: (call) => {
      if (isPost(call, '/comments')) return Object.assign(new TypeError('fetch failed'), { cause: { code: 'ECONNRESET' } });
      if (call.method === 'GET' && call.path.endsWith('/comments')) return jsonRes({ data: [{ id: 'c_9', from: { id: PAGE_ID } }] });
      return okGraph(call);
    },
  });
  try {
    const p = postOf(10);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(callsTo(s, '/comments').length, 1, 'đúng 1 lần POST cmt');
    assert.equal(s.store.get(p.postId).comment_id, 'c_9');
    assert.equal(s.log.find('comment.ok')[0].recovered, true);
    assert.equal(s.store.get(p.postId).status, 'done');
  } finally { s.cleanup(); }
});

test('lỗi mạng mơ hồ nhưng guard KHÔNG thấy cmt -> thử lại và đăng thành công', async () => {
  let n = 0;
  const s = setup({
    script: (call) => {
      if (isPost(call, '/comments')) { n += 1; return n === 1 ? new TypeError('fetch failed') : okGraph(call); }
      return okGraph(call); // GET comments: rỗng
    },
  });
  try {
    const p = postOf(11);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(n, 2);
    assert.equal(s.store.get(p.postId).comment_id, `${p.postId}_c`);
  } finally { s.cleanup(); }
});

test('like bị từ chối (Page không được tự like / thiếu quyền): cmt giữ nguyên, chỉ cảnh báo, không thử lại', async () => {
  const s = setup({ script: (call) => (isPost(call, '/likes') ? graphError(200, 'Permissions error', { status: 403 }) : okGraph(call)) });
  try {
    const p = postOf(12);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    const rec = s.store.get(p.postId);
    assert.equal(rec.status, 'done');
    assert.equal(rec.liked, false);
    assert.equal(rec.comment_id, `${p.postId}_c`);
    const w = s.log.find('like.skipped');
    assert.equal(w.length, 1);
    assert.equal(w[0].level, 'warn');
    assert.match(w[0].hint, /pages_manage_engagement/);
    assert.equal(callsTo(s, '/likes').length, 1);
  } finally { s.cleanup(); }
});

test('like gặp lỗi tạm thời: thử tối đa 3 lần rồi bỏ; cmt không bị ảnh hưởng', async () => {
  const s = setup({ script: (call) => (isPost(call, '/likes') ? graphError(2, 'Service unavailable', { status: 503 }) : okGraph(call)) });
  try {
    const p = postOf(13);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(callsTo(s, '/likes').length, 3);
    assert.equal(s.store.get(p.postId).status, 'done');
    assert.equal(s.store.get(p.postId).liked, false);
  } finally { s.cleanup(); }
});

test('LIKE_POST=0: không gọi /likes', async () => {
  const s = setup({ cfg: { likePost: false } });
  try {
    const p = postOf(14);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(callsTo(s, '/likes').length, 0);
    assert.equal(s.store.get(p.postId).liked, null);
    assert.equal(s.store.get(p.postId).status, 'done');
  } finally { s.cleanup(); }
});

test('DRY_RUN: dựng cmt + ghi log + đánh dấu done nhưng KHÔNG gọi Graph', async () => {
  const s = setup({ cfg: { dryRun: true } });
  try {
    const p = postOf(15);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(s.fetchImpl.calls.length, 0);
    const rec = s.store.get(p.postId);
    assert.equal(rec.status, 'done');
    assert.equal(rec.dry_run, true);
    assert.ok(s.log.find('comment.dry_run')[0].message.includes(`@[${PAGE_ID}]`));
  } finally { s.cleanup(); }
});

test('cầu chì giờ: vượt MAX_COMMENTS_PER_HOUR thì bài sau bị failed(hourly_cap); sau 1 giờ đăng lại được', async () => {
  const s = setup({ cfg: { maxCommentsPerHour: 2 } });
  try {
    for (const n of [16, 17, 18]) s.worker.enqueue(postOf(n));
    await s.worker.drain(2000);
    assert.equal(callsTo(s, '/comments').length, 2);
    const r3 = s.store.get(postOf(18).postId);
    assert.equal(r3.status, 'failed');
    assert.equal(r3.error, 'hourly_cap');
    assert.equal(s.log.find('comment.hourly_cap')[0].cap, 2);

    s.clock.t += 3600001;
    assert.equal(s.worker.enqueue(postOf(19)), 'queued');
    await s.worker.drain(2000);
    assert.equal(s.store.get(postOf(19).postId).status, 'done');
  } finally { s.cleanup(); }
});

test('xử lý tuần tự: cmt/like của bài A xong hẳn rồi mới tới bài B (không đan xen)', async () => {
  const order = [];
  const s = setup({
    script: async (call) => {
      order.push(`${call.method} ${call.path.split('/').slice(2).join('/')}`);
      await delay(3);
      return okGraph(call);
    },
  });
  try {
    const ps = [postOf(20), postOf(21), postOf(22)];
    ps.forEach((p) => s.worker.enqueue(p));
    await s.worker.drain(3000);
    assert.deepEqual(order, ps.flatMap((p) => [`POST ${p.postId}/comments`, `POST ${p.postId}/likes`]));
  } finally { s.cleanup(); }
});

test('mẫu hỏng (thiếu tag) -> failed(template), không gọi Graph', async () => {
  const s = setup({ templates: ['không có tag, chỉ có số 0901234567'] });
  try {
    const p = postOf(23);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(s.store.get(p.postId).error, 'template');
    assert.equal(s.fetchImpl.calls.length, 0);
    assert.equal(s.log.find('comment.template_error').length, 1);
  } finally { s.cleanup(); }
});

test('hàng đợi đầy -> bài mới bị "dropped" + ghi failed(queue_full); các bài đang chờ vẫn xử lý xong', async () => {
  const gate = deferred();
  const s = setup({ cfg: { maxQueue: 1, commentDelayMs: 10 }, sleep: () => gate.promise });
  try {
    assert.equal(s.worker.enqueue(postOf(24)), 'queued'); // chạy ngay, kẹt ở bước chờ
    assert.equal(s.worker.enqueue(postOf(25)), 'queued'); // nằm hàng đợi (1/1)
    assert.equal(s.worker.enqueue(postOf(26)), 'dropped');
    assert.equal(s.store.get(postOf(26).postId).error, 'queue_full');
    assert.deepEqual(s.worker.stats(), { queued: 1, running: 1, comments_last_hour: 0 });
    gate.resolve();
    assert.equal(await s.worker.drain(2000), true);
    assert.equal(s.store.get(postOf(24).postId).status, 'done');
    assert.equal(s.store.get(postOf(25).postId).status, 'done');
  } finally { gate.resolve(); s.cleanup(); }
});

test('drain: hết giờ chờ trả false, xong việc trả true', async () => {
  const gate = deferred();
  const s = setup({ cfg: { commentDelayMs: 10 }, sleep: () => gate.promise });
  try {
    s.worker.enqueue(postOf(27));
    assert.equal(await s.worker.drain(30), false);
    gate.resolve();
    assert.equal(await s.worker.drain(2000), true);
    assert.equal(await s.worker.drain(10), true, 'không còn việc thì trả true ngay');
  } finally { gate.resolve(); s.cleanup(); }
});

test('stop(): từ chối bài mới và KHÔNG claim (để Facebook còn cơ hội gửi lại)', () => {
  const s = setup();
  try {
    s.worker.stop();
    const p = postOf(28);
    assert.equal(s.worker.enqueue(p), 'rejected');
    assert.equal(s.store.has(p.postId), false);
    assert.equal(s.log.find('post.rejected_shutdown').length, 1);
  } finally { s.cleanup(); }
});

test('ghi đĩa lỗi lúc claim -> trả "error", không ném, không đăng cmt', () => {
  const s = setup();
  try {
    s.store.close();
    assert.equal(s.worker.enqueue(postOf(29)), 'error');
    assert.equal(s.log.find('post.claim_failed').length, 1);
    assert.equal(s.fetchImpl.calls.length, 0);
  } finally { s.cleanup(); }
});

test('Graph trả 200 nhưng không có id: cảnh báo, KHÔNG đăng lại, vẫn hoàn tất', async () => {
  const s = setup({ script: (call) => (isPost(call, '/comments') ? jsonRes({}) : okGraph(call)) });
  try {
    const p = postOf(30);
    s.worker.enqueue(p);
    await s.worker.drain(2000);
    assert.equal(callsTo(s, '/comments').length, 1);
    assert.equal(s.log.find('comment.no_id').length, 1);
    assert.equal(s.store.get(p.postId).status, 'done');
    assert.equal(s.store.get(p.postId).comment_id, null);
  } finally { s.cleanup(); }
});

test('kho dữ liệu hỏng giữa chừng: lỗi được ghi log, hàng đợi KHÔNG bị treo, không đăng lại', async () => {
  const s = setup();
  try {
    const realUpdate = s.store.update.bind(s.store);
    s.store.update = () => { throw new Error('disk full'); };
    const p = postOf(31);
    s.worker.enqueue(p);
    assert.equal(await s.worker.drain(2000), true);
    assert.equal(s.log.find('post.unhandled').length, 1);
    assert.equal(callsTo(s, '/comments').length <= 1, true);
    s.store.update = realUpdate;
  } finally { s.cleanup(); }
});
