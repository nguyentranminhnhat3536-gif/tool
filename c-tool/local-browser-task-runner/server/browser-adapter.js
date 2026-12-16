import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { chromium, errors } from 'playwright';

export class BrowserSessionError extends Error {
  constructor(code, message, options) {
    super(message, options);
    this.code = code;
  }
}

function parseProxy(value) {
  if (!value) return undefined;

  const url = URL.parse(value);
  if (!url?.hostname || !['http:', 'https:', 'socks5:'].includes(url.protocol)
      || (url.pathname && url.pathname !== '/') || url.search || url.hash) {
    throw new BrowserSessionError('PROXY_INVALID', 'Use an HTTP, HTTPS, or SOCKS5 proxy URL.');
  }
  if (url.protocol === 'socks5:' && (url.username || url.password)) {
    throw new BrowserSessionError('SOCKS5_AUTH_UNSUPPORTED', 'Chromium SOCKS5 proxies require a proxy without authentication.');
  }

  try {
    return {
      server: `${url.protocol}//${url.host}`,
      ...(url.username && { username: decodeURIComponent(url.username) }),
      ...(url.password && { password: decodeURIComponent(url.password) }),
    };
  } catch {
    throw new BrowserSessionError('PROXY_INVALID', 'Proxy credentials contain invalid URL encoding.');
  }
}

function parseEndpoint(value) {
  const url = typeof value === 'string' && URL.parse(value);
  if (!url?.hostname || !['ws:', 'wss:'].includes(url.protocol) || url.username || url.password || url.hash) {
    throw new BrowserSessionError('CDP_ENDPOINT_INVALID', 'Use a ws:// or wss:// CDP endpoint without embedded credentials.');
  }
  return url.href;
}

async function getPage(context, timeout) {
  const current = context.pages().find((page) => !page.isClosed());
  if (current) return current;

  let timer;
  const deadline = new Promise((_resolve, reject) => {
    timer = setTimeout(() => reject(new BrowserSessionError('BROWSER_OPEN_TIMEOUT', 'Chromium did not provide a page in time.')), timeout);
  });
  try {
    return await Promise.race([context.newPage(), deadline]);
  } finally {
    clearTimeout(timer);
  }
}

function createSession(mode, context, page, resource) {
  const closeEvent = mode === 'CDP' ? 'disconnected' : 'close';
  let ended = false;
  let closing;
  const { promise: closed, resolve: resolveClosed } = Promise.withResolvers();
  const finish = () => {
    if (ended) return;
    ended = true;
    resource.off(closeEvent, finish);
    resolveClosed();
  };
  resource.once(closeEvent, finish);
  if (context.browser()?.isConnected() === false) finish();

  return {
    mode,
    context,
    get page() {
      return page.isClosed() ? context.pages().find((candidate) => !candidate.isClosed()) : page;
    },
    closed,
    get isClosed() { return ended; },
    async close() {
      if (closing) return closing;
      if (ended) return;
      closing = resource.close().then(finish).catch((cause) => {
        closing = undefined;
        throw new BrowserSessionError('BROWSER_CLOSE_FAILED', 'Chromium session could not be closed.', { cause });
      });
      return closing;
    },
  };
}

export class BrowserAdapter {
  constructor({ profilesDirectory, headless = false, timeout = 15_000, browserType = chromium }) {
    this.profilesDirectory = resolve(profilesDirectory);
    this.headless = headless;
    this.timeout = timeout;
    this.browserType = browserType;
  }

  async open(profile) {
    if (!Number.isSafeInteger(profile.id) || profile.id < 1) {
      throw new BrowserSessionError('PROFILE_ID_INVALID', 'The profile ID must be a positive integer.');
    }
    const mode = profile.browserMode;
    if (mode !== 'LOCAL' && mode !== 'CDP') {
      throw new BrowserSessionError('BROWSER_MODE_INVALID', 'Choose local Chromium or CDP.');
    }

    let resource;
    try {
      let context;
      if (mode === 'CDP') {
        resource = await this.browserType.connectOverCDP(parseEndpoint(profile.endpoint), {
          timeout: this.timeout,
          noDefaults: true,
        });
        [context] = resource.contexts();
        if (!context) throw new BrowserSessionError('CDP_CONTEXT_MISSING', 'The CDP browser has no existing context.');
      } else {
        const proxy = parseProxy(profile.proxy);
        const directory = resolve(this.profilesDirectory, String(profile.id));
        await mkdir(directory, { recursive: true, mode: 0o700 });
        context = await this.browserType.launchPersistentContext(directory, {
          headless: this.headless,
          timeout: this.timeout,
          ...(proxy && { proxy }),
          handleSIGINT: false,
          handleSIGTERM: false,
        });
        resource = context;
      }

      const page = await getPage(context, this.timeout);
      const session = createSession(mode, context, page, resource);
      if (session.isClosed) throw new BrowserSessionError('BROWSER_DISCONNECTED', 'Chromium closed while opening the session.');
      return session;
    } catch (cause) {
      // For CDP the resource is the connection. Closing it leaves the external browser and its tabs open.
      if (resource) await resource.close().catch(() => {});
      if (cause instanceof BrowserSessionError) throw cause;
      if (cause instanceof errors.TimeoutError) {
        throw new BrowserSessionError('BROWSER_OPEN_TIMEOUT', 'Chromium did not open in time.', { cause });
      }
      throw new BrowserSessionError('BROWSER_OPEN_FAILED', 'Chromium session could not be opened.', { cause });
    }
  }
}
