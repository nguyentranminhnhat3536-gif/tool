'use strict';
// Đọc .env (tự viết, không cần gói dotenv) + kiểm tra TOÀN BỘ biến môi trường lúc khởi động.
// Nguyên tắc: thiếu/sai -> báo rõ mọi lỗi một lượt rồi dừng; không bao giờ chạy với giá trị mặc định nguy hiểm
// (bản cũ có thể đăng nguyên chữ "{{SĐT}}" lên Page nếu quên đặt PHONE).

const fs = require('fs');
const path = require('path');

class ConfigError extends Error {
  constructor(problems) {
    super(`Cấu hình không hợp lệ:\n - ${problems.join('\n - ')}`);
    this.name = 'ConfigError';
    this.problems = problems;
  }
}

/** Parse nội dung .env: bỏ BOM/CRLF, hỗ trợ `export KEY=...`, nháy đơn/kép, chú thích `#`. */
function parseEnv(text) {
  const out = {};
  for (const rawLine of String(text).replace(/^﻿/, '').split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith('#')) continue;
    const m = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/.exec(line);
    if (!m) continue;
    const val = m[2].trim();
    const quoted = /^(["'])(.*?)\1\s*(?:\s#.*)?$/.exec(val);
    out[m[1]] = quoted ? quoted[2] : val.replace(/\s+#.*$/, '').trim();
  }
  return out;
}

/** Nạp .env vào `env`. Biến đã có sẵn trong hệ thống thắng giá trị trong file. Trả về true nếu có file. */
function loadEnvFile(file, env = process.env) {
  if (!fs.existsSync(file)) return false;
  const buf = fs.readFileSync(file);
  // PowerShell 5.1 (`> .env`, Out-File) mặc định lưu UTF-16 LE kèm BOM — nhận diện để khỏi đọc ra rác
  const text = buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe ? buf.toString('utf16le') : buf.toString('utf8');
  const parsed = parseEnv(text);
  for (const [k, v] of Object.entries(parsed)) if (env[k] === undefined) env[k] = v;
  return true;
}

const LOG_LEVELS = ['debug', 'info', 'warn', 'error'];
const WEAK_VERIFY = new Set(['heybay123', 'heybay', '12345678', 'password', 'verifytoken', 'changeme']);
const PHONE_RE = /^\+?\d[\d\s.\-()]{5,24}$/;
const ZALO_RE = /^(?:https:\/\/(?:chat\.)?zalo\.me\/\S+|\+?\d[\d\s.\-()]{5,24})$/i;
const GRAPH_BASE_RE = /^(?:https:\/\/graph\.facebook\.com|http:\/\/(?:127\.0\.0\.1|localhost|\[::1\])(?::\d+)?)$/;

/**
 * Dựng object cấu hình từ biến môi trường. Ném ConfigError (liệt kê hết lỗi) nếu có lỗi.
 * Trả về { config, warnings }.
 */
function buildConfig(env = process.env, baseDir = process.cwd()) {
  const problems = [];
  const warnings = [];
  const raw = (k) => (env[k] == null ? '' : String(env[k]).trim());
  const int = (k, def, min, max) => {
    const s = raw(k);
    if (s === '') return def;
    const n = Number(s);
    if (!Number.isInteger(n) || n < min || n > max) {
      problems.push(`${k} phải là số nguyên từ ${min} đến ${max} (đang là "${s}").`);
      return def;
    }
    return n;
  };
  const flag = (k, def) => {
    const s = raw(k).toLowerCase();
    if (s === '') return def;
    if (['1', 'true', 'yes', 'on'].includes(s)) return true;
    if (['0', 'false', 'no', 'off'].includes(s)) return false;
    problems.push(`${k} chỉ nhận 1 hoặc 0 (đang là "${s}").`);
    return def;
  };
  const dir = (k, def) => path.resolve(baseDir, raw(k) || def);

  const dryRun = flag('DRY_RUN', false);

  const pageId = raw('PAGE_ID');
  if (!/^\d{5,25}$/.test(pageId)) problems.push('PAGE_ID thiếu/sai — phải là dãy số (ID của Page).');

  const token = raw('PAGE_ACCESS_TOKEN');
  if (!dryRun && (token.length < 20 || /\s/.test(token))) {
    problems.push('PAGE_ACCESS_TOKEN thiếu/sai — dán Page access token (không có khoảng trắng).');
  }

  const appSecret = raw('APP_SECRET');
  if (appSecret.length < 16 || /\s/.test(appSecret)) {
    problems.push('APP_SECRET thiếu/sai — lấy ở App Dashboard > Settings > Basic.');
  } else if (!/^[0-9a-f]{32}$/i.test(appSecret)) {
    warnings.push('APP_SECRET không phải chuỗi hex 32 ký tự như thường thấy — kiểm tra lại đã copy đúng chưa.');
  }

  const verifyToken = raw('VERIFY_TOKEN');
  if (verifyToken.length < 8 || /\s/.test(verifyToken)) {
    problems.push('VERIFY_TOKEN thiếu/sai — tự đặt chuỗi >= 8 ký tự, không khoảng trắng, trùng ô "Verify token" trên Facebook App.');
  } else if (WEAK_VERIFY.has(verifyToken.toLowerCase())) {
    warnings.push('VERIFY_TOKEN quá dễ đoán — nên đổi sang chuỗi ngẫu nhiên dài.');
  }

  const phone = raw('PHONE');
  if (!PHONE_RE.test(phone)) problems.push('PHONE thiếu/sai — ví dụ 0901234567 hoặc "1900 1234" (không được để nguyên {{SĐT}}).');
  const zalo = raw('ZALO');
  if (!ZALO_RE.test(zalo)) problems.push('ZALO thiếu/sai — ví dụ https://zalo.me/0901234567 (không được để nguyên {{ZALO}}).');

  const graphVer = raw('GRAPH_VER') || 'v25.0';
  if (!/^v\d{1,2}\.\d$/.test(graphVer)) problems.push(`GRAPH_VER sai định dạng (ví dụ v25.0), đang là "${graphVer}".`);

  const graphBase = (raw('GRAPH_BASE_URL') || 'https://graph.facebook.com').replace(/\/+$/, '');
  if (!GRAPH_BASE_RE.test(graphBase)) {
    problems.push('GRAPH_BASE_URL chỉ được là https://graph.facebook.com (hoặc http://127.0.0.1:<cổng> để test local).');
  }

  const host = raw('HOST');
  if (host && !/^[\w.:\-]+$/.test(host)) problems.push(`HOST không hợp lệ: "${host}".`);

  const logLevel = (raw('LOG_LEVEL') || 'info').toLowerCase();
  if (!LOG_LEVELS.includes(logLevel)) problems.push(`LOG_LEVEL phải là một trong: ${LOG_LEVELS.join(', ')}.`);

  const config = {
    port: int('PORT', 3000, 0, 65535),
    host,
    pageId,
    token,
    appSecret,
    verifyToken,
    phone,
    zalo,
    likePost: flag('LIKE_POST', true),
    dryRun,
    skipStartupCheck: flag('SKIP_STARTUP_CHECK', false),
    useAppSecretProof: flag('APPSECRET_PROOF', true),
    graphVer,
    graphBase,
    commentDelayMs: int('COMMENT_DELAY_MS', 2000, 0, 600000),
    maxPostAgeMin: int('MAX_POST_AGE_MIN', 360, 0, 10080),
    maxCommentsPerHour: int('MAX_COMMENTS_PER_HOUR', 20, 1, 500),
    dataDir: dir('DATA_DIR', 'data'),
    logDir: dir('LOG_DIR', 'logs'),
    logLevel,
    logRetentionDays: int('LOG_RETENTION_DAYS', 30, 1, 3650),
    templatesFile: dir('TEMPLATES_FILE', 'templates.txt'),
    // Thông số nội bộ — hiếm khi cần đổi:
    maxAttempts: 5,
    retryBaseMs: 1000,
    rateLimitBaseMs: 30000,
    retryMaxMs: 300000,
    concurrency: 1,
    maxQueue: 200,
    httpTimeoutMs: 15000,
    maxBodyBytes: 1048576,
    dedupTtlDays: 90,
    shutdownGraceMs: 15000,
  };

  if (problems.length) throw new ConfigError(problems);
  return { config: Object.freeze(config), warnings };
}

module.exports = { ConfigError, parseEnv, loadEnvFile, buildConfig };
