import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, rmdir } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { createApp } from '../server/app.js';
import { openDatabase } from '../server/db.js';
import { decodeProfileFile, encodeProfileFile } from '../server/profile-files.js';

test('profile files preserve text across supported formats and neutralize CSV formulas', async () => {
  const records = [{ name: 'Kiểm thử', username: 'qa-user', twoFactor: '001234', cookie: 'sample="a|b"\nnext=1' }];
  const columns = ['2FA', 'ProfileName', 'Cookie'];
  for (const format of ['txt', 'csv', 'xlsx']) {
    const { body } = await encodeProfileFile(format, records, columns);
    const [row] = await decodeProfileFile(format, body);
    assert.deepEqual(row, { row: 2, twoFactor: '001234', name: 'Kiểm thử', cookie: records[0].cookie });
  }
  const { body } = await encodeProfileFile('csv', [{ name: '=1+1' }], ['ProfileName']);
  assert.equal((await decodeProfileFile('csv', body))[0].name, "'=1+1");
  const [headerless] = await decodeProfileFile('txt', Buffer.from('profile-a|test-user|test-pass'));
  assert.equal(headerless.name, 'profile-a');
  assert.equal(headerless.password, 'test-pass');
  assert.equal((await decodeProfileFile('csv', Buffer.from('ProfileName;Username\nqa;tester')))[0].username, 'tester');
});

test('profile API groups records, encrypts secrets, imports atomically and tracks sessions', async (t) => {
  const directory = await mkdtemp(join(tmpdir(), 'browser-runner-profiles-'));
  const filename = join(directory, 'profiles.sqlite');
  const db = openDatabase(filename);
  const openSessions = new Map();
  const browserSessions = {
    has: (id) => openSessions.has(id),
    async open(profile, { onClose }) {
      assert.equal(profile.proxy, 'http://qa-proxy-user:qa-proxy-pass@127.0.0.1:8888');
      openSessions.set(profile.id, onClose);
    },
    async close(id) {
      const onClose = openSessions.get(id);
      openSessions.delete(id);
      onClose?.();
    },
  };
  const server = createApp({ db, browserSessions }).listen(0, '127.0.0.1');
  t.after(async () => {
    await new Promise((done) => server.close(done));
    db.close();
    for (const suffix of ['', '-shm', '-wal', '-journal', '.key']) {
      await rm(`${filename}${suffix}`, { force: true });
    }
    await rmdir(directory);
  });
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  const request = (path, options) => fetch(`${origin}/api${path}`, options);
  const jsonRequest = (method, path, body = {}) => request(path, {
    method,
    body: JSON.stringify(body),
    headers: { 'Content-Type': 'application/json' },
  });

  const newFolder = await jsonRequest('POST', '/folders', { name: 'Nhóm QA' });
  assert.equal(newFolder.status, 201);
  const { id: folderId } = await newFolder.json();
  const renamed = await jsonRequest('PATCH', `/folders/${folderId}`, { name: 'Nhóm trình duyệt' });
  assert.equal((await renamed.json()).name, 'Nhóm trình duyệt');

  const success = await jsonRequest('POST', '/profiles', {
    name: 'QA local',
    folderId,
    username: 'qa-user',
    password: 'qa-only-password-6681',
    twoFactor: '001234',
    cookie: 'qa-only-cookie-5571',
    proxy: 'http://qa-proxy-user:qa-proxy-pass@127.0.0.1:8888',
    browserMode: 'LOCAL',
  });
  assert.equal(success.status, 201);
  const profile = await success.json();
  const { id } = profile;
  assert.equal(profile.status, 'READY');
  assert.equal(profile.folderId, folderId);
  assert.equal(profile.hasPassword, true);
  assert.equal(profile.hasTwoFactor, true);
  assert.equal(profile.hasCookie, true);
  assert.equal(profile.proxy, 'http://127.0.0.1:8888');

  const columns = 'ProfileName,Password,2FA,Cookie,Proxy';
  const exportPath = `/profiles/export?format=xlsx&folderId=${folderId}&columns=${columns}`;
  const standard = await request(exportPath);
  assert.equal(standard.status, 200);
  const [standardRow] = await decodeProfileFile('xlsx', Buffer.from(await standard.arrayBuffer()));
  assert.equal(standardRow.password, '');
  assert.equal(standardRow.cookie, '');
  assert.equal(standardRow.proxy, 'http://127.0.0.1:8888');

  const sensitive = await request(`${exportPath}&includeSecrets=true`);
  const [fullRow] = await decodeProfileFile('xlsx', Buffer.from(await sensitive.arrayBuffer()));
  assert.equal(fullRow.twoFactor, '001234');
  assert.equal(fullRow.password, 'qa-only-password-6681');
  assert.equal(fullRow.cookie, 'qa-only-cookie-5571');
  assert.match(fullRow.proxy, /qa-proxy-pass/);
  assert.equal((await request(`${exportPath}&includeSecrets=true`, { headers: { 'Sec-Fetch-Site': 'cross-site' } })).status, 403);

  db.pragma('wal_checkpoint(TRUNCATE)');
  const stored = await readFile(filename);
  for (const secret of [fullRow.password, fullRow.cookie, 'qa-proxy-pass']) {
    assert.equal(stored.includes(secret), false);
  }

  const upload = (body) => request(`/profiles/import?format=txt&folderId=${folderId}`, {
    method: 'POST',
    body,
    headers: { 'Content-Type': 'application/octet-stream' },
  });
  const invalid = await upload('ProfileName|Proxy\nQA first|\nQA invalid|ftp://127.0.0.1:8080');
  assert.equal(invalid.status, 400);
  assert.equal((await (await request('/profiles')).json()).length, 1);
  const imported = await upload('ProfileName|Endpoint\nQA CDP|ws://127.0.0.1:9222/devtools/browser/test-only-id');
  assert.deepEqual(await imported.json(), { imported: 1 });
  const profiles = await (await request('/profiles')).json();
  const cdp = profiles.find((candidate) => candidate.name === 'QA CDP');
  assert.equal(cdp.browserMode, 'CDP');
  assert.equal(cdp.folderId, folderId);
  assert.doesNotMatch(JSON.stringify(cdp), /test-only-id/);

  const started = await jsonRequest('POST', `/profiles/${id}/open`);
  assert.equal(started.status, 200);
  assert.equal((await started.json()).status, 'RUNNING');
  const locked = await jsonRequest('PATCH', `/profiles/${id}`, { name: 'QA update' });
  assert.equal(locked.status, 409);
  const stopped = await jsonRequest('POST', `/profiles/${id}/close`);
  assert.equal((await stopped.json()).status, 'READY');
  const changed = await jsonRequest('PATCH', `/profiles/${id}`, { name: 'QA update', password: null });
  const updated = await changed.json();
  assert.equal(updated.name, 'QA update');
  assert.equal(updated.hasPassword, false);
  assert.equal(updated.hasCookie, true);

  await jsonRequest('PATCH', `/profiles/${id}`, { status: 'PAUSED' });
  const paused = await jsonRequest('POST', `/profiles/${id}/open`);
  assert.equal(paused.status, 409);
  assert.equal((await paused.json()).error, 'PROFILE_PAUSED');

  assert.equal((await request(`/folders/${folderId}`, { method: 'DELETE' })).status, 204);
  const unfiled = await (await request('/profiles')).json();
  assert.ok(unfiled.every((candidate) => candidate.folderId === null));
  assert.equal((await request(`/profiles/${id}`, { method: 'DELETE' })).status, 204);
});
