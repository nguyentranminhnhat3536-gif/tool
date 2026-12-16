/**
 * Marketing Suite Companion — net-hook.js (chạy ở MAIN world, document_start)
 *
 * Hai nhiệm vụ trong MAIN world (nơi thực sự thấy request fetch/XHR của trang):
 *  1) Facebook GraphQL learner: học {friendlyName → {docId, variables}} và đọc
 *     fb_dtsg / lsd / jazoest / c_user để gọi lại phân trang chuẩn xác.
 *  2) Record Mode: ghi nhận request fetch/XHR thực tế trên Facebook/TikTok/Zalo
 *     khi người dùng bấm "Bắt đầu ghi" (sửa lỗi bản cũ đặt hook ở isolated world).
 *
 * KHÔNG tự gửi request nào khi chưa được yêu cầu.
 */
(() => {
  if (window.__rvNetHook) return;
  window.__rvNetHook = true;

  const GRAPHQL_PATH = "/api/graphql/";
  const isGraphqlUrl = (u) => typeof u === "string" && (u.includes("/api/graphql") || u.includes("/graphql"));
  const MAX_OPS = 120;
  const KEEP_RESPONSE = 40;
  const RECORD_LIMIT = 200;

  const isFacebook = () => location.hostname.includes("facebook.com");
  const nowIso = () => new Date().toISOString();
  const trunc = (s, n = 4000) => (typeof s === "string" && s.length > n ? `${s.slice(0, n)}…` : s);

  /* ------------------------- kho operation đã học ------------------------- */

  /** friendlyName → { docId, variables, at, count } */
  const ops = new Map();
  /** friendlyName → response JSON gần nhất (để lấy cursor/edges) */
  const responses = new Map();

  /* ---------------------------- kho ghi request --------------------------- */

  let recording = false;
  const records = [];

  function pushRecord(entry) {
    if (!recording) return;
    records.push(entry);
    if (records.length > RECORD_LIMIT) records.splice(0, records.length - RECORD_LIMIT);
  }

  function headersToObject(h) {
    const out = {};
    try {
      if (!h) return out;
      if (typeof h.forEach === "function" && !Array.isArray(h)) {
        h.forEach((v, k) => {
          out[k] = v;
        });
        return out;
      }
      if (Array.isArray(h)) {
        for (const [k, v] of h) out[k] = v;
        return out;
      }
      for (const [k, v] of Object.entries(h)) out[k] = v;
    } catch {
      /* ignore */
    }
    return out;
  }

  function serializeBodyPreview(body) {
    if (body == null) return null;
    if (typeof body === "string") return trunc(body, 4000);
    if (body instanceof URLSearchParams) return trunc(body.toString(), 4000);
    if (typeof FormData !== "undefined" && body instanceof FormData) {
      const p = new URLSearchParams();
      for (const [k, v] of body.entries()) {
        if (typeof v === "string") p.append(k, v);
      }
      const s = p.toString();
      return s ? trunc(s, 4000) : "[FormData]";
    }
    if (typeof Blob !== "undefined" && body instanceof Blob) return "[Blob]";
    try {
      return trunc(JSON.stringify(body), 4000);
    } catch {
      return "[non-serialisable body]";
    }
  }

  function rememberOp({ friendlyName, docId, variables }) {
    if (!friendlyName || !docId) return;
    if (!/^\d{10,32}$/.test(String(docId))) return;
    const prev = ops.get(friendlyName);
    ops.set(friendlyName, {
      docId: String(docId),
      variables: variables || prev?.variables || null,
      at: Date.now(),
      count: (prev?.count || 0) + 1,
    });
    while (ops.size > MAX_OPS) ops.delete(ops.keys().next().value);
  }

  /** Tách friendlyName / docId / variables từ body của request GraphQL. */
  function parseGraphQLBody(body) {
    if (!body) return null;
    let text = "";
    if (typeof body === "string") text = body;
    else if (body instanceof URLSearchParams) text = body.toString();
    else if (typeof FormData !== "undefined" && body instanceof FormData) {
      const p = new URLSearchParams();
      for (const [k, v] of body.entries()) if (typeof v === "string") p.append(k, v);
      text = p.toString();
    } else return null;

    if (!text.includes("doc_id") && !text.includes("fb_api_req_friendly_name")) return null;

    let params;
    try {
      params = new URLSearchParams(text);
    } catch {
      return null;
    }
    const friendlyName = params.get("fb_api_req_friendly_name") || "";
    const docId = params.get("doc_id") || "";
    let variables = null;
    const rawVars = params.get("variables");
    if (rawVars) {
      try {
        variables = JSON.parse(rawVars);
      } catch {
        variables = null;
      }
    }
    if (!friendlyName && !docId) return null;
    return { friendlyName, docId, variables };
  }

  /* ------------------------------ token trang ----------------------------- */

  function pageTokens() {
    const out = { dtsg: null, lsd: null, userId: null, jazoest: null };
    if (!isFacebook()) return out;

    try {
      if (typeof window.require === "function") {
        const d = window.require("DTSGInitialData");
        if (d?.token) out.dtsg = d.token;
        else if (d?.initialToken) out.dtsg = d.initialToken;
        const l = window.require("LSD");
        if (l?.token) out.lsd = l.token;
        const u = window.require("CurrentUserInitialData");
        if (u?.USER_ID) out.userId = u.USER_ID;
        const s = window.require("SiteData");
        if (!out.dtsg && s?.serverRequestConfig?.dtsg) out.dtsg = s.serverRequestConfig.dtsg;
      }
    } catch {
      /* bỏ qua */
    }

    if (!out.dtsg) {
      const el = document.querySelector('input[name="fb_dtsg"]');
      if (el?.value) out.dtsg = el.value;
    }
    if (!out.lsd) {
      const el = document.querySelector('input[name="lsd"]');
      if (el?.value) out.lsd = el.value;
    }

    if (!out.dtsg || !out.lsd) {
      const scripts = document.querySelectorAll("script:not([src])");
      for (const s of scripts) {
        const t = s.textContent || "";
        if (!out.dtsg) {
          const m = t.match(/"DTSGInitialData",\[\],\{"token":"([^"]+)"/);
          if (m) out.dtsg = m[1];
          else {
            const m2 = t.match(/"DTSGInitData",\[\],\{"token":"([^"]+)"/);
            if (m2) out.dtsg = m2[1];
          }
        }
        if (!out.lsd) {
          const m = t.match(/"LSD",\[\],\{"token":"([^"]+)"/);
          if (m) out.lsd = m[1];
        }
        if (out.dtsg && out.lsd) break;
      }
    }

    if (!out.userId) {
      const m = document.cookie.match(/(?:^|;\s*)c_user=(\d+)/);
      if (m) out.userId = m[1];
    }

    if (out.dtsg) {
      let sum = 0;
      for (let i = 0; i < out.dtsg.length; i++) sum += out.dtsg.charCodeAt(i);
      out.jazoest = `2${sum}`;
    }
    return out;
  }

  /* -------------------------------- gọi API ------------------------------- */

  const origFetch = window.fetch;

  async function callGraphQL({ friendlyName, docId, variables, timeoutMs = 25000 }) {
    const known = friendlyName ? ops.get(friendlyName) : null;
    const useDocId = docId || known?.docId;
    if (!useDocId) {
      return { ok: false, error: `chưa học được doc_id cho ${friendlyName || "?"}` };
    }
    const tokens = pageTokens();
    if (!tokens.dtsg) return { ok: false, error: "không lấy được fb_dtsg (chưa đăng nhập?)" };

    const vars = variables ?? known?.variables ?? null;
    if (!vars) return { ok: false, error: "chưa có variables mẫu cho operation này" };

    const body = new URLSearchParams();
    body.set("av", tokens.userId || "0");
    body.set("__user", tokens.userId || "0");
    body.set("__a", "1");
    body.set("__req", "1");
    body.set("__hs", "0");
    body.set("dpr", "1");
    body.set("__ccg", "EXCELLENT");
    if (tokens.lsd) body.set("lsd", tokens.lsd);
    body.set("fb_dtsg", tokens.dtsg);
    if (tokens.jazoest) body.set("jazoest", tokens.jazoest);
    body.set("doc_id", String(useDocId));
    body.set("variables", JSON.stringify(vars));
    body.set("server_timestamps", "true");
    body.set("fb_api_caller_class", "RelayModern");
    if (friendlyName) body.set("fb_api_req_friendly_name", friendlyName);

    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const res = await origFetch.call(window, GRAPHQL_PATH, {
        method: "POST",
        credentials: "include",
        headers: {
          "content-type": "application/x-www-form-urlencoded",
          "x-fb-friendly-name": friendlyName || "",
          "x-asbd-id": "129477",
        },
        body: body.toString(),
        signal: controller.signal,
      });
      const text = await res.text();
      let json = null;
      try {
        json = JSON.parse(text);
      } catch {
        try {
          json = JSON.parse(text.split("\n")[0]);
        } catch {
          json = null;
        }
      }
      if (!res.ok) return { ok: false, status: res.status, error: `HTTP ${res.status}`, raw: text.slice(0, 400) };
      if (json?.errors?.length) {
        return { ok: false, errors: json.errors.map((e) => e?.message || String(e)), data: json.data ?? null };
      }
      return { ok: true, status: res.status, data: json?.data ?? json, friendlyName, docId: useDocId };
    } catch (err) {
      return { ok: false, error: err.name === "AbortError" ? `timeout ${timeoutMs}ms` : err.message };
    } finally {
      clearTimeout(timer);
    }
  }

  /* ------------------------------ hook fetch ------------------------------ */

  window.fetch = async function (input, init = {}) {
    const req = input instanceof Request ? input : null;
    const url = typeof input === "string" ? input : req ? req.url : String(input);
    const isGql = isFacebook() && isGraphqlUrl(url);
    const body = init?.body;
    const method = String(init?.method || req?.method || "GET").toUpperCase();
    const started = recording ? performance.now() : 0;
    const reqHeaders = recording ? headersToObject(init?.headers || req?.headers) : null;
    const reqBody = recording ? serializeBodyPreview(body) : null;

    const response = await origFetch.apply(this, arguments);

    if (isGql && method === "POST" && body) {
      try {
        const parsed = parseGraphQLBody(body);
        if (parsed) {
          rememberOp(parsed);
          if (parsed.friendlyName) {
            response
              .clone()
              .text()
              .then((t) => {
                try {
                  const j = JSON.parse(t.split("\n")[0]);
                  responses.set(parsed.friendlyName, { at: Date.now(), data: j?.data ?? j });
                  while (responses.size > KEEP_RESPONSE) responses.delete(responses.keys().next().value);
                } catch {
                  /* bỏ qua */
                }
              })
              .catch(() => {});
          }
        }
      } catch {
        /* không phải body đọc được */
      }
    }

    if (recording) {
      response
        .clone()
        .text()
        .then((t) => {
          pushRecord({
            at: nowIso(),
            kind: "fetch",
            method,
            url,
            requestHeaders: reqHeaders || {},
            requestBody: reqBody,
            status: response.status,
            responseType: response.headers.get("content-type") || "",
            responseBody: trunc(t),
            durationMs: Math.round(performance.now() - started),
          });
        })
        .catch(() => {
          pushRecord({
            at: nowIso(),
            kind: "fetch",
            method,
            url,
            requestHeaders: reqHeaders || {},
            requestBody: reqBody,
            status: response.status,
            responseType: response.headers.get("content-type") || "",
            responseBody: "",
            durationMs: Math.round(performance.now() - started),
          });
        });
    }

    return response;
  };

  /* ------------------------------- hook XHR ------------------------------- */

  const OrigOpen = XMLHttpRequest.prototype.open;
  const OrigSend = XMLHttpRequest.prototype.send;
  const OrigSetHeader = XMLHttpRequest.prototype.setRequestHeader;

  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    this.__rvMeta = {
      method: String(method || "GET").toUpperCase(),
      url: String(url),
      headers: {},
    };
    return OrigOpen.call(this, method, url, ...rest);
  };
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    if (this.__rvMeta) this.__rvMeta.headers[name] = value;
    return OrigSetHeader.call(this, name, value);
  };
  XMLHttpRequest.prototype.send = function (body) {
    const meta = this.__rvMeta;
    if (meta && isFacebook() && isGraphqlUrl(meta.url) && meta.method === "POST") {
      try {
        const parsed = parseGraphQLBody(body);
        if (parsed) {
          if (!parsed.friendlyName && meta.headers["x-fb-friendly-name"]) {
            parsed.friendlyName = meta.headers["x-fb-friendly-name"];
          }
          rememberOp(parsed);
          if (parsed.friendlyName) {
            const fnName = parsed.friendlyName;
            this.addEventListener("load", () => {
              try {
                const t = typeof this.responseText === "string" ? this.responseText : "";
                if (!t) return;
                const cleaned = t.replace(/^for\s*\(;;\);\s*/, "");
                const j = JSON.parse(cleaned.split("\n")[0]);
                responses.set(fnName, { at: Date.now(), data: j?.data ?? j });
                while (responses.size > KEEP_RESPONSE) responses.delete(responses.keys().next().value);
              } catch {
                /* bỏ qua */
              }
            });
          }
        }
      } catch {
        /* bỏ qua */
      }
    }
    if (meta && recording) {
      const started = performance.now();
      const bodyPreview = serializeBodyPreview(body);
      this.addEventListener("loadend", () => {
        pushRecord({
          at: nowIso(),
          kind: "xhr",
          method: meta.method,
          url: meta.url,
          requestHeaders: meta.headers,
          requestBody: bodyPreview,
          status: this.status,
          responseType: this.getResponseHeader("content-type") || "",
          responseBody: trunc(typeof this.responseText === "string" ? this.responseText : ""),
          durationMs: Math.round(performance.now() - started),
        });
      });
    }
    return OrigSend.call(this, body);
  };

  /* ----------------------------- kênh postMessage ------------------------- */

  const CHANNEL = "__rvRelay";

  function reply(id, payload) {
    window.postMessage({ __rvChannel: CHANNEL, id, ...payload }, window.location.origin);
  }

  window.addEventListener("message", async (e) => {
    if (e.source !== window) return;
    const msg = e.data;
    if (!msg || msg.__rvChannel !== CHANNEL || msg.from !== "isolated") return;

    try {
      switch (msg.cmd) {
        case "PING":
          return reply(msg.id, { ok: true, result: { ready: true, learned: ops.size, recording } });
        case "TOKENS":
          return reply(msg.id, { ok: true, result: pageTokens() });
        case "OPS": {
          const list = [...ops.entries()].map(([name, v]) => ({
            friendlyName: name,
            docId: v.docId,
            at: v.at,
            count: v.count,
            variables: v.variables,
          }));
          return reply(msg.id, { ok: true, result: list });
        }
        case "CALL":
          return reply(msg.id, { ok: true, result: await callGraphQL(msg.args || {}) });
        case "LAST_RESPONSE": {
          const r = responses.get(msg.args?.friendlyName);
          return reply(msg.id, { ok: true, result: r || null });
        }
        case "RECORD_START":
          recording = true;
          return reply(msg.id, { ok: true, result: { recording: true, count: records.length } });
        case "RECORD_STOP":
          recording = false;
          return reply(msg.id, { ok: true, result: { recording: false, count: records.length } });
        case "RECORD_GET":
          return reply(msg.id, { ok: true, result: { recording, records: [...records] } });
        case "RECORD_CLEAR":
          records.length = 0;
          return reply(msg.id, { ok: true, result: { recording, count: 0 } });
        default:
          return reply(msg.id, { ok: false, error: `net-hook: lệnh lạ ${msg.cmd}` });
      }
    } catch (err) {
      reply(msg.id, { ok: false, error: err.message });
    }
  });

  try {
    document.documentElement.setAttribute("data-rv-net-hook", "1");
  } catch {
    /* document_start có thể chưa có <html> */
  }
})();
