'use strict';
// Ghi log: console (dễ đọc) + file JSON-lines theo ngày (dễ tra cứu: logs/YYYY-MM-DD.log).
// Mọi dòng log đều được che token/secret trước khi ghi; không bao giờ log nguyên payload webhook.

const fs = require('fs');
const path = require('path');

const LEVELS = { debug: 10, info: 20, warn: 30, error: 40 };
const pad = (n, w = 2) => String(n).padStart(w, '0');

function dayStamp(d) {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** ISO-8601 theo giờ máy, kèm múi giờ (vd 2026-12-11T16:30:00.123+07:00). */
function isoLocal(d) {
  const off = -d.getTimezoneOffset();
  const a = Math.abs(off);
  const sign = off >= 0 ? '+' : '-';
  return `${dayStamp(d)}T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}${sign}${pad(Math.floor(a / 60))}:${pad(a % 60)}`;
}

/** Chỉ lấy các trường an toàn của lỗi (không stack, không object lồng). */
function errorFields(err) {
  if (err === null || err === undefined) return undefined;
  if (typeof err !== 'object') return { message: String(err) };
  const o = { name: err.name, message: err.message };
  for (const k of ['kind', 'status', 'code', 'subcode', 'fbtrace_id', 'attempts']) {
    if (err[k] !== undefined) o[k] = err[k];
  }
  return o;
}

function makeRedactor(secrets) {
  const variants = new Set();
  for (const s of secrets) {
    if (typeof s !== 'string' || s.length < 6) continue; // quá ngắn thì che sẽ phá log
    variants.add(s);
    variants.add(JSON.stringify(s).slice(1, -1));
    variants.add(encodeURIComponent(s));
  }
  const list = [...variants].sort((a, b) => b.length - a.length);
  return (str) => {
    let out = str;
    for (const v of list) out = out.split(v).join('[REDACTED]');
    return out
      .replace(/\b(access_token|appsecret_proof|client_secret|fb_exchange_token)=[^&\s"'\\]+/gi, '$1=[REDACTED]')
      // dạng JSON, kể cả JSON lồng trong chuỗi (dấu " bị escape thành \")
      .replace(/(\\*"(?:access_token|appsecret_proof)\\*"\s*:\s*\\*")[^"\\]+/gi, '$1[REDACTED]');
  };
}

function pretty(rec) {
  const { ts, level, event, ...rest } = rec;
  const kv = Object.entries(rest)
    .map(([k, v]) => `${k}=${typeof v === 'string' && !/[\s"]/.test(v) ? v : JSON.stringify(v)}`)
    .join(' ');
  return `${ts.slice(11, 19)} ${level.toUpperCase().padEnd(5)} ${event}${kv ? ` ${kv}` : ''}`;
}

/**
 * @param {object} o
 * @param {string|null} o.dir          thư mục log (null = không ghi file)
 * @param {string} o.level             debug|info|warn|error
 * @param {number} o.retentionDays     xoá file log cũ hơn N ngày
 * @param {string[]} o.secrets         các chuỗi bí mật cần che
 * @param {boolean} o.toConsole
 * @param {() => Date} o.now
 */
function createLogger({ dir = null, level = 'info', retentionDays = 30, secrets = [], toConsole = true, now = () => new Date() } = {}) {
  const min = LEVELS[level] || LEVELS.info;
  const redact = makeRedactor(secrets);
  const everyState = new Map();
  let currentDay = '';
  let fileBroken = false;

  function prune(d) {
    try {
      const cut = dayStamp(new Date(d.getFullYear(), d.getMonth(), d.getDate() - retentionDays));
      for (const f of fs.readdirSync(dir)) {
        if (/^\d{4}-\d{2}-\d{2}\.log$/.test(f) && f.slice(0, 10) < cut) fs.unlinkSync(path.join(dir, f));
      }
    } catch { /* không dọn được thì thôi */ }
  }

  function writeLine(d, line) {
    if (!dir) return;
    try {
      const day = dayStamp(d);
      if (day !== currentDay) {
        fs.mkdirSync(dir, { recursive: true });
        currentDay = day;
        prune(d);
      }
      fs.appendFileSync(path.join(dir, `${day}.log`), `${line}\n`);
    } catch (e) {
      if (!fileBroken) {
        fileBroken = true;
        console.error(`[logger] KHÔNG ghi được file log: ${e.message}`);
      }
    }
  }

  function emit(lvl, event, fields) {
    if (LEVELS[lvl] < min) return;
    const d = now();
    const { err, ...rest } = fields || {};
    const rec = { ts: isoLocal(d), level: lvl, event, ...rest };
    if (err !== undefined) rec.err = errorFields(err);
    let line;
    try { line = JSON.stringify(rec); } catch { line = JSON.stringify({ ts: rec.ts, level: lvl, event, note: 'không serialize được' }); }
    writeLine(d, redact(line));
    if (toConsole) {
      const out = lvl === 'error' ? console.error : lvl === 'warn' ? console.warn : console.log;
      out(redact(pretty(rec)));
    }
  }

  /** Giống warn nhưng chống ngập log: cùng `event` chỉ ghi tối đa 1 lần / everyMs (kèm số lần bị nuốt). */
  function warnEvery(event, fields, everyMs = 10000) {
    const t = now().getTime();
    const st = everyState.get(event) || { last: 0, skipped: 0 };
    if (t - st.last < everyMs) {
      st.skipped += 1;
      everyState.set(event, st);
      return;
    }
    emit('warn', event, st.skipped ? { ...fields, suppressed: st.skipped } : fields);
    everyState.set(event, { last: t, skipped: 0 });
  }

  return {
    debug: (event, fields) => emit('debug', event, fields),
    info: (event, fields) => emit('info', event, fields),
    warn: (event, fields) => emit('warn', event, fields),
    error: (event, fields) => emit('error', event, fields),
    warnEvery,
  };
}

module.exports = { createLogger, isoLocal, errorFields };
