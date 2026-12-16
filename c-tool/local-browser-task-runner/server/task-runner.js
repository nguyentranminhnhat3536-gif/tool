import { basename } from 'node:path';
import { stopPaths } from '../config/stopUrls.js';
import { renderSpintax } from './content.js';
import { createProfileRepository, parseProfileId, ProfileApiError } from './profiles.js';
import { QaPause, runQaBrowserTask } from './qa-browser-task.js';
import { defaultScriptId, getScript } from './script-registry.js';

const settingsFields = ['concurrency', 'minDelay', 'maxDelay'];
const jobFields = ['script', 'profileIds', 'templateId', 'mediaFolderId', 'mediaCount', 'stopPath'];
const queuedMessage = 'Đã xếp hàng kiểm thử Chromium.';
const stoppedMessage = 'Đã dừng theo yêu cầu.';

function invalid(message) {
  return new ProfileApiError(400, 'INVALID_QA_TASK', message);
}

function valueObject(input, fields) {
  if (!input || typeof input !== 'object' || Array.isArray(input) || Object.keys(input).some((key) => !fields.includes(key))) {
    throw invalid('Yêu cầu chứa trường cấu hình tác vụ không hợp lệ.');
  }
  return input;
}

function integer(value, min, max, message) {
  if (!Number.isSafeInteger(value) || value < min || value > max) throw invalid(message);
  return value;
}

function settingsInput(input, current) {
  valueObject(input, settingsFields);
  const values = { ...current, ...input };
  integer(values.concurrency, 1, 20, 'Số phiên song song phải từ 1 đến 20.');
  integer(values.minDelay, 0, 10_000, 'Delay tối thiểu phải từ 0 đến 10000 ms.');
  integer(values.maxDelay, values.minDelay, 10_000, 'Delay tối đa phải từ delay tối thiểu đến 10000 ms.');
  return values;
}

function originValue(value) {
  const url = typeof value === 'string' && URL.parse(value);
  if (!url || !/^http:\/\/127\.0\.0\.1(?::[0-9]+)?\/?$/u.test(value)) {
    throw new Error('TaskRunner requires the local app origin.');
  }
  return url.origin;
}

function isRunning(pid) {
  if (!Number.isInteger(pid) || pid < 1) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code !== 'ESRCH';
  }
}

function createRunRepository(db, profiles) {
  const insert = db.prepare(`
    INSERT INTO runs (schedule_id, profile_id, profile_name, script, qa_owner_pid) VALUES (?, ?, ?, ?, ?)
  `);
  const log = db.prepare('INSERT INTO logs (run_id, status, message) VALUES (?, ?, ?)');
  const elapsedTime = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
  const scheduleName = db.prepare('SELECT name FROM schedules WHERE id = ?').pluck();
  const scheduleEvent = db.prepare(`
    INSERT INTO runs (schedule_id, profile_name, script, status, finished_at)
    VALUES (?, ?, ?, ?, ${elapsedTime})
  `);
  const run = db.prepare(`
    UPDATE runs SET status = 'RUNNING', started_at = ${elapsedTime}
    WHERE id = ? AND status = 'QUEUED' AND qa_owner_pid = ?
  `);
  const finish = db.prepare(`
    UPDATE runs SET status = ?, finished_at = ${elapsedTime}
    WHERE id = ? AND status IN ('QUEUED', 'RUNNING') AND qa_owner_pid = ?
  `);
  const pending = db.prepare(`
    SELECT 1 FROM runs WHERE profile_id = ? AND status IN ('QUEUED', 'RUNNING') AND qa_owner_pid IS NOT NULL
  `);
  const pendingSchedule = db.prepare(`
    SELECT 1 FROM runs WHERE schedule_id = ? AND status IN ('QUEUED', 'RUNNING') LIMIT 1
  `);
  const unfinished = db.prepare(`
    SELECT id, qa_owner_pid AS pid FROM runs WHERE qa_owner_pid IS NOT NULL AND status IN ('QUEUED', 'RUNNING')
  `);
  const list = db.prepare(`
    SELECT id, profile_id AS profileId, profile_name AS profile, script, status,
           created_at AS createdAt, started_at AS startedAt, finished_at AS finishedAt
    FROM runs WHERE qa_owner_pid IS NOT NULL ORDER BY id DESC LIMIT 100
  `);
  const stopRun = (id, { status, message }, ownerPid = process.pid) => {
    if (finish.run(status, id, ownerPid).changes) log.run(id, status, message);
  };

  return {
    list: () => list.all(),
    hasSchedule: (id) => Boolean(pendingSchedule.get(id)),
    reportScheduleEvent: db.transaction(({ scheduleId, script, message, status }) => {
      const name = scheduleName.get(scheduleId);
      if (!name) return;
      const runId = scheduleEvent.run(scheduleId, `Lịch · ${name}`, script, status === 'ERROR' ? 'ERROR' : 'STOPPED').lastInsertRowid;
      log.run(runId, status, message);
    }).immediate,
    recover: db.transaction(() => {
      for (const { id, pid } of unfinished.all()) {
        if (!isRunning(pid)) stopRun(id, { status: 'STOPPED', message: 'Phiên kiểm thử bị gián đoạn khi ứng dụng đóng.' }, pid);
      }
    }).immediate,
    queue: db.transaction((ids, script, scheduleId) => {
      if (scheduleId !== null) {
        if (!scheduleName.get(scheduleId)) throw new ProfileApiError(404, 'NOT_FOUND', 'Không tìm thấy lịch chạy.');
        if (pendingSchedule.get(scheduleId)) {
          throw new ProfileApiError(409, 'SCHEDULE_BUSY', 'Lịch này còn lượt đang chạy hoặc đang chờ.');
        }
      }
      return ids.map((id) => {
        const profile = profiles.get(id);
        if (profile.browserMode !== 'LOCAL') throw invalid('Tác vụ QA chỉ chạy với profile Chromium local.');
        if (profile.status === 'PAUSED' || profile.status === 'RUNNING' || pending.get(id)) {
          throw new ProfileApiError(409, 'QA_PROFILE_UNAVAILABLE', 'Profile đang được sử dụng hoặc đang tạm dừng.');
        }
        const runId = insert.run(scheduleId, id, profile.name, script, process.pid).lastInsertRowid;
        log.run(runId, 'QUEUED', queuedMessage);
        return runId;
      });
    }).immediate,
    start: db.transaction((id, profileId) => {
      const profile = profiles.get(profileId);
      if (profile.browserMode !== 'LOCAL') throw invalid('Profile đã đổi sang kết nối CDP.');
      const session = profiles.beginSession(profileId, { localQa: true });
      if (!run.run(id, process.pid).changes) throw new Error('QA run has already finished.');
      log.run(id, 'RUNNING', 'Đang chuẩn bị phiên kiểm thử Chromium.');
      return { token: session.token, profile: { id: profileId, name: profile.name } };
    }).immediate,
    finalize: db.transaction((job, outcome, token) => {
      if (token) {
        const status = ['ERROR', 'PAUSED'].includes(outcome.status) ? outcome.status : 'READY';
        profiles.finishSession(job.profileId, token, status);
      }
      stopRun(job.id, outcome);
    }).immediate,
    stopQueued: db.transaction((jobs) => {
      for (const job of jobs) stopRun(job.id, { status: 'STOPPED', message: stoppedMessage });
    }).immediate,
  };
}

export class TaskRunner {
  #queue = [];
  #active = new Map();
  #reserved = new Set();
  #settings;
  #stopping;
  #shutdown;

  constructor({ db, browserSessions, origin, content }) {
    this.browserSessions = browserSessions;
    this.origin = originValue(origin);
    this.content = content;
    this.runs = createRunRepository(db, createProfileRepository(db));
    this.runs.recover();
    this.readSettings = db.prepare(`
      SELECT concurrency, min_delay AS minDelay, max_delay AS maxDelay FROM task_runner_settings WHERE id = 1
    `);
    this.saveSettings = db.prepare(`
      UPDATE task_runner_settings SET concurrency = @concurrency, min_delay = @minDelay, max_delay = @maxDelay WHERE id = 1
    `);
    this.#settings = this.readSettings.get();
  }

  hasProfile(id) {
    return this.#reserved.has(id) || this.browserSessions.has(id);
  }

  hasSchedule(id) {
    return this.runs.hasSchedule(id);
  }

  reportScheduleEvent(event) {
    this.runs.reportScheduleEvent(event);
  }

  list() {
    return {
      settings: { ...this.#settings },
      stopPaths,
      active: this.#active.size,
      queued: this.#queue.length,
      runs: this.runs.list(),
    };
  }

  configure(input) {
    const settings = settingsInput(input, this.#settings);
    this.saveSettings.run(settings);
    this.#settings = settings;
    this.#pump();
    return { ...settings };
  }

  enqueue(input, { scheduleId = null } = {}) {
    if (this.#stopping || this.#shutdown) {
      throw new ProfileApiError(409, 'QA_QUEUE_STOPPING', 'Hàng đợi đang dừng.');
    }
    const { script = defaultScriptId, profileIds, templateId, mediaFolderId, mediaCount, stopPath } = valueObject(input, jobFields);
    const scriptId = getScript(script).id;
    if (!Array.isArray(profileIds) || profileIds.length < 1 || profileIds.length > 100) {
      throw invalid('Chọn từ 1 đến 100 profile cho một lần xếp hàng.');
    }
    const ids = [...new Set(profileIds.map(parseProfileId))];
    if (stopPath != null && !stopPaths.includes(stopPath)) throw invalid('Chọn điểm dừng QA có sẵn.');
    if (ids.some((id) => this.hasProfile(id))) {
      throw new ProfileApiError(409, 'QA_PROFILE_UNAVAILABLE', 'Profile đã có tác vụ QA đang chờ hoặc đang chạy.');
    }
    if (mediaFolderId == null && mediaCount != null) throw invalid('Chọn thư mục khi cấu hình số tệp media.');
    const template = templateId == null ? null : this.content.getTemplate(parseProfileId(templateId));
    const folderId = mediaFolderId == null ? null : parseProfileId(mediaFolderId);
    const count = folderId === null ? 0 : integer(mediaCount ?? 1, 1, 50, 'Số tệp media phải từ 1 đến 50.');
    if (folderId !== null) this.content.getMediaFolder(folderId);
    const runIds = this.runs.queue(ids, scriptId, scheduleId);

    for (const [index, id] of runIds.entries()) {
      const profileId = ids[index];
      this.#reserved.add(profileId);
      this.#queue.push({ id, profileId, scriptId, template, folderId, count, stopPath, settings: { ...this.#settings } });
    }
    this.#pump();
    return { runIds };
  }

  stopAll() {
    if (this.#stopping) return this.#stopping;
    const waiting = [...this.#queue];
    this.runs.stopQueued(waiting);
    this.#queue.length = 0;
    for (const job of waiting) this.#reserved.delete(job.profileId);

    const active = [...this.#active.values()];
    for (const job of active) {
      job.controller.abort();
      this.browserSessions.close(job.profileId).catch(() => {});
    }
    this.#stopping = Promise.all(active.map(({ completion }) => completion)).then(() => ({
      stopped: waiting.length + active.length,
    })).finally(() => { this.#stopping = undefined; });
    return this.#stopping;
  }

  shutdown() {
    this.#shutdown ??= this.stopAll().finally(() => this.browserSessions.closeAll());
    return this.#shutdown;
  }

  #pump() {
    while (!this.#stopping && !this.#shutdown && this.#active.size < this.#settings.concurrency && this.#queue.length) {
      const job = this.#queue.shift();
      job.controller = new AbortController();
      this.#active.set(job.id, job);
      job.completion = Promise.resolve().then(() => this.#execute(job)).catch(() => {
        console.error('Không lưu được trạng thái cuối của tác vụ kiểm thử.');
      }).finally(() => {
        this.#active.delete(job.id);
        this.#reserved.delete(job.profileId);
        this.#pump();
      });
    }
  }

  async #execute(job) {
    const { signal } = job.controller;
    let token;
    let outcome;
    try {
      signal.throwIfAborted();
      const claim = this.runs.start(job.id, job.profileId);
      token = claim.token;
      const files = job.folderId === null ? [] : await this.content.pickMedia(job.folderId, job.count);
      const text = job.template ? renderSpintax(job.template.body) : '';
      signal.throwIfAborted();
      const session = await this.browserSessions.open({ id: job.profileId, browserMode: 'LOCAL' });
      signal.throwIfAborted();
      await runQaBrowserTask({
        session, origin: this.origin, stopPath: job.stopPath, settings: job.settings, signal,
        script: job.scriptId, profile: claim.profile,
        text, mediaNames: files.map((path) => basename(path)),
      });
      outcome = { status: 'SUCCEEDED', message: 'Đã hoàn thành kịch bản kiểm thử Chromium.' };
    } catch (error) {
      outcome = error instanceof QaPause
        ? { status: 'PAUSED', message: error.message }
        : { status: 'ERROR', message: error instanceof ProfileApiError ? error.message
            : token ? 'Tác vụ QA thất bại.' : 'Không thể dành phiên Chromium cho tác vụ QA.' };
    }

    try {
      if (token) await this.browserSessions.close(job.profileId);
    } catch {
      if (outcome.status !== 'PAUSED') outcome = { status: 'ERROR', message: 'Không đóng được phiên Chromium QA.' };
    }
    if (signal.aborted) outcome = { status: 'STOPPED', message: stoppedMessage };
    this.runs.finalize(job, outcome, token);
  }
}
