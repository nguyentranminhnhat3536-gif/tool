import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { createApp } from '../server/app.js';
import { BrowserAdapter } from '../server/browser-adapter.js';
import { BrowserSessions } from '../server/browser-sessions.js';
import { createContentRepository } from '../server/content.js';
import { openDatabase } from '../server/db.js';
import { LiveLogs } from '../server/live-logs.js';
import { decodeProfileFile } from '../server/profile-files.js';
import { Scheduler } from '../server/scheduler.js';
import { scriptCatalog } from '../server/script-registry.js';
import { TaskRunner } from '../server/task-runner.js';

const buildDirectory = fileURLToPath(new URL('../dist/', import.meta.url));
const groupName = 'Nhóm kiểm thử';
const templateName = 'Lời chào kiểm thử';
const mediaName = 'Ảnh kiểm thử';
const scheduleName = 'Lịch kiểm thử';
const profile = { browse: 'E2E duyệt', cron: 'E2E lịch', pause: 'E2E tạm dừng', queued: 'E2E chờ' };

function row(logs, name, script, status) {
  return logs.getByRole('row')
    .filter({ has: logs.getByRole('cell', { name, exact: true }) })
    .filter({ has: logs.getByRole('cell', { name: script, exact: true }) })
    .filter({ has: logs.getByRole('cell', { name: status, exact: true }) })
    .first();
}

test('built dashboard runs browser QA and hands off customer enquiries', { timeout: 90_000 }, async (t) => {
  const tempRoot = resolve(tmpdir());
  const workspace = await mkdtemp(join(tempRoot, 'local-task-runner-e2e-'));
  const mediaPath = join(workspace, 'media');
  let db;
  let server;
  let runner;
  let scheduler;
  let liveLogs;
  let browser;
  t.after(async () => {
    try {
      scheduler?.stop();
      const results = await Promise.allSettled([browser?.close(), runner?.shutdown()]);
      for (const result of results) if (result.status === 'rejected') throw result.reason;
    } finally {
      liveLogs?.close();
      if (server?.listening) await new Promise((done) => server.close(done));
      db?.close();
      assert.equal(dirname(workspace), tempRoot);
      await rm(workspace, { recursive: true, force: true, maxRetries: 5 });
    }
  });

  await mkdir(mediaPath);
  const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/0m8AAAAASUVORK5CYII=';
  await writeFile(join(mediaPath, 'qa.png'), Buffer.from(png, 'base64'));
  db = openDatabase(join(workspace, 'e2e.sqlite'));
  server = createServer().listen(0, '127.0.0.1');
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  const qaSessions = new BrowserSessions({
    adapter: new BrowserAdapter({ profilesDirectory: join(workspace, 'profiles'), headless: true }),
  });
  liveLogs = new LiveLogs(db);
  runner = new TaskRunner({ db, browserSessions: qaSessions, origin, content: createContentRepository(db) });
  scheduler = new Scheduler({ db, runner, scriptCatalog });
  server.on('request', createApp({ db, staticDirectory: buildDirectory, taskRunner: runner, scheduler, liveLogs }));
  scheduler.start();

  browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  const page = await context.newPage();
  const logs = await context.newPage();
  const errors = [];
  for (const tab of [page, logs]) {
    tab.setDefaultTimeout(12_000);
    tab.on('pageerror', (error) => errors.push(error.message));
  }

  await page.goto(`${origin}/#profile`);
  await page.getByRole('button', { name: 'Thêm thư mục', exact: true }).click();
  await page.getByRole('textbox', { name: 'Tên thư mục' }).fill(groupName);
  await page.getByRole('button', { name: 'Tạo thư mục' }).click();
  await page.getByRole('heading', { name: /Nhóm kiểm thử/ }).waitFor();
  await page.getByRole('button', { name: 'Nhập tệp' }).click();
  const csv = ['ProfileName,Username', ...Object.entries(profile).map(([key, name]) => `${name},qa-${key}`)].join('\n');
  await page.getByLabel('Tệp profile').setInputFiles({ name: 'qa.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await page.getByRole('button', { name: 'Nhập profile' }).click();
  for (const name of Object.values(profile)) await page.getByText(name, { exact: true }).waitFor();

  await page.getByRole('button', { name: 'Xuất tệp' }).click();
  const [download] = await Promise.all([
    page.waitForEvent('download'), page.getByRole('button', { name: 'Tải tệp xuất' }).click(),
  ]);
  assert.equal(download.suggestedFilename(), 'profiles.csv');
  const exportPath = join(workspace, 'profiles.csv');
  await download.saveAs(exportPath);
  const exported = await decodeProfileFile('csv', await readFile(exportPath));
  assert.deepEqual(exported.map(({ name }) => name).sort(), Object.values(profile).sort());

  await page.getByRole('link', { name: 'Nội dung' }).click();
  await page.getByRole('button', { name: 'Thêm mẫu' }).click();
  await page.getByRole('textbox', { name: 'Tên mẫu' }).fill(templateName);
  await page.locator('textarea[name=body]').fill('Chào {đội {QA|web}|cả nhóm}!');
  await page.getByRole('button', { name: 'Xem biến thể' }).click();
  const preview = page.getByLabel('Biến thể xem trước');
  await preview.waitFor();
  assert.match(await preview.innerText(), /^Chào (đội (QA|web)|cả nhóm)!$/u);
  await page.getByRole('button', { name: 'Tạo mới' }).click();
  await page.getByText(templateName, { exact: true }).waitFor();
  await page.getByRole('button', { name: 'Thêm thư mục', exact: true }).click();
  await page.getByRole('textbox', { name: 'Tên thư mục' }).fill(mediaName);
  await page.getByRole('textbox', { name: 'Đường dẫn thư mục' }).fill(mediaPath);
  await page.getByRole('button', { name: 'Tạo mới' }).click();
  await page.getByText(mediaName, { exact: true }).waitFor();

  await logs.goto(`${origin}/#live-logs`);
  await logs.getByText('Đã kết nối', { exact: true }).waitFor();
  await page.getByRole('link', { name: 'Tác vụ QA' }).click();
  await page.getByRole('checkbox', { name: new RegExp(profile.browse) }).check();
  await page.getByLabel('Kịch bản').selectOption('browseAndScroll');
  await page.getByLabel('Mẫu nội dung').selectOption({ label: templateName });
  await page.getByLabel('Thư mục media').selectOption({ label: mediaName });
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await row(logs, profile.browse, 'browseAndScroll', 'SUCCEEDED').waitFor({ timeout: 20_000 });

  await page.getByRole('checkbox', { name: new RegExp(profile.pause) }).check();
  await page.getByLabel('Mô phỏng URL cần dừng').selectOption('/qa/checkpoint');
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await row(logs, profile.pause, 'browseAndScroll', 'PAUSED').waitFor({ timeout: 20_000 });

  await page.getByRole('link', { name: 'Lịch chạy' }).click();
  await page.getByRole('button', { name: 'Thêm lịch' }).click();
  await page.getByRole('textbox', { name: 'Tên lịch' }).fill(scheduleName);
  await page.getByRole('textbox', { name: 'Biểu thức cron' }).fill('*/2 * * * * *');
  await page.getByLabel('Kịch bản').selectOption('formSubmitter');
  await page.getByRole('checkbox', { name: new RegExp(profile.cron) }).check();
  await page.getByRole('button', { name: 'Tạo lịch' }).click();
  await row(logs, profile.cron, 'formSubmitter', 'QUEUED').waitFor();
  const [schedule] = await (await page.request.get(`${origin}/api/schedules`)).json();
  const disabled = await page.request.patch(`${origin}/api/schedules/${schedule.id}`, { data: { enabled: false } });
  assert.equal(disabled.status(), 200);
  await row(logs, profile.cron, 'formSubmitter', 'SUCCEEDED').waitFor({ timeout: 20_000 });

  await page.getByRole('link', { name: 'Tác vụ QA' }).click();
  await page.getByLabel('Số phiên chạy đồng thời').fill('1');
  await page.getByLabel('Trễ tối đa (ms)').fill('10000');
  await page.getByLabel('Trễ tối thiểu (ms)').fill('10000');
  await page.getByRole('button', { name: 'Lưu cấu hình' }).click();
  await page.getByText('Đã lưu cấu hình.', { exact: true }).waitFor();
  for (const name of [profile.browse, profile.queued]) await page.getByRole('checkbox', { name: new RegExp(name) }).check();
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await row(logs, profile.queued, 'browseAndScroll', 'QUEUED').waitFor();
  await logs.getByRole('button', { name: 'Stop All' }).click();
  for (const name of [profile.browse, profile.queued]) await row(logs, name, 'browseAndScroll', 'STOPPED').waitFor();

  await page.getByRole('link', { name: 'Bàn giao sale' }).click();
  await page.getByRole('button', { name: 'Nhập CSV', exact: true }).click();
  await page.getByLabel('Tệp CSV').setInputFiles({
    name: 'khach.csv', mimeType: 'text/csv',
    buffer: Buffer.from('Name,Contact,Need,Source\nKhách E2E,lead@example.invalid,Cần báo giá,Form tư vấn'),
  });
  await page.getByRole('button', { name: 'Nhập khách hàng' }).click();
  await page.getByRole('button', { name: 'Sửa khách hàng Khách E2E' }).click();
  await page.getByRole('dialog').getByLabel('Phụ trách').fill('Lan');
  await page.getByRole('dialog').getByLabel('Trạng thái').selectOption('IN_PROGRESS');
  await page.getByRole('button', { name: 'Lưu khách hàng' }).click();
  await page.getByRole('dialog').waitFor({ state: 'hidden' });
  const [lead] = await (await page.request.get(`${origin}/api/sales/leads`)).json();
  assert.equal(lead.assignee, 'Lan');
  assert.equal(lead.status, 'IN_PROGRESS');

  await page.getByRole('button', { name: 'Nội dung', exact: true }).click();
  await page.getByRole('button', { name: 'Tạo bản nháp' }).click();
  await page.getByLabel('Tiêu đề', { exact: true }).fill('Thông tin tư vấn');
  await page.getByLabel('Kênh', { exact: true }).fill('Fanpage công ty');
  await page.getByLabel('Nội dung bài đăng', { exact: true }).fill('Để lại thông tin nếu bạn cần đội tư vấn hỗ trợ.');
  await page.getByRole('button', { name: 'Lưu bản nháp' }).click();
  await page.getByRole('button', { name: /^Duyệt/u }).click();
  await page.getByRole('button', { name: /^Ghi nhận đã đăng/u }).click();
  await page.getByLabel('Liên kết bài đã đăng').fill('https://example.invalid/thong-tin-tu-van');
  await page.getByRole('button', { name: 'Ghi nhận', exact: true }).click();
  await page.getByRole('dialog').waitFor({ state: 'hidden' });
  const [content] = await (await page.request.get(`${origin}/api/sales/content`)).json();
  assert.equal(content.status, 'PUBLISHED');

  for (const tab of [page, logs]) {
    assert.equal(await tab.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
  }
  assert.deepEqual(errors, []);
});
