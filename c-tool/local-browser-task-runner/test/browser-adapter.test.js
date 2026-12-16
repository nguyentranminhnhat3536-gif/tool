import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { EventEmitter, once } from 'node:events';
import { existsSync } from 'node:fs';
import { mkdtemp, realpath, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { chromium } from 'playwright';
import { BrowserAdapter } from '../server/browser-adapter.js';
import { BrowserSessions } from '../server/browser-sessions.js';

const chromiumMissing = !existsSync(chromium.executablePath()) && 'Run npx playwright install chromium';

async function tempDirectory() {
  const base = await realpath(tmpdir());
  const directory = await mkdtemp(join(base, 'local-runner-chromium-'));
  return {
    directory,
    async remove() {
      assert.equal(dirname(await realpath(directory)), base);
      await rm(directory, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    },
  };
}

test('BrowserAdapter normalizes HTTP(S) and SOCKS5 proxies for local contexts', async (t) => {
  const temp = await tempDirectory();
  t.after(temp.remove);
  const launches = [];
  const page = { isClosed: () => false };
  const browserType = {
    async launchPersistentContext(directory, options) {
      launches.push({ directory, proxy: options.proxy });
      const context = Object.assign(new EventEmitter(), {
        pages: () => [page],
        browser: () => null,
        async close() { this.emit('close'); },
      });
      return context;
    },
  };
  const adapter = new BrowserAdapter({ profilesDirectory: temp.directory, browserType });

  await assert.rejects(adapter.open({ id: 1, browserMode: 'LOCAL', proxy: 'socks5://user:pass@127.0.0.1:1080' }), {
    code: 'SOCKS5_AUTH_UNSUPPORTED',
  });
  for (const [id, proxy] of ['http://127.0.0.1:3128', 'https://user:p%40ss@127.0.0.1:8443', 'socks5://127.0.0.1:1080'].entries()) {
    const session = await adapter.open({ id: id + 1, browserMode: 'LOCAL', proxy });
    assert.equal(session.page, page);
    await session.close();
    assert.equal(session.isClosed, true);
  }
  assert.deepEqual(launches, [
    { directory: join(temp.directory, '1'), proxy: { server: 'http://127.0.0.1:3128' } },
    { directory: join(temp.directory, '2'), proxy: { server: 'https://127.0.0.1:8443', username: 'user', password: 'p@ss' } },
    { directory: join(temp.directory, '3'), proxy: { server: 'socks5://127.0.0.1:1080' } },
  ]);
});

test('BrowserSessions isolates local Chromium profiles and releases sessions independently', { skip: chromiumMissing }, async (t) => {
  const temp = await tempDirectory();
  const adapter = new BrowserAdapter({ profilesDirectory: temp.directory, headless: true });
  const sessions = new BrowserSessions({ adapter });
  t.after(async () => {
    try { await sessions.closeAll(); } finally { await temp.remove(); }
  });

  const firstClosed = Promise.withResolvers();
  let closures = 0;
  const profile = { id: 1, browserMode: 'LOCAL' };
  const opening = sessions.open(profile, { onClose: firstClosed.resolve });
  assert.equal(sessions.has(1), true);
  await assert.rejects(sessions.open(profile), { code: 'SESSION_ALREADY_OPEN' });
  const first = await opening;
  const secondOpening = sessions.open({ id: 2, browserMode: 'LOCAL' }, { onClose: () => { closures += 1; } });
  const secondClosing = sessions.close(2);
  const second = await secondOpening;
  await secondClosing;
  assert.notEqual(first.context, second.context);
  assert.equal((await stat(join(temp.directory, '1'))).isDirectory(), true);
  assert.equal((await stat(join(temp.directory, '2'))).isDirectory(), true);
  assert.equal(first.page.isClosed(), false);
  assert.equal(second.isClosed, true);
  assert.equal(sessions.has(2), false);
  assert.equal(closures, 1);
  await first.context.close();
  await firstClosed.promise;
  assert.equal(sessions.has(1), false);
  await sessions.closeAll();
  await assert.rejects(sessions.open(profile), { code: 'SESSIONS_SHUTTING_DOWN' });
});

test('BrowserAdapter detaches from external CDP Chromium and preserves its existing tab', { skip: chromiumMissing }, async (t) => {
  const temp = await tempDirectory();
  const external = spawn(chromium.executablePath(), [
    '--headless', '--no-first-run', '--no-default-browser-check', '--disable-background-networking',
    '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0',
    `--user-data-dir=${join(temp.directory, 'external')}`, 'about:blank',
    ...(process.getuid?.() === 0 ? ['--no-sandbox'] : []),
  ], { stdio: ['ignore', 'ignore', 'pipe'], windowsHide: true });
  const exited = once(external, 'close').catch(() => {});
  const sessions = new BrowserSessions({
    adapter: new BrowserAdapter({ profilesDirectory: join(temp.directory, 'profiles') }),
  });
  t.after(async () => {
    try { await sessions.closeAll(); }
    finally {
      if (external.exitCode === null && external.signalCode === null) external.kill();
      await exited;
      await temp.remove();
    }
  });

  const { promise: ready, resolve: resolveReady, reject: rejectReady } = Promise.withResolvers();
  external.once('error', rejectReady);
  external.once('exit', (code) => rejectReady(new Error(`Fixture Chromium exited with code ${code}`)));
  let stderr = '';
  external.stderr.on('data', (data) => {
    stderr = (stderr + data).slice(-2_000);
    const endpoint = stderr.match(/DevTools listening on (ws:\/\/127\.0\.0\.1:\d+\/[^\s]+)/)?.[1];
    if (endpoint) resolveReady(endpoint);
  });
  const timer = setTimeout(() => rejectReady(new Error(`Fixture Chromium did not start: ${stderr}`)), 20_000);
  let endpoint;
  try { endpoint = await ready; } finally { clearTimeout(timer); }
  const tabsUrl = `http://${new URL(endpoint).host}/json/list`;
  const tabIds = async () => (await (await fetch(tabsUrl)).json()).filter(({ type }) => type === 'page').map(({ id }) => id);
  let before = await tabIds();
  const deadline = Date.now() + 3_000;
  while (!before.length && Date.now() < deadline) {
    await delay(50);
    before = await tabIds();
  }
  assert.equal(before.length, 1);

  const session = await sessions.open({ id: 3, browserMode: 'CDP', endpoint });
  assert.deepEqual(await tabIds(), before);
  assert.equal(session.page.url(), 'about:blank');
  await sessions.close(3);
  assert.equal(sessions.has(3), false);
  assert.deepEqual(await tabIds(), before);
});
