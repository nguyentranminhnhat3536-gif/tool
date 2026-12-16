import cron from 'node-cron';
import { stopPaths } from '../config/stopUrls.js';
import { parseProfileId, ProfileApiError } from './profiles.js';

const inputFields = [
  'name', 'script', 'cronExpression', 'timezone', 'enabled', 'profileIds',
  'templateId', 'mediaFolderId', 'mediaCount', 'stopPath',
];
const cronBounds = [[0, 59], [0, 59], [0, 23], [1, 31], [1, 12], [0, 7]];
const warningInterval = 30_000;

function invalid(message) {
  return new ProfileApiError(400, 'INVALID_SCHEDULE', message);
}

function requireSchedule(record) {
  if (!record) throw new ProfileApiError(404, 'NOT_FOUND', 'Không tìm thấy lịch chạy.');
  return record;
}

function cronValue(value, validator) {
  if (typeof value !== 'string' || value.length > 120 || /\d{3}/u.test(value)) {
    throw invalid('Biểu thức cron không hợp lệ.');
  }
  const expression = value.trim().replace(/\s+/gu, ' ');
  const fields = expression.split(' ');
  if (fields.length === 5) fields.unshift('0');
  if (fields.length === 6) {
    for (const [index, field] of fields.entries()) {
      const [min, max] = cronBounds[index];
      const ranges = field.matchAll(/(?:^|,)([a-z]+|\d+)-([a-z]+|\d+)(?:\/\d+)?(?=,|$)/giu);
      for (const [, start, end] of ranges) {
        if (start.toUpperCase() === 'L') continue;
        if ([start, end].some((limit) => /^\d+$/u.test(limit) && (Number(limit) < min || Number(limit) > max))) {
          throw invalid('Giá trị trong khoảng cron vượt giới hạn cho phép.');
        }
      }
    }
  }
  if (!validator.validate(expression)) throw invalid('Biểu thức cron không hợp lệ.');
  return expression;
}

function timezoneValue(value) {
  if (typeof value !== 'string' || !value || value.length > 100 || !/^[a-z][a-z0-9_+/-]*$/iu.test(value)) {
    throw invalid('Chọn múi giờ IANA hợp lệ, ví dụ Asia/Bangkok.');
  }
  try {
    new Intl.DateTimeFormat('en', { timeZone: value });
  } catch {
    throw invalid('Chọn múi giờ IANA hợp lệ, ví dụ Asia/Bangkok.');
  }
  return value;
}

function nameValue(value) {
  if (typeof value !== 'string' || !value.trim() || value.trim().length > 150 || /[\u0000-\u001f\u007f]/u.test(value)) {
    throw invalid('Tên lịch phải có từ 1 đến 150 ký tự.');
  }
  return value.trim();
}

function scheduleRepository(db) {
  const columns = `
    id, name, script, cron_expression AS cronExpression, timezone, enabled,
    template_id AS templateId, media_folder_id AS mediaFolderId, task_config AS taskConfig
  `;
  const listRows = db.prepare(`SELECT ${columns} FROM schedules ORDER BY name COLLATE NOCASE, id`);
  const getRow = db.prepare(`SELECT ${columns} FROM schedules WHERE id = ?`);
  const getProfiles = db.prepare(`
    SELECT profile_id FROM schedule_profiles WHERE schedule_id = ? ORDER BY profile_id
  `).pluck();
  const getProfileMode = db.prepare('SELECT browser_mode FROM profiles WHERE id = ?').pluck();
  const getTemplateId = db.prepare('SELECT id FROM templates WHERE id = ?').pluck();
  const getMediaFolderId = db.prepare('SELECT id FROM media_folders WHERE id = ?').pluck();
  const insertSchedule = db.prepare(`
    INSERT INTO schedules (
      name, script, cron_expression, timezone, enabled, template_id, media_folder_id, task_config
    ) VALUES (@name, @script, @cronExpression, @timezone, @enabled, @templateId, @mediaFolderId, @taskConfig)
  `);
  const updateSchedule = db.prepare(`
    UPDATE schedules SET name = @name, script = @script, cron_expression = @cronExpression,
      timezone = @timezone, enabled = @enabled, template_id = @templateId,
      media_folder_id = @mediaFolderId, task_config = @taskConfig
    WHERE id = @id
  `);
  const deleteSchedule = db.prepare('DELETE FROM schedules WHERE id = ?');
  const disableSchedule = db.prepare('UPDATE schedules SET enabled = 0 WHERE id = ?');
  const deleteProfiles = db.prepare('DELETE FROM schedule_profiles WHERE schedule_id = ?');
  const insertProfile = db.prepare('INSERT INTO schedule_profiles VALUES (?, ?)');

  function scheduleFromRow(row) {
    const { taskConfig, enabled, ...fields } = requireSchedule(row);
    const { mediaCount: configuredCount, stopPath = null } = JSON.parse(taskConfig);
    const mediaCount = fields.mediaFolderId === null ? null : configuredCount ?? 1;
    return { ...fields, enabled: Boolean(enabled), profileIds: getProfiles.all(fields.id), mediaCount, stopPath };
  }

  return {
    read: db.transaction((read) => read()).deferred,
    write: db.transaction((write) => write()).immediate,
    list: () => listRows.all().map(scheduleFromRow),
    get: (id) => scheduleFromRow(getRow.get(id)),
    ensureReferences({ profileIds, templateId, mediaFolderId }) {
      if (profileIds.some((id) => getProfileMode.get(id) !== 'LOCAL')) {
        throw invalid('Lịch QA chỉ nhận profile Chromium local còn tồn tại.');
      }
      if (templateId !== null && !getTemplateId.get(templateId)) throw invalid('Mẫu nội dung không còn tồn tại.');
      if (mediaFolderId !== null && !getMediaFolderId.get(mediaFolderId)) throw invalid('Thư mục media không còn tồn tại.');
    },
    save(values, id) {
      const { profileIds, mediaCount, stopPath, ...row } = values;
      row.enabled = Number(row.enabled);
      row.taskConfig = JSON.stringify({ mediaCount, stopPath });
      if (id === undefined) {
        id = Number(insertSchedule.run(row).lastInsertRowid);
      } else {
        updateSchedule.run({ ...row, id });
        deleteProfiles.run(id);
      }
      for (const profileId of profileIds) insertProfile.run(id, profileId);
      return { ...values, id };
    },
    remove(id) {
      requireSchedule(deleteSchedule.run(id).changes);
    },
    disable(id) {
      requireSchedule(disableSchedule.run(id).changes);
      return scheduleFromRow(getRow.get(id));
    },
  };
}

export class Scheduler {
  #started = false;
  #jobs = new Map();
  #dispatching = new Set();
  #notices = new Map();

  constructor({ db, runner, scriptCatalog, cron: clock = cron }) {
    this.runner = runner;
    this.clock = clock;
    this.repository = scheduleRepository(db);
    this.scripts = new Set(scriptCatalog.map(({ id }) => id));
  }

  start() {
    if (this.#started) return;
    this.#started = true;
    const schedules = this.repository.read(this.repository.list);
    for (const schedule of schedules) this.#refresh(schedule);
  }

  stop() {
    this.#started = false;
    for (const id of this.#jobs.keys()) this.#removeJob(id);
    this.#notices.clear();
  }

  list() {
    return this.repository.read(this.repository.list).map((schedule) => this.#publicSchedule(schedule));
  }

  add(input) {
    const schedule = this.repository.write(() => this.repository.save(this.#validate(input, {
      timezone: 'Asia/Bangkok', enabled: true, templateId: null, mediaFolderId: null, mediaCount: null, stopPath: null,
    })));
    this.#refresh(schedule);
    return this.#publicSchedule(schedule);
  }

  patch(id, input) {
    const schedule = this.repository.write(() => {
      if (input?.enabled === false && Object.keys(input).length === 1) return this.repository.disable(id);
      const current = this.repository.get(id);
      return this.repository.save(this.#validate(input, current), id);
    });
    this.#refresh(schedule);
    return this.#publicSchedule(schedule);
  }

  remove(id) {
    this.repository.remove(id);
    this.#removeJob(id);
    this.#notices.delete(id);
  }

  async run(id) {
    const schedule = this.repository.read(() => this.repository.get(id));
    return this.#enqueue(schedule);
  }

  #script(script) {
    const id = script === 'qa-browser' && this.scripts.has('browseAndScroll') ? 'browseAndScroll' : script;
    if (!this.scripts.has(id)) throw invalid('Chọn một kịch bản QA có trong bộ kịch bản.');
    return id;
  }

  #validate(input, current) {
    if (!input || typeof input !== 'object' || Array.isArray(input)
        || Object.keys(input).some((field) => !inputFields.includes(field))) {
      throw invalid('Yêu cầu chứa trường lịch không hợp lệ.');
    }
    const schedule = { ...current, ...input };
    const { enabled, profileIds, stopPath } = schedule;
    if (typeof enabled !== 'boolean') throw invalid('Trạng thái bật lịch phải là true hoặc false.');
    if (!Array.isArray(profileIds) || profileIds.length < 1 || profileIds.length > 100) {
      throw invalid('Chọn từ 1 đến 100 profile Chromium local cho lịch.');
    }
    if (stopPath !== null && !stopPaths.includes(stopPath)) throw invalid('Chọn điểm dừng QA có sẵn.');
    const templateId = schedule.templateId === null ? null : parseProfileId(schedule.templateId);
    const mediaFolderId = schedule.mediaFolderId === null ? null : parseProfileId(schedule.mediaFolderId);
    const removingMedia = input.mediaFolderId === null && !Object.hasOwn(input, 'mediaCount');
    const mediaCount = removingMedia ? null : schedule.mediaCount ?? (mediaFolderId === null ? null : 1);
    if (mediaFolderId === null && mediaCount !== null) throw invalid('Chọn thư mục để đặt số tệp media.');
    if (mediaFolderId !== null && (!Number.isInteger(mediaCount) || mediaCount < 1 || mediaCount > 50)) {
      throw invalid('Số tệp media phải từ 1 đến 50.');
    }
    const values = {
      name: nameValue(schedule.name),
      script: this.#script(schedule.script),
      cronExpression: cronValue(schedule.cronExpression, this.clock),
      timezone: timezoneValue(schedule.timezone),
      enabled, templateId, mediaFolderId, mediaCount, stopPath,
      profileIds: [...new Set(profileIds.map(parseProfileId))].sort((a, b) => a - b),
    };
    this.repository.ensureReferences(values);
    return values;
  }

  #publicSchedule(schedule) {
    const job = this.#jobs.get(schedule.id);
    let nextRunAt = null;
    if (schedule.enabled && job && job.cronExpression === schedule.cronExpression && job.timezone === schedule.timezone) {
      try {
        const next = job.task.getNextRun();
        if (next instanceof Date && Number.isFinite(next.getTime())) nextRunAt = next.toISOString();
      } catch {
        this.#report(schedule, 'NEXT_RUN_FAILED', 'ERROR', 'Không xác định được lần chạy cron tiếp theo.');
      }
    }
    return { ...schedule, nextRunAt };
  }

  #removeJob(id) {
    const job = this.#jobs.get(id);
    if (!job) return;
    this.#jobs.delete(id);
    job.task.destroy();
  }

  #refresh(schedule) {
    if (!this.#started) return;
    const { id, enabled, cronExpression, timezone } = schedule;
    const current = this.#jobs.get(id);
    if (enabled && current?.cronExpression === cronExpression && current.timezone === timezone) return;
    this.#removeJob(id);
    if (!enabled) return;

    const job = { cronExpression, timezone };
    try {
      cronValue(cronExpression, this.clock);
      timezoneValue(timezone);
      job.task = this.clock.createTask(cronExpression, () => this.#tick(id, job), {
        timezone, noOverlap: true, unref: true,
      });
      this.#jobs.set(id, job);
      job.task.on?.('execution:missed', () => {
        if (this.#jobs.get(id) === job) this.#report(schedule, 'MISSED', 'WARN', 'Bỏ qua lượt cron bị trễ.');
      });
      job.task.start();
    } catch {
      this.#removeJob(id);
      this.#report(schedule, 'REGISTRATION_FAILED', 'ERROR', 'Không thể khởi động lịch cron. Kiểm tra cron và múi giờ.');
    }
  }

  async #enqueue(schedule) {
    const { id } = schedule;
    if (this.#dispatching.has(id) || this.runner.hasSchedule(id)) {
      throw new ProfileApiError(409, 'SCHEDULE_OVERLAP', 'Lượt trước của lịch đang chờ hoặc đang chạy.');
    }
    this.#dispatching.add(id);
    try {
      const values = this.repository.read(() => this.#validate({}, schedule));
      const { script, profileIds, templateId, mediaFolderId, mediaCount, stopPath } = values;
      return await this.runner.enqueue({ script, profileIds, templateId, mediaFolderId, mediaCount, stopPath }, { scheduleId: id });
    } finally {
      this.#dispatching.delete(id);
    }
  }

  async #tick(id, job) {
    if (!this.#started || this.#jobs.get(id) !== job) return;
    let schedule;
    try {
      schedule = this.repository.read(() => this.repository.get(id));
      if (!schedule.enabled || schedule.cronExpression !== job.cronExpression || schedule.timezone !== job.timezone) {
        this.#refresh(schedule);
        return;
      }
      await this.#enqueue(schedule);
    } catch (error) {
      if (error.code === 'NOT_FOUND' && !schedule) {
        this.#removeJob(id);
        return;
      }
      if (schedule) {
        const warning = error instanceof ProfileApiError && error.status < 500;
        this.#report(
          schedule, error.code ?? 'DISPATCH_FAILED', warning ? 'WARN' : 'ERROR',
          warning ? 'Bỏ qua lượt cron. ' + error.message : 'Không thể xếp hàng cho lịch cron.',
        );
      }
    }
  }

  #report(schedule, code, status, message) {
    const notices = this.#notices.get(schedule.id) ?? new Map();
    const now = Date.now();
    if (now - (notices.get(code) ?? -Infinity) < warningInterval) return;
    notices.set(code, now);
    this.#notices.set(schedule.id, notices);
    const script = this.scripts.has(schedule.script) ? schedule.script : 'schedule';
    try {
      this.runner.reportScheduleEvent({ scheduleId: schedule.id, script, message, status });
    } catch {
      console.error('Không lưu được nhật ký lịch chạy.');
    }
  }
}
