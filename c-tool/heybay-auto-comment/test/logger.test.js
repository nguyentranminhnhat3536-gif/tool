'use strict';
// Test: log ra file theo ngày, che token/secret, lọc theo mức, chống ngập, dọn log cũ.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { createLogger, isoLocal, errorFields } = require('../src/logger');
const { tmpDir, rmDir } = require('./_fakes');

const NOW = () => new Date(2026, 11, 11, 10, 0, 0, 123); // theo giờ máy
const readLines = (file) => fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));

function withDir(fn) {
  const dir = tmpDir();
  try { return fn(dir); } finally { rmDir(dir); }
}

function captureConsole(fn) {
  const out = { log: [], warn: [], error: [] };
  const orig = { log: console.log, warn: console.warn, error: console.error };
  for (const k of Object.keys(out)) console[k] = (...a) => out[k].push(a.join(' '));
  try { fn(); } finally { Object.assign(console, orig); }
  return out;
}

test('isoLocal: ISO-8601 theo giờ máy kèm múi giờ', () => {
  assert.match(isoLocal(NOW()), /^2026-12-11T10:00:00\.123[+-]\d{2}:\d{2}$/);
});

test('ghi JSON-lines vào logs/YYYY-MM-DD.log: thời gian, post_id, comment_id, lỗi (không có stack)', () => withDir((dir) => {
  const log = createLogger({ dir, level: 'info', toConsole: false, now: NOW });
  log.info('comment.ok', { post_id: '1_2', comment_id: '1_3', message: 'xin chào ✓' });
  log.error('comment.failed', { post_id: '1_4', err: Object.assign(new Error('boom'), { kind: 'rate', code: 613, stack: 'STACK-BI-MAT' }) });
  const file = path.join(dir, '2026-12-11.log');
  const [a, b] = readLines(file);
  assert.equal(a.event, 'comment.ok');
  assert.equal(a.level, 'info');
  assert.equal(a.post_id, '1_2');
  assert.equal(a.comment_id, '1_3');
  assert.equal(a.message, 'xin chào ✓');
  assert.match(a.ts, /^2026-12-11T10:00:00\.123/);
  assert.equal(b.level, 'error');
  assert.deepEqual(b.err, { name: 'Error', message: 'boom', kind: 'rate', code: 613 });
  assert.ok(!fs.readFileSync(file, 'utf8').includes('STACK-BI-MAT'));
}));

test('lọc theo mức: level=warn thì info/debug không được ghi', () => withDir((dir) => {
  const log = createLogger({ dir, level: 'warn', toConsole: false, now: NOW });
  log.debug('d', {});
  log.info('i', {});
  log.warn('w', {});
  log.error('e', {});
  assert.deepEqual(readLines(path.join(dir, '2026-12-11.log')).map((r) => r.event), ['w', 'e']);
}));

test('che token/secret ở mọi dạng: nguyên văn, URL-encode, JSON-escape, trong URL, trong err.message', () => withDir((dir) => {
  const S1 = 'EAAFAKE_secret/with+chars=1234';
  const S2 = 'quo"te\\back_slash_secret';
  const log = createLogger({ dir, level: 'debug', secrets: [S1, S2, 'ab'], toConsole: false, now: NOW });
  log.info('x', {
    plain: `token ${S1}`,
    enc: encodeURIComponent(S1),
    json: `đây là ${S2} đó`,
    url: 'https://graph.facebook.com/v25.0/me?access_token=TOKEN_LA_KHAC_123&appsecret_proof=abcdef&a=1',
    body: '{"access_token":"MOT_TOKEN_NUA_999","x":1}',
    short: 'abc xyz',
    err: new Error(`failed with ${S1} and ${S2}`),
  });
  const text = fs.readFileSync(path.join(dir, '2026-12-11.log'), 'utf8');
  for (const leaked of [S1, encodeURIComponent(S1), JSON.stringify(S2).slice(1, -1), 'TOKEN_LA_KHAC_123', 'MOT_TOKEN_NUA_999', 'abcdef']) {
    assert.ok(!text.includes(leaked), `rò rỉ: ${leaked}`);
  }
  assert.ok(text.includes('[REDACTED]'));
  assert.ok(text.includes('a=1'), 'phần còn lại của URL được giữ nguyên');
  assert.ok(text.includes('abc xyz'), 'secret quá ngắn (<6) không bị che để khỏi phá log');
}));

test('console cũng được che; mức lỗi đi đúng kênh console', () => withDir((dir) => {
  const SECRET = 'EAAFAKE_console_secret_9876';
  const log = createLogger({ dir, level: 'debug', secrets: [SECRET], toConsole: true, now: NOW });
  const out = captureConsole(() => {
    log.info('a.info', { m: SECRET });
    log.warn('a.warn', { m: SECRET });
    log.error('a.error', { m: `lỗi ${SECRET}` });
  });
  assert.equal(out.log.length, 1);
  assert.equal(out.warn.length, 1);
  assert.equal(out.error.length, 1);
  assert.match(out.log[0], /^10:00:00 INFO\s+a\.info/);
  for (const line of [...out.log, ...out.warn, ...out.error]) assert.ok(!line.includes(SECRET));
}));

test('warnEvery: cùng sự kiện chỉ ghi 1 lần mỗi khoảng, kèm số lần bị nuốt', () => withDir((dir) => {
  let t = NOW().getTime();
  const log = createLogger({ dir, level: 'info', toConsole: false, now: () => new Date(t) });
  log.warnEvery('spam', { n: 1 }, 10000);
  t += 1000;
  log.warnEvery('spam', { n: 2 }, 10000);
  log.warnEvery('spam', { n: 3 }, 10000);
  log.warnEvery('khac', { n: 9 }, 10000); // sự kiện khác không bị ảnh hưởng
  t += 20000;
  log.warnEvery('spam', { n: 4 }, 10000);
  const rows = readLines(path.join(dir, '2026-12-11.log'));
  const spam = rows.filter((r) => r.event === 'spam');
  assert.deepEqual(spam.map((r) => r.n), [1, 4]);
  assert.equal(spam[0].suppressed, undefined);
  assert.equal(spam[1].suppressed, 2);
  assert.equal(rows.filter((r) => r.event === 'khac').length, 1);
}));

test('dọn file log cũ hơn retentionDays (chỉ file YYYY-MM-DD.log)', () => withDir((dir) => {
  fs.writeFileSync(path.join(dir, '2026-01-01.log'), 'cũ\n');
  fs.writeFileSync(path.join(dir, '2026-12-10.log'), 'mới\n');
  fs.writeFileSync(path.join(dir, 'ghi-chu.txt'), 'không phải log\n');
  const log = createLogger({ dir, level: 'info', retentionDays: 30, toConsole: false, now: NOW });
  log.info('x', {});
  assert.deepEqual(fs.readdirSync(dir).sort(), ['2026-12-10.log', '2026-12-11.log', 'ghi-chu.txt']);
}));

test('qua nửa đêm: sang file log của ngày mới', () => withDir((dir) => {
  let d = new Date(2026, 11, 11, 23, 59, 59, 900);
  const log = createLogger({ dir, level: 'info', toConsole: false, now: () => d });
  log.info('truoc', {});
  d = new Date(2026, 11, 12, 0, 0, 0, 100);
  log.info('sau', {});
  assert.deepEqual(readLines(path.join(dir, '2026-12-11.log')).map((r) => r.event), ['truoc']);
  assert.deepEqual(readLines(path.join(dir, '2026-12-12.log')).map((r) => r.event), ['sau']);
}));

test('không ghi được file log -> không ném lỗi, chỉ báo 1 lần ra console', () => withDir((dir) => {
  const notADir = path.join(dir, 'la-file');
  fs.writeFileSync(notADir, 'x');
  const log = createLogger({ dir: path.join(notADir, 'con'), level: 'info', toConsole: false, now: NOW });
  const out = captureConsole(() => {
    log.info('a', {});
    log.info('b', {});
  });
  assert.equal(out.error.length, 1);
  assert.match(out.error[0], /KHÔNG ghi được file log/);
}));

test('dir=null: chỉ ra console, không tạo file', () => {
  const log = createLogger({ dir: null, level: 'info', toConsole: true, now: NOW });
  const out = captureConsole(() => log.info('chi.console', { a: 1 }));
  assert.equal(out.log.length, 1);
});

test('errorFields: chỉ lấy trường an toàn', () => {
  assert.equal(errorFields(null), undefined);
  assert.equal(errorFields(undefined), undefined);
  assert.deepEqual(errorFields('lỗi chuỗi'), { message: 'lỗi chuỗi' });
  assert.deepEqual(
    errorFields({ name: 'X', message: 'm', secret: 's', stack: 'st', response: { a: 1 }, code: 190, fbtrace_id: 'T' }),
    { name: 'X', message: 'm', code: 190, fbtrace_id: 'T' },
  );
});
