const $ = (s) => document.querySelector(s);

async function bg(type, payload = {}) {
  const res = await chrome.runtime.sendMessage({ type, ...payload });
  if (!res) throw new Error("extension không phản hồi");
  if (!res.ok) throw new Error(res.error || "lỗi không xác định");
  return res;
}

function setStatus(id, text, kind = "") {
  const el = $(id);
  el.textContent = text;
  el.className = `status ${kind}`;
}

async function renderCaps() {
  try {
    const res = await bg("CAP_STATUS");
    const fields = res.caps?.fields || [];
    $("#caps-box").textContent = fields.map((f) => `${f.label}: ${f.used}/${f.limit}`).join("  ·  ") || "Chưa có dữ liệu";
  } catch (err) {
    $("#caps-box").textContent = `Lỗi đọc hạn mức: ${err.message}`;
  }
}

async function init() {
  const { settings } = await bg("GET_SETTINGS");
  $("#server-url").value = settings.serverUrl || "http://127.0.0.1:3462";
  $("#panel-token").value = settings.panelToken || "";
  setStatus("#status", `Đang cấu hình ${settings.serverUrl}${settings.panelToken ? " · đã có token" : " · chưa có token"}`);

  const as = settings.autoScan || {};
  $("#as-enabled").checked = !!as.enabled;
  $("#as-phone").checked = !!as.requirePhone;
  $("#as-groups").value = (as.groups || []).join("\n");
  $("#as-keywords").value = (as.keywords || []).join(", ");
  $("#as-filter").value = as.filterPreset || "none";
  $("#as-every").value = as.everyMinutes || 30;
  $("#as-max").value = as.maxPosts || 30;
  await renderCaps();
}

$("#btn-toggle-tok").onclick = () => {
  const inp = $("#panel-token");
  const show = inp.type === "password";
  inp.type = show ? "text" : "password";
  $("#btn-toggle-tok").textContent = show ? "Ẩn" : "Hiện";
};

$("#btn-save").onclick = async () => {
  let url = $("#server-url").value.trim() || "http://127.0.0.1:3462";
  if (!/^https?:\/\//.test(url)) url = `http://${url}`;
  url = url.replace(/\/+$/, "");
  const panelToken = $("#panel-token").value.trim();
  await bg("SAVE_SETTINGS", { patch: { serverUrl: url, panelToken } });
  $("#server-url").value = url;
  setStatus("#status", `Đã lưu ${url} ${panelToken ? "(kèm Panel Token)" : "(chưa nhập Token)"}`, "ok");
};

$("#btn-test").onclick = async () => {
  setStatus("#status", "Đang kiểm tra kết nối…");
  try {
    await $("#btn-save").onclick();
    const res = await bg("PING_DASHBOARD");
    const h = res.health || {};
    setStatus(
      "#status",
      `Kết nối OK · Marketing Suite · ${h.ext_leads ?? 0} lead ext · ${h.queued_bridge ?? 0} việc đang chờ`,
      "ok"
    );
  } catch (err) {
    setStatus("#status", `Không kết nối được: ${err.message}`, "err");
  }
};

$("#btn-open").onclick = () => bg("OPEN_DASHBOARD");

$("#btn-save-as").onclick = async () => {
  const groups = $("#as-groups").value
    .split(/[\n,]+/)
    .map((s) => s.trim())
    .filter(Boolean);
  const keywords = $("#as-keywords").value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  const patch = {
    enabled: $("#as-enabled").checked,
    requirePhone: $("#as-phone").checked,
    groups,
    keywords,
    filterPreset: $("#as-filter").value,
    everyMinutes: Math.max(15, Number($("#as-every").value) || 30),
    maxPosts: Math.max(5, Math.min(100, Number($("#as-max").value) || 30)),
  };
  await bg("AUTO_SCAN_SET", { patch });
  setStatus(
    "#as-status",
    patch.enabled
      ? `Đã bật Auto-Scan: ${groups.length} nhóm, mỗi ${patch.everyMinutes} phút.`
      : "Đã lưu cấu hình (Auto-Scan đang tắt).",
    "ok"
  );
};

$("#btn-run-as").onclick = async () => {
  setStatus("#as-status", "Đang chạy 1 vòng Auto-Scan…");
  try {
    await $("#btn-save-as").onclick();
    const res = await bg("AUTO_SCAN_RUN");
    const r = res.result || {};
    if (r.skipped) {
      setStatus("#as-status", `Bỏ qua: ${r.skipped}`, "err");
    } else {
      const okCount = (r.results || []).filter((x) => x.ok).length;
      setStatus("#as-status", `Xong ${okCount}/${(r.results || []).length} nhóm lúc ${r.ranAt}`, "ok");
    }
    await renderCaps();
  } catch (err) {
    setStatus("#as-status", `Lỗi: ${err.message}`, "err");
  }
};

$("#btn-reset-caps").onclick = async () => {
  await bg("CAP_RESET");
  await renderCaps();
};

init();
