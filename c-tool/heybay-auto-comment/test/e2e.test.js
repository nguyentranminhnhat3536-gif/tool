'use strict';
// E2E: chạy `node index.js` THẬT (tiến trình con) với Graph GIẢ chạy ngay trên máy (GRAPH_BASE_URL=http://127.0.0.1:<cổng>).
// Kiểm cả dây nối main.js: nạp cấu hình, kho chống trùng, kiểm token, server, worker, log file.
// Không bao giờ gọi Facebook thật, không dùng token thật.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { spawn, spawnSync } = require('node:child_process');
const crypto = require('node:crypto');
const http = require('node:http');
const net = require('node:net');
const fs = require('node:fs');
const path = require('node:path');
const { PAGE_ID, APP_SECRET, TOKEN, VERIFY, VARS, sign, feedPayload, tmpDir, rmDir, waitFor, delay } = require('./_fakes');

const INDEX = path.resolve(__dirname, '..', 'index.js');
const TEMPLATE = '# mẫu test\n@[PAGE_ID] {ưu đãi|giá tốt} gọi {{SĐT}}\n';
const PROOF = crypto.createHmac('sha256', APP_SECRET).update(TOKEN).digest('hex');

function freePort() {
  return new Promise((resolve, reject) => {
    const s = net.createServer();
    s.on('error', reject);
    s.listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => resolve(port)); });
  });
}

/** Graph giả: ghi lại mọi yêu cầu; `me` điều khiển kết quả của GET /me (kiểm token lúc khởi động). */
function startFakeGraph({ me = 'ok' } = {}) {
  const seen = [];
  const server = http.createServer((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => {
      const u = new URL(req.url, 'http://x');
      const body = Buffer.concat(chunks).toString('utf8');
      const q = Object.fromEntries(req.method === 'GET' ? u.searchParams : new URLSearchParams(body));
      seen.push({ method: req.method, path: u.pathname, rawUrl: req.url, q });
      const send = (obj, code = 200) => { res.writeHead(code, { 'content-type': 'application/json' }); res.end(JSON.stringify(obj)); };
      if (req.method === 'GET' && u.pathname === '/v25.0/me') {
        if (me === 'invalid') return send({ error: { message: 'Invalid OAuth access token.', type: 'OAuthException', code: 190, fbtrace_id: 'T' } }, 400);
        if (me === 'other') return send({ id: '999000111222', name: 'Trang khác' });
        return send({ id: PAGE_ID, name: 'Trang Test' });
      }
      if (req.method === 'POST' && u.pathname.endsWith('/comments')) return send({ id: `${u.pathname.split('/')[2]}_c1` });
      if (req.method === 'POST' && u.pathname.endsWith('/likes')) return send({ success: true });
      if (req.method === 'GET' && u.pathname.endsWith('/comments')) return send({ data: [] });
      return send({ error: { message: 'không mong đợi', code: 100 } }, 400);
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve({
    seen,
    port: server.address().port,
    close: () => new Promise((r) => { if (typeof server.closeAllConnections === 'function') server.closeAllConnections(); server.close(() => r()); }),
    count: (suffix) => seen.filter((c) => c.method === 'POST' && c.path.endsWith(suffix)).length,
  })));
}

function childEnv({ graphPort, port, dir, over = {} }) {
  return {
    ...process.env,
    PAGE_ID,
    PAGE_ACCESS_TOKEN: TOKEN,
    APP_SECRET,
    VERIFY_TOKEN: VERIFY,
    PHONE: VARS.PHONE,
    ZALO: VARS.ZALO,
    PORT: String(port),
    HOST: '127.0.0.1',
    GRAPH_BASE_URL: `http://127.0.0.1:${graphPort}`,
    GRAPH_VER: 'v25.0',
    APPSECRET_PROOF: '1',
    COMMENT_DELAY_MS: '0',
    LIKE_POST: '1',
    DRY_RUN: '0',
    SKIP_STARTUP_CHECK: '0',
    MAX_POST_AGE_MIN: '0',
    MAX_COMMENTS_PER_HOUR: '20',
    LOG_LEVEL: 'debug',
    LOG_RETENTION_DAYS: '30',
    DATA_DIR: path.join(dir, 'data'),
    LOG_DIR: path.join(dir, 'logs'),
    TEMPLATES_FILE: path.join(dir, 'templates.txt'),
    ...over,
  };
}

function startServer(env) {
  const child = spawn(process.execPath, [INDEX], { env, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  const out = [];
  let exitCode = null;
  child.stdout.on('data', (d) => out.push(String(d)));
  child.stderr.on('data', (d) => out.push(String(d)));
  child.on('exit', (code) => { exitCode = code === null ? -1 : code; });
  return {
    output: () => out.join(''),
    exited: () => exitCode,
    stop: () => new Promise((resolve) => {
      if (exitCode !== null) { resolve(); return; }
      child.once('exit', () => resolve());
      child.kill();
    }),
  };
}

/** Gọi HTTP bằng kết nối mới mỗi lần (agent:false) — tránh tái dùng socket cũ sau khi server bị kill/restart. */
function httpCall(method, url, { body, headers = {} } = {}) {
  return new Promise((resolve, reject) => {
    const payload = body === undefined ? undefined : Buffer.from(body);
    const req = http.request(url, { method, agent: false, headers: { ...(payload ? { 'content-length': payload.length } : {}), ...headers } }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, text: Buffer.concat(chunks).toString('utf8') }));
    });
    req.on('error', reject);
    req.end(payload);
  });
}

async function waitHealthy(srv, port) {
  await waitFor(async () => {
    if (srv.exited() !== null) throw new Error(`server thoát sớm (mã ${srv.exited()}):\n${srv.output()}`);
    try { return (await httpCall('GET', `http://127.0.0.1:${port}/healthz`)).status === 200; } catch { return false; }
  }, { timeout: 15000, what: 'server khởi động' });
}

const webhook = (port, body, secret = APP_SECRET) => httpCall('POST', `http://127.0.0.1:${port}/webhook`, {
  body,
  headers: { 'content-type': 'application/json', 'x-hub-signature-256': sign(body, secret) },
});

function readLogs(dir) {
  const d = path.join(dir, 'logs');
  if (!fs.existsSync(d)) return '';
  return fs.readdirSync(d).filter((f) => f.endsWith('.log')).map((f) => fs.readFileSync(path.join(d, f), 'utf8')).join('');
}
const storeText = (dir, name = 'processed.jsonl') => {
  const f = path.join(dir, 'data', name);
  return fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : '';
};

function sandbox() {
  const dir = tmpDir('hbac-e2e-');
  fs.writeFileSync(path.join(dir, 'templates.txt'), TEMPLATE);
  return dir;
}

// ---------------------------------------------------------------------------------------------

test('E2E: ký đúng -> ACK nhanh -> cmt + like lên Graph giả; kill + restart vẫn chống trùng; ký sai bị chặn; log sạch', { timeout: 90000 }, async () => {
  const dir = sandbox();
  const graph = await startFakeGraph();
  const port = await freePort();
  const env = childEnv({ graphPort: graph.port, port, dir });
  let srv = startServer(env);
  try {
    await waitHealthy(srv, port);
    const postId = `${PAGE_ID}_424242`;
    const body = JSON.stringify(feedPayload({ value: { post_id: postId } }));

    // 1) chữ ký sai -> 401, chưa có gì lên Graph (ngoài bước kiểm token lúc khởi động)
    assert.equal((await webhook(port, body, 'sai-secret-sai-secret-sai-sai')).status, 401);

    // 2) chữ ký đúng -> ACK nhanh, rồi cmt + like chạy nền
    const t0 = Date.now();
    const ack = await webhook(port, body);
    assert.equal(ack.status, 200);
    assert.equal(ack.text, 'EVENT_RECEIVED');
    assert.ok(Date.now() - t0 < 2000, 'ACK phải < 2 giây');
    await waitFor(() => graph.count('/likes') === 1, { what: 'like lên Graph giả' });
    assert.equal(graph.count('/comments'), 1);

    const me = graph.seen[0];
    assert.deepEqual([me.method, me.path], ['GET', '/v25.0/me'], 'kiểm token lúc khởi động');
    assert.equal(me.q.access_token, TOKEN);
    assert.equal(me.q.appsecret_proof, PROOF);

    const comment = graph.seen.find((c) => c.method === 'POST' && c.path.endsWith('/comments'));
    assert.equal(comment.path, `/v25.0/${postId}/comments`);
    assert.ok(comment.q.message.includes(`@[${PAGE_ID}]`) && comment.q.message.includes(VARS.PHONE), comment.q.message);
    assert.equal(comment.q.access_token, TOKEN);
    assert.equal(comment.q.appsecret_proof, PROOF);
    assert.ok(!comment.rawUrl.includes('access_token'), 'token không nằm trên URL');

    await waitFor(() => /"status":"done"/.test(storeText(dir)), { what: 'kho ghi done' });

    // 3) kill đột ngột + khởi động lại + webhook gửi trùng -> KHÔNG cmt lần 2
    await srv.stop();
    srv = startServer(env);
    await waitHealthy(srv, port);
    assert.equal((await webhook(port, body)).status, 200);
    await waitFor(() => /post\.duplicate/.test(readLogs(dir)), { what: 'log post.duplicate' });
    assert.equal(graph.count('/comments'), 1, 'sau restart bài cũ không được cmt lại');

    // 4) bài mới sau restart vẫn xử lý bình thường (chứng minh bước 3 không phải do server hỏng)
    const body2 = JSON.stringify(feedPayload({ value: { post_id: `${PAGE_ID}_424243` } }));
    assert.equal((await webhook(port, body2)).status, 200);
    await waitFor(() => graph.count('/comments') === 2, { what: 'cmt bài mới' });

    // 5) log file: có post_id + comment_id, tuyệt đối không có token/secret
    await waitFor(() => /comment\.ok/.test(readLogs(dir)), { what: 'log comment.ok' });
    const logs = readLogs(dir);
    assert.ok(logs.includes(postId) && logs.includes(`${postId}_c1`));
    for (const secret of [TOKEN, APP_SECRET, VERIFY, PROOF]) assert.ok(!logs.includes(secret), 'log không được chứa token/secret');
    for (const secret of [TOKEN, APP_SECRET, VERIFY, PROOF]) assert.ok(!srv.output().includes(secret), 'console không được chứa token/secret');
  } finally {
    await srv.stop();
    await graph.close();
    rmDir(dir);
  }
});

test('E2E: DRY_RUN không gọi Graph lần nào (kể cả kiểm token) nhưng vẫn ghi log + kho riêng', { timeout: 60000 }, async () => {
  const dir = sandbox();
  const graph = await startFakeGraph();
  const port = await freePort();
  const srv = startServer(childEnv({ graphPort: graph.port, port, dir, over: { DRY_RUN: '1', PAGE_ACCESS_TOKEN: '' } }));
  try {
    await waitHealthy(srv, port);
    const body = JSON.stringify(feedPayload({ value: { post_id: `${PAGE_ID}_5151` } }));
    assert.equal((await webhook(port, body)).status, 200);
    await waitFor(() => /comment\.dry_run/.test(readLogs(dir)), { what: 'log dry_run' });
    assert.equal(graph.seen.length, 0);
    assert.match(storeText(dir, 'processed.dry-run.jsonl'), /"dry_run":true/);
    assert.equal(storeText(dir, 'processed.jsonl'), '', 'dry-run không đụng kho của chế độ thật');
  } finally {
    await srv.stop();
    await graph.close();
    rmDir(dir);
  }
});

test('E2E: token hỏng lúc khởi động -> thoát mã 1 với hướng dẫn rõ, không mở cổng', { timeout: 60000 }, async () => {
  const dir = sandbox();
  const graph = await startFakeGraph({ me: 'invalid' });
  const port = await freePort();
  const srv = startServer(childEnv({ graphPort: graph.port, port, dir }));
  try {
    await waitFor(() => srv.exited() !== null, { timeout: 20000, what: 'tiến trình thoát' });
    assert.equal(srv.exited(), 1);
    assert.match(srv.output(), /startup\.token_rejected/);
    assert.match(srv.output(), /PAGE_ACCESS_TOKEN/);
    assert.ok(!srv.output().includes(TOKEN));
    await assert.rejects(httpCall('GET', `http://127.0.0.1:${port}/healthz`), 'cổng phải chưa mở');
  } finally {
    await srv.stop();
    await graph.close();
    rmDir(dir);
  }
});

test('E2E: token của Page khác / token người dùng (id không khớp PAGE_ID) -> thoát mã 1', { timeout: 60000 }, async () => {
  const dir = sandbox();
  const graph = await startFakeGraph({ me: 'other' });
  const port = await freePort();
  const srv = startServer(childEnv({ graphPort: graph.port, port, dir }));
  try {
    await waitFor(() => srv.exited() !== null, { timeout: 20000, what: 'tiến trình thoát' });
    assert.equal(srv.exited(), 1);
    assert.match(srv.output(), /startup\.page_mismatch/);
  } finally {
    await srv.stop();
    await graph.close();
    rmDir(dir);
  }
});

test('E2E: --check in thử bình luận, không lộ token/secret, không tạo log/data, không mở cổng', () => {
  const dir = sandbox();
  try {
    const r = spawnSync(process.execPath, [INDEX, '--check'], { env: childEnv({ graphPort: 1, port: 1, dir }), encoding: 'utf8' });
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /Cấu hình hợp lệ/);
    assert.match(r.stdout, /Ví dụ bình luận/);
    assert.ok(r.stdout.includes(`@[${PAGE_ID}]`) && r.stdout.includes(VARS.PHONE));
    for (const secret of [TOKEN, APP_SECRET, VERIFY]) assert.ok(!r.stdout.includes(secret) && !r.stderr.includes(secret));
    assert.equal(fs.existsSync(path.join(dir, 'logs')), false);
    assert.equal(fs.existsSync(path.join(dir, 'data')), false);
  } finally { rmDir(dir); }
});

test('E2E: cấu hình sai -> thoát mã 1, liệt kê MỌI lỗi một lượt, không lộ giá trị bí mật', () => {
  const dir = sandbox();
  try {
    const env = childEnv({ graphPort: 1, port: 1, dir, over: { PHONE: '{{SĐT}}', VERIFY_TOKEN: 'ngan', ZALO: '' } });
    const r = spawnSync(process.execPath, [INDEX], { env, encoding: 'utf8' });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /PHONE/);
    assert.match(r.stderr, /VERIFY_TOKEN/);
    assert.match(r.stderr, /ZALO/);
    for (const secret of [TOKEN, APP_SECRET]) assert.ok(!r.stdout.includes(secret) && !r.stderr.includes(secret));
    assert.equal(fs.existsSync(path.join(dir, 'logs')), false, 'chưa chạy thì chưa tạo gì');
  } finally { rmDir(dir); }
});

test('E2E: file mẫu có nhánh thiếu tag/SĐT -> từ chối chạy (không đăng nhầm cmt thiếu thông tin)', () => {
  const dir = sandbox();
  try {
    fs.writeFileSync(path.join(dir, 'templates.txt'), '{@[PAGE_ID] ok|không có tag} gọi {{SĐT}}\n');
    const r = spawnSync(process.execPath, [INDEX, '--check'], { env: childEnv({ graphPort: 1, port: 1, dir }), encoding: 'utf8' });
    assert.equal(r.status, 1);
    assert.match(r.stderr, /Mẫu #1/);
  } finally { rmDir(dir); }
});

test('E2E: --help in hướng dẫn và thoát 0', () => {
  const r = spawnSync(process.execPath, [INDEX, '--help'], { encoding: 'utf8' });
  assert.equal(r.status, 0);
  assert.match(r.stdout, /--check/);
  assert.match(r.stdout, /--selftest/);
});

test('E2E: cổng đang bị chiếm -> thoát mã 1 với gợi ý đổi PORT', { timeout: 60000 }, async () => {
  const dir = sandbox();
  const graph = await startFakeGraph();
  const blocker = net.createServer();
  await new Promise((r) => blocker.listen(0, '127.0.0.1', r));
  const port = blocker.address().port;
  const srv = startServer(childEnv({ graphPort: graph.port, port, dir }));
  try {
    await waitFor(() => srv.exited() !== null, { timeout: 20000, what: 'tiến trình thoát' });
    assert.equal(srv.exited(), 1);
    assert.match(srv.output(), /server\.listen_failed/);
    assert.match(srv.output(), /PORT/);
  } finally {
    await srv.stop();
    await new Promise((r) => blocker.close(r));
    await graph.close();
    await delay(10);
    rmDir(dir);
  }
});
