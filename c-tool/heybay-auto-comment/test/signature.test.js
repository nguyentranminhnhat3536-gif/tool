'use strict';
// Test: xác minh chữ ký X-Hub-Signature-256 (timing-safe) + đọc body thô không hỏng ký tự đa byte.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { verifySignature, safeEqual, readBody } = require('../src/webhook');
const { APP_SECRET, sign } = require('./_fakes');

const fakeReq = (headers = {}) => Object.assign(new EventEmitter(), { headers });
const BODY = Buffer.from(JSON.stringify({ object: 'page', note: 'Tết này đi Đà Nẵng 🎉' }));

test('verifySignature: chữ ký đúng (body có tiếng Việt/emoji, tính trên bytes)', () => {
  assert.equal(verifySignature(BODY, sign(BODY), APP_SECRET), true);
  assert.equal(verifySignature(BODY.toString('utf8'), sign(BODY), APP_SECRET), true, 'truyền chuỗi cũng cho cùng kết quả');
  assert.equal(verifySignature(Buffer.alloc(0), sign(Buffer.alloc(0)), APP_SECRET), true, 'body rỗng');
  assert.equal(verifySignature(BODY, sign(BODY).toUpperCase().replace('SHA256=', 'sha256='), APP_SECRET), true, 'hex viết hoa vẫn hợp lệ');
});

test('verifySignature: sai secret / sửa 1 byte body -> từ chối', () => {
  assert.equal(verifySignature(BODY, sign(BODY, 'secret-khac-hoan-toan-xxxxxxxxxxxx'), APP_SECRET), false);
  const tampered = Buffer.from(BODY);
  tampered[tampered.length - 3] ^= 0x01;
  assert.equal(verifySignature(tampered, sign(BODY), APP_SECRET), false);
  assert.equal(verifySignature(Buffer.concat([BODY, Buffer.from(' ')]), sign(BODY), APP_SECRET), false, 'thêm khoảng trắng cuối cũng bị bắt');
});

test('verifySignature: header thiếu/sai định dạng -> false, không ném lỗi', () => {
  const good = sign(BODY);
  const hex = good.slice('sha256='.length);
  for (const bad of [
    undefined, null, '', 'sha256=', 123, {}, [],
    `sha1=${hex}`,                  // sai thuật toán
    hex,                            // thiếu tiền tố
    `sha256=${hex.slice(1)}`,       // thiếu 1 ký tự
    `sha256=${hex}0`,               // dư 1 ký tự
    `sha256=${'z'.repeat(64)}`,     // không phải hex
    `sha256=${hex.slice(0, 63)}g`,  // 1 ký tự không phải hex
  ]) {
    assert.equal(verifySignature(BODY, bad, APP_SECRET), false, `header=${String(bad)}`);
  }
});

test('verifySignature: thiếu APP_SECRET -> luôn false (không "mở cửa" khi quên cấu hình)', () => {
  assert.equal(verifySignature(BODY, sign(BODY, ''), ''), false);
  assert.equal(verifySignature(BODY, sign(BODY), undefined), false);
});

test('safeEqual: so sánh chuỗi không ném lỗi khi khác độ dài', () => {
  assert.equal(safeEqual('abc', 'abc'), true);
  assert.equal(safeEqual('abc', 'abd'), false);
  assert.equal(safeEqual('abc', 'abcd'), false);
  assert.equal(safeEqual('', 'x'), false);
  assert.equal(safeEqual('', ''), true);
  assert.equal(safeEqual('Đà Nẵng', 'Đà Nẵng'), true);
  assert.equal(safeEqual('Đà Nẵng', 'Da Nang'), false);
});

test('readBody: ghép nhiều chunk, KHÔNG làm hỏng ký tự đa byte bị cắt giữa chừng -> chữ ký vẫn đúng', async () => {
  const cut = BODY.indexOf(Buffer.from('ế')) + 1; // cắt GIỮA 3 byte của "ế"
  const a = BODY.subarray(0, cut);
  const b = BODY.subarray(cut);
  const req = fakeReq();
  const p = readBody(req, 10000);
  req.emit('data', a);
  req.emit('data', b);
  req.emit('end');
  const got = await p;
  assert.ok(Buffer.isBuffer(got) && got.equals(BODY));
  assert.equal(verifySignature(got, sign(BODY), APP_SECRET), true);
});

test('hồi quy bản v1: nối chuỗi từng chunk (raw += chunk) làm hỏng body -> chữ ký sai', () => {
  const cut = BODY.indexOf(Buffer.from('ế')) + 1;
  let v1 = '';
  for (const chunk of [BODY.subarray(0, cut), BODY.subarray(cut)]) v1 += chunk; // đúng như index.js bản cũ
  assert.notEqual(v1, BODY.toString('utf8'));
  assert.equal(verifySignature(Buffer.from(v1), sign(BODY), APP_SECRET), false);
});

test('readBody: vượt giới hạn -> TOO_LARGE (theo Content-Length khai báo, và theo dữ liệu thực nhận)', async () => {
  await assert.rejects(readBody(fakeReq({ 'content-length': '5000' }), 1000), { code: 'TOO_LARGE' });

  const req = fakeReq();
  const p = readBody(req, 1000);
  req.emit('data', Buffer.alloc(600));
  req.emit('data', Buffer.alloc(600));
  await assert.rejects(p, { code: 'TOO_LARGE' });
  assert.doesNotThrow(() => { req.emit('data', Buffer.alloc(10)); req.emit('end'); }, 'sự kiện đến muộn không gây lỗi');
});

test('readBody: lỗi luồng -> reject; đúng giới hạn thì vẫn nhận', async () => {
  const req = fakeReq();
  const p = readBody(req, 1000);
  req.emit('error', new Error('socket hang up'));
  await assert.rejects(p, /socket hang up/);

  const r2 = fakeReq();
  const p2 = readBody(r2, 1000);
  r2.emit('data', Buffer.alloc(1000, 1));
  r2.emit('end');
  assert.equal((await p2).length, 1000);
});
