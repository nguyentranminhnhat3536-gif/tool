import { execFile } from 'node:child_process';
import { randomInt } from 'node:crypto';
import { lstat, opendir, realpath, statfs } from 'node:fs/promises';
import { extname, isAbsolute, join, parse, resolve, sep } from 'node:path';
import { promisify } from 'node:util';
import { ProfileApiError } from './profiles.js';

const maxTemplateLength = 20_000;
const maxTemplateDepth = 24;
const maxMediaCount = 50;
const maxDirectoryEntries = 20_000;
const run = promisify(execFile);
const controlCharacters = /[\u0000-\u001f\u007f]/u;
const escapable = new Set(['{', '}', '|', '\\']);
const mediaExtensions = new Set([
  '.avif', '.bmp', '.gif', '.heic', '.heif', '.ico', '.jpeg', '.jpg', '.png', '.svg', '.tif', '.tiff', '.webp',
  '.3gp', '.avi', '.m2ts', '.m4v', '.mkv', '.mov', '.mp4', '.mpeg', '.mpg', '.mts', '.ogv', '.webm', '.wmv',
]);
const linuxRemoteFilesystemTypes = new Set([
  0x00c36400, // Ceph
  0x01021997, // 9P
  0x0000517b, // SMB
  0x0000564c, // NCP
  0x00006969, // NFS
  0x5346414f, // OpenAFS
  0x53464846, // WSL shared folders
  0x65735546, // FUSE (includes SSHFS)
  0xfe534d42, // SMB2
  0xff534d42, // CIFS
]);

function contentError(status, code, message) {
  return new ProfileApiError(status, code, message);
}

function spintaxError(body, offset, message) {
  const lines = body.slice(0, offset).split(/\r\n|\r|\n/u);
  const column = [...lines.at(-1)].length + 1;
  return contentError(400, 'INVALID_SPINTAX', `Dòng ${lines.length}, cột ${column}. ${message}`);
}

function parseSpintax(body) {
  if (typeof body !== 'string' || body.length > maxTemplateLength) {
    throw contentError(400, 'INVALID_SPINTAX', 'Nội dung phải là văn bản tối đa 20.000 ký tự.');
  }
  const nullOffset = body.indexOf('\0');
  if (nullOffset !== -1) throw spintaxError(body, nullOffset, 'Ký tự NUL không hợp lệ.');

  const root = [];
  const stack = [];
  let sequence = root;
  let text = '';

  function flushText() {
    if (text) sequence.push(text);
    text = '';
  }

  for (let offset = 0; offset < body.length; offset++) {
    const char = body[offset];
    if (char === '\\' && escapable.has(body[offset + 1])) {
      text += body[++offset];
    } else if (char === '{') {
      if (stack.length === maxTemplateDepth) throw spintaxError(body, offset, 'Tối đa 24 cấp lồng nhau.');
      flushText();
      const first = [];
      const options = [first];
      sequence.push(options);
      stack.push({ outer: sequence, options, offset });
      sequence = first;
    } else if (char === '}') {
      if (!stack.length) throw spintaxError(body, offset, 'Dấu } thiếu dấu { tương ứng.');
      flushText();
      sequence = stack.pop().outer;
    } else if (char === '|' && stack.length) {
      flushText();
      sequence = [];
      stack.at(-1).options.push(sequence);
    } else {
      text += char;
    }
  }
  if (stack.length) throw spintaxError(body, stack.at(-1).offset, 'Dấu { thiếu dấu } tương ứng.');
  flushText();
  return root;
}

export function renderSpintax(body, random = Math.random) {
  const output = [];
  function render(sequence) {
    for (const node of sequence) {
      if (typeof node === 'string') {
        output.push(node);
        continue;
      }
      if (node.length === 1) {
        render(node[0]);
        continue;
      }
      const value = random();
      if (!Number.isFinite(value) || value < 0 || value >= 1) {
        throw new RangeError('Spintax random source must return a number from 0 up to 1.');
      }
      render(node[Math.floor(value * node.length)]);
    }
  }
  render(parseSpintax(body));
  return output.join('');
}

function requestFields(input, fields) {
  if (!input || typeof input !== 'object' || Array.isArray(input)
      || Object.keys(input).some((field) => !fields.includes(field))) {
    throw contentError(400, 'INVALID_CONTENT_INPUT', 'Dữ liệu yêu cầu có trường không hợp lệ.');
  }
  return input;
}

function contentName(value) {
  if (typeof value !== 'string' || controlCharacters.test(value) || !value.trim() || value.trim().length > 150) {
    throw contentError(400, 'INVALID_CONTENT_INPUT', 'Tên phải có từ 1 đến 150 ký tự.');
  }
  return value.trim();
}

function invalidPath() {
  return contentError(400, 'INVALID_MEDIA_PATH', 'Hãy chọn đường dẫn tuyệt đối đến thư mục trên ổ đĩa cục bộ.');
}

function folderUnavailable() {
  return contentError(409, 'MEDIA_FOLDER_UNAVAILABLE', 'Không thể truy cập thư mục media. Kiểm tra đường dẫn và quyền truy cập.');
}

function normalizeLocalPath(value) {
  if (typeof value !== 'string' || !value || value.length > 4096
      || controlCharacters.test(value) || !isAbsolute(value)) throw invalidPath();
  if (process.platform === 'win32') {
    if (!/^[a-z]:[\\/]/iu.test(value) || /[<>:"|?*]/u.test(value.slice(2))) throw invalidPath();
    const normalized = resolve(value);
    return normalized[0].toUpperCase() + normalized.slice(1);
  }
  if (value.startsWith('//')) throw invalidPath();
  const normalized = resolve(value);
  if (/^\/(?:dev|proc|sys)(?:\/|$)/u.test(normalized)) throw invalidPath();
  return normalized;
}

async function assertLocalDrive(path) {
  if (process.platform === 'win32') {
    const powershell = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe');
    const driveLetter = path[0];
    const { stdout } = await run(powershell, [
      '-NoLogo', '-NoProfile', '-NonInteractive', '-Command',
      `[int]([System.IO.DriveInfo]::new('${driveLetter}').DriveType)`,
    ], { timeout: 4_000, windowsHide: true });
    if (!['2', '3', '5', '6'].includes(stdout.trim())) throw invalidPath();
  } else if (process.platform === 'linux') {
    if (linuxRemoteFilesystemTypes.has((await statfs(path)).type >>> 0)) throw invalidPath();
  }
}

async function inspectDirectory(path) {
  const { root } = parse(path);
  let current = root;
  let stat = await lstat(current, { bigint: true });
  for (const part of path.slice(root.length).split(sep).filter(Boolean)) {
    current = join(current, part);
    stat = await lstat(current, { bigint: true });
    if (!stat.isDirectory() || stat.isSymbolicLink()) throw invalidPath();
  }
  const canonical = normalizeLocalPath(await realpath(path));
  const matches = process.platform === 'win32' ? path.toLowerCase() === canonical.toLowerCase() : path === canonical;
  const canonicalStat = await lstat(canonical, { bigint: true });
  if (!matches || !canonicalStat.isDirectory() || canonicalStat.isSymbolicLink()
      || stat.dev !== canonicalStat.dev || stat.ino !== canonicalStat.ino) throw invalidPath();
  return { path: canonical, stat: canonicalStat };
}

async function localDirectory(value) {
  const path = normalizeLocalPath(value);
  try {
    if (process.platform === 'win32') await assertLocalDrive(path);
    const directory = await inspectDirectory(path);
    if (process.platform === 'linux') await assertLocalDrive(directory.path);
    return directory;
  } catch (error) {
    if (error instanceof ProfileApiError) throw error;
    throw folderUnavailable();
  }
}

function mediaCount(value) {
  if (!Number.isInteger(value) || value < 1 || value > maxMediaCount) {
    throw contentError(400, 'INVALID_MEDIA_COUNT', 'Số tệp cần chọn phải là số nguyên từ 1 đến 50.');
  }
  return value;
}

async function sampleMedia(path, count) {
  const directory = await localDirectory(path);
  const selected = [];
  try {
    let visited = 0;
    let candidates = 0;
    const entries = await opendir(directory.path);
    for await (const entry of entries) {
      if (++visited > maxDirectoryEntries) {
        throw contentError(409, 'MEDIA_FOLDER_TOO_LARGE', 'Thư mục media vượt quá 20.000 mục.');
      }
      if (!entry.isFile() || !mediaExtensions.has(extname(entry.name).toLowerCase())) continue;
      const index = randomInt(++candidates);
      if (selected.length < count) selected.push(entry.name);
      else if (index < count) selected[index] = entry.name;
    }
    const checked = await inspectDirectory(directory.path);
    if (checked.path !== directory.path || checked.stat.dev !== directory.stat.dev
        || checked.stat.ino !== directory.stat.ino) throw folderUnavailable();
    if (selected.length < count) {
      throw contentError(409, 'MEDIA_FILES_INSUFFICIENT', 'Thư mục không đủ tệp ảnh hoặc video để chọn.');
    }
    const files = selected.map((name) => join(directory.path, name));
    const stats = await Promise.all(files.map((file) => lstat(file)));
    if (stats.some((stat) => !stat.isFile() || stat.isSymbolicLink())) throw folderUnavailable();
    return files;
  } catch (error) {
    if (error instanceof ProfileApiError) throw error;
    throw folderUnavailable();
  }
}

export function createContentRepository(db) {
  const listTemplates = db.prepare('SELECT id, name, body FROM templates ORDER BY name COLLATE NOCASE, id');
  const selectTemplate = db.prepare('SELECT id, name, body FROM templates WHERE id = ?');
  const insertTemplate = db.prepare('INSERT INTO templates (name, body) VALUES (?, ?) RETURNING id, name, body');
  const patchTemplate = db.prepare(`
    UPDATE templates SET name = COALESCE(?, name), body = COALESCE(?, body)
    WHERE id = ? RETURNING id, name, body
  `);
  const deleteTemplate = db.prepare('DELETE FROM templates WHERE id = ?');
  const listMediaFolders = db.prepare('SELECT id, name, local_path AS path FROM media_folders ORDER BY name COLLATE NOCASE, id');
  const selectMediaFolder = db.prepare('SELECT id, name, local_path AS path FROM media_folders WHERE id = ?');
  const insertMediaFolder = db.prepare(`
    INSERT INTO media_folders (name, local_path) VALUES (?, ?) RETURNING id, name, local_path AS path
  `);
  const patchMediaFolder = db.prepare(`
    UPDATE media_folders SET name = COALESCE(?, name), local_path = COALESCE(?, local_path)
    WHERE id = ? RETURNING id, name, local_path AS path
  `);
  const deleteMediaFolder = db.prepare('DELETE FROM media_folders WHERE id = ?');

  function requireRecord(record) {
    if (!record) throw contentError(404, 'NOT_FOUND', 'Không tìm thấy mẫu nội dung hoặc thư mục media.');
    return record;
  }

  function withUniqueConstraint(write, message) {
    try {
      return write();
    } catch (error) {
      if (error.code !== 'SQLITE_CONSTRAINT_UNIQUE') throw error;
      throw contentError(409, 'CONTENT_EXISTS', message);
    }
  }

  function saveTemplate(input, id) {
    requestFields(input, ['name', 'body']);
    const inserting = id === undefined;
    const name = inserting || Object.hasOwn(input, 'name') ? contentName(input.name) : null;
    let body = null;
    if (inserting || Object.hasOwn(input, 'body')) {
      parseSpintax(input.body);
      body = input.body;
    }
    return withUniqueConstraint(() => (inserting
      ? insertTemplate.get(name, body)
      : requireRecord(patchTemplate.get(name, body, id))), 'Tên mẫu nội dung đã tồn tại.');
  }

  async function saveMediaFolder(input, id) {
    requestFields(input, ['name', 'path']);
    const inserting = id === undefined;
    const name = inserting || Object.hasOwn(input, 'name') ? contentName(input.name) : null;
    const path = inserting || Object.hasOwn(input, 'path') ? (await localDirectory(input.path)).path : null;
    return withUniqueConstraint(() => (inserting
      ? insertMediaFolder.get(name, path)
      : requireRecord(patchMediaFolder.get(name, path, id))), 'Đường dẫn thư mục media đã tồn tại.');
  }

  return {
    listTemplates: () => listTemplates.all(),
    getTemplate: (id) => requireRecord(selectTemplate.get(id)),
    addTemplate: (input) => saveTemplate(input),
    patchTemplate: (id, input) => saveTemplate(input, id),
    deleteTemplate: (id) => requireRecord(deleteTemplate.run(id).changes),
    previewTemplate(input) {
      requestFields(input, ['body']);
      return renderSpintax(input.body);
    },
    listMediaFolders: () => listMediaFolders.all(),
    getMediaFolder: (id) => requireRecord(selectMediaFolder.get(id)),
    addMediaFolder: (input) => saveMediaFolder(input),
    patchMediaFolder: (id, input) => saveMediaFolder(input, id),
    deleteMediaFolder: (id) => requireRecord(deleteMediaFolder.run(id).changes),
    pickMedia(id, count = 1) {
      const folder = requireRecord(selectMediaFolder.get(id));
      return sampleMedia(folder.path, mediaCount(count));
    },
  };
}
