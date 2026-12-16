import express from 'express';
import { contentRoutes } from './content-routes.js';
import { LiveLogs } from './live-logs.js';
import { profileRoutes } from './profile-routes.js';
import { ProfileSecretError } from './profile-secrets.js';
import { ProfileApiError } from './profiles.js';
import { registerQaFixture } from './qa-browser-task.js';
import { salesRoutes } from './sales-routes.js';
import { scheduleRoutes } from './schedule-routes.js';
import { scriptCatalog } from './script-registry.js';
import { taskRoutes } from './task-routes.js';

const loopbackHost = /^(?:localhost|127\.0\.0\.1|\[::1\])(?::\d{1,5})?$/i;

export function createApp({ db, staticDirectory, browserSessions, taskRunner, scheduler, liveLogs = new LiveLogs(db) }) {
  const app = express();
  app.disable('x-powered-by');
  app.use((request, response, next) => {
    response.set('X-Content-Type-Options', 'nosniff');
    if (!loopbackHost.test(request.get('host') ?? '')) {
      return response.status(403).json({ error: 'INVALID_HOST' });
    }
    next();
  });
  app.use('/api', (request, response, next) => {
    response.set('Cache-Control', 'no-store');
    const origin = request.get('origin');
    if ((origin !== undefined && origin !== `http://${request.get('host')}`)
        || request.get('Sec-Fetch-Site') === 'cross-site') {
      return response.status(403).json({ error: 'INVALID_ORIGIN' });
    }
    next();
  });

  const schemaVersion = db.prepare('SELECT user_version FROM pragma_user_version').pluck();
  app.get('/api/health', (_request, response) => {
    response.json({ status: 'ok', database: 'ok', schemaVersion: schemaVersion.get() });
  });

  const counts = db.prepare(`
    SELECT (SELECT COUNT(*) FROM folders) AS folders,
           (SELECT COUNT(*) FROM profiles) AS profiles,
           (SELECT COUNT(*) FROM templates) AS templates,
           (SELECT COUNT(*) FROM media_folders) AS mediaFolders,
           (SELECT COUNT(*) FROM schedules) AS schedules,
           (SELECT COUNT(*) FROM logs) AS logs
  `);
  const profileStatuses = db.prepare(`
    SELECT COUNT(*) FILTER (WHERE status = 'READY') AS READY,
           COUNT(*) FILTER (WHERE status = 'RUNNING') AS RUNNING,
           COUNT(*) FILTER (WHERE status = 'PAUSED') AS PAUSED,
           COUNT(*) FILTER (WHERE status = 'ERROR') AS ERROR
    FROM profiles
  `);
  const recentLogs = db.prepare(`
    SELECT logs.id, logs.timestamp, COALESCE(runs.profile_name, profiles.name, '—') AS profile,
           runs.script, logs.status, logs.message
    FROM logs
    JOIN runs ON runs.id = logs.run_id
    LEFT JOIN profiles ON profiles.id = runs.profile_id
    ORDER BY logs.timestamp DESC, logs.id DESC
    LIMIT 20
  `);
  const overview = db.transaction(() => ({
    counts: counts.get(),
    profileStatuses: profileStatuses.get(),
    recentLogs: recentLogs.all(),
  }));
  app.get('/api/overview', (_request, response) => {
    response.json(overview());
  });
  app.get('/api/scripts', (_request, response) => response.json(scriptCatalog));
  app.get('/api/logs/stream', (request, response) => liveLogs.connect(request, response));
  app.use('/api', profileRoutes(db, browserSessions, (id) => taskRunner?.hasProfile(id)));
  app.use('/api', contentRoutes(db));
  app.use('/api/sales', salesRoutes(db));
  if (taskRunner) app.use('/api', taskRoutes(taskRunner));
  if (scheduler) app.use('/api', scheduleRoutes(scheduler));
  app.use('/api', (_request, response) => response.status(404).json({ error: 'NOT_FOUND' }));

  registerQaFixture(app);
  if (staticDirectory) app.use(express.static(staticDirectory));

  app.use((_request, response) => response.status(404).json({ error: 'NOT_FOUND' }));
  app.use((error, _request, response, next) => {
    if (response.headersSent) return next(error);
    if (error instanceof ProfileApiError || error.code === 'INVALID_PROFILE_FILE') {
      return response.status(error.status).json({ error: error.code, message: error.message });
    }
    if (error instanceof ProfileSecretError) {
      return response.status(500).json({ error: 'PROFILE_KEY_UNAVAILABLE', message: error.message });
    }
    if (error.type === 'entity.too.large') {
      return response.status(413).json({ error: 'REQUEST_TOO_LARGE', message: 'Dữ liệu vượt quá giới hạn kích thước.' });
    }
    if (error.type === 'entity.parse.failed') {
      return response.status(400).json({ error: 'INVALID_JSON', message: 'Dữ liệu JSON không hợp lệ.' });
    }
    if (error.status === 415) {
      return response.status(415).json({ error: 'UNSUPPORTED_MEDIA_TYPE' });
    }
    console.error('API request failed.');
    response.status(500).json({ error: 'INTERNAL_ERROR' });
  });
  return app;
}
