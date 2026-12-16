import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, rmdir } from 'node:fs/promises';
import { get } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import Database from 'better-sqlite3';
import { createApp } from '../server/app.js';
import { openDatabase } from '../server/db.js';

test('Phase 1 SQLite data survives subsequent migrations and remains available through the API', async (t) => {
  const directory = await mkdtemp(join(tmpdir(), 'local-browser-runner-'));
  const filename = join(directory, 'runner.sqlite');
  let db;
  let server;
  t.after(async () => {
    try {
      if (server?.listening) {
        await new Promise((resolve, reject) => {
          server.close((error) => (error ? reject(error) : resolve()));
        });
      }
    } finally {
      db?.close();
      for (const suffix of ['', '-shm', '-wal', '-journal']) {
        await rm(`${filename}${suffix}`, { force: true });
      }
      await rmdir(directory);
    }
  });

  const firstOpen = new Database(filename);
  const profile = 'Hồ sơ QA';
  const script = 'qa-smoke';
  const timestamp = '2026-12-11T01:00:00.000Z';
  let latestId;

  try {
    firstOpen.pragma('foreign_keys = ON');
    firstOpen.exec(await readFile(new URL('../server/migrations/001-initial.sql', import.meta.url), 'utf8'));
    firstOpen.pragma('user_version = 1');
    const folderId = firstOpen.prepare('INSERT INTO folders (name) VALUES (?)')
      .run('Kiểm thử nội bộ').lastInsertRowid;
    const insertProfile = firstOpen.prepare(
      'INSERT INTO profiles (folder_id, name, status) VALUES (?, ?, ?)',
    );
    const profileId = insertProfile.run(folderId, profile, 'RUNNING').lastInsertRowid;
    insertProfile.run(folderId, 'Hồ sơ chờ', 'READY');
    assert.throws(() => insertProfile.run(folderId + 1, 'Folder absent', 'READY'), {
      code: 'SQLITE_CONSTRAINT_FOREIGNKEY',
    });

    const runId = firstOpen.prepare('INSERT INTO runs (profile_id, script, status) VALUES (?, ?, ?)')
      .run(profileId, script, 'RUNNING').lastInsertRowid;
    const insertLog = firstOpen.prepare(
      'INSERT INTO logs (run_id, timestamp, status, message) VALUES (?, ?, ?, ?)',
    );
    latestId = insertLog.run(runId, timestamp, 'INFO', 'Đã mở phiên kiểm thử').lastInsertRowid;
    insertLog.run(runId, '2026-12-11T00:59:00.000Z', 'INFO', 'Đã xếp lịch');
  } finally {
    firstOpen.close();
  }

  db = openDatabase(filename);
  server = createApp({ db }).listen(0, '127.0.0.1');
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;

  const health = await fetch(`${origin}/api/health`);
  assert.equal(health.status, 200);
  assert.deepEqual(await health.json(), { status: 'ok', database: 'ok', schemaVersion: 4 });

  const overview = await fetch(`${origin}/api/overview`);
  assert.equal(overview.status, 200);
  const { counts, profileStatuses, recentLogs } = await overview.json();
  assert.deepEqual(counts, { folders: 1, profiles: 2, templates: 0, mediaFolders: 0, schedules: 0, logs: 2 });
  assert.deepEqual(profileStatuses, { READY: 1, RUNNING: 1, PAUSED: 0, ERROR: 0 });
  assert.equal(recentLogs.length, 2);
  assert.deepEqual(recentLogs[0], {
    id: latestId, timestamp, profile, script, status: 'INFO', message: 'Đã mở phiên kiểm thử',
  });

  const missing = await fetch(`${origin}/api/missing`);
  assert.equal(missing.status, 404);
  assert.match(missing.headers.get('content-type'), /^application\/json\b/);
  await missing.json();

  const hostileStatus = await new Promise((resolve, reject) => {
    get(`${origin}/api/overview`, { headers: { host: 'untrusted.invalid' } }, (response) => {
      response.resume();
      resolve(response.statusCode);
    }).on('error', reject);
  });
  assert.equal(hostileStatus, 403);
});
