'use strict';
// Spintax + dựng bình luận từ mẫu. Không phụ thuộc gói ngoài.
//
//   {a|b|c}            chọn ngẫu nhiên 1 phương án (lồng được: {a|{b|c}})
//   {{SĐT}} {{ZALO}}   điền từ .env — được thay SAU khi chạy spintax, nên giá trị chèn vào
//                      (có thể chứa { } |) không bao giờ bị hiểu nhầm là spintax
//   @[PAGE_ID]         thẻ tag chính Page (tự đổi thành @[<id thật>])
//
// File mẫu (templates.txt): các mẫu cách nhau bằng 1 dòng chỉ có `---`;
// dòng bắt đầu bằng `# ` (dấu # + khoảng trắng) là ghi chú — còn `#HeyBay` (hashtag) vẫn là nội dung.

const fs = require('fs');

const OPEN = ''; // ký tự private-use làm "chỗ giữ" cho {{BIẾN}} trong lúc chạy spintax
const CLOSE = '';
const MAX_COMMENT_LEN = 8000;
const VAR_RE = /\{\{\s*([^{}|]+?)\s*\}\}/g;
const VAR_ALIASES = { 'SĐT': 'PHONE', SDT: 'PHONE', PHONE: 'PHONE', ZALO: 'ZALO' };

class TemplateError extends Error {
  constructor(msg) {
    super(msg);
    this.name = 'TemplateError';
  }
}

/** Chọn ngẫu nhiên từ trong cùng ra ngoài. `rng` trả số trong [0,1) — truyền vào để test tất định. */
function resolveSpintax(text, rng = Math.random) {
  let s = String(text);
  for (let pass = 0; pass < 100; pass += 1) {
    let found = false;
    s = s.replace(/\{([^{}]*)\}/g, (_, group) => {
      found = true;
      const opts = group.split('|');
      return opts[Math.min(opts.length - 1, Math.floor(rng() * opts.length))];
    });
    if (!found) break;
  }
  if (/[{}]/.test(s)) throw new TemplateError(`Dấu { } không cân bằng trong mẫu: "${s.slice(0, 80)}"`);
  return s;
}

function lookupVar(vars, name) {
  const key = VAR_ALIASES[name.trim().toUpperCase()];
  if (!key || vars[key] === undefined) {
    throw new TemplateError(`Biến {{${name}}} không tồn tại (chỉ có {{SĐT}} và {{ZALO}}).`);
  }
  return vars[key];
}

/** Render 1 mẫu thành chuỗi bình luận (chưa kiểm). vars = { PAGE_ID, PHONE, ZALO }. */
function renderTemplate(template, vars, rng = Math.random) {
  const slots = [];
  let s = String(template).replace(/[]/g, '');
  s = s.replace(VAR_RE, (_, name) => {
    slots.push(name);
    return `${OPEN}${slots.length - 1}${CLOSE}`;
  });
  s = resolveSpintax(s, rng);
  s = s.replace(new RegExp(`${OPEN}(\\d+)${CLOSE}`, 'g'), (_, i) => lookupVar(vars, slots[Number(i)]));
  s = s.split('@[PAGE_ID]').join(`@[${vars.PAGE_ID}]`);
  return s.replace(/[ \t]{2,}/g, ' ').trim();
}

/** Kiểm bình luận đã render: không còn placeholder, có tag Page, có SĐT/Zalo (yêu cầu brand). */
function checkRendered(text, vars) {
  if (!text) throw new TemplateError('Bình luận rỗng.');
  if (text.length > MAX_COMMENT_LEN) throw new TemplateError(`Bình luận dài ${text.length} ký tự (> ${MAX_COMMENT_LEN}).`);
  if (/\{\{|\}\}|@\[PAGE_ID\]|[]/.test(text)) throw new TemplateError('Còn sót placeholder chưa thay.');
  if (!text.includes(`@[${vars.PAGE_ID}]`)) throw new TemplateError('Thiếu thẻ tag @[PAGE_ID] (brand yêu cầu tag Page).');
  if (!text.includes(vars.PHONE) && !text.includes(vars.ZALO)) throw new TemplateError('Thiếu SĐT/Zalo ({{SĐT}} hoặc {{ZALO}}).');
  return text;
}

/** Chọn chỉ số mẫu, tránh lặp lại mẫu vừa dùng (nếu có >= 2 mẫu). */
function pickIndex(n, last, rng = Math.random) {
  if (n <= 1) return 0;
  if (last === undefined || last === null || last < 0 || last >= n) return Math.min(n - 1, Math.floor(rng() * n));
  const i = Math.min(n - 2, Math.floor(rng() * (n - 1)));
  return i >= last ? i + 1 : i;
}

/** Chọn mẫu + render + kiểm. Trả { text, index }. */
function buildComment(templates, vars, { last, rng = Math.random } = {}) {
  const index = pickIndex(templates.length, last, rng);
  return { text: checkRendered(renderTemplate(templates[index], vars, rng), vars), index };
}

/** Tách nội dung templates.txt thành mảng mẫu. */
function parseTemplates(text) {
  const out = [];
  let cur = [];
  const flush = () => {
    const t = cur.join('\n').trim();
    if (t) out.push(t);
    cur = [];
  };
  for (const line of String(text).replace(/^﻿/, '').split(/\r?\n/)) {
    if (/^\s*---\s*$/.test(line)) flush();
    else if (/^\s*#(\s|$)/.test(line)) continue;
    else cur.push(line.replace(/\s+$/, ''));
  }
  flush();
  return out;
}

function loadTemplates(file) {
  let text;
  try { text = fs.readFileSync(file, 'utf8'); } catch (e) { throw new TemplateError(`Không đọc được file mẫu ${file}: ${e.message}`); }
  const list = parseTemplates(text);
  if (!list.length) throw new TemplateError(`${file} chưa có mẫu nào (mỗi mẫu cách nhau bằng 1 dòng ---).`);
  return list;
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Kiểm toàn bộ mẫu lúc khởi động: biến lạ, ngoặc lệch, thiếu tag/SĐT ở BẤT KỲ nhánh spintax nào.
 * Mỗi mẫu được thử `samples` lần ngẫu nhiên (PRNG cố định -> kết quả lặp lại được) + 2 nhánh cực trị.
 * Trả về mảng lỗi (rỗng = ổn).
 */
function validateTemplates(templates, vars, { samples = 60 } = {}) {
  const errors = [];
  templates.forEach((tpl, i) => {
    try {
      for (const m of tpl.matchAll(VAR_RE)) lookupVar(vars, m[1]);
      const rand = mulberry32(i + 1);
      for (let k = 0; k < samples; k += 1) checkRendered(renderTemplate(tpl, vars, rand), vars);
      checkRendered(renderTemplate(tpl, vars, () => 0), vars);
      checkRendered(renderTemplate(tpl, vars, () => 0.999999), vars);
    } catch (e) {
      errors.push(`Mẫu #${i + 1}: ${e.message}`);
    }
  });
  return errors;
}

module.exports = {
  TemplateError,
  resolveSpintax,
  renderTemplate,
  checkRendered,
  pickIndex,
  buildComment,
  parseTemplates,
  loadTemplates,
  validateTemplates,
};
