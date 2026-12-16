import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createApp } from './app.js';
import { BrowserAdapter } from './browser-adapter.js';
import { BrowserSessions } from './browser-sessions.js';
import { createContentRepository } from './content.js';
import { defaultDatabasePath, openDatabase } from './db.js';
import { LiveLogs } from './live-logs.js';
import { reconcileBrowserSessions } from './profiles.js';
import { Scheduler } from './scheduler.js';
import { scriptCatalog } from './script-registry.js';
import { TaskRunner } from './task-runner.js';

const host = '127.0.0.1';
const port = Number(process.env.API_PORT ?? '4317');
if (!Number.isInteger(port) || port < 1 || port > 65535) {
  throw new Error('API_PORT must be an integer between 1 and 65535.');
}

const serveFrontend = process.argv.includes('--serve') || process.env.NODE_ENV === 'production';
const distDirectory = new URL('../dist/', import.meta.url);
if (serveFrontend && !existsSync(new URL('index.html', distDirectory))) {
  throw new Error('Frontend build missing. Run npm run build first.');
}

const databaseFile = process.env.DATABASE_PATH || defaultDatabasePath;
const profilesDirectory = process.env.PROFILES_DIR || defaultProfilesDirectory(databaseFile);
const db = openDatabase(databaseFile);
reconcileBrowserSessions(db);
const browserSessions = new BrowserSessions({ adapter: new BrowserAdapter({ profilesDirectory }) });
const qaSessions = new BrowserSessions({
  adapter: new BrowserAdapter({ profilesDirectory: join(profilesDirectory, 'qa'), headless: true }),
});
const taskRunner = new TaskRunner({
  db,
  browserSessions: qaSessions,
  origin: `http://${host}:${port}`,
  content: createContentRepository(db),
});
const scheduler = new Scheduler({ db, runner: taskRunner, scriptCatalog });
const liveLogs = new LiveLogs(db);
const app = createApp({
  db,
  browserSessions,
  taskRunner,
  scheduler,
  liveLogs,
  staticDirectory: serveFrontend ? fileURLToPath(distDirectory) : undefined,
});
const server = app.listen(port, host);

server.once('listening', async () => {
  try {
    await scheduler.start();
    console.log(`Local Task Runner: http://${host}:${port}`);
  } catch {
    console.error('Không khởi động được bộ lập lịch.');
    process.exitCode = 1;
    await shutdown();
  }
});
server.once('error', (error) => {
  console.error(error.message);
  db.close();
  process.exitCode = 1;
});

function defaultProfilesDirectory(filename) {
  if (filename === ':memory:') return mkdtempSync(join(tmpdir(), 'browser-runner-'));
  const location = resolve(filename);
  return location === defaultDatabasePath ? join(dirname(location), 'profiles') : `${location}.profiles`;
}

let shuttingDown = false;
async function shutdown() {
  if (shuttingDown) return;
  shuttingDown = true;
  const serverClosed = new Promise((done) => server.close(done));
  liveLogs.close();
  const results = await Promise.allSettled([
    Promise.resolve().then(() => scheduler.stop()),
    Promise.resolve().then(() => taskRunner.shutdown()),
    browserSessions.closeAll(),
  ]);
  await serverClosed;
  if (results.some(({ status }) => status === 'rejected')) {
    console.error('Không đóng được toàn bộ lịch, tác vụ hoặc phiên trình duyệt.');
    process.exitCode = 1;
  }
  if (db.open) db.close();
}

process.once('SIGINT', shutdown);
process.once('SIGTERM', shutdown);
