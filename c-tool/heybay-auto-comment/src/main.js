'use strict';
// Điểm vào: nạp .env -> kiểm cấu hình + mẫu -> mở kho chống trùng -> kiểm token -> chạy webhook server + worker nền.
//   node index.js            chạy server
//   node index.js --check    chỉ kiểm cấu hình + in thử bình luận (không gọi Facebook, không mở cổng)
//   node index.js --selftest chạy bộ test tự động

const path = require('path');
const { spawnSync } = require('child_process');
const { loadEnvFile, buildConfig, ConfigError } = require('./config');
const { createLogger } = require('./logger');
const { loadTemplates, validateTemplates, buildComment } = require('./spintax');
const { Store } = require('./store');
const { createGraph, hintFor } = require('./graph');
const { createWorker } = require('./worker');
const { createWebhookServer } = require('./webhook');

const ROOT = path.resolve(__dirname, '..');
// Lỗi lúc kiểm token khởi động mà chạy tiếp cũng vô nghĩa (cấu hình sai) -> dừng ngay.
const FATAL_STARTUP_KINDS = new Set(['auth', 'permission', 'rejected', 'internal']);

const HELP = `Webhook tự bình luận + like bài mới của CHÍNH Page (1 Page, Graph API chính thức)

  node index.js             chạy webhook server (đọc cấu hình từ .env)
  node index.js --check     kiểm tra .env + templates.txt, in thử bình luận (không gọi Facebook, không mở cổng)
  node index.js --selftest  chạy bộ test tự động (giống npm test)
  node index.js --help      hiện hướng dẫn này`;

const say = (...a) => console.log(...a);
const fail = (...lines) => { console.error(lines.join('\n')); return 1; };

function printCheck(config, templates, vars, warnings) {
  const row = (k, v) => say(`  ${k.padEnd(26, '.')} ${v}`);
  say('[OK] Cấu hình hợp lệ (chưa gọi Facebook, chưa mở cổng).');
  row('Page ID', config.pageId);
  row('Page access token', config.token ? `${config.token.length} ký tự (đã ẩn)` : '(trống — chỉ chấp nhận khi DRY_RUN=1)');
  row('App secret / verify token', 'đã đặt (đã ẩn)');
  row('Graph API', `${config.graphBase}/${config.graphVer}${config.useAppSecretProof ? ' + appsecret_proof' : ''}`);
  row('Lắng nghe', `${config.host || '(mọi giao diện)'}:${config.port}  ->  đường dẫn /webhook`);
  row('Chế độ', config.dryRun ? 'DRY_RUN — KHÔNG đăng gì lên Page' : 'THẬT — sẽ đăng cmt lên Page');
  row('Like bài', config.likePost ? 'có (best-effort)' : 'không');
  row('Chờ trước khi cmt', `${config.commentDelayMs} ms`);
  row('Bỏ qua bài cũ hơn', config.maxPostAgeMin ? `${config.maxPostAgeMin} phút` : 'tắt');
  row('Hạn mức cmt / giờ', config.maxCommentsPerHour);
  row('Dữ liệu chống trùng', config.dataDir);
  row('Thư mục log', config.logDir);
  row('Mẫu bình luận', `${templates.length} mẫu trong ${config.templatesFile} (đã thử mọi nhánh spintax)`);
  say('\nVí dụ bình luận sẽ đăng:');
  let last;
  for (let i = 0; i < 3; i += 1) {
    const c = buildComment(templates, vars, { last });
    last = c.index;
    say(`  ${i + 1}. [mẫu ${c.index + 1}] ${c.text}`);
  }
  for (const w of warnings) say(`\n[!] ${w}`);
}

/** Kiểm token bằng GET /me. true = chạy tiếp được. */
async function startupCheck(config, graph, log) {
  try {
    const me = await graph.retrying('startup', () => graph.whoami(), { maxAttempts: 3 });
    if (!me || String(me.id) !== config.pageId) {
      log.error('startup.page_mismatch', {
        expected: config.pageId,
        got: me && me.id,
        hint: 'PAGE_ACCESS_TOKEN không phải token của Page này (đang dùng token người dùng, hoặc sai PAGE_ID).',
      });
      return false;
    }
    log.info('startup.token_ok', { page_id: me.id, page_name: me.name });
    return true;
  } catch (e) {
    if (FATAL_STARTUP_KINDS.has(e.kind)) {
      log.error('startup.token_rejected', { err: e, hint: hintFor(e.kind) || 'Facebook từ chối yêu cầu kiểm tra — xem chi tiết lỗi.' });
      return false;
    }
    log.warn('startup.check_skipped', {
      err: e,
      hint: 'Không kiểm tra được token lúc khởi động (lỗi tạm thời) — vẫn chạy; nếu token hỏng sẽ báo lỗi khi đăng.',
    });
    return true;
  }
}

/** @returns {Promise<number>} mã thoát (0 = ổn; server vẫn chạy tiếp sau khi hàm này trả về 0) */
async function main(argv = []) {
  const args = new Set(argv);
  if (args.has('--help') || args.has('-h')) { say(HELP); return 0; }
  if (args.has('--selftest') || args.has('--test')) {
    const r = spawnSync(process.execPath, ['--test'], { cwd: ROOT, stdio: 'inherit' });
    return r.status === null ? 1 : r.status;
  }
  const checkOnly = args.has('--check');

  // 1) Cấu hình — sai/thiếu là dừng, không bao giờ chạy với giá trị mặc định nguy hiểm
  const envFile = path.join(ROOT, '.env');
  const hadEnv = loadEnvFile(envFile);
  let loaded;
  try {
    loaded = buildConfig(process.env, ROOT);
  } catch (e) {
    if (!(e instanceof ConfigError)) throw e;
    return fail(e.message, '', hadEnv ? `Sửa file ${envFile} rồi chạy lại.` : `Chưa có ${envFile} — chép .env.example thành .env rồi điền giá trị.`);
  }
  const { config, warnings } = loaded;

  const log = createLogger({
    dir: checkOnly ? null : config.logDir,
    level: config.logLevel,
    retentionDays: config.logRetentionDays,
    secrets: [config.token, config.appSecret, config.verifyToken],
    toConsole: !checkOnly,
  });
  if (!checkOnly) for (const w of warnings) log.warn('config.warning', { msg: w });

  // 2) Mẫu bình luận
  const vars = { PAGE_ID: config.pageId, PHONE: config.phone, ZALO: config.zalo };
  let templates;
  try { templates = loadTemplates(config.templatesFile); } catch (e) { return fail(e.message); }
  const tplErrors = validateTemplates(templates, vars);
  if (tplErrors.length) return fail(`File mẫu ${config.templatesFile} có lỗi:`, ...tplErrors.map((x) => `  - ${x}`));

  if (checkOnly) { printCheck(config, templates, vars, warnings); return 0; }

  // 3) Kho chống trùng bền (dry-run dùng file riêng để không "đốt" post_id của lần chạy thật)
  let store;
  try {
    store = new Store(path.join(config.dataDir, config.dryRun ? 'processed.dry-run.jsonl' : 'processed.jsonl'), { ttlDays: config.dedupTtlDays });
  } catch (e) {
    return fail(`Không mở được kho chống trùng trong ${config.dataDir}: ${e.message}`);
  }
  log.info('store.loaded', { entries: store.size, ...store.loadInfo });
  if (store.interrupted.length) {
    log.warn('recover.interrupted', {
      count: store.interrupted.length,
      post_ids: store.interrupted.slice(0, 20),
      hint: 'Lần chạy trước dừng giữa chừng — các bài này KHÔNG được tự đăng lại (tránh cmt trùng). Mở bài trên Page kiểm tra, cần thì cmt tay.',
    });
  }

  // 4) Kiểm token
  const graph = createGraph(config, { log });
  if (!config.dryRun && !config.skipStartupCheck && !(await startupCheck(config, graph, log))) {
    store.close();
    return 1;
  }

  // 5) Worker + server
  const worker = createWorker({ cfg: config, log, graph, store, templates, vars });
  const startedAt = Date.now();
  const server = createWebhookServer({
    cfg: config,
    log,
    onPosts: (posts) => posts.forEach((p) => worker.enqueue(p)),
    getHealth: () => ({
      ...worker.stats(),
      token_status: graph.state.tokenStatus,
      gate: graph.gateInfo(),
      dry_run: config.dryRun,
      uptime_s: Math.round((Date.now() - startedAt) / 1000),
    }),
  });
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen(...(config.host ? [config.port, config.host] : [config.port]), () => { server.off('error', reject); resolve(); });
    });
  } catch (e) {
    log.error('server.listen_failed', {
      err: e,
      hint: e.code === 'EADDRINUSE' ? `Cổng ${config.port} đang bị chương trình khác dùng — đổi PORT trong .env.` : undefined,
    });
    store.close();
    return 1;
  }
  server.on('error', (err) => log.error('server.error', { err }));

  process.on('unhandledRejection', (reason) => log.error('process.unhandled_rejection', { err: reason }));
  process.on('uncaughtException', (err) => { log.error('process.uncaught_exception', { err }); process.exit(1); });

  log.info('server.listening', {
    port: server.address().port,
    host: config.host || 'all',
    callback_path: '/webhook',
    page_id: config.pageId,
    dry_run: config.dryRun,
    graph: config.graphVer,
    templates: templates.length,
    like_post: config.likePost,
    delay_ms: config.commentDelayMs,
    max_comments_per_hour: config.maxCommentsPerHour,
    pid: process.pid,
  });
  if (config.dryRun) log.warn('mode.dry_run', { hint: 'DRY_RUN=1: nhận webhook, dựng cmt, ghi log nhưng KHÔNG gọi Graph/đăng gì lên Page.' });

  // 6) Tắt êm: ngừng nhận việc mới, cho việc đang chạy nốt (tối đa shutdownGraceMs), rồi đóng kho
  let closing = false;
  const shutdown = async (signal) => {
    if (closing) return;
    closing = true;
    log.info('shutdown.begin', { signal });
    server.close();
    if (typeof server.closeIdleConnections === 'function') server.closeIdleConnections();
    await new Promise((r) => setTimeout(r, 200)); // cho các webhook vừa nhận xong kịp vào hàng đợi
    worker.stop();
    const drained = await worker.drain(config.shutdownGraceMs);
    if (!drained) log.warn('shutdown.drain_timeout', { grace_ms: config.shutdownGraceMs, hint: 'Còn bài chưa xử lý xong -> lần chạy sau sẽ đánh dấu "interrupted" (không tự đăng lại).' });
    store.close();
    log.info('shutdown.done', { signal });
    process.exit(0);
  };
  for (const sig of ['SIGINT', 'SIGTERM', ...(process.platform === 'win32' ? ['SIGBREAK'] : [])]) {
    process.on(sig, () => { shutdown(sig); });
  }
  return 0;
}

module.exports = { main, startupCheck, ROOT };
