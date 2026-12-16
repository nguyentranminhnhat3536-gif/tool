'use strict';
// Test: đọc .env, kiểm toàn bộ biến môi trường lúc khởi động.

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { parseEnv, loadEnvFile, buildConfig, ConfigError } = require('../src/config');
const { PAGE_ID, APP_SECRET, TOKEN, VERIFY, tmpDir, rmDir } = require('./_fakes');

const BASE = path.resolve('/du-an-gia');
const GOOD = {
  PAGE_ID,
  PAGE_ACCESS_TOKEN: TOKEN,
  APP_SECRET,
  VERIFY_TOKEN: VERIFY,
  PHONE: '0901234567',
  ZALO: 'https://zalo.me/0901234567',
};
const cfgOf = (over = {}) => buildConfig({ ...GOOD, ...over }, BASE);
const problemsOf = (env) => {
  try { buildConfig(env, BASE); } catch (e) { if (e instanceof ConfigError) return e.problems; throw e; }
  return [];
};

// ---------- parseEnv / loadEnvFile ----------

test('parseEnv: BOM, CRLF, export, nháy, chú thích cuối dòng, khoảng trắng quanh =', () => {
  const text = '﻿# ghi chú\r\nA=1\r\nexport B="two words" # note\r\nC=\'q # không phải ghi chú\'\r\n'
    + 'D=plain # đuôi\r\nE=\r\n  F = spaced  \r\ndòng không có dấu bằng\r\n9BAD=x\r\nG=a=b=c\r\n';
  assert.deepEqual(parseEnv(text), {
    A: '1', B: 'two words', C: 'q # không phải ghi chú', D: 'plain', E: '', F: 'spaced', G: 'a=b=c',
  });
});

test('loadEnvFile: biến đã có trong hệ thống thắng giá trị trong file; thiếu file -> false', () => {
  const dir = tmpDir();
  try {
    const f = path.join(dir, '.env');
    fs.writeFileSync(f, 'KEEP=tu-file\nNEW=moi\n');
    const env = { KEEP: 'tu-he-thong' };
    assert.equal(loadEnvFile(f, env), true);
    assert.deepEqual(env, { KEEP: 'tu-he-thong', NEW: 'moi' });
    assert.equal(loadEnvFile(path.join(dir, 'khong-co'), {}), false);
  } finally {
    rmDir(dir);
  }
});

test('loadEnvFile: đọc được cả file .env lưu UTF-16 LE (mặc định của PowerShell 5.1) và UTF-8 có BOM', () => {
  const dir = tmpDir();
  try {
    const content = 'PAGE_ID=12345\r\nPHONE=0901 234 567\r\nGHI_CHU=Đà Nẵng\r\n';
    const f16 = path.join(dir, 'utf16.env');
    fs.writeFileSync(f16, Buffer.concat([Buffer.from([0xff, 0xfe]), Buffer.from(content, 'utf16le')]));
    const f8 = path.join(dir, 'utf8bom.env');
    fs.writeFileSync(f8, Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from(content, 'utf8')]));
    for (const f of [f16, f8]) {
      const env = {};
      assert.equal(loadEnvFile(f, env), true);
      assert.deepEqual(env, { PAGE_ID: '12345', PHONE: '0901 234 567', GHI_CHU: 'Đà Nẵng' }, path.basename(f));
    }
  } finally {
    rmDir(dir);
  }
});

// ---------- buildConfig: hợp lệ ----------

test('buildConfig: bộ tối thiểu hợp lệ -> mặc định an toàn, đóng băng (không sửa được)', () => {
  const { config, warnings } = cfgOf();
  assert.deepEqual(warnings, []);
  assert.equal(config.port, 3000);
  assert.equal(config.graphVer, 'v25.0');
  assert.equal(config.graphBase, 'https://graph.facebook.com');
  assert.equal(config.likePost, true);
  assert.equal(config.dryRun, false);
  assert.equal(config.useAppSecretProof, true);
  assert.equal(config.commentDelayMs, 2000);
  assert.equal(config.maxPostAgeMin, 360);
  assert.equal(config.maxCommentsPerHour, 20);
  assert.equal(config.dataDir, path.resolve(BASE, 'data'));
  assert.equal(config.logDir, path.resolve(BASE, 'logs'));
  assert.equal(config.templatesFile, path.resolve(BASE, 'templates.txt'));
  assert.equal(config.pageId, PAGE_ID);
  assert.ok(Object.isFrozen(config));
});

test('buildConfig: ghi đè bằng biến tuỳ chọn; đường dẫn tính từ thư mục dự án', () => {
  const { config } = cfgOf({
    PORT: '8080', HOST: '127.0.0.1', LIKE_POST: '0', COMMENT_DELAY_MS: '0', MAX_POST_AGE_MIN: '0',
    MAX_COMMENTS_PER_HOUR: '5', DATA_DIR: 'luu/du-lieu', LOG_DIR: 'nhat-ky', LOG_LEVEL: 'DEBUG',
    GRAPH_VER: 'v26.0', APPSECRET_PROOF: 'off', TEMPLATES_FILE: 'mau/cmt.txt',
  });
  assert.equal(config.port, 8080);
  assert.equal(config.host, '127.0.0.1');
  assert.equal(config.likePost, false);
  assert.equal(config.commentDelayMs, 0);
  assert.equal(config.maxPostAgeMin, 0);
  assert.equal(config.maxCommentsPerHour, 5);
  assert.equal(config.dataDir, path.resolve(BASE, 'luu/du-lieu'));
  assert.equal(config.logDir, path.resolve(BASE, 'nhat-ky'));
  assert.equal(config.logLevel, 'debug');
  assert.equal(config.graphVer, 'v26.0');
  assert.equal(config.useAppSecretProof, false);
  assert.equal(config.templatesFile, path.resolve(BASE, 'mau/cmt.txt'));
});

test('buildConfig: khoảng trắng thừa quanh giá trị được cắt; ZALO có thể là số điện thoại', () => {
  const { config } = cfgOf({ PAGE_ID: `  ${PAGE_ID}  `, ZALO: '0901 234 567', PHONE: '+84 901-234-567' });
  assert.equal(config.pageId, PAGE_ID);
  assert.equal(config.zalo, '0901 234 567');
});

test('buildConfig: DRY_RUN=1 cho phép để trống token (chạy thử không gọi Facebook)', () => {
  const { config } = cfgOf({ PAGE_ACCESS_TOKEN: '', DRY_RUN: '1' });
  assert.equal(config.dryRun, true);
  assert.equal(config.token, '');
});

// ---------- buildConfig: lỗi ----------

test('buildConfig: thiếu hết -> MỘT lỗi liệt kê toàn bộ biến bắt buộc', () => {
  const problems = problemsOf({});
  for (const k of ['PAGE_ID', 'PAGE_ACCESS_TOKEN', 'APP_SECRET', 'VERIFY_TOKEN', 'PHONE', 'ZALO']) {
    assert.ok(problems.some((p) => p.startsWith(k)), `phải báo thiếu ${k}`);
  }
  assert.throws(() => buildConfig({}, BASE), (e) => e instanceof ConfigError && /PAGE_ID/.test(e.message) && /ZALO/.test(e.message));
});

test('buildConfig: để nguyên placeholder {{SĐT}}/{{ZALO}} (lỗi nguy hiểm của bản v1) -> từ chối', () => {
  const problems = problemsOf({ ...GOOD, PHONE: '{{SĐT}}', ZALO: '{{ZALO}}' });
  assert.ok(problems.some((p) => p.startsWith('PHONE')));
  assert.ok(problems.some((p) => p.startsWith('ZALO')));
});

test('buildConfig: giá trị sai định dạng bị bắt đúng biến', () => {
  const has = (env, key) => problemsOf({ ...GOOD, ...env }).some((p) => p.startsWith(key));
  assert.ok(has({ PAGE_ID: 'abc' }, 'PAGE_ID'));
  assert.ok(has({ PAGE_ID: '123' }, 'PAGE_ID'), 'quá ngắn');
  assert.ok(has({ PAGE_ACCESS_TOKEN: 'ngan' }, 'PAGE_ACCESS_TOKEN'));
  assert.ok(has({ PAGE_ACCESS_TOKEN: `${TOKEN} có khoảng trắng` }, 'PAGE_ACCESS_TOKEN'));
  assert.ok(has({ APP_SECRET: 'ngan' }, 'APP_SECRET'));
  assert.ok(has({ VERIFY_TOKEN: 'ngan' }, 'VERIFY_TOKEN'));
  assert.ok(has({ VERIFY_TOKEN: 'co khoang trang dai' }, 'VERIFY_TOKEN'));
  assert.ok(has({ PORT: 'abc' }, 'PORT'));
  assert.ok(has({ PORT: '70000' }, 'PORT'));
  assert.ok(has({ PORT: '3000.5' }, 'PORT'));
  assert.ok(has({ COMMENT_DELAY_MS: '-5' }, 'COMMENT_DELAY_MS'));
  assert.ok(has({ MAX_COMMENTS_PER_HOUR: '0' }, 'MAX_COMMENTS_PER_HOUR'));
  assert.ok(has({ LIKE_POST: 'có' }, 'LIKE_POST'));
  assert.ok(has({ DRY_RUN: 'maybe' }, 'DRY_RUN'));
  assert.ok(has({ GRAPH_VER: '25' }, 'GRAPH_VER'));
  assert.ok(has({ GRAPH_VER: 'v25.0; rm -rf' }, 'GRAPH_VER'));
  assert.ok(has({ LOG_LEVEL: 'verbose' }, 'LOG_LEVEL'));
  assert.ok(has({ HOST: 'a b' }, 'HOST'));
  assert.ok(has({ PHONE: 'abc' }, 'PHONE'));
  assert.ok(has({ ZALO: 'https://evil.example.com/x' }, 'ZALO'));
});

test('buildConfig: GRAPH_BASE_URL chỉ nhận graph.facebook.com (https) hoặc localhost (để test)', () => {
  assert.equal(cfgOf({ GRAPH_BASE_URL: 'https://graph.facebook.com/' }).config.graphBase, 'https://graph.facebook.com');
  assert.equal(cfgOf({ GRAPH_BASE_URL: 'http://127.0.0.1:4010' }).config.graphBase, 'http://127.0.0.1:4010');
  assert.equal(cfgOf({ GRAPH_BASE_URL: 'http://localhost:4010' }).config.graphBase, 'http://localhost:4010');
  for (const bad of ['https://graph.evil.com', 'http://graph.facebook.com', 'https://graph.facebook.com.evil.com', 'https://evil.com/graph.facebook.com', 'ftp://127.0.0.1']) {
    assert.ok(problemsOf({ ...GOOD, GRAPH_BASE_URL: bad }).some((p) => p.startsWith('GRAPH_BASE_URL')), bad);
  }
});

test('buildConfig: cảnh báo (không chặn) khi VERIFY_TOKEN dễ đoán hoặc APP_SECRET lạ', () => {
  const weak = cfgOf({ VERIFY_TOKEN: 'heybay123' });
  assert.ok(weak.warnings.some((w) => /VERIFY_TOKEN/.test(w)));
  const odd = cfgOf({ APP_SECRET: 'x'.repeat(20) });
  assert.ok(odd.warnings.some((w) => /APP_SECRET/.test(w)));
});
