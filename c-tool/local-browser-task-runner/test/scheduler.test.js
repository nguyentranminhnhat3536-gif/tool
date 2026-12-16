import assert from 'node:assert/strict';
import test from 'node:test';
import cron from 'node-cron';
import { openDatabase } from '../server/db.js';
import { Scheduler } from '../server/scheduler.js';

const nextRun = new Date('2032-01-02T03:04:00.000Z');

function fixture(t, useRealClock = false) {
  const db = openDatabase(':memory:');
  db.prepare('INSERT INTO profiles (name) VALUES (?)').run('Profile local');
  db.prepare('INSERT INTO profiles (name,browser_mode,cdp_endpoint) VALUES (?, ?, ?)').run('CDP', 'CDP', 'ws://127.0.0.1/');
  db.prepare('INSERT INTO templates (name,body) VALUES (?, ?)').run('Template', 'Hi');
  db.prepare('INSERT INTO media_folders (name,local_path) VALUES (?, ?)').run('Media', '/fixture-media');
  const queued = [];
  const events = [];
  const jobs = [];
  let overlapping = false;
  const runner = {
    hasSchedule: () => overlapping,
    enqueue(input, options) {
      queued.push({ input, options });
      return { runIds: [queued.length] };
    },
    reportScheduleEvent(event) { events.push(event); },
  };
  const fakeClock = {
    validate: cron.validate,
    createTask(expression, tick, options) {
      const job = {
        expression, tick, options, active: false,
        start() { this.active = true; },
        destroy() { this.active = false; },
        getNextRun() { return nextRun; },
      };
      jobs.push(job);
      return job;
    },
  };
  const scheduler = new Scheduler({
    db, runner, scriptCatalog: [{ id: 'browseAndScroll' }, { id: 'formSubmitter' }],
    cron: useRealClock ? cron : fakeClock,
  });
  t.after(() => {
    scheduler.stop();
    db.close();
  });
  return { db, scheduler, queued, events, jobs, setOverlap: (value) => { overlapping = value; } };
}

test('scheduler persists schedule settings, refreshes timers and dispatches through the runner', async (t) => {
  const { db, scheduler, queued, jobs } = fixture(t);
  const input = {
    name: 'Morning QA', script: 'qa-browser', cronExpression: '0 9 * * 1-5',
    timezone: 'Asia/Bangkok', profileIds: [1, 1], templateId: 1, mediaFolderId: 1, stopPath: '/qa/verify',
  };
  const saved = scheduler.add(input);
  assert.equal(saved.nextRunAt, null);
  assert.equal(saved.script, 'browseAndScroll');
  assert.equal(saved.mediaCount, 1);
  assert.deepEqual(saved.profileIds, [1]);

  scheduler.start();
  scheduler.start();
  assert.equal(jobs.length, 1);
  assert.deepEqual(jobs[0].options, { timezone: 'Asia/Bangkok', noOverlap: true, unref: true });
  assert.equal(scheduler.list()[0].nextRunAt, nextRun.toISOString());
  await jobs[0].tick();
  assert.deepEqual(queued[0], {
    input: {
      script: 'browseAndScroll', profileIds: [1], templateId: 1,
      mediaFolderId: 1, mediaCount: 1, stopPath: '/qa/verify',
    },
    options: { scheduleId: saved.id },
  });

  db.prepare('DELETE FROM media_folders WHERE id = 1').run();
  assert.equal(scheduler.list()[0].mediaCount, null);
  await jobs[0].tick();
  assert.equal(queued[1].input.mediaCount, null);
  assert.equal(scheduler.patch(saved.id, { mediaFolderId: null }).mediaCount, null);
  assert.equal(jobs.length, 1);
  scheduler.patch(saved.id, { cronExpression: '0 10 * * 1-5' });
  assert.equal(jobs[0].active, false);
  assert.equal(jobs[1].active, true);
  scheduler.patch(saved.id, { enabled: false });
  assert.equal(jobs[1].active, false);
  await jobs[1].tick();
  assert.equal(queued.length, 2);
  assert.deepEqual(await scheduler.run(saved.id), { runIds: [3] });

  scheduler.remove(saved.id);
  assert.equal(db.prepare('SELECT COUNT(*) AS count FROM schedule_profiles').get().count, 0);
  assert.deepEqual(scheduler.list(), []);
});

test('scheduler validates inputs and records bounded skip events for overlapping or orphaned schedules', async (t) => {
  const { db, scheduler, queued, jobs, events, setOverlap } = fixture(t);
  const input = { name: 'QA', script: 'formSubmitter', cronExpression: '* * * * * *', profileIds: [1] };
  for (const patch of [
    { cronExpression: '0-9999999 * * * *' },
    { cronExpression: '0 0-35/50 * * *' },
    { cronExpression: '70 * * * *' },
    { timezone: 'UTC+07:00' },
    { script: 'unknown' },
    { profileIds: [2] },
    { templateId: 99 },
    { mediaCount: 2 },
    { stopPath: '/unconfigured' },
  ]) assert.throws(() => scheduler.add({ ...input, ...patch }), { code: 'INVALID_SCHEDULE' });
  assert.deepEqual(scheduler.list(), []);

  scheduler.start();
  const saved = scheduler.add(input);
  setOverlap(true);
  await assert.rejects(scheduler.run(saved.id), { code: 'SCHEDULE_OVERLAP' });
  await jobs[0].tick();
  await jobs[0].tick();
  assert.equal(events.length, 1);
  assert.equal(events[0].status, 'WARN');

  setOverlap(false);
  db.prepare('DELETE FROM profiles WHERE id = 1').run();
  await jobs[0].tick();
  assert.equal(events.length, 2);
  assert.equal(events[1].status, 'WARN');
  assert.deepEqual(queued, []);
  assert.equal(scheduler.patch(saved.id, { enabled: false }).enabled, false);
  assert.equal(jobs[0].active, false);
});

test('node-cron returns the next IANA-timezone run and removes its timer on stop', (t) => {
  const { scheduler } = fixture(t, true);
  const initialJobs = cron.getTasks().size;
  scheduler.start();
  const record = scheduler.add({
    name: 'QA mỗi ngày', script: 'browseAndScroll', cronExpression: '15 9 * * *',
    timezone: 'Asia/Bangkok', profileIds: [1],
  });
  assert.equal(cron.getTasks().size, initialJobs + 1);
  const when = new Date(record.nextRunAt);
  assert(when > new Date());
  assert.equal(when.getUTCHours(), 2);
  assert.equal(when.getUTCMinutes(), 15);
  scheduler.stop();
  assert.equal(cron.getTasks().size, initialJobs);
  assert.equal(scheduler.list()[0].nextRunAt, null);
});
