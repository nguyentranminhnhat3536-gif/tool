import assert from 'node:assert/strict';
import { once } from 'node:events';
import test from 'node:test';
import express from 'express';
import { openDatabase } from '../server/db.js';
import { LiveLogs } from '../server/live-logs.js';

async function connect(url, lastId) {
  const abort = new AbortController();
  const signal = AbortSignal.any([abort.signal, AbortSignal.timeout(10_000)]);
  const headers = lastId === undefined ? undefined : { 'Last-Event-ID': String(lastId) };
  const response = await fetch(url, { headers, signal });
  assert.equal(response.status, 200);
  assert.match(response.headers.get('content-type'), /^text\/event-stream/);
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffer = '';

  return {
    close: () => abort.abort(),
    async next() {
      for (;;) {
        const separator = buffer.indexOf('\n\n');
        if (separator === -1) {
          const { value, done } = await reader.read();
          assert.equal(done, false, 'Stream ended before the next event.');
          buffer += decoder.decode(value, { stream: true });
          continue;
        }
        const frame = buffer.slice(0, separator);
        buffer = buffer.slice(separator + 2);
        const event = /^event: (.+)$/m.exec(frame)?.[1];
        if (!event) continue;
        const id = Number(/^id: (.+)$/m.exec(frame)[1]);
        return { event, id, body: JSON.parse(/^data: (.+)$/m.exec(frame)[1]) };
      }
    },
  };
}

test('live log SSE streams persisted changes and resumes after the last event', { timeout: 15_000 }, async (t) => {
  const db = openDatabase(':memory:');
  const liveLogs = new LiveLogs(db);
  const app = express();
  app.get('/api/logs/stream', (request, response) => liveLogs.connect(request, response));
  const server = app.listen(0, '127.0.0.1');
  t.after(async () => {
    liveLogs.close();
    await new Promise((done) => server.close(done));
    db.close();
  });
  await once(server, 'listening');

  const url = `http://127.0.0.1:${server.address().port}/api/logs/stream`;
  const run = db.prepare('INSERT INTO runs (profile_name, script) VALUES (?, ?)').run('Profile thử', 'browseAndScroll');
  const write = db.prepare('INSERT INTO logs (run_id, status, message) VALUES (?, ?, ?)');
  const queuedId = write.run(run.lastInsertRowid, 'QUEUED', 'Đã xếp hàng').lastInsertRowid;
  const first = await connect(url);
  t.after(first.close);
  const snapshot = await first.next();
  assert.equal(snapshot.event, 'snapshot');
  assert.equal(snapshot.id, queuedId);
  assert.deepEqual(snapshot.body.logs.map(({ id }) => id), [queuedId]);

  const updated = write.run(run.lastInsertRowid, 'RUNNING', 'Đang chạy').lastInsertRowid;
  const change = await first.next();
  assert.equal(change.event, 'log');
  assert.equal(change.id, updated);
  assert.equal(change.body.profile, 'Profile thử');
  assert.equal(change.body.script, 'browseAndScroll');
  first.close();

  const finished = write.run(run.lastInsertRowid, 'SUCCEEDED', 'Đã hoàn thành').lastInsertRowid;
  const resumed = await connect(url, updated);
  t.after(resumed.close);
  const replay = await resumed.next();
  assert.deepEqual([replay.event, replay.id, replay.body.status], ['log', finished, 'SUCCEEDED']);
});
