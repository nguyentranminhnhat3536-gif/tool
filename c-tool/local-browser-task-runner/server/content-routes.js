import { basename } from 'node:path';
import express from 'express';
import { createContentRepository } from './content.js';
import { parseProfileId, ProfileApiError } from './profiles.js';

const json = express.json({ limit: '128kb', inflate: false });

function requireJson(request, _response, next) {
  if (request.get('content-type')?.split(';', 1)[0].trim().toLowerCase() !== 'application/json') {
    return next(new ProfileApiError(415, 'UNSUPPORTED_MEDIA_TYPE', 'Yêu cầu phải có Content-Type application/json.'));
  }
  next();
}

export function contentRoutes(db) {
  const content = createContentRepository(db);
  const router = express.Router();

  router.get('/templates', (_request, response) => response.json(content.listTemplates()));
  router.post('/templates', requireJson, json, (request, response) => {
    response.status(201).json(content.addTemplate(request.body));
  });
  router.post('/templates/preview', requireJson, json, (request, response) => {
    response.json({ text: content.previewTemplate(request.body) });
  });
  router.patch('/templates/:id', requireJson, json, (request, response) => {
    response.json(content.patchTemplate(parseProfileId(request.params.id), request.body));
  });
  router.delete('/templates/:id', (request, response) => {
    content.deleteTemplate(parseProfileId(request.params.id));
    response.status(204).end();
  });

  router.get('/media-folders', (_request, response) => response.json(content.listMediaFolders()));
  router.post('/media-folders', requireJson, json, async (request, response) => {
    response.status(201).json(await content.addMediaFolder(request.body));
  });
  router.patch('/media-folders/:id', requireJson, json, async (request, response) => {
    response.json(await content.patchMediaFolder(parseProfileId(request.params.id), request.body));
  });
  router.delete('/media-folders/:id', (request, response) => {
    content.deleteMediaFolder(parseProfileId(request.params.id));
    response.status(204).end();
  });
  router.post('/media-folders/:id/pick', requireJson, json, async (request, response) => {
    const input = request.body;
    if (!input || typeof input !== 'object' || Array.isArray(input)
        || Object.keys(input).some((field) => field !== 'count')) {
      throw new ProfileApiError(400, 'INVALID_CONTENT_INPUT', 'Dữ liệu yêu cầu có trường không hợp lệ.');
    }
    const selected = await content.pickMedia(parseProfileId(request.params.id), input.count);
    response.json({ files: selected.map((file) => ({ name: basename(file) })) });
  });
  return router;
}
