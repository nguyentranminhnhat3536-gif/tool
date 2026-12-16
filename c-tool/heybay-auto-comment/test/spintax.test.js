'use strict';
// Test: bộ resolver spintax, render template, kiểm bình luận, đọc/kiểm file mẫu.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const sp = require('../src/spintax');
const { VARS, tmpDir, rmDir } = require('./_fakes');

/** rng trả lần lượt các giá trị đã cho (giá trị cuối lặp lại). */
const seq = (...vals) => {
  let i = 0;
  return () => vals[Math.min(i++, vals.length - 1)];
};
/** PRNG tất định đơn giản. */
const lcg = (seed) => () => {
  seed = (seed * 1664525 + 1013904223) % 4294967296;
  return seed / 4294967296;
};
const TAG = `@[${VARS.PAGE_ID}]`;

// ---------- resolveSpintax ----------

test('resolveSpintax: chọn đúng phương án theo rng', () => {
  assert.equal(sp.resolveSpintax('{a|b|c}', () => 0), 'a');
  assert.equal(sp.resolveSpintax('{a|b|c}', () => 0.5), 'b');
  assert.equal(sp.resolveSpintax('{a|b|c}', () => 0.999999), 'c');
  assert.equal(sp.resolveSpintax('{a|b|c}', () => 1), 'c', 'rng trả đúng 1 cũng không vượt mảng');
  assert.equal(sp.resolveSpintax('không có ngoặc', () => 0), 'không có ngoặc');
  assert.equal(sp.resolveSpintax('', () => 0), '');
});

test('resolveSpintax: lồng nhau xử lý từ trong ra ngoài', () => {
  // rng lần 1 cho nhóm trong {b|c}, lần 2 cho nhóm ngoài {a|<kết quả trong>}
  assert.equal(sp.resolveSpintax('{a|{b|c}}', seq(0.9, 0.1)), 'a');
  assert.equal(sp.resolveSpintax('{a|{b|c}}', seq(0.9, 0.9)), 'c');
  assert.equal(sp.resolveSpintax('{a|{b|c}}', seq(0.1, 0.9)), 'b');
  assert.equal(sp.resolveSpintax('{x|{y|{z|w}}}', () => 0.999999), 'w');
});

test('resolveSpintax: phương án rỗng và nhiều nhóm trong một mẫu', () => {
  assert.equal(sp.resolveSpintax('x{|y}z', () => 0), 'xz');
  assert.equal(sp.resolveSpintax('x{|y}z', () => 0.99), 'xyz');
  assert.equal(sp.resolveSpintax('{a|b} {c|d}', seq(0, 0.99)), 'a d');
  assert.equal(sp.resolveSpintax('{}', () => 0), '');
});

test('resolveSpintax: ngoặc không cân bằng -> báo lỗi (không đăng bậy)', () => {
  assert.throws(() => sp.resolveSpintax('{a|b', () => 0), sp.TemplateError);
  assert.throws(() => sp.resolveSpintax('a}', () => 0), sp.TemplateError);
  assert.throws(() => sp.resolveSpintax('{a|{b}', () => 0), sp.TemplateError);
});

test('resolveSpintax: dùng Math.random thật thì mọi phương án đều xuất hiện', () => {
  const seen = new Set();
  for (let i = 0; i < 300; i += 1) seen.add(sp.resolveSpintax('{a|b|c}'));
  assert.deepEqual([...seen].sort(), ['a', 'b', 'c']);
});

test('resolveSpintax: cùng seed -> cùng kết quả (tất định khi test)', () => {
  const t = '{a|b|c} {d|e|f} {g|h}';
  assert.equal(sp.resolveSpintax(t, lcg(42)), sp.resolveSpintax(t, lcg(42)));
});

// ---------- renderTemplate ----------

test('renderTemplate: điền {{SĐT}}/{{ZALO}} và đổi @[PAGE_ID] thành id thật', () => {
  const out = sp.renderTemplate('@[PAGE_ID] {chào|hi} gọi {{SĐT}} hoặc Zalo {{ZALO}}', VARS, () => 0);
  assert.equal(out, `${TAG} chào gọi ${VARS.PHONE} hoặc Zalo ${VARS.ZALO}`);
});

test('renderTemplate: biến nằm trong phương án spintax và xuất hiện nhiều lần', () => {
  assert.equal(sp.renderTemplate('{Gọi {{SĐT}}|Nhắn {{ZALO}}}', VARS, () => 0), `Gọi ${VARS.PHONE}`);
  assert.equal(sp.renderTemplate('{Gọi {{SĐT}}|Nhắn {{ZALO}}}', VARS, () => 0.99), `Nhắn ${VARS.ZALO}`);
  assert.equal(sp.renderTemplate('{{SĐT}} - {{SĐT}}', VARS), `${VARS.PHONE} - ${VARS.PHONE}`);
});

test('renderTemplate: giá trị biến chứa { } | không bị hiểu nhầm là spintax', () => {
  const vars = { ...VARS, PHONE: '09{1|2}3' };
  assert.equal(sp.renderTemplate('Gọi {{SĐT}}', vars, () => 0), 'Gọi 09{1|2}3');
});

test('renderTemplate: alias biến, không phân biệt hoa thường/khoảng trắng', () => {
  assert.equal(sp.renderTemplate('{{ sdt }} {{zalo}} {{PHONE}}', VARS), `${VARS.PHONE} ${VARS.ZALO} ${VARS.PHONE}`);
});

test('renderTemplate: biến lạ -> lỗi rõ ràng', () => {
  assert.throws(() => sp.renderTemplate('{{EMAIL}} x', VARS), /không tồn tại/);
});

test('renderTemplate: gộp khoảng trắng thừa do phương án rỗng', () => {
  assert.equal(sp.renderTemplate('a {|} b', VARS, () => 0), 'a b');
});

test('renderTemplate: ký tự giữ-chỗ nội bộ trong mẫu không thể giả mạo biến', () => {
  // '' + '0' + '' là đúng dạng chỗ-giữ nội bộ của biến số 0
  const out = sp.renderTemplate('x0y {{SĐT}}', VARS);
  assert.equal(out, `x0y ${VARS.PHONE}`);
});

// ---------- checkRendered ----------

test('checkRendered: chấp nhận bình luận đủ tag + SĐT/Zalo, từ chối phần còn lại', () => {
  const ok = `${TAG} gọi ${VARS.PHONE}`;
  assert.equal(sp.checkRendered(ok, VARS), ok);
  assert.doesNotThrow(() => sp.checkRendered(`${TAG} ${VARS.ZALO}`, VARS), 'chỉ có Zalo vẫn đạt');
  assert.throws(() => sp.checkRendered('', VARS), sp.TemplateError);
  assert.throws(() => sp.checkRendered(`gọi ${VARS.PHONE}`, VARS), /tag/);
  assert.throws(() => sp.checkRendered(`${TAG} không có số`, VARS), /SĐT\/Zalo/);
  assert.throws(() => sp.checkRendered(`${TAG} {{SĐT}} ${VARS.PHONE}`, VARS), /placeholder/);
  assert.throws(() => sp.checkRendered(`@[PAGE_ID] ${VARS.PHONE}`, VARS), /placeholder/);
  assert.throws(() => sp.checkRendered(`${TAG} ${VARS.PHONE} ${'x'.repeat(8001)}`, VARS), /dài/);
});

// ---------- pickIndex / buildComment ----------

test('pickIndex: không lặp mẫu vừa dùng khi có >= 2 mẫu; luôn nằm trong khoảng', () => {
  assert.equal(sp.pickIndex(1, 0), 0);
  assert.equal(sp.pickIndex(0, undefined), 0);
  for (const r of [0, 0.2, 0.5, 0.8, 0.999999]) {
    const i = sp.pickIndex(3, 1, () => r);
    assert.ok(i === 0 || i === 2, `r=${r} -> ${i}`);
  }
  assert.equal(sp.pickIndex(3, undefined, () => 0.999999), 2);
  assert.equal(sp.pickIndex(3, 5, () => 0), 0, 'last ngoài khoảng được coi như chưa có');
  assert.equal(sp.pickIndex(2, 0, () => 0.5), 1);
  assert.equal(sp.pickIndex(2, 1, () => 0.5), 0);
});

test('buildComment: 200 lần liên tiếp không bao giờ lặp mẫu liền trước, và luôn đạt kiểm tra', () => {
  const T = ['@[PAGE_ID] A {{SĐT}}', '@[PAGE_ID] B {{SĐT}}', '@[PAGE_ID] C {{ZALO}}'];
  const rng = lcg(7);
  let last;
  let prev = -1;
  for (let i = 0; i < 200; i += 1) {
    const c = sp.buildComment(T, VARS, { last, rng });
    assert.notEqual(c.index, prev);
    assert.ok(c.text.startsWith(TAG));
    prev = c.index;
    last = c.index;
  }
});

test('buildComment: mẫu hỏng (thiếu tag) bị từ chối thay vì đăng', () => {
  assert.throws(() => sp.buildComment(['không có tag, có số 0901234567'], VARS), sp.TemplateError);
});

// ---------- parseTemplates / loadTemplates ----------

test('parseTemplates: tách bằng ---, bỏ ghi chú "# ", giữ hashtag #abc, xử lý BOM + CRLF', () => {
  const text = '﻿# ghi chú đầu file\r\n\r\nMẫu 1 dòng 1\r\nMẫu 1 dòng 2   \r\n---\r\n'
    + '#HeyBay là hashtag, không phải ghi chú\r\n# ghi chú giữa file\r\nMẫu 2\r\n  ---  \r\n\r\n---\r\nMẫu 3\r\n';
  assert.deepEqual(sp.parseTemplates(text), [
    'Mẫu 1 dòng 1\nMẫu 1 dòng 2',
    '#HeyBay là hashtag, không phải ghi chú\nMẫu 2',
    'Mẫu 3',
  ]);
  assert.deepEqual(sp.parseTemplates('# chỉ ghi chú\n\n   \n'), []);
  assert.deepEqual(sp.parseTemplates('#\n#\tx\nmẫu'), ['mẫu'], '"#" đứng một mình hoặc theo sau là tab cũng là ghi chú');
});

test('loadTemplates: đọc file; thiếu file hoặc rỗng -> TemplateError', () => {
  const dir = tmpDir();
  try {
    const f = path.join(dir, 't.txt');
    fs.writeFileSync(f, '# c\nMẫu A\n---\nMẫu B\n');
    assert.deepEqual(sp.loadTemplates(f), ['Mẫu A', 'Mẫu B']);
    assert.throws(() => sp.loadTemplates(path.join(dir, 'khong-co.txt')), sp.TemplateError);
    fs.writeFileSync(f, '# chỉ có ghi chú\n');
    assert.throws(() => sp.loadTemplates(f), /chưa có mẫu nào/);
  } finally {
    rmDir(dir);
  }
});

test('templates.txt đi kèm: 3 mẫu gốc của bản v1, hợp lệ ở MỌI nhánh spintax', () => {
  const list = sp.loadTemplates(path.join(__dirname, '..', 'templates.txt'));
  assert.equal(list.length, 3);
  assert.deepEqual(sp.validateTemplates(list, VARS), []);
  for (const t of list) assert.ok(t.includes('@[PAGE_ID]') && t.includes('{{SĐT}}'));
});

// ---------- validateTemplates ----------

test('validateTemplates: mẫu tốt -> không lỗi', () => {
  assert.deepEqual(sp.validateTemplates(['@[PAGE_ID] {a|b} {{SĐT}}'], VARS), []);
});

test('validateTemplates: bắt lỗi thiếu tag ở MỘT nhánh spintax', () => {
  const errs = sp.validateTemplates(['{@[PAGE_ID] x|x} {{SĐT}}'], VARS);
  assert.equal(errs.length, 1);
  assert.match(errs[0], /Mẫu #1/);
  assert.match(errs[0], /tag/);
});

test('validateTemplates: bắt lỗi thiếu SĐT/Zalo, biến lạ, ngoặc lệch; chỉ ra đúng số thứ tự mẫu', () => {
  const good = '@[PAGE_ID] ok {{SĐT}}';
  assert.match(sp.validateTemplates([good, '@[PAGE_ID] hi'], VARS)[0], /Mẫu #2.*SĐT\/Zalo/);
  assert.match(sp.validateTemplates(['@[PAGE_ID] {{EMAIL}} {{SĐT}}'], VARS)[0], /không tồn tại/);
  assert.match(sp.validateTemplates(['@[PAGE_ID] {a|b {{SĐT}}'], VARS)[0], /không cân bằng/);
  assert.equal(sp.validateTemplates([good, good, '@[PAGE_ID] hi'], VARS).length, 1);
});

test('validateTemplates: kết quả lặp lại được (PRNG cố định)', () => {
  const t = ['{@[PAGE_ID]|x} {a|b|c} {{SĐT}}', '@[PAGE_ID] {{SĐT}}'];
  assert.deepEqual(sp.validateTemplates(t, VARS), sp.validateTemplates(t, VARS));
});
