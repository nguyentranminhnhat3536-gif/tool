import { randomInt } from 'node:crypto';
import { setTimeout as delay } from 'node:timers/promises';
import { selectors } from '../config/selectors.js';
import { stopPaths } from '../config/stopUrls.js';
import { defaultScriptId, getScript } from './script-registry.js';

const graphemes = new Intl.Segmenter();
export const qaPath = '/qa';
const submittedPath = '/qa/submitted';
const fixturePaths = [qaPath, submittedPath];

export class QaPause extends Error {
  constructor(path) {
    super(`Phiên đã gặp điểm dừng ${path}.`);
  }
}

function sendsQaHtml(response, html) {
  response.set({
    'Cache-Control': 'no-store',
    'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
  }).type('html').send(html);
}

const stopLinks = stopPaths.map((path) => `<a href="${path}">${path}</a>`).join('');
const fixture = `<!doctype html>
<html lang="vi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Trang thử nghiệm QA</title>
<style>body{font:16px system-ui;max-width:40rem;margin:3rem auto;padding:0 1rem}label,textarea,a{display:block;margin:1rem 0}textarea{width:100%;box-sizing:border-box}footer{margin-top:115vh}</style>
</head><body><main><h1>Trang thử nghiệm QA</h1>
<form id="qa-form" action="${submittedPath}" method="post">
<label for="qa-content">Nội dung mẫu</label><textarea id="qa-content" rows="6"></textarea>
<label for="qa-media">Tên tệp media</label><textarea id="qa-media" rows="3"></textarea>
<button id="qa-submit" type="submit">Gửi biểu mẫu</button></form>
${stopLinks}
</main><footer>Cuối trang thử nghiệm</footer></body></html>`;

export function registerQaFixture(app) {
  app.get(qaPath, (_request, response) => sendsQaHtml(response, fixture));
  app.post(submittedPath, (_request, response) => sendsQaHtml(response,
    `<!doctype html><html lang="vi"><meta charset="utf-8"><title>Kết quả QA</title><h1 id="qa-success">Đã gửi biểu mẫu QA</h1>${stopLinks}</html>`));
  for (const path of stopPaths) {
    app.get(path, (_request, response) => sendsQaHtml(response,
      `<!doctype html><html lang="vi"><meta charset="utf-8"><title>Điểm dừng QA</title><h1>Điểm dừng QA</h1><p>${path}</p></html>`));
  }
}

function fixtureUrl(value, origin) {
  const url = URL.parse(value);
  return url?.origin === origin && !url.search && !url.hash && !url.username && !url.password ? url : null;
}

function documentState(value, origin) {
  const path = fixtureUrl(value, origin)?.pathname;
  if (stopPaths.includes(path)) return new QaPause(path);
  if (!fixturePaths.includes(path) && value !== 'about:blank') return new Error('Trang đã rời khỏi phạm vi kiểm thử.');
  return null;
}

async function humanType(page, selector, text, signal) {
  const input = page.locator(selector);
  await input.fill('');
  // Insert whole graphemes so accented characters and multiline samples survive paced input.
  const characters = Array.from(graphemes.segment(text), ({ segment }) => segment);
  for (let start = 0; start < characters.length; start += 12) {
    signal.throwIfAborted();
    await page.keyboard.insertText(characters.slice(start, start + 12).join(''));
    if (start + 12 < characters.length) await delay(15, undefined, { signal });
  }
}

async function humanScroll(page) {
  await page.mouse.move(100, 100);
  await page.mouse.wheel(0, randomInt(120, 401));
}

export async function runQaBrowserTask({ session, origin, stopPath, text, mediaNames, settings, signal, script = defaultScriptId, profile }) {
  const { run } = getScript(script);
  const startUrl = URL.parse(origin);
  if (!startUrl || startUrl.origin !== origin || startUrl.protocol !== 'http:' || startUrl.hostname !== '127.0.0.1') {
    throw new Error('Tác vụ QA yêu cầu địa chỉ loopback của ứng dụng.');
  }
  if (stopPath != null && !stopPaths.includes(stopPath)) throw new Error('Điểm dừng QA không hợp lệ.');
  const { context, page } = session;
  const pageStop = new AbortController();
  const stepSignal = AbortSignal.any([signal, pageStop.signal]);
  const inspect = (url) => {
    const stop = documentState(url, origin);
    if (stop && !pageStop.signal.aborted) pageStop.abort(stop);
  };
  const navigation = (frame) => {
    if (frame === page.mainFrame()) inspect(frame.url());
  };
  const requestGuard = (route) => {
    const request = route.request();
    const path = fixtureUrl(request.url(), origin)?.pathname;
    if (request.method() === 'GET' && (path === qaPath || stopPaths.includes(path))) return route.continue();
    if (request.method() === 'POST' && path === submittedPath && !request.postData()) return route.continue();
    return route.abort('blockedbyclient');
  };

  page.setDefaultTimeout(5000);
  page.on('framenavigated', navigation);
  const requireFixture = () => {
    inspect(page.url());
    stepSignal.throwIfAborted();
    if (!fixturePaths.includes(fixtureUrl(page.url(), origin)?.pathname)) throw new Error('Không tìm thấy trang kiểm thử.');
  };
  const step = async (action) => {
    requireFixture();
    const milliseconds = randomInt(settings.minDelay, settings.maxDelay + 1);
    if (milliseconds) await delay(milliseconds, undefined, { signal: stepSignal });
    requireFixture();
    await action();
    requireFixture();
  };

  try {
    await context.route('**/*', requestGuard);
    await context.routeWebSocket('**/*', (socket) => socket.close({ code: 1008 }));
    stepSignal.throwIfAborted();
    const response = await page.goto(`${origin}${qaPath}`, { waitUntil: 'domcontentloaded', timeout: 5000 });
    requireFixture();
    if (!response?.ok()) throw new Error('Trang kiểm thử không phản hồi thành công.');
    const helpers = Object.freeze({
      step,
      signal: stepSignal,
      humanType(target, selector, value) {
        requireFixture();
        if (target !== page) throw new Error('Trang thao tác không thuộc phiên kiểm thử.');
        return humanType(page, selector, value, stepSignal);
      },
      humanScroll(target) {
        requireFixture();
        if (target !== page) throw new Error('Trang thao tác không thuộc phiên kiểm thử.');
        return humanScroll(page);
      },
      async fillFixtureFields(taskConfig) {
        if (taskConfig.text) await step(() => humanType(page, selectors.qa.content, taskConfig.text, stepSignal));
        if (taskConfig.mediaNames.length) await step(() => page.locator(selectors.qa.media).fill(taskConfig.mediaNames.join('\n')));
      },
    });
    await run(page, Object.freeze({ id: profile?.id, name: profile?.name }), Object.freeze({
      text, mediaNames: Object.freeze([...mediaNames]), stopPath, settings: Object.freeze({ ...settings }),
    }), helpers);
    requireFixture();
    if (stopPath) await step(() => page.locator(selectors.qa.stopLink(stopPath)).click());
  } catch (error) {
    inspect(page.url());
    signal.throwIfAborted();
    pageStop.signal.throwIfAborted();
    throw error;
  } finally {
    page.off('framenavigated', navigation);
  }
}
