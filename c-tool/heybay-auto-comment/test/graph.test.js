'use strict';
// Test: client Graph — phân loại lỗi, backoff, retry, cầu dao, chống đăng trùng khi lỗi mơ hồ.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const { createGraph, GraphError, classify, hintFor, retryAfterFromHeaders, backoffDelay } = require('../src/graph');
const { PAGE_ID, APP_SECRET, TOKEN, baseCfg, silentLog, fakeFetch, jsonRes, graphError } = require('./_fakes');

/** Dựng graph với đồng hồ giả: sleep() chỉ ghi lại + tua đồng hồ, không chờ thật. */
function mk(script, cfgOver = {}, extra = {}) {
  const fetchImpl = fakeFetch(script);
  const log = silentLog();
  const clock = { t: 1_700_000_000_000 };
  const delays = [];
  const sleep = async (ms) => { delays.push(ms); clock.t += ms; };
  const g = createGraph(baseCfg(cfgOver), { log, fetchImpl, sleep, now: () => clock.t, rng: () => 0.5, ...extra });
  return { g, fetchImpl, log, clock, delays };
}
const netErr = () => Object.assign(new TypeError('fetch failed'), { cause: { code: 'ECONNRESET' } });
const post = (g) => g.post('111_900/comments', { message: 'xin chào' });

// ---------- classify / hint ----------

const CLASSIFY = [
  [{ status: 400, error: { code: 613 } }, 'rate', true, false],
  [{ status: 400, error: { code: 4 } }, 'rate', true, false],
  [{ status: 400, error: { code: 17 } }, 'rate', true, false],
  [{ status: 400, error: { code: 32 } }, 'rate', true, false],
  [{ status: 400, error: { code: 341 } }, 'rate', true, false],
  [{ status: 400, error: { code: 80001 } }, 'rate', true, false],
  [{ status: 400, error: { code: 80004 } }, 'rate', true, false],
  [{ status: 429 }, 'rate', true, false],
  [{ status: 400, error: { code: 190 } }, 'auth', false, false],
  [{ status: 400, error: { code: 190, error_subcode: 463 } }, 'auth', false, false],
  [{ status: 400, error: { code: 190, error_subcode: 458 } }, 'auth', false, false],
  [{ status: 400, error: { code: 102 } }, 'auth', false, false],
  [{ status: 400, error: { code: 368 } }, 'blocked', false, false],
  [{ status: 403, error: { code: 10 } }, 'permission', false, false],
  [{ status: 403, error: { code: 200 } }, 'permission', false, false],
  [{ status: 403, error: { code: 299 } }, 'permission', false, false],
  [{ status: 400, error: { code: 3 } }, 'permission', false, false],
  [{ status: 400, error: { code: 506 } }, 'duplicate', false, false],
  [{ status: 400, error: { code: 100, error_subcode: 33 } }, 'not_found', true, false],
  [{ status: 400, error: { code: 100 } }, 'rejected', false, false],
  [{ status: 400, error: { code: 9999 } }, 'rejected', false, false],
  [{ status: 400, error: { code: 'abc' } }, 'rejected', false, false],
  [{ status: 400, error: { code: 1 } }, 'transient', true, true],
  [{ status: 500, error: { code: 2 } }, 'transient', true, true],
  [{ status: 400, error: { code: 1234, is_transient: true } }, 'transient', true, true],
  [{ status: 500 }, 'transient', true, true],
  [{ status: 502, error: {} }, 'transient', true, true],
  [{ status: 503 }, 'transient', true, true],
  [{ networkError: true }, 'network', true, true],
];
for (const [input, kind, retryable, ambiguous] of CLASSIFY) {
  test(`classify ${JSON.stringify(input)} -> ${kind}`, () => {
    assert.deepEqual(classify(input), { kind, retryable, ambiguous });
  });
}

test('classify: gọi không tham số không ném lỗi; hintFor có gợi ý cho lỗi người dùng sửa được', () => {
  assert.equal(classify().kind, 'rejected');
  for (const k of ['auth', 'permission', 'rate', 'blocked', 'duplicate', 'not_found']) assert.equal(typeof hintFor(k), 'string', k);
  assert.equal(hintFor('network'), undefined);
  assert.match(hintFor('auth'), /token/i);
  assert.match(hintFor('permission'), /pages_manage_engagement/);
});

// ---------- retryAfterFromHeaders / backoffDelay ----------

test('retryAfterFromHeaders: Retry-After (giây / ngày giờ HTTP), x-business-use-case-usage (phút), kẹp 15 phút', () => {
  const now0 = Date.UTC(2026, 11, 11, 12, 0, 0);
  const buc = (minutes) => new Headers({
    'x-business-use-case-usage': JSON.stringify({ [PAGE_ID]: [{ type: 'pages', call_count: 100, estimated_time_to_regain_access: minutes }] }),
  });
  assert.equal(retryAfterFromHeaders(new Headers({ 'retry-after': '30' }), now0), 30000);
  assert.equal(retryAfterFromHeaders(new Headers({ 'retry-after': new Date(now0 + 20000).toUTCString() }), now0), 20000);
  assert.equal(retryAfterFromHeaders(new Headers({ 'retry-after': 'abc' }), now0), 0);
  assert.equal(retryAfterFromHeaders(buc(5), now0), 300000);
  assert.equal(retryAfterFromHeaders(buc(0), now0), 0);
  assert.equal(retryAfterFromHeaders(buc(60), now0), 900000, 'kẹp tối đa 15 phút');
  assert.equal(retryAfterFromHeaders(new Headers({ 'retry-after': '99999' }), now0), 900000);
  const both = new Headers({ 'retry-after': '10', 'x-business-use-case-usage': buc(2).get('x-business-use-case-usage') });
  assert.equal(retryAfterFromHeaders(both, now0), 120000, 'lấy giá trị lớn hơn');
  assert.equal(retryAfterFromHeaders(new Headers({ 'x-business-use-case-usage': '{not json' }), now0), 0);
  assert.equal(retryAfterFromHeaders(new Headers(), now0), 0);
  assert.equal(retryAfterFromHeaders(null, now0), 0);
  assert.equal(retryAfterFromHeaders({}, now0), 0);
});

test('backoffDelay: exponential + equal jitter, rate-limit mốc đầu lớn hơn, Retry-After là sàn', () => {
  const cfg = baseCfg({ retryBaseMs: 1000, rateLimitBaseMs: 30000, retryMaxMs: 300000 });
  const lo = (o) => backoffDelay({ cfg, rng: () => 0, ...o });
  const hi = (o) => backoffDelay({ cfg, rng: () => 0.999999, ...o });

  assert.equal(lo({ attempt: 1, kind: 'transient' }), 500);
  assert.equal(hi({ attempt: 1, kind: 'transient' }), 1000);
  assert.equal(lo({ attempt: 3, kind: 'network' }), 2000);
  assert.equal(hi({ attempt: 3, kind: 'network' }), 4000);
  assert.equal(lo({ attempt: 10, kind: 'network' }), 15000, 'lỗi thường kẹp 30s');
  assert.equal(hi({ attempt: 10, kind: 'network' }), 30000);

  assert.equal(lo({ attempt: 1, kind: 'rate' }), 15000);
  assert.equal(hi({ attempt: 1, kind: 'rate' }), 30000);
  assert.equal(lo({ attempt: 4, kind: 'rate' }), 120000);
  assert.equal(lo({ attempt: 9, kind: 'rate' }), 150000, 'rate-limit kẹp theo retryMaxMs');

  assert.equal(lo({ attempt: 1, kind: 'transient', retryAfterMs: 200000 }), 200000);
  assert.equal(lo({ attempt: 1, kind: 'transient', retryAfterMs: 5e7 }), 900000);
  assert.equal(lo({ attempt: 5, kind: 'transient', retryAfterMs: 100 }), 8000, 'Retry-After nhỏ hơn thì dùng backoff');

  let prev = 0;
  for (let a = 1; a <= 8; a += 1) {
    const d = lo({ attempt: a, kind: 'transient' });
    assert.ok(d >= prev, `attempt ${a}`);
    prev = d;
  }
});

// ---------- request ----------

test('post: URL sạch (token KHÔNG nằm trên URL), body urlencoded có access_token + appsecret_proof, có timeout', async () => {
  const { g, fetchImpl } = mk([() => jsonRes({ id: '111_222' })]);
  const r = await g.post('111_900/comments', { message: 'Xin chào ✓ & 30% + @[1]' });
  assert.deepEqual(r, { id: '111_222' });
  const c = fetchImpl.calls[0];
  assert.equal(c.method, 'POST');
  assert.equal(c.url, 'https://graph.facebook.com/v25.0/111_900/comments');
  assert.equal(c.headers['Content-Type'], 'application/x-www-form-urlencoded');
  assert.equal(c.q.message, 'Xin chào ✓ & 30% + @[1]', 'ký tự đặc biệt đi nguyên vẹn qua urlencoding');
  assert.equal(c.q.access_token, TOKEN);
  assert.equal(c.q.appsecret_proof, crypto.createHmac('sha256', APP_SECRET).update(TOKEN).digest('hex'));
  assert.ok(!c.url.includes(TOKEN));
  assert.ok(c.signal instanceof AbortSignal);
});

test('get: tham số + token đi qua query; useAppSecretProof=false thì không gửi proof', async () => {
  const { g, fetchImpl } = mk([() => jsonRes({ id: PAGE_ID })], { useAppSecretProof: false });
  await g.get('me', { fields: 'id,name', bo_qua: undefined, null_bo_qua: null });
  const c = fetchImpl.calls[0];
  assert.equal(c.method, 'GET');
  assert.equal(c.path, '/v25.0/me');
  assert.deepEqual(c.q, { fields: 'id,name', access_token: TOKEN });
  assert.equal(c.body, '');
});

test('graphBase/graphVer lấy từ cấu hình', async () => {
  const { g, fetchImpl } = mk([() => jsonRes({})], { graphBase: 'http://127.0.0.1:4010', graphVer: 'v26.0' });
  await g.get('me');
  assert.equal(fetchImpl.calls[0].url.split('?')[0], 'http://127.0.0.1:4010/v26.0/me');
});

test('path không hợp lệ bị chặn trước khi gọi mạng (chống chèn vào URL)', async () => {
  const { g, fetchImpl } = mk([() => jsonRes({})]);
  for (const bad of ['../x', 'a/../b', 'a?b=c', 'a#b', 'a b', '', 'http://evil.com/x', 'a\nb']) {
    await assert.rejects(g.get(bad), (e) => e instanceof GraphError && e.kind === 'internal', JSON.stringify(bad));
  }
  assert.equal(fetchImpl.calls.length, 0);
});

test('phản hồi 200 dạng `true` / {success:true} đều là thành công', async () => {
  const { g } = mk([() => jsonRes('true'), () => jsonRes({ success: true }), () => new Response('', { status: 200 })]);
  assert.equal(await g.post('1_1/likes', {}), true);
  assert.deepEqual(await g.post('1_1/likes', {}), { success: true });
  assert.equal(await g.post('1_1/likes', {}), null);
  assert.equal(g.state.tokenStatus, 'ok');
});

test('lỗi Graph -> GraphError có kind/code/subcode/fbtrace_id; thông báo không chứa token', async () => {
  const { g } = mk([() => graphError(190, 'Error validating access token', { sub: 463 })]);
  await assert.rejects(post(g), (e) => {
    assert.ok(e instanceof GraphError);
    assert.equal(e.kind, 'auth');
    assert.equal(e.code, 190);
    assert.equal(e.subcode, 463);
    assert.equal(e.fbtrace_id, 'TRACE123');
    assert.equal(e.status, 400);
    assert.equal(e.retryable, false);
    assert.ok(!e.message.includes(TOKEN));
    return true;
  });
});

test('200 nhưng thân có "error" vẫn là lỗi', async () => {
  const { g } = mk([() => jsonRes({ error: { code: 1, message: 'Có lỗi không xác định' } })]);
  await assert.rejects(post(g), (e) => e.kind === 'transient' && e.ambiguous === true);
});

test('lỗi mạng -> kind network (mơ hồ), thông báo có mã lỗi nhưng không lộ URL/token', async () => {
  const { g } = mk([() => netErr()]);
  await assert.rejects(post(g), (e) => {
    assert.equal(e.kind, 'network');
    assert.equal(e.ambiguous, true);
    assert.match(e.message, /ECONNRESET/);
    assert.ok(!e.message.includes(TOKEN) && !e.message.includes('graph.facebook.com'));
    return true;
  });
});

test('đọc thân phản hồi bị đứt giữa chừng cũng là lỗi mạng mơ hồ', async () => {
  const broken = { ok: true, status: 200, headers: new Headers(), text: async () => { throw new TypeError('terminated'); } };
  const { g } = mk([() => broken]);
  await assert.rejects(post(g), (e) => e.kind === 'network' && e.ambiguous === true);
});

test('502 với thân HTML (không phải JSON) -> transient mơ hồ', async () => {
  const { g } = mk([() => new Response('<html>Bad Gateway</html>', { status: 502 })]);
  await assert.rejects(post(g), (e) => e.kind === 'transient' && e.ambiguous === true && /502/.test(e.message));
});

// ---------- retrying ----------

test('retrying: bị giới hạn tốc độ (613) -> chờ theo Retry-After rồi thử lại thành công', async () => {
  const { g, fetchImpl, delays, log } = mk([
    () => graphError(613, 'Calls to this api have exceeded the rate limit', { headers: { 'retry-after': '2' } }),
    () => jsonRes({ id: 'c1' }),
  ]);
  const r = await g.retrying('comment', () => post(g), { ctx: { post_id: '111_900' } });
  assert.deepEqual(r, { id: 'c1' });
  assert.equal(fetchImpl.calls.length, 2);
  assert.deepEqual(delays, [2000]);
  const ev = log.find('comment.retry')[0];
  assert.equal(ev.kind, 'rate');
  assert.equal(ev.wait_ms, 2000);
  assert.equal(ev.attempt, 1);
  assert.equal(ev.post_id, '111_900');
  assert.equal(g.state.tokenStatus, 'ok');
  assert.equal(g.gateInfo(), null);
});

test('retrying: token hỏng (190) -> không thử lại, mở cầu dao; lệnh sau fail-nhanh không gọi mạng; hết hạn cầu dao thì gọi lại', async () => {
  const { g, fetchImpl, clock } = mk((call, i) => (i === 0 ? graphError(190, 'Error validating access token', { sub: 463 }) : jsonRes({ id: 'c2' })));
  await assert.rejects(g.retrying('comment', () => post(g)), (e) => e.kind === 'auth' && e.attempts === 1 && !e.circuit);
  assert.equal(fetchImpl.calls.length, 1);
  assert.equal(g.state.tokenStatus, 'invalid');
  assert.equal(g.gateInfo().kind, 'auth');

  clock.t += 60_000;
  await assert.rejects(g.retrying('like', () => g.post('111_900/likes', {})), (e) => e.circuit === true && e.kind === 'auth');
  assert.equal(fetchImpl.calls.length, 1, 'cầu dao mở -> không gọi mạng');
  const left = g.gateInfo().remaining_s;
  assert.ok(left > 530 && left <= 540, `cầu dao không bị gia hạn lại bởi lỗi fail-nhanh (còn ${left}s)`);

  clock.t += 10 * 60_000;
  assert.equal(g.gateInfo(), null);
  assert.deepEqual(await g.retrying('comment', () => post(g)), { id: 'c2' });
  assert.equal(fetchImpl.calls.length, 2);
  assert.equal(g.state.tokenStatus, 'ok');
});

test('retrying: Page bị chặn tạm thời (368) -> cầu dao 30 phút', async () => {
  const { g, fetchImpl, clock } = mk([() => graphError(368, 'Hành động bị chặn tạm thời')]);
  await assert.rejects(g.retrying('comment', () => post(g)), (e) => e.kind === 'blocked');
  assert.equal(g.gateInfo().kind, 'blocked');
  clock.t += 29 * 60_000;
  await assert.rejects(g.retrying('comment', () => post(g)), (e) => e.circuit === true);
  assert.equal(fetchImpl.calls.length, 1);
  clock.t += 2 * 60_000;
  assert.equal(g.gateInfo(), null);
});

test('retrying: lỗi mạng MƠ HỒ + guard tìm thấy cmt đã đăng -> trả về cmt đó, KHÔNG gửi lại', async () => {
  const { g, fetchImpl, delays } = mk([() => netErr()]);
  let guards = 0;
  const r = await g.retrying('comment', () => post(g), { guard: async () => { guards += 1; return 'c_77'; } });
  assert.deepEqual(r, { id: 'c_77', recovered: true });
  assert.equal(fetchImpl.calls.length, 1);
  assert.equal(guards, 1);
  assert.equal(delays.length, 1);
});

test('retrying: lỗi mơ hồ + guard không thấy -> thử lại; guard ném lỗi thì bỏ qua và vẫn thử lại', async () => {
  const a = mk([() => netErr(), () => jsonRes({ id: 'c2' })]);
  let n = 0;
  assert.deepEqual(await a.g.retrying('comment', () => post(a.g), { guard: async () => { n += 1; return null; } }), { id: 'c2' });
  assert.equal(n, 1);
  assert.equal(a.fetchImpl.calls.length, 2);

  const b = mk([() => graphError(1, 'Please reduce the amount of data', { status: 500 }), () => jsonRes({ id: 'c3' })]);
  assert.deepEqual(
    await b.g.retrying('comment', () => post(b.g), { guard: async () => { throw new Error('guard hỏng'); } }),
    { id: 'c3' },
  );
  assert.equal(b.log.find('comment.guard_failed').length, 1);
});

test('retrying: lỗi KHÔNG mơ hồ (rate-limit) không bao giờ gọi guard', async () => {
  const { g } = mk([() => graphError(4, 'App request limit reached'), () => jsonRes({ id: 'c4' })]);
  let n = 0;
  await g.retrying('comment', () => post(g), { guard: async () => { n += 1; return 'sai'; } });
  assert.equal(n, 0);
});

test('retrying: hết số lần thử -> ném lỗi cuối với attempts; số lần chờ = attempts-1', async () => {
  const { g, fetchImpl, delays } = mk([() => graphError(2, 'Service temporarily unavailable', { status: 503 })]);
  await assert.rejects(g.retrying('comment', () => post(g), { maxAttempts: 3 }), (e) => e.kind === 'transient' && e.attempts === 3);
  assert.equal(fetchImpl.calls.length, 3);
  assert.equal(delays.length, 2);
  assert.ok(delays[1] > delays[0], 'backoff tăng dần');
});

test('retrying: lỗi quyền (200), trùng (506), tham số sai (100) -> đúng 1 lần gọi, không thử lại', async () => {
  for (const code of [200, 506, 100]) {
    const { g, fetchImpl } = mk([() => graphError(code, 'x', { status: 403 })]);
    await assert.rejects(g.retrying('comment', () => post(g)), (e) => e.attempts === 1);
    assert.equal(fetchImpl.calls.length, 1, `code ${code}`);
  }
});

test('retrying: "không tìm thấy đối tượng" (100/33) được thử lại vì bài có thể chưa kịp hiện', async () => {
  const { g, fetchImpl } = mk([() => graphError(100, 'Unsupported post request', { sub: 33 }), () => jsonRes({ id: 'c5' })]);
  assert.deepEqual(await g.retrying('comment', () => post(g)), { id: 'c5' });
  assert.equal(fetchImpl.calls.length, 2);
});

test('retrying: lỗi lập trình (không phải GraphError) -> bọc lại, không thử lại, không treo', async () => {
  const { g } = mk([() => jsonRes({})]);
  let n = 0;
  await assert.rejects(g.retrying('x', async () => { n += 1; throw new TypeError('bug'); }), (e) => e instanceof GraphError && e.kind === 'internal' && /bug/.test(e.message));
  assert.equal(n, 1);
});

// ---------- findOwnComment / whoami ----------

test('findOwnComment: tìm cmt cấp 1 do chính Page đăng; không có -> null', async () => {
  const list = { data: [{ id: '1_1', from: { id: '999' } }, { id: '1_2', from: { id: PAGE_ID } }, { id: '1_3' }] };
  const { g, fetchImpl } = mk([() => jsonRes(list), () => jsonRes({ data: [{ id: '1_1', from: { id: '999' } }, { id: '1_3' }] }), () => jsonRes({ data: [] }), () => jsonRes({})]);
  assert.equal(await g.findOwnComment('111_900'), '1_2');
  const c = fetchImpl.calls[0];
  assert.equal(c.method, 'GET');
  assert.equal(c.path, '/v25.0/111_900/comments');
  assert.equal(c.q.filter, 'toplevel');
  assert.match(c.q.fields, /from/);
  assert.equal(await g.findOwnComment('111_900'), null);
  assert.equal(await g.findOwnComment('111_900'), null);
  assert.equal(await g.findOwnComment('111_900'), null);
});

test('whoami: GET /me?fields=id,name', async () => {
  const { g, fetchImpl } = mk([() => jsonRes({ id: PAGE_ID, name: 'HeyBay' })]);
  assert.deepEqual(await g.whoami(), { id: PAGE_ID, name: 'HeyBay' });
  assert.equal(fetchImpl.calls[0].path, '/v25.0/me');
  assert.equal(fetchImpl.calls[0].q.fields, 'id,name');
});
