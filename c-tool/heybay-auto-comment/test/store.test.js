'use strict';
// Test: kho chống trùng bền qua restart (thay cho Set in-memory của bản v1).

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { Store } = require('../src/store');
const { tmpDir, rmDir } = require('./_fakes');

const DAY = 86400000;
const lines = (file) => fs.readFileSync(file, 'utf8').split('\n').filter(Boolean);

function withFile(fn) {
  const dir = tmpDir();
  try { return fn(path.join(dir, 'p.jsonl'), dir); } finally { rmDir(dir); }
}

test('claim: lần đầu true, lần sau false; vẫn nhớ sau "restart" (mở lại file)', () => withFile((file) => {
  const a = new Store(file);
  assert.equal(a.claim('1_1', { item: 'status' }), true);
  assert.equal(a.claim('1_1'), false);
  assert.equal(a.has('1_1'), true);
  a.update('1_1', { status: 'done', comment_id: 'c1' });
  a.close();

  const b = new Store(file); // restart
  assert.equal(b.has('1_1'), true);
  assert.equal(b.claim('1_1'), false, 'webhook gửi lại sau restart bị chặn');
  const rec = b.get('1_1');
  assert.deepEqual([rec.status, rec.comment_id, rec.item, rec.post_id], ['done', 'c1', 'status', '1_1']);
  b.close();
}));

test('giành quyền được GHI XUỐNG ĐĨA ngay (trước khi gọi Graph), không đợi đóng store', () => withFile((file) => {
  const s = new Store(file);
  s.claim('7_7');
  // đọc file trong khi store còn mở — mô phỏng process bị kill ngay sau claim
  assert.ok(fs.readFileSync(file, 'utf8').includes('"post_id":"7_7"'));
  assert.ok(fs.readFileSync(file, 'utf8').includes('"status":"claimed"'));
  s.close();
}));

test('dòng hỏng (ghi dở khi mất điện, rác) bị bỏ qua và file được ghi gọn lại', () => withFile((file) => {
  const now = Date.now();
  fs.writeFileSync(file, [
    JSON.stringify({ post_id: '1_1', status: 'done', ts: now }),
    '{"post_id":"1_2","sta',
    'không phải json',
    JSON.stringify({ khong_co_post_id: 1 }),
    JSON.stringify({ post_id: '1_3', status: 'done', ts: now }),
    '',
  ].join('\n'));
  const s = new Store(file);
  assert.equal(s.size, 2);
  assert.equal(s.loadInfo.bad, 3);
  assert.equal(s.has('1_1') && s.has('1_3'), true);
  s.close();
  assert.equal(lines(file).length, 2, 'chỉ còn các dòng hợp lệ');
}));

test('bài còn ở trạng thái "claimed" khi khởi động -> "interrupted", KHÔNG được đăng lại', () => withFile((file) => {
  fs.writeFileSync(file, `${JSON.stringify({ post_id: '9_9', status: 'claimed', ts: Date.now() })}\n`);
  const s = new Store(file);
  assert.deepEqual(s.interrupted, ['9_9']);
  assert.equal(s.get('9_9').status, 'interrupted');
  assert.equal(s.claim('9_9'), false);
  s.close();
  const again = new Store(file);
  assert.deepEqual(again.interrupted, [], 'chỉ báo một lần');
  assert.equal(again.get('9_9').status, 'interrupted');
  again.close();
}));

test('TTL: bản ghi quá hạn bị dọn, bản ghi còn hạn được giữ', () => withFile((file) => {
  let t = Date.UTC(2026, 0, 1);
  const a = new Store(file, { ttlDays: 90, now: () => t });
  a.claim('1_old');
  a.update('1_old', { status: 'done' });
  t += 50 * DAY;
  a.claim('1_new');
  a.update('1_new', { status: 'done' });
  a.close();

  t = Date.UTC(2026, 0, 1) + 100 * DAY; // old: 100 ngày tuổi (>90), new: 50 ngày (<90)
  const b = new Store(file, { ttlDays: 90, now: () => t });
  assert.equal(b.has('1_old'), false);
  assert.equal(b.has('1_new'), true);
  assert.equal(b.loadInfo.pruned, 1);
  assert.equal(b.claim('1_old'), true, 'bài quá hạn coi như chưa từng thấy');
  b.close();
}));

test('nén file: nhiều lần update cùng một bài -> sau khi mở lại chỉ còn 1 dòng', () => withFile((file) => {
  const a = new Store(file);
  a.claim('1_1');
  a.update('1_1', { status: 'done' }); // (nếu để "claimed" thì lần mở lại sẽ đánh dấu interrupted -> thêm 1 dòng)
  for (let i = 0; i < 250; i += 1) a.update('1_1', { n: i });
  a.close();
  assert.ok(lines(file).length > 250);

  const b = new Store(file);
  assert.equal(b.get('1_1').n, 249);
  b.close();
  assert.equal(lines(file).length, 1);
}));

test('ghi đĩa lỗi -> claim ném lỗi và KHÔNG ghi nhận trong bộ nhớ', () => withFile((file) => {
  const s = new Store(file);
  s.close(); // fd đã đóng => mọi lần ghi sẽ lỗi
  assert.throws(() => s.claim('5_5'));
  assert.equal(s.has('5_5'), false);
}));

test('counts() đếm theo trạng thái; get() trả undefined nếu chưa có', () => withFile((file) => {
  const s = new Store(file);
  s.claim('1_1'); s.claim('1_2'); s.claim('1_3');
  s.update('1_1', { status: 'done' });
  s.update('1_2', { status: 'failed', error: 'auth #190' });
  assert.deepEqual(s.counts(), { done: 1, failed: 1, claimed: 1 });
  assert.equal(s.get('khong-co'), undefined);
  s.close();
}));

test('tự tạo thư mục cha nếu chưa có', () => withFile((_, dir) => {
  const nested = path.join(dir, 'a', 'b', 'p.jsonl');
  const s = new Store(nested);
  s.claim('1_1');
  s.close();
  assert.ok(fs.existsSync(nested));
}));
