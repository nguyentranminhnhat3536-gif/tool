/**
 * Marketing Suite Companion — background service worker.
 * Cầu nối 2 chiều giữa Chrome thật (FB/TikTok/Zalo) và Marketing Suite tại 127.0.0.1:3462.
 */

import {
  scanFeed,
  scanComments,
  harvestGroups,
  pushGroupsToSuite,
  bumpPost,
  capStatus,
  findScanTab,
} from "./scanner.js";

const DEFAULT_SETTINGS = {
  serverUrl: "http://127.0.0.1:3462",
  panelToken: "",
  filterPreset: "none",
  dedup: true,
  autoSyncOnNavigate: false,
  lastSyncAt: null,
  autoScan: {
    enabled: false,
    groups: [],
    keywords: [],
    filterPreset: "none",
    maxPosts: 30,
    scrollRounds: 3,
    requirePhone: false,
    everyMinutes: 30,
  },
  defaultBumpMessage: "ủng hộ bài viết ạ",
};

export const PLATFORMS = {
  facebook: {
    label: "Facebook",
    cookieDomain: ".facebook.com",
    hosts: ["facebook.com"],
    required: ["c_user", "xs"],
    loginUrl: "https://www.facebook.com/",
  },
  tiktok: {
    label: "TikTok",
    cookieDomain: ".tiktok.com",
    hosts: ["tiktok.com"],
    required: ["sessionid"],
    loginUrl: "https://www.tiktok.com/",
  },
  zalo: {
    label: "Zalo",
    cookieDomain: ".zalo.me",
    hosts: ["zalo.me"],
    required: ["zpsid"],
    loginUrl: "https://chat.zalo.me/",
  },
};

export function platformFromUrl(url) {
  try {
    const host = new URL(url).hostname.replace(/^www\./, "");
    for (const [key, p] of Object.entries(PLATFORMS)) {
      if (p.hosts.some((h) => host === h || host.endsWith(`.${h}`))) return key;
    }
  } catch {
    /* ignore */
  }
  return null;
}

let localDefaultsPromise = null;
async function getLocalDefaults() {
  if (!localDefaultsPromise) {
    localDefaultsPromise = fetch(chrome.runtime.getURL("local-config.json"))
      .then((r) => (r.ok ? r.json() : {}))
      .catch(() => ({}));
  }
  return localDefaultsPromise;
}

async function getSettings() {
  const [stored, localCfg] = await Promise.all([
    chrome.storage.local.get("settings"),
    getLocalDefaults(),
  ]);
  const cur = stored.settings || {};
  const merged = {
    ...DEFAULT_SETTINGS,
    ...(localCfg && typeof localCfg === "object" ? localCfg : {}),
    ...cur,
    autoScan: { ...DEFAULT_SETTINGS.autoScan, ...(cur.autoScan || {}) },
  };
  if (!merged.panelToken && localCfg?.panelToken) {
    merged.panelToken = localCfg.panelToken;
  }
  return merged;
}

async function setSettings(patch) {
  const current = await getSettings();
  const next = {
    ...current,
    ...patch,
    autoScan: patch.autoScan ? { ...current.autoScan, ...patch.autoScan } : current.autoScan,
  };
  await chrome.storage.local.set({ settings: next });
  return next;
}

async function api(method, path, body) {
  const { serverUrl, panelToken } = await getSettings();
  const headers = {};
  if (body) headers["content-type"] = "application/json";
  if (panelToken && String(panelToken).trim()) headers["x-panel-token"] = String(panelToken).trim();
  const res = await fetch(`${serverUrl}${path}`, {
    method,
    headers: Object.keys(headers).length ? headers : undefined,
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let data;
  try {
    data = text ? JSON.parse(text) : {};
  } catch {
    data = { raw: text };
  }
  if (res.status === 401) {
    throw new Error("Thiếu hoặc sai Panel Token — mở Cài đặt extension để dán token từ Marketing Suite.");
  }
  if (!res.ok) throw new Error(data.error || `Marketing Suite HTTP ${res.status}`);
  return data;
}

async function cookiesFor(platform) {
  const p = PLATFORMS[platform];
  const cookies = await chrome.cookies.getAll({ domain: p.cookieDomain });
  const map = {};
  for (const c of cookies) {
    if (!c.name) continue;
    if (map[c.name] !== undefined && c.domain !== p.cookieDomain) continue;
    map[c.name] = c.value;
  }
  return map;
}

function missingRequired(platform, cookies) {
  return PLATFORMS[platform].required.filter((name) => cookies[name] === undefined);
}

async function syncPlatform(platform, { label, mode = "create", accountId } = {}) {
  const cookies = await cookiesFor(platform);
  if (!Object.keys(cookies).length) {
    throw new Error(`Chưa có cookie ${PLATFORMS[platform].label}. Hãy đăng nhập trước.`);
  }
  const missing = missingRequired(platform, cookies);
  const result = await api("POST", "/api/ext/sync", {
    platform,
    label,
    cookies,
    userAgent: navigator.userAgent,
    mode,
    accountId,
    missing,
  });
  await setSettings({ lastSyncAt: new Date().toISOString() });
  return { ...result, missing, cookieCount: Object.keys(cookies).length, platform };
}

async function activeTab() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return tab || null;
}

async function sendToTab(tabId, message, file = "content.js") {
  try {
    const reply = await chrome.tabs.sendMessage(tabId, message);
    if (reply !== undefined) return reply;
    throw new Error("no reply");
  } catch {
    const files = file === "scan.js" ? ["fb-parse.js", "scan.js"] : [file];
    await chrome.scripting.executeScript({ target: { tabId }, files });
    return chrome.tabs.sendMessage(tabId, message);
  }
}

/* --------------------------- Messenger tab (DM) --------------------------- */

const MESSENGER_ROOT = "https://www.facebook.com/messages/";

function waitTabComplete(tabId, timeoutMs = 45000) {
  return new Promise((resolve) => {
    let done = false;
    const finish = (tab) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      chrome.tabs.onUpdated.removeListener(onUpd);
      resolve(tab);
    };
    const onUpd = (id, info, tab) => {
      if (id === tabId && info.status === "complete") finish(tab);
    };
    const timer = setTimeout(() => finish(null), timeoutMs);
    chrome.tabs.onUpdated.addListener(onUpd);
    chrome.tabs
      .get(tabId)
      .then((tab) => {
        if (tab?.status === "complete") finish(tab);
      })
      .catch(() => finish(null));
  });
}

/** Chỉ trả tab khớp chính xác `key` — tuyệt đối không đoán bừa khi gửi DM. */
function findMessengerTab(key) {
  return chrome.tabs.query({ url: "https://*.facebook.com/messages*" }).then((tabs) => {
    if (!key) return null;
    return tabs.find((t) => String(t.url || "").includes(key) || String(t.title || "").includes(key)) || null;
  });
}

/** Chỉ dùng để kiểm tra trạng thái DM_STATUS (không gửi tin). */
function findAnyMessengerTab() {
  return chrome.tabs.query({ url: "https://*.facebook.com/messages*" }).then((tabs) => tabs[0] || null);
}

async function ensureMessengerTab({ tabId, userId, threadId } = {}) {
  const target = threadId || userId;
  if (tabId) {
    const tab = await chrome.tabs.get(tabId);
    const url = String(tab?.url || "");
    if (/facebook\.com\/messages/.test(url)) return tab;
    if (!target) throw new Error("thiếu người nhận nên không mở được hội thoại Messenger");
    const to = `${MESSENGER_ROOT}t/${encodeURIComponent(target)}`;
    await chrome.tabs.update(tabId, { url: to });
    await waitTabComplete(tabId);
    return chrome.tabs.get(tabId);
  }

  if (!target) throw new Error("thiếu người nhận nên không mở được hội thoại Messenger");

  const existing = await findMessengerTab(String(target));
  if (existing) return existing;

  const tab = await chrome.tabs.create({
    url: `${MESSENGER_ROOT}t/${encodeURIComponent(target)}`,
    active: false,
  });
  await waitTabComplete(tab.id);
  return chrome.tabs.get(tab.id);
}

/* --------------------------- browser bridge loop -------------------------- */

const TASK_PLATFORM_MATCH = (task) => platformFromUrl(task.request?.url || "");

async function tabsForPlatform(platform) {
  const tabs = await chrome.tabs.query({});
  const p = PLATFORMS[platform];
  const hosts = p?.hosts || [];
  return tabs.filter((t) => {
    try {
      const host = new URL(t.url).hostname.replace(/^www\./, "");
      return hosts.some((h) => host === h || host.endsWith(`.${h}`));
    } catch {
      return false;
    }
  });
}

async function runScanTask(task) {
  let result;
  try {
    const { serverUrl, panelToken, filterPreset, dedup } = await getSettings();
    const o = task.options || {};
    if (task.action === "feed") {
      result = await scanFeed({
        serverUrl,
        panelToken,
        filterPreset: o.filterPreset || filterPreset || "none",
        dedup: o.dedup !== undefined ? !!o.dedup : dedup !== false,
        ...o,
      });
    } else if (task.action === "comments") {
      result = await scanComments({
        serverUrl,
        panelToken,
        filterPreset: o.filterPreset || filterPreset || "none",
        dedup: o.dedup !== undefined ? !!o.dedup : dedup !== false,
        ...o,
      });
    } else if (task.action === "groups") {
      result = await harvestGroups({ max: o.max || 300 });
      if (o.importToSuite && result?.groups?.length) {
        result.imported = await pushGroupsToSuite({
          serverUrl,
          panelToken,
          name: o.setName || `Nhóm từ Extension (${new Date().toLocaleDateString("vi-VN")})`,
          filter: o.filter || "heysoft",
          groups: result.groups,
        }).catch((e) => ({ error: e.message }));
      }
    } else if (task.action === "bump") {
      result = await bumpPost({ url: o.url, message: o.message, dryRun: !!o.dryRun });
    } else {
      throw new Error("việc lạ: " + task.action);
    }
    result = { ok: result?.ok !== false, ...result };
    delete result.tabId;
  } catch (err) {
    result = { ok: false, error: err.message };
  }
  await api("POST", "/api/ext/bridge/result", { taskId: task.id, result }).catch(() => {});
}

export async function pollBridge({ max = 5 } = {}) {
  let done = 0;
  for (let i = 0; i < max; i++) {
    let task = null;
    try {
      const dm = await api("GET", "/api/ext/bridge/next?kind=dm");
      task = dm.task;
      if (!task) task = (await api("GET", "/api/ext/bridge/next?kind=scan")).task;
      if (!task) {
        const platform = await preferredBridgePlatform();
        if (!platform) break;
        const res = await api("GET", `/api/ext/bridge/next?platform=${encodeURIComponent(platform)}`);
        task = res.task;
      }
    } catch {
      break;
    }
    if (!task) break;

    if (task.kind === "dm") {
      await runDmTask(task);
      done += 1;
      continue;
    }
    if (task.kind === "scan") {
      await runScanTask(task);
      done += 1;
      continue;
    }

    const platform = task.platform || TASK_PLATFORM_MATCH(task);
    const tabs = await tabsForPlatform(platform);
    if (!tabs.length) {
      await api("POST", "/api/ext/bridge/result", {
        taskId: task.id,
        result: {
          ok: false,
          error: `Không tìm thấy tab ${PLATFORMS[platform]?.label || platform} đang mở. Mở tab đã đăng nhập rồi thử lại.`,
        },
      });
      done += 1;
      continue;
    }
    try {
      const reply = await sendToTab(tabs[0].id, { type: "RUN_FETCH", request: task.request });
      await api("POST", "/api/ext/bridge/result", {
        taskId: task.id,
        result: reply?.result || { ok: false, error: reply?.error || "content script không phản hồi" },
      });
      done += 1;
    } catch (err) {
      await api("POST", "/api/ext/bridge/result", {
        taskId: task.id,
        result: { ok: false, error: `Không chạy được trong tab: ${err.message}` },
      });
      done += 1;
    }
    await chrome.action.setBadgeText({ text: "▶" });
    setTimeout(() => chrome.action.setBadgeText({ text: "" }), 4000);
  }
  return done;
}

async function runDmTask(task) {
  const dm = task.dm || {};
  let result;
  try {
    if (!String(dm.text || "").trim()) throw new Error("thiếu nội dung tin nhắn");
    const targetId = dm.threadId || dm.userId;
    const tab = await ensureMessengerTab({ userId: dm.userId, threadId: dm.threadId });
    const reply = await sendToTab(
      tab.id,
      { type: "SEND_DM", text: dm.text, expect: targetId || null, expectName: dm.author || null },
      "scan.js"
    );
    result =
      reply?.ok === false
        ? { ok: false, sent: false, error: reply.error || "không gửi được" }
        : reply?.result || { ok: false, sent: false, error: "content script không phản hồi" };
  } catch (err) {
    result = { ok: false, sent: false, error: err.message };
  }
  try {
    await api("POST", "/api/ext/bridge/result", { taskId: task.id, result });
  } catch {
    /* ignore */
  }
  await chrome.action.setBadgeText({ text: result?.ok ? "✓" : "!" });
  setTimeout(() => chrome.action.setBadgeText({ text: "" }), 5000);
  return result;
}

async function preferredBridgePlatform() {
  const tabs = await chrome.tabs.query({});
  const candidates = [];
  for (const [key, p] of Object.entries(PLATFORMS)) {
    const has = tabs.some((t) => {
      try {
        const host = new URL(t.url).hostname.replace(/^www\./, "");
        return p.hosts.some((h) => host === h || host.endsWith(`.${h}`));
      } catch {
        return false;
      }
    });
    if (has) candidates.push(key);
  }
  if (!candidates.length) return null;
  const state = (await chrome.storage.local.get("bridgeRR")).bridgeRR || 0;
  const pick = candidates[state % candidates.length];
  await chrome.storage.local.set({ bridgeRR: state + 1 });
  return pick;
}

/* --------------------------- Săn khách tự động --------------------------- */

const AUTO_SCAN_ALARM = "auto-scan";

async function syncAutoScanAlarm(settings) {
  const conf = settings?.autoScan || (await getSettings()).autoScan;
  await chrome.alarms.clear(AUTO_SCAN_ALARM);
  if (!conf?.enabled) return { scheduled: false };
  const period = Math.max(15, Number(conf.everyMinutes) || 30);
  await chrome.alarms.create(AUTO_SCAN_ALARM, { periodInMinutes: period, delayInMinutes: 1 });
  return { scheduled: true, periodInMinutes: period };
}

async function runAutoScan(providedSettings) {
  const settings = providedSettings || (await getSettings());
  const conf = settings.autoScan || {};
  if (!conf.enabled) return { skipped: "auto scan đang tắt" };
  const tab = await findScanTab({ preferActive: false });
  if (!tab) return { skipped: "không có tab Facebook nào mở" };

  const groups = (conf.groups || []).filter(Boolean);
  if (!groups.length) return { skipped: "chưa cấu hình nhóm nào để quét" };

  const out = [];
  for (const groupId of groups) {
    try {
      const res = await scanFeed({
        serverUrl: settings.serverUrl,
        panelToken: settings.panelToken,
        groupId,
        keywords: conf.keywords || [],
        filterPreset: conf.filterPreset || settings.filterPreset || "none",
        dedup: settings.dedup !== false,
        maxPosts: conf.maxPosts || 30,
        scrollRounds: conf.scrollRounds || 3,
        requirePhone: !!conf.requirePhone,
        tabId: tab.id,
      });
      out.push({ groupId, ok: true, scanned: res.scanned, newLeads: res.pushed?.created ?? null });
      if ((res.pushed?.created || 0) > 0) {
        chrome.notifications?.create({
          type: "basic",
          iconUrl: "icons/icon128.png",
          title: "Marketing Suite — Săn khách",
          message: `Nhóm ${groupId}: +${res.pushed.created} khách mới`,
        });
      }
    } catch (err) {
      out.push({ groupId, ok: false, error: err.message });
      if (/hạn mức/.test(err.message)) break;
    }
  }
  await chrome.storage.local.set({ lastAutoScanAt: new Date().toISOString(), lastAutoScan: out });
  return { ranAt: new Date().toISOString(), results: out };
}

/* ------------------------------- messaging ------------------------------- */

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    try {
      switch (msg.type) {
        case "PING":
          return sendResponse({ ok: true, version: chrome.runtime.getManifest().version });
        case "GET_SETTINGS":
          return sendResponse({ ok: true, settings: await getSettings() });
        case "GET_CONTEXT": {
          const tab = await activeTab();
          const platform = tab ? platformFromUrl(tab.url) : null;
          let info = null;
          if (platform) {
            const cookies = await cookiesFor(platform);
            const missing = missingRequired(platform, cookies);
            info = {
              platform,
              label: PLATFORMS[platform].label,
              loginUrl: PLATFORMS[platform].loginUrl,
              tabsUrl: tab.url,
              title: tab.title,
              cookieCount: Object.keys(cookies).length,
              missing,
              loggedIn: missing.length === 0,
            };
          }
          return sendResponse({ ok: true, platform, info, settings: await getSettings() });
        }
        case "SYNC": {
          const result = await syncPlatform(msg.platform, { label: msg.label, mode: msg.mode, accountId: msg.accountId });
          return sendResponse({ ok: true, result });
        }
        case "SYNC_ALL": {
          const out = [];
          for (const platform of Object.keys(PLATFORMS)) {
            try {
              out.push(await syncPlatform(platform, { label: msg.label }));
            } catch (err) {
              out.push({ platform, error: err.message });
            }
          }
          return sendResponse({ ok: true, results: out });
        }
        case "PING_DASHBOARD": {
          const ver = chrome.runtime.getManifest().version;
          const health = await api("GET", `/api/ext/health?v=${encodeURIComponent(ver)}`);
          return sendResponse({ ok: true, health, settings: await getSettings() });
        }
        case "DASHBOARD_STATE": {
          const st = await api("GET", "/api/ext/state");
          return sendResponse({ ok: true, state: st });
        }
        case "SAVE_SETTINGS": {
          const settings = await setSettings(msg.patch || {});
          if (msg.patch?.autoScan) await syncAutoScanAlarm(settings);
          return sendResponse({ ok: true, settings });
        }
        case "OPEN_DASHBOARD": {
          const { serverUrl, panelToken } = await getSettings();
          const url = panelToken ? `${serverUrl}/?token=${encodeURIComponent(panelToken)}` : serverUrl;
          await chrome.tabs.create({ url });
          return sendResponse({ ok: true });
        }
        case "START_RECORD":
        case "STOP_RECORD":
        case "GET_RECORDS":
        case "CLEAR_RECORDS":
        case "RUN_FETCH":
        case "PAGE_INFO": {
          const tab = await activeTab();
          if (!tab) throw new Error("không có tab đang hoạt động");
          const reply = await sendToTab(tab.id, msg);
          return sendResponse(reply);
        }
        case "POLL_BRIDGE": {
          const done = await pollBridge({ max: Number(msg.max || 5) });
          return sendResponse({ ok: true, done });
        }
        case "SAVE_CUSTOM_OP": {
          const saved = await api("POST", "/api/ext/custom-ops", msg.op);
          return sendResponse({ ok: true, saved });
        }

        /* ------------------------- Săn khách (Lead Radar) ------------------------ */
        case "SCAN_DETECT": {
          const tab = msg.tabId ? await chrome.tabs.get(msg.tabId) : await activeTab();
          if (!tab) throw new Error("không có tab đang hoạt động");
          const reply = await sendToTab(tab.id, { type: "SCAN_DETECT", options: msg.options || {} }, "scan.js");
          return sendResponse(reply);
        }
        case "SCAN_RELAY": {
          const tab = msg.tabId ? await chrome.tabs.get(msg.tabId) : await activeTab();
          if (!tab) throw new Error("không có tab đang hoạt động");
          const reply = await sendToTab(tab.id, { type: "SCAN_RELAY" }, "scan.js");
          return sendResponse(reply);
        }
        case "DM_STATUS": {
          const tab = await findAnyMessengerTab().catch(() => null);
          if (!tab) return sendResponse({ ok: true, result: { isMessenger: false, hasComposer: false } });
          const reply = await sendToTab(tab.id, { type: "DM_STATUS" }, "scan.js");
          return sendResponse(reply);
        }
        case "SEND_DM": {
          const text = String(msg.text || "").trim();
          if (!text) return sendResponse({ ok: false, error: "nội dung tin nhắn trống" });
          const tab = await ensureMessengerTab(msg);
          const reply = await sendToTab(
            tab.id,
            {
              type: "SEND_DM",
              text,
              expect: msg.expect || msg.threadId || msg.userId || null,
              expectName: msg.expectName || msg.author || null,
            },
            "scan.js"
          );
          return sendResponse({ ...(reply || { ok: false, error: "không có phản hồi" }), tabId: tab.id });
        }
        case "SCAN_FEED": {
          const { serverUrl, panelToken, filterPreset, dedup } = await getSettings();
          const result = await scanFeed({
            serverUrl,
            panelToken,
            filterPreset,
            dedup,
            ...(msg.options || {}),
          });
          return sendResponse({ ok: true, result });
        }
        case "SCAN_COMMENTS_NOW": {
          const { serverUrl, panelToken, filterPreset, dedup } = await getSettings();
          const result = await scanComments({
            serverUrl,
            panelToken,
            filterPreset,
            dedup,
            ...(msg.options || {}),
          });
          return sendResponse({ ok: true, result });
        }
        case "SCAN_GROUPS_NOW": {
          const result = await harvestGroups(msg.options || {});
          return sendResponse({ ok: true, result });
        }
        case "IMPORT_GROUPS": {
          const { serverUrl, panelToken } = await getSettings();
          const imported = await pushGroupsToSuite({
            serverUrl,
            panelToken,
            name: msg.name,
            filter: msg.filter || "heysoft",
            groups: msg.groups || [],
          });
          return sendResponse({ ok: true, imported });
        }
        case "SCAN_BUMP_NOW": {
          const result = await bumpPost(msg.options || {});
          return sendResponse({ ok: true, result });
        }
        case "CAP_STATUS":
          return sendResponse({ ok: true, caps: await capStatus() });
        case "CAP_RESET": {
          await chrome.storage.local.remove("caps");
          return sendResponse({ ok: true, caps: await capStatus() });
        }
        case "AUTO_SCAN_SET": {
          const settings = await setSettings({ autoScan: msg.patch || {} });
          await syncAutoScanAlarm(settings);
          return sendResponse({ ok: true, autoScan: settings.autoScan });
        }
        case "AUTO_SCAN_RUN": {
          const settings = await getSettings();
          const done = await runAutoScan(settings);
          return sendResponse({ ok: true, result: done });
        }
        default:
          return sendResponse({ ok: false, error: `unknown message: ${msg.type}` });
      }
    } catch (err) {
      sendResponse({ ok: false, error: err.message });
    }
  })();
  return true;
});

async function pingDashboardNow() {
  try {
    const ver = chrome.runtime.getManifest().version;
    await api("GET", `/api/ext/health?v=${encodeURIComponent(ver)}`);
    await chrome.action.setBadgeText({ text: "" });
    return true;
  } catch {
    await chrome.action.setBadgeText({ text: "!" });
    await chrome.action.setBadgeBackgroundColor({ color: "#ef4444" });
    return false;
  }
}

function registerAlarms() {
  chrome.alarms.create("ping-dashboard", { periodInMinutes: 5 });
  chrome.alarms.create("bridge-poll", { periodInMinutes: 0.5 });
  syncAutoScanAlarm().catch(() => {});
  pingDashboardNow().catch(() => {});
}

chrome.runtime.onInstalled.addListener(registerAlarms);
chrome.runtime.onStartup.addListener(registerAlarms);
// Ping ngay khi service worker vừa khởi chạy để Panel hiện xanh lập tức.
pingDashboardNow().catch(() => {});

chrome.alarms.onAlarm.addListener(async (alarm) => {
  if (alarm.name === AUTO_SCAN_ALARM) {
    await runAutoScan().catch(() => {});
    return;
  }
  if (alarm.name === "bridge-poll") {
    await pollBridge().catch(() => {});
    return;
  }
  if (alarm.name !== "ping-dashboard") return;
  await pingDashboardNow();
});
