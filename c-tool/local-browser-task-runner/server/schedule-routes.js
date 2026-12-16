import express from 'express';
import { parseProfileId, ProfileApiError } from './profiles.js';

const parseJson = express.json({ limit: '32kb', inflate: false });

function requireJson(request, _response, next) {
  if (request.get('content-type')?.split(';', 1)[0].trim().toLowerCase() !== 'application/json') {
    return next(new ProfileApiError(415, 'UNSUPPORTED_MEDIA_TYPE', 'Yêu cầu phải có Content-Type application/json.'));
  }
  next();
}

export function scheduleRoutes(scheduler) {
  const router = express.Router();
  router.get('/schedules', (_request, response) => response.json(scheduler.list()));
  router.post('/schedules', requireJson, parseJson, (request, response) => {
    response.status(201).json(scheduler.add(request.body));
  });
  router.patch('/schedules/:id', requireJson, parseJson, (request, response) => {
    response.json(scheduler.patch(parseProfileId(request.params.id), request.body));
  });
  router.delete('/schedules/:id', (request, response) => {
    scheduler.remove(parseProfileId(request.params.id));
    response.status(204).end();
  });
  router.post('/schedules/:id/run', requireJson, parseJson, async (request, response) => {
    if (request.body !== undefined && (Array.isArray(request.body) || Object.keys(request.body).length)) {
      throw new ProfileApiError(400, 'INVALID_SCHEDULE', 'Lấy cấu hình đã lưu để chạy lịch.');
    }
    response.status(202).json(await scheduler.run(parseProfileId(request.params.id)));
  });
  return router;
}
