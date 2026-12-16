import express from 'express';
import { ProfileApiError } from './profiles.js';

const parseJson = express.json({ limit: '32kb', inflate: false });

function requireJson(request, _response, next) {
  if (!request.is('application/json')) {
    return next(new ProfileApiError(415, 'UNSUPPORTED_MEDIA_TYPE', 'Yêu cầu phải có Content-Type application/json.'));
  }
  next();
}

export function taskRoutes(runner) {
  const router = express.Router();
  router.get('/tasks', (_request, response) => response.json(runner.list()));
  router.patch('/tasks/settings', requireJson, parseJson, (request, response) => {
    runner.configure(request.body);
    response.json(runner.list());
  });
  router.post('/tasks', requireJson, parseJson, async (request, response) => {
    response.status(202).json(await runner.enqueue(request.body));
  });
  router.post('/tasks/stop', requireJson, parseJson, async (_request, response) => {
    await runner.stopAll();
    response.json(runner.list());
  });
  return router;
}
