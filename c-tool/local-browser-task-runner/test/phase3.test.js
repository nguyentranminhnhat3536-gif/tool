import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { createApp } from '../server/app.js';
import { BrowserAdapter } from '../server/browser-adapter.js';
import { BrowserSessions } from '../server/browser-sessions.js';
import { createContentRepository } from '../server/content.js';
import { openDatabase } from '../server/db.js';
import { TaskRunner } from '../server/task-runner.js';

test('content and task APIs complete one Chromium job while pausing another', { timeout: 30_000 }, async (t) => {
  const tempRoot = resolve(tmpdir());
  const workspace = await mkdtemp(join(tempRoot, 'browser-runner-phase3-'));
  await writeFile(join(workspace, 'fixture.png'), Buffer.alloc(0));
  const db = openDatabase(':memory:');
  const server = createServer().listen(0, '127.0.0.1');
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  const browserSessions = new BrowserSessions({
    adapter: new BrowserAdapter({ profilesDirectory: join(workspace, 'browser'), headless: true }),
  });
  const runner = new TaskRunner({ db, browserSessions, origin, content: createContentRepository(db) });
  server.on('request', createApp({ db, taskRunner: runner, browserSessions }));
  t.after(async () => {
    await runner.shutdown();
    await new Promise((done) => server.close(done));
    db.close();
    assert.equal(dirname(workspace), tempRoot);
    await rm(workspace, { recursive: true, force: true, maxRetries: 3 });
  });

  async function request(path, { method = 'GET', body, status = 200 } = {}) {
    const response = await fetch(`${origin}/api${path}`, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const data = await response.json();
    assert.equal(response.status, status, JSON.stringify(data));
    return data;
  }

  const post = (path, body, status = 201) => request(path, { method: 'POST', body, status });
  const { id: templateId } = await post('/templates', { name: 'Mẫu QA', body: '{A|{B|C}}' });
  assert.match((await post('/templates/preview', { body: '{A|{B|C}}' }, 200)).text, /^[ABC]$/);
  const { id: mediaFolderId } = await post('/media-folders', { name: 'Tệp QA', path: workspace });
  assert.deepEqual((await post(`/media-folders/${mediaFolderId}/pick`, { count: 1 }, 200)).files, [{ name: 'fixture.png' }]);

  const { id: firstId } = await post('/profiles', { name: 'QA bình thường' });
  const { id: secondId } = await post('/profiles', { name: 'QA gặp checkpoint' });
  const settings = { concurrency: 2, minDelay: 150, maxDelay: 150 };
  const configured = await request('/tasks/settings', { method: 'PATCH', body: settings });
  assert.deepEqual(configured.settings, settings);
  assert.equal(db.prepare('SELECT concurrency FROM task_runner_settings WHERE id = 1').pluck().get(), 2);

  const first = await post('/tasks', { profileIds: [firstId], templateId, mediaFolderId, mediaCount: 1 }, 202);
  const second = await post('/tasks', { profileIds: [secondId], stopPath: '/qa/checkpoint' }, 202);

  let history;
  const deadline = Date.now() + 20_000;
  do {
    history = await request('/tasks');
    if (history.active === 0 && history.queued === 0) break;
    await delay(100);
  } while (Date.now() < deadline);

  const statuses = new Map(history.runs.map(({ id, status }) => [id, status]));
  assert.equal(statuses.get(first.runIds[0]), 'SUCCEEDED');
  assert.equal(statuses.get(second.runIds[0]), 'PAUSED');
  const profiles = await request('/profiles');
  assert.equal(profiles.find(({ id }) => id === firstId).status, 'READY');
  assert.equal(profiles.find(({ id }) => id === secondId).status, 'PAUSED');
  const overview = await request('/overview');
  assert.ok(overview.recentLogs.some(({ status }) => status === 'PAUSED'));

  const { id: thirdId } = await post('/profiles', { name: 'QA chờ chạy' });
  await request('/tasks/settings', { method: 'PATCH', body: { concurrency: 1, minDelay: 1500, maxDelay: 1500 } });
  const batch = await post('/tasks', { profileIds: [firstId, thirdId], mediaCount: null }, 202);
  const pending = await request('/tasks');
  assert.equal(pending.active, 1);
  assert.equal(pending.queued, 1);
  const forbidden = await post(`/profiles/${thirdId}/close`, {}, 409);
  assert.equal(forbidden.error, 'PROFILE_IN_QA_QUEUE');
  const stopped = await post('/tasks/stop', {}, 200);
  assert.equal(stopped.active, 0);
  assert.equal(stopped.queued, 0);
  assert.ok(batch.runIds.every((id) => stopped.runs.find((run) => run.id === id)?.status === 'STOPPED'));
});
