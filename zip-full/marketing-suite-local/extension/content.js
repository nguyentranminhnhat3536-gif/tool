/**
 * Marketing Suite Companion — content.js (ISOLATED world)
 *  - Chuyển tiếp lệnh Record Mode (START/STOP/GET/CLEAR_RECORDS) sang net-hook.js
 *    (MAIN world) qua postMessage để bắt ĐƯỢC request thật của trang web.
 *  - Chạy RUN_FETCH từ trong ngữ cảnh trang (credentials: include) khi Bridge yêu cầu.
 *  - Đọc PAGE_INFO cơ bản của trang hiện tại.
 */
(() => {
  if (window.__revidapiInstalled) return;
  window.__revidapiInstalled = true;

  const RELAY_CHANNEL = "__rvRelay";
  const trunc = (s, n = 4000) => (typeof s === "string" && s.length > n ? `${s.slice(0, n)}…` : s);

  let relaySeq = 0;
  const relayPending = new Map();

  window.addEventListener("message", (ev) => {
    if (ev.source !== window) return;
    const d = ev.data;
    if (!d || d.__rvChannel !== RELAY_CHANNEL) return;
    const p = relayPending.get(d.id);
    if (!p) return;
    relayPending.delete(d.id);
    clearTimeout(p.timer);
    if (d.ok) p.resolve(d.result);
    else p.reject(new Error(d.error || "relay lỗi"));
  });

  function relayMain(cmd, args = {}, timeoutMs = 6000) {
    return new Promise((resolve, reject) => {
      const id = `ct${Date.now().toString(36)}${(relaySeq += 1)}`;
      const timer = setTimeout(() => {
        relayPending.delete(id);
        reject(new Error(`net-hook chưa sẵn sàng (${cmd}) — tải lại trang rồi thử lại`));
      }, timeoutMs);
      relayPending.set(id, { resolve, reject, timer });
      window.postMessage(
        { __rvChannel: RELAY_CHANNEL, from: "isolated", id, cmd, args },
        location.origin
      );
    });
  }

  /* ----------------------------- page helpers ----------------------------- */

  function pageInfo() {
    const origin = location.origin;
    const out = { origin, href: location.href, title: document.title, platform: null, tokens: {} };
    const host = location.hostname;
    if (host.includes("facebook.com")) out.platform = "facebook";
    else if (host.includes("tiktok.com")) out.platform = "tiktok";
    else if (host.includes("zalo.me")) out.platform = "zalo";

    const dtsg = document.querySelector('input[name="fb_dtsg"]')?.value;
    if (dtsg) out.tokens.fb_dtsg = dtsg;
    const lsd = document.querySelector('input[name="lsd"]')?.value;
    if (lsd) out.tokens.lsd = lsd;
    const jazoest = document.querySelector('input[name="jazoest"]')?.value;
    if (jazoest) out.tokens.jazoest = jazoest;
    try {
      const scripts = [...document.querySelectorAll("script:not([src])")].map((s) => s.textContent || "");
      for (const text of scripts) {
        const m = text.match(/"DTSGInitialData",\[\],\{"token":"([^"]+)"/);
        if (m && !out.tokens.fb_dtsg) out.tokens.fb_dtsg = m[1];
        const l = text.match(/"LSD",\[\],\{"token":"([^"]+)"/);
        if (l && !out.tokens.lsd) out.tokens.lsd = l[1];
      }
    } catch {
      /* ignore */
    }
    return out;
  }

  async function runFetch({ url, method = "GET", headers = {}, body = null, timeoutMs = 30000 }) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    const started = performance.now();
    try {
      const resp = await window.fetch(url, {
        method,
        headers,
        body: body ?? undefined,
        credentials: "include",
        signal: controller.signal,
      });
      const text = await resp.text();
      const respHeaders = {};
      resp.headers.forEach((v, k) => {
        if (k.toLowerCase() !== "set-cookie") respHeaders[k] = v;
      });
      return {
        ok: resp.ok,
        status: resp.status,
        statusText: resp.statusText,
        headers: respHeaders,
        body: trunc(text, 200000),
        durationMs: Math.round(performance.now() - started),
      };
    } catch (err) {
      return {
        ok: false,
        error: err.name === "AbortError" ? `timeout ${timeoutMs}ms` : err.message,
        durationMs: Math.round(performance.now() - started),
      };
    } finally {
      clearTimeout(timer);
    }
  }

  /* ------------------------------- messaging ------------------------------ */

  const OWNED_MESSAGES = new Set([
    "START_RECORD",
    "STOP_RECORD",
    "GET_RECORDS",
    "CLEAR_RECORDS",
    "RUN_FETCH",
    "PAGE_INFO",
  ]);

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (!OWNED_MESSAGES.has(msg?.type)) return false;
    (async () => {
      try {
        switch (msg.type) {
          case "START_RECORD": {
            const r = await relayMain("RECORD_START");
            return sendResponse({ ok: true, recording: !!r.recording, count: r.count || 0 });
          }
          case "STOP_RECORD": {
            const r = await relayMain("RECORD_STOP");
            return sendResponse({ ok: true, recording: !!r.recording, count: r.count || 0 });
          }
          case "GET_RECORDS": {
            const r = await relayMain("RECORD_GET");
            return sendResponse({ ok: true, recording: !!r.recording, records: r.records || [] });
          }
          case "CLEAR_RECORDS": {
            await relayMain("RECORD_CLEAR");
            return sendResponse({ ok: true });
          }
          case "RUN_FETCH":
            return sendResponse({ ok: true, result: await runFetch(msg.request || {}) });
          case "PAGE_INFO":
            return sendResponse({ ok: true, info: pageInfo() });
          default:
            return false;
        }
      } catch (err) {
        sendResponse({ ok: false, error: err.message });
      }
    })();
    return true;
  });
})();
