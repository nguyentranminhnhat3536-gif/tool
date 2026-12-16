import assert from 'node:assert/strict';
import { once } from 'node:events';
import test from 'node:test';
import express from 'express';
import { chromium } from 'playwright';
import { selectors } from '../config/selectors.js';
import { QaPause, registerQaFixture, runQaBrowserTask } from '../server/qa-browser-task.js';
import { defaultScriptId, getScript, scriptCatalog } from '../server/script-registry.js';

test('registry exposes canonical IDs without executable functions in the catalog', () => {
  assert.ok(scriptCatalog.some(({ id }) => id === 'browseAndScroll'));
  assert.ok(scriptCatalog.some(({ id }) => id === 'formSubmitter'));
  assert.equal(scriptCatalog.some(({ id }) => id === 'qa-browser'), false);
  assert.ok(scriptCatalog.every((item) => Object.keys(item).join(',') === 'id,name,description'));
  assert.equal(getScript('qa-browser'), getScript(defaultScriptId));
  assert.throws(() => getScript('../formSubmitter'), { code: 'INVALID_QA_SCRIPT' });
});

test('trusted plugins scroll, submit a local form, pause on checkpoints and block other routes', { timeout: 30_000 }, async (t) => {
  const app = express();
  const requests = [];
  app.use((req, _res, next) => {
    requests.push({ path: req.path, method: req.method, length: req.get('Content-Length') });
    next();
  });
  registerQaFixture(app);
  const server = app.listen(0, '127.0.0.1');
  let browser;
  t.after(async () => {
    try { await browser?.close(); } finally { await new Promise((resolve) => server.close(resolve)); }
  });
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  browser = await chromium.launch();

  async function openTask(script, options) {
    const context = await browser.newContext({ serviceWorkers: 'block' });
    const page = await context.newPage();
    const task = runQaBrowserTask({
      session: { context, page }, origin, script, profile: { id: 1, name: 'QA' },
      text: 'Dữ liệu kiểm thử\nBản tiếng Việt', mediaNames: ['fixture.png'],
      settings: { minDelay: 0, maxDelay: 0 }, signal: new AbortController().signal, ...options,
    });
    return { context, page, task };
  }

  const browse = await openTask('browseAndScroll');
  await browse.task;
  assert.equal(await browse.page.locator(selectors.qa.content).inputValue(), 'Dữ liệu kiểm thử\nBản tiếng Việt');
  assert.equal(await browse.page.locator(selectors.qa.media).inputValue(), 'fixture.png');
  assert.ok(await browse.page.evaluate(() => window.scrollY > 0));
  await assert.rejects(browse.page.goto(`${origin}/outside-the-fixture`));
  await browse.context.close();

  const form = await openTask('formSubmitter');
  await form.task;
  assert.equal(form.page.url(), `${origin}/qa/submitted`);
  assert.match(await form.page.locator(selectors.qa.success).textContent(), /Đã gửi/);
  await form.context.close();
  const submissions = requests.filter(({ path }) => path === '/qa/submitted');
  assert.equal(submissions.length, 1);
  assert.equal(submissions[0].method, 'POST');
  assert.ok(!submissions[0].length || Number(submissions[0].length) === 0);

  const paused = await openTask('formSubmitter', { stopPath: '/qa/verify' });
  await assert.rejects(paused.task, QaPause);
  assert.equal(paused.page.url(), `${origin}/qa/verify`);
  await paused.context.close();
  assert.equal(requests.some(({ path }) => path === '/outside-the-fixture'), false);
});
