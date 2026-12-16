import assert from 'node:assert/strict';
import { mkdir, mkdtemp, realpath, rename, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { createContentRepository, renderSpintax } from '../server/content.js';
import { openDatabase } from '../server/db.js';

test('Spintax preserves text and escapes, renders blank and nested alternatives, and locates errors', () => {
  assert.equal(renderSpintax('Chào {A|{B|C}}!', () => 0), 'Chào A!');
  assert.equal(renderSpintax('Chào {A|{B|C}}!', () => 0.99), 'Chào C!');
  assert.equal(renderSpintax('Trước{|sau}.', () => 0), 'Trước.');
  assert.equal(renderSpintax(String.raw`\{A\|B\} / C:\temp / \\`), '{A|B} / C:\\temp / \\');
  assert.equal(renderSpintax('Đơn | lẻ\n'), 'Đơn | lẻ\n');
  assert.throws(
    () => renderSpintax('Xin chào\r\n🙂{A|B'),
    { code: 'INVALID_SPINTAX', message: /Dòng 2, cột 2/u },
  );
  assert.throws(() => renderSpintax('Sai }'), { code: 'INVALID_SPINTAX' });
  assert.throws(() => renderSpintax('{'.repeat(25) + '}'.repeat(25)), { code: 'INVALID_SPINTAX' });
  assert.throws(() => renderSpintax('a'.repeat(20_001)), { code: 'INVALID_SPINTAX' });
});

test('content repository validates template writes and selects only unique immediate local media', async (t) => {
  const root = await mkdtemp(join(await realpath(tmpdir()), 'runner-content-'));
  const media = join(root, 'media');
  const db = openDatabase(':memory:');
  t.after(async () => {
    db.close();
    await rm(root, { recursive: true, force: true });
  });
  await mkdir(join(media, 'nested'), { recursive: true });
  await Promise.all([
    writeFile(join(media, 'ảnh.PNG'), ''),
    writeFile(join(media, 'clip.mp4'), ''),
    writeFile(join(media, 'notes.txt'), ''),
    writeFile(join(media, 'nested', 'hidden.jpg'), ''),
  ]);

  const content = createContentRepository(db);
  const template = content.addTemplate({ name: 'Ghi chú', body: '{A|}' });
  assert.throws(() => content.patchTemplate(template.id, { body: 'Sai }' }), { code: 'INVALID_SPINTAX' });
  assert.throws(() => content.addTemplate({ name: template.name, body: '' }), { code: 'CONTENT_EXISTS' });
  assert.equal(content.getTemplate(template.id).body, '{A|}');
  assert.equal(content.patchTemplate(template.id, { name: 'Tiêu đề' }).body, '{A|}');
  assert.deepEqual(content.listTemplates().map(({ name }) => name), ['Tiêu đề']);
  content.deleteTemplate(template.id);
  assert.throws(() => content.getTemplate(template.id), { code: 'NOT_FOUND' });

  await assert.rejects(content.addMediaFolder({ name: 'Relative', path: './media' }), { code: 'INVALID_MEDIA_PATH' });
  await assert.rejects(content.addMediaFolder({ name: 'Network', path: '//host/share' }), { code: 'INVALID_MEDIA_PATH' });
  if (process.platform === 'win32') {
    await assert.rejects(content.addMediaFolder({ name: 'Device', path: '\\\\.\\C:\\media' }), { code: 'INVALID_MEDIA_PATH' });
  }
  const folder = await content.addMediaFolder({ name: 'Kho', path: media });
  assert.deepEqual(new Set(await content.pickMedia(folder.id, 2)), new Set([
    join(folder.path, 'ảnh.PNG'),
    join(folder.path, 'clip.mp4'),
  ]));
  assert.equal((await content.pickMedia(folder.id)).length, 1);
  await assert.rejects(content.pickMedia(folder.id, 3), { code: 'MEDIA_FILES_INSUFFICIENT' });
  assert.throws(() => content.pickMedia(folder.id, 51), { code: 'INVALID_MEDIA_COUNT' });
  assert.equal((await content.patchMediaFolder(folder.id, { name: 'Kho mới' })).path, folder.path);

  const moved = join(root, 'moved');
  await rename(media, moved);
  await assert.rejects(content.pickMedia(folder.id), { code: 'MEDIA_FOLDER_UNAVAILABLE' });
  try {
    await symlink(moved, media, process.platform === 'win32' ? 'junction' : 'dir');
    await assert.rejects(content.pickMedia(folder.id), { code: 'INVALID_MEDIA_PATH' });
  } catch (error) {
    if (!['EPERM', 'EACCES'].includes(error.code)) throw error;
  }
  content.deleteMediaFolder(folder.id);
  assert.deepEqual(content.listMediaFolders(), []);
});
