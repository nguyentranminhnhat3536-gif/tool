"use strict";

const byId = (id) => document.getElementById(id);
const token = document.querySelector('meta[name="marketing-session"]').content;
const state = { daily: null, seo: null, scheduler: false };
const labels = {
  draft: "Bản nháp",
  scheduled: "Đã lên lịch",
  publishing: "Đang đăng",
  published: "Đã đăng",
  failed: "Gặp lỗi",
};

function element(tag, text, css) {
  const item = document.createElement(tag);
  if (text) item.textContent = text;
  if (css) item.className = css;
  return item;
}

function button(text, action) {
  const item = element("button", text, "secondary");
  item.type = "button";
  item.addEventListener("click", () => action(item));
  return item;
}

function feedback(node, text, error = false) {
  node.textContent = text;
  node.classList.toggle("error", error);
}

async function request(path, body) {
  const headers = { "X-Marketing-Session": token };
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const response = await fetch(path, {
    method: body === undefined ? "GET" : "POST",
    headers,
    body: JSON.stringify(body),
  });
  const result = await response.json();
  if (!response.ok || result.ok === false) throw new Error(result.error || "Tác vụ gặp lỗi.");
  return result;
}

async function run(item, status, action) {
  item.disabled = true;
  feedback(status, "Đang xử lý…");
  try {
    feedback(status, await action() || "");
  } catch (error) {
    feedback(status, error.message, true);
  } finally {
    item.disabled = false;
  }
}

function formAction(id, action) {
  const form = byId(id);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const data = Object.fromEntries(new FormData(form));
    if (event.submitter.name) data[event.submitter.name] = event.submitter.value;
    run(event.submitter, form.querySelector(".status"), () => action(data, form));
  });
}

function download(name, content, type) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const link = element("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 500);
}

const dateFormat = new Intl.DateTimeFormat("vi-VN", {
  dateStyle: "short", timeStyle: "short", timeZone: "Asia/Ho_Chi_Minh",
});

async function loadReport() {
  state.daily = await request("/api/report");
  const daily = state.daily;
  const period = daily.window_vietnam;
  byId("report-period").textContent = `${dateFormat.format(new Date(period.from))} – ${dateFormat.format(new Date(period.until))} (giờ Việt Nam)`;
  byId("metric-comment").textContent = daily.verified_comments_count_in_window ?? "—";
  byId("metric-share").textContent = daily.verified_shares_count_in_window ?? "—";
  byId("metric-check").textContent = daily.comments_needs_reconciliation_in_window ?? "—";
  const sources = Object.values(daily.source_last_modified_or_error || {});
  const hasData = sources.some((value) => /^\d{4}-\d{2}-\d{2}T/.test(value));
  byId("report-note").textContent = hasData
    ? "Số liệu đọc từ thư mục marketing-suite/data."
    : "Chưa có dữ liệu để hiển thị. Đặt bản sao tệp báo cáo vào thư mục marketing-suite/data.";
  byId("export-daily").disabled = false;
}

byId("refresh-report").onclick = (event) => run(event.currentTarget, byId("report-status"), loadReport);
byId("export-daily").onclick = () => download("bao-cao-ngay.json", JSON.stringify(state.daily, null, 2), "application/json");
byId("export-weekly").onclick = (event) => run(event.currentTarget, byId("report-status"), async () => {
  const result = await request("/api/report/weekly", {});
  download(result.filename, "\uFEFF" + result.csv, "text/csv;charset=utf-8");
  return "Đã tạo báo cáo tuần.";
});

formAction("seo-form", async (data) => {
  byId("seo-result").hidden = true;
  state.seo = await request("/api/seo", data);
  const summary = state.seo.summary;
  const rows = [[summary.my_domain, summary.my_score], ...Object.entries(summary.competitor_scores)];
  byId("seo-scores").replaceChildren(...rows.map(([domain, score]) => element("div", `${domain} · ${score}/100`, "record")));
  byId("seo-gap").textContent = summary.top_gap || "";
  byId("seo-result").hidden = false;
  return "Đã tạo báo cáo so sánh.";
});
byId("export-seo-html").onclick = () => download("bao-cao-seo.html", state.seo.html, "text/html;charset=utf-8");
byId("export-seo-csv").onclick = () => download("bao-cao-seo.csv", "\uFEFF" + state.seo.csv, "text/csv;charset=utf-8");

function facebookLink(value) {
  try {
    const url = new URL(value);
    const domains = ["facebook.com", "www.facebook.com", "m.facebook.com", "mbasic.facebook.com", "web.facebook.com"];
    if (url.protocol !== "https:" || !domains.includes(url.hostname) || url.username || url.password) return null;
    const link = element("a", "Mở bài Facebook", "button secondary");
    link.href = url.href;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    return link;
  } catch {
    return null;
  }
}

async function loadDrafts() {
  const result = await request("/api/drafts");
  const list = byId("draft-list");
  list.replaceChildren();
  for (const draft of result.drafts) {
    const entry = element("article", "", "record");
    entry.append(element("strong", draft.nguoi), element("small", draft.ngay_tao));
    for (const text of [draft.binh_luan_1, draft.binh_luan_2]) {
      if (!text) continue;
      const actions = element("div", "", "actions");
      actions.append(button("Chép bình luận", (item) => run(item, byId("draft-status"), async () => {
        await navigator.clipboard.writeText(text);
        return "Đã chép bình luận.";
      })));
      entry.append(element("p", text), actions);
    }
    const link = facebookLink(draft.link_bai);
    if (link) {
      const linkActions = element("div", "", "actions");
      linkActions.append(link);
      entry.append(linkActions);
    }
    list.append(entry);
  }
  if (!result.drafts.length) list.append(element("p", "Chưa có bản nháp."));
}

formAction("draft-form", async (data, form) => {
  await request("/api/drafts", data);
  form.reset();
  await loadDrafts();
  return "Đã lưu bản nháp.";
});

byId("snapshot-file").addEventListener("change", async (event) => {
  const file = event.target.files[0];
  const status = byId("verify-form").querySelector(".status");
  if (!file) return;
  if (file.size > 1_000_000) {
    feedback(status, "Tệp JSON vượt 1 MB.", true);
    return;
  }
  try {
    byId("snapshot-text").value = await file.text();
    feedback(status, "Đã đọc tệp. Bấm Đối chiếu để kiểm tra.");
  } catch {
    feedback(status, "Không đọc được tệp JSON.", true);
  }
});

formAction("verify-form", async (data) => {
  byId("verify-result").hidden = true;
  const result = await request("/api/verify", data);
  byId("verify-label").textContent = result.label;
  byId("verify-match").textContent = result.matched_text || "";
  byId("verify-result").hidden = false;
});

const pageStatus = byId("page-status");
async function loadFanpage() {
  const result = await request("/api/pages");
  const pageList = byId("page-list");
  const pageSelect = byId("post-page");
  const selected = pageSelect.value;
  pageList.replaceChildren();
  pageSelect.replaceChildren(new Option("Chọn Fanpage", ""));
  for (const page of result.pages) {
    const option = new Option(page.page_name, page.id);
    pageSelect.add(option);
    const entry = element("div", "", "record");
    entry.append(element("strong", page.page_name),
      element("small", `Page ID ${page.graph_page_id} · ${page.has_token ? "Đã lưu token" : "Chưa có token"}`),
      button("Kiểm tra kết nối", (item) => run(item, pageStatus, async () => {
        await request("/api/pages/test", { id: String(page.id) });
        return "Kết nối Graph API thành công.";
      })));
    pageList.append(entry);
  }
  pageSelect.value = result.pages.some((page) => String(page.id) === selected) ? selected : "";
  if (!result.pages.length) pageList.append(element("p", "Chưa có Fanpage."));
  const postList = byId("post-list");
  postList.replaceChildren();
  for (const post of result.posts) {
    const entry = element("article", "", "record");
    entry.append(
      element("strong", result.pages.find((page) => page.id === post.page_id)?.page_name || "Fanpage"),
      element("small", [labels[post.status] || post.status, post.scheduled_at].filter(Boolean).join(" · ")),
      element("p", post.caption || post.link_url),
    );
    if (post.error_message) entry.append(element("p", post.error_message, "error"));
    if (["draft", "scheduled", "failed"].includes(post.status)) {
      entry.append(button("Đăng ngay", (item) => {
        if (!confirm("Đăng bài này lên Fanpage đã chọn?")) return;
        run(item, pageStatus, async () => {
          await request("/api/posts/publish", { id: String(post.id) });
          await loadFanpage();
          return "Đã đăng bài.";
        });
      }));
    }
    postList.append(entry);
  }
  if (!result.posts.length) postList.append(element("p", "Chưa có bài đăng."));
  state.scheduler = result.scheduler.running;
  byId("toggle-scheduler").textContent = state.scheduler ? "Tạm dừng lịch Fanpage" : "Bật lịch Fanpage";
}

formAction("page-form", async (body, form) => {
  await request("/api/pages", body);
  form.reset();
  await loadFanpage();
  return "Đã lưu Fanpage.";
});
formAction("post-form", async (body, form) => {
  await request("/api/posts", body);
  form.reset();
  await loadFanpage();
  return body.action === "scheduled" ? "Đã lưu lịch đăng." : "Đã lưu bản nháp.";
});
byId("refresh-pages").onclick = (event) => run(event.currentTarget, pageStatus, loadFanpage);
byId("toggle-scheduler").onclick = (event) => {
  if (!state.scheduler && !confirm("Cho phép gửi các bài đến hạn lên Fanpage đã kết nối?")) return;
  run(event.currentTarget, pageStatus, async () => {
    await request("/api/scheduler", { running: !state.scheduler });
    await loadFanpage();
    return state.scheduler ? "Lịch Fanpage đang chạy." : "Đã tạm dừng lịch Fanpage.";
  });
};

const views = Array.from(document.querySelectorAll(".view"));
const navLinks = Array.from(document.querySelectorAll("nav a"));
const loaders = {
  "bao-cao": [loadReport, "report-status"],
  "ban-nhap": [loadDrafts, "draft-status"],
  fanpage: [loadFanpage, "page-status"],
};

async function navigate() {
  const hash = location.hash.slice(1);
  if (hash === "workbench") return;
  const view = views.find((item) => item.id === hash) || views[0];
  for (const item of views) item.hidden = item !== view;
  for (const link of navLinks) {
    if (link.hash === "#" + view.id) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
  document.title = view.querySelector("h1").textContent + " · Marketing Suite";
  const loader = loaders[view.id];
  if (loader) {
    const [load, status] = loader;
    try {
      await load();
    } catch (error) {
      feedback(byId(status), error.message, true);
    }
  }
}

window.addEventListener("hashchange", navigate);
navigate();
