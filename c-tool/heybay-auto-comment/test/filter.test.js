'use strict';
// Test: bộ lọc "bài MỚI do CHÍNH Page đăng" (extractNewPosts).

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { extractNewPosts, POST_ITEMS } = require('../src/webhook');
const { PAGE_ID, feedPayload } = require('./_fakes');

const NOW = Date.UTC(2026, 11, 11, 12, 0, 0); // ms
const NOW_SEC = NOW / 1000;
const run = (value, opts = {}) => extractNewPosts(feedPayload({ value }), { pageId: PAGE_ID, now: NOW, maxAgeSec: 0, ...opts });
const POST_ID = `${PAGE_ID}_900000001`;

// ---------- CHẤP NHẬN ----------

test('nhận bài status mới của chính Page', () => {
  const { posts, skipped } = run({ created_time: NOW_SEC });
  assert.deepEqual(posts, [{ postId: POST_ID, item: 'status', createdTime: NOW_SEC }]);
  assert.deepEqual(skipped, []);
});

test('nhận mọi loại item bài đăng, kể cả "post" (mẫu của Meta) mà bản v1 bỏ sót', () => {
  assert.ok(POST_ITEMS.has('post') && POST_ITEMS.has('link') && POST_ITEMS.has('photo-album'));
  for (const item of POST_ITEMS) {
    assert.equal(run({ item }).posts.length, 1, `item=${item}`);
  }
});

test('item ảnh KHÔNG có trường published -> vẫn nhận (coi là đã đăng)', () => {
  const { posts } = run({ item: 'photo', published: undefined });
  assert.equal(posts.length, 1);
});

test('published ở các dạng hợp lệ: 1, true, "1" đều nhận (bản v1 chặn nhầm true)', () => {
  for (const published of [1, true, '1']) assert.equal(run({ published }).posts.length, 1, `published=${published}`);
});

test('from.id dạng số hay chuỗi đều so khớp được', () => {
  assert.equal(run({ from: { id: Number(PAGE_ID) } }).posts.length, 1);
  assert.equal(run({ from: { id: PAGE_ID } }).posts.length, 1);
});

test('post_id chỉ có số (không gạch dưới) vẫn hợp lệ', () => {
  assert.equal(run({ post_id: '900000001' }).posts[0].postId, '900000001');
});

// ---------- TỪ CHỐI (kèm lý do) ----------

const REJECT = [
  ['bình luận của người khác', { item: 'comment', verb: 'add', comment_id: `${POST_ID}_5`, from: { id: '777' } }, 'item'],
  ['bình luận do CHÍNH Page đăng (chống vòng lặp tự kích hoạt)', { item: 'comment', verb: 'add', comment_id: `${POST_ID}_6`, from: { id: PAGE_ID } }, 'item'],
  ['reaction/like', { item: 'reaction', verb: 'add' }, 'item'],
  ['like cũ', { item: 'like', verb: 'add' }, 'item'],
  ['sự kiện không phải bài (profile)', { item: 'profile', verb: 'add' }, 'item'],
  ['bài vừa được sửa (edited)', { verb: 'edited' }, 'verb'],
  ['bài vừa bị sửa (edit)', { verb: 'edit' }, 'verb'],
  ['bài bị xoá (remove)', { verb: 'remove' }, 'verb'],
  ['bài bị ẩn (hide)', { verb: 'hide' }, 'verb'],
  ['bài chưa publish (published=0)', { published: 0 }, 'unpublished'],
  ['bài chưa publish (published="0")', { published: '0' }, 'unpublished'],
  ['bài chưa publish (published=false)', { published: false }, 'unpublished'],
  ['bài hẹn giờ (is_published=false)', { published: undefined, is_published: false }, 'unpublished'],
  ['ảnh chưa publish', { item: 'photo', published: 0 }, 'unpublished'],
  ['bài do người khác đăng lên tường Page', { from: { id: '777000111' } }, 'not_from_page'],
  ['thiếu from (fail-closed, bản v1 cho lọt)', { from: undefined }, 'not_from_page'],
  ['from rỗng', { from: {} }, 'not_from_page'],
  ['thiếu post_id', { post_id: undefined }, 'bad_post_id'],
  ['post_id rác', { post_id: 'abc' }, 'bad_post_id'],
  ['post_id có ký tự đường dẫn (chống chèn vào URL Graph)', { post_id: '123_456/../me' }, 'bad_post_id'],
  ['post_id có dấu hỏi', { post_id: '123_456?fields=x' }, 'bad_post_id'],
  ['post_id quá dài', { post_id: '1'.repeat(40) }, 'bad_post_id'],
];
for (const [name, value, reason] of REJECT) {
  test(`từ chối: ${name} -> ${reason}`, () => {
    const { posts, skipped } = run(value);
    assert.equal(posts.length, 0);
    assert.equal(skipped.length, 1);
    assert.equal(skipped[0].reason, reason);
  });
}

test('không ghi lại id của người đăng khác (tối thiểu hoá dữ liệu người dùng)', () => {
  const s = run({ from: { id: '777000111', name: 'Người Lạ' } }).skipped[0];
  assert.equal(s.reason, 'not_from_page');
  assert.ok(!JSON.stringify(s).includes('777000111') && !JSON.stringify(s).includes('Người Lạ'));
});

test('cờ "notable": chỉ các lý do bất thường mới được log mức info', () => {
  const notable = (value) => run(value).skipped[0].notable;
  assert.equal(notable({ published: 0 }), true);
  assert.equal(notable({ from: { id: '777' } }), true);
  assert.equal(notable({ post_id: 'xx' }), true);
  assert.equal(notable({ item: 'comment' }), false);
  assert.equal(notable({ verb: 'edited' }), false);
});

// ---------- Tuổi bài (created_time) ----------

test('too_old: bài cũ hơn maxAgeSec bị bỏ; tính được cả created_time dạng mili-giây', () => {
  const six = 6 * 3600;
  const old = run({ created_time: NOW_SEC - 7 * 3600 }, { maxAgeSec: six });
  assert.equal(old.posts.length, 0);
  assert.equal(old.skipped[0].reason, 'too_old');
  assert.equal(old.skipped[0].age_sec, 7 * 3600);

  assert.equal(run({ created_time: NOW - 7 * 3600 * 1000 }, { maxAgeSec: six }).skipped[0].reason, 'too_old', 'mili-giây');
  assert.equal(run({ created_time: NOW_SEC - 3600 }, { maxAgeSec: six }).posts.length, 1, 'mới 1 giờ thì nhận');
});

test('maxAgeSec=0 tắt kiểm tuổi; thiếu/lạ created_time không chặn', () => {
  assert.equal(run({ created_time: NOW_SEC - 999999 }, { maxAgeSec: 0 }).posts.length, 1);
  assert.equal(run({ created_time: undefined }, { maxAgeSec: 3600 }).posts.length, 1);
  assert.equal(run({ created_time: 'không-phải-số' }, { maxAgeSec: 3600 }).posts.length, 1);
});

// ---------- Payload tổng thể ----------

test('payload gồm nhiều thay đổi: chỉ giữ đúng bài mới của Page, trùng post_id trong batch chỉ lấy 1', () => {
  const payload = feedPayload({
    entries: [
      { post_id: `${PAGE_ID}_1` },                                         // nhận
      { item: 'comment', comment_id: `${PAGE_ID}_1_9`, from: { id: '9' } }, // bỏ
      { post_id: `${PAGE_ID}_2`, from: { id: '888' } },                      // bỏ: người khác
      { post_id: `${PAGE_ID}_1` },                                         // bỏ: trùng trong batch
      { post_id: `${PAGE_ID}_3`, item: 'video' },                            // nhận
    ],
  });
  const { posts, skipped } = extractNewPosts(payload, { pageId: PAGE_ID, now: NOW });
  assert.deepEqual(posts.map((p) => p.postId), [`${PAGE_ID}_1`, `${PAGE_ID}_3`]);
  assert.deepEqual(skipped.map((s) => s.reason), ['item', 'not_from_page', 'dup_in_batch']);
});

test('nhiều entry trong một payload đều được duyệt', () => {
  const a = feedPayload({ value: { post_id: `${PAGE_ID}_10` } });
  const b = feedPayload({ value: { post_id: `${PAGE_ID}_11` } });
  const merged = { object: 'page', entry: [...a.entry, ...b.entry] };
  assert.deepEqual(extractNewPosts(merged, { pageId: PAGE_ID, now: NOW }).posts.map((p) => p.postId), [`${PAGE_ID}_10`, `${PAGE_ID}_11`]);
});

test('field khác "feed" (mention, ...) và change hỏng -> bỏ', () => {
  const p = feedPayload();
  p.entry[0].changes[0].field = 'mention';
  assert.equal(extractNewPosts(p, { pageId: PAGE_ID, now: NOW }).skipped[0].reason, 'field');
  const q = { object: 'page', entry: [{ changes: [null, {}, { field: 'feed' }, { field: 'feed', value: 'x' }] }] };
  const r = extractNewPosts(q, { pageId: PAGE_ID, now: NOW });
  assert.equal(r.posts.length, 0);
  assert.equal(r.skipped.length, 4);
});

test('payload không phải của Page / hỏng cấu trúc -> bad_payload, không ném lỗi', () => {
  for (const bad of [null, undefined, 'x', 42, [], {}, { object: 'user', entry: [] }, { object: 'page' }, { object: 'page', entry: 'x' }]) {
    const r = extractNewPosts(bad, { pageId: PAGE_ID, now: NOW });
    assert.equal(r.posts.length, 0);
    assert.equal(r.skipped[0].reason, 'bad_payload');
  }
  assert.deepEqual(extractNewPosts({ object: 'page', entry: [{}, null, { changes: 'x' }] }, { pageId: PAGE_ID, now: NOW }).posts, []);
});

test('Page khác (pageId cấu hình khác) không nhận bài của Page này', () => {
  const r = extractNewPosts(feedPayload(), { pageId: '999888777666', now: NOW });
  assert.equal(r.posts.length, 0);
  assert.equal(r.skipped[0].reason, 'not_from_page');
});
