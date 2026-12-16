import { parse } from 'csv-parse/sync';
import express from 'express';
import { ProfileApiError } from './profiles.js';

const leadFields = {
  name: ['Tên khách', 160, true],
  contact: ['Liên hệ', 240, true],
  need: ['Nhu cầu', 2000],
  source: ['Nguồn', 160],
  assignee: ['Người phụ trách', 160],
  notes: ['Ghi chú', 2000],
};
const contentFields = {
  title: ['Tiêu đề', 160, true],
  channel: ['Kênh đăng', 160, true],
  body: ['Nội dung', 20_000, true],
};
const leadStatuses = ['NEW', 'IN_PROGRESS', 'WON', 'CLOSED'];
const contentTransitions = {
  DRAFT: ['DRAFT', 'APPROVED'],
  APPROVED: ['DRAFT', 'APPROVED', 'PUBLISHED'],
  PUBLISHED: ['DRAFT', 'PUBLISHED'],
};
const csvHeaders = new Map([
  ['name', 'name'], ['ten', 'name'], ['tenkhach', 'name'], ['hoten', 'name'],
  ['contact', 'contact'], ['lienhe', 'contact'], ['thongtinlienhe', 'contact'],
  ['need', 'need'], ['nhucau', 'need'],
  ['source', 'source'], ['nguon', 'source'],
  ['assignee', 'assignee'], ['phutrach', 'assignee'], ['nguoiphutrach', 'assignee'],
  ['notes', 'notes'], ['ghichu', 'notes'],
]);
const json = express.json({ limit: '1mb', inflate: false });
const clock = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

function invalid(message) {
  return new ProfileApiError(400, 'INVALID_SALES_INPUT', message);
}

function duplicateLead() {
  return new ProfileApiError(409, 'DUPLICATE_LEAD', 'Đã có lead dùng thông tin liên hệ này.');
}

function requireJson(request, _response, next) {
  if (request.get('content-type')?.split(';', 1)[0].trim().toLowerCase() !== 'application/json') {
    return next(new ProfileApiError(415, 'UNSUPPORTED_MEDIA_TYPE', 'Yêu cầu phải có Content-Type application/json.'));
  }
  next();
}

function idValue(value) {
  const id = /^[1-9]\d*$/u.test(value) ? Number(value) : NaN;
  if (!Number.isSafeInteger(id)) throw invalid('Mã bản ghi không hợp lệ.');
  return id;
}

function requireRecord(record) {
  if (!record) throw new ProfileApiError(404, 'NOT_FOUND', 'Không tìm thấy bản ghi.');
  return record;
}

function validateInput(input, allowed) {
  if (!input || typeof input !== 'object' || Array.isArray(input)
      || Object.keys(input).some((field) => !allowed.includes(field))) {
    throw invalid('Dữ liệu có trường không hợp lệ.');
  }
}

function readField(input, current, field, fallback = '') {
  return Object.hasOwn(input, field) ? input[field] : current?.[field] ?? fallback;
}

function readText(input, current, fields) {
  return Object.fromEntries(Object.entries(fields).map(([field, [label, max, required]]) => {
    const value = readField(input, current, field);
    if (typeof value !== 'string') throw invalid(label + ' phải là văn bản.');
    const text = value.trim();
    if (required && !text) throw invalid('Nhập ' + label.toLowerCase() + '.');
    if (text.length > max || /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/u.test(text)) {
      throw invalid(label + ' phải có tối đa ' + max + ' ký tự và dùng ký tự văn bản hợp lệ.');
    }
    return [field, text];
  }));
}

function contactKey(contact) {
  const normalized = contact.normalize('NFKC').trim().toLowerCase();
  return /^\+?[\d\s().-]+$/u.test(normalized) && /\d/u.test(normalized)
    ? normalized.replace(/\D/gu, '')
    : normalized;
}

function readLead(input, current) {
  validateInput(input, [...Object.keys(leadFields), 'status']);
  const text = readText(input, current, leadFields);
  const status = readField(input, current, 'status', 'NEW');
  if (!leadStatuses.includes(status)) throw invalid('Trạng thái lead không hợp lệ.');
  return { ...text, status, contactKey: contactKey(text.contact) };
}

function publishedUrlValue(value) {
  if (value == null || value === '') return '';
  if (typeof value !== 'string' || value.length > 2048) throw invalid('URL bài đăng không hợp lệ.');
  const input = value.trim();
  if (!input) return '';
  const url = /^https?:\/\//iu.test(input) && !/[\s\\\u0000-\u001f\u007f]/u.test(input) && URL.parse(input);
  if (!url || url.username || url.password) throw invalid('URL bài đăng phải dùng HTTP hoặc HTTPS hợp lệ.');
  return url.href;
}

function readContent(input, current) {
  validateInput(input, [...Object.keys(contentFields), 'status', 'publishedUrl']);
  const text = readText(input, current, contentFields);
  const status = readField(input, current, 'status', 'DRAFT');
  if (typeof status !== 'string' || !Object.hasOwn(contentTransitions, status)) {
    throw invalid('Trạng thái nội dung không hợp lệ.');
  }
  const allowed = current ? contentTransitions[current.status] : ['DRAFT'];
  if (!allowed.includes(status)) {
    throw new ProfileApiError(409, 'INVALID_CONTENT_TRANSITION', 'Duyệt nội dung trước khi ghi nhận đã đăng.');
  }
  const revising = current && current.status !== 'DRAFT' && status === 'DRAFT';
  if (current && current.status !== 'DRAFT' && !revising
      && Object.keys(contentFields).some((field) => current[field] !== text[field])) {
    throw new ProfileApiError(409, 'INVALID_CONTENT_TRANSITION', 'Đưa nội dung về bản nháp trước khi chỉnh sửa.');
  }
  const publishedUrl = publishedUrlValue(readField(input, current, 'publishedUrl'));
  return { ...text, status, publishedUrl: revising ? '' : publishedUrl };
}

function readCsv(input) {
  validateInput(input, ['csv']);
  const csv = input.csv;
  if (typeof csv !== 'string' || !csv.trim() || Buffer.byteLength(csv) > 128 * 1024 || csv.includes('\ufffd')) {
    throw invalid('Chọn tệp CSV UTF-8 có dung lượng tối đa 128 KiB.');
  }
  let records;
  try {
    const firstLine = csv.trimStart().split(/\r\n?|\n/u, 1)[0];
    const delimiter = firstLine.includes(';') && !firstLine.includes(',') ? ';' : ',';
    records = parse(csv, { bom: true, delimiter, skip_empty_lines: true, trim: true, max_record_size: 16_384 });
  } catch {
    throw invalid('CSV không hợp lệ. Kiểm tra dấu phẩy, dấu ngoặc kép và số cột trên mỗi hàng.');
  }
  const [header, ...rows] = records;
  if (rows.length < 1 || rows.length > 1000) throw invalid('Mỗi tệp CSV cần có từ 1 đến 1.000 lead.');
  const columns = header.map((name) => {
    const key = name.toLowerCase().normalize('NFD').replace(/\p{M}|[\s_]/gu, '').replace(/đ/gu, 'd');
    return csvHeaders.get(key);
  });
  if (columns.includes(undefined) || new Set(columns).size !== columns.length
      || !columns.includes('name') || !columns.includes('contact')) {
    throw invalid('CSV cần cột Name và Contact. Có thể thêm Need, Source, Assignee và Notes.');
  }
  return rows.map((row, index) => {
    try {
      return readLead(Object.fromEntries(columns.map((column, field) => [column, row[field]])));
    } catch (error) {
      if (!(error instanceof ProfileApiError)) throw error;
      throw invalid('Lead trong CSV số ' + (index + 1) + ' không hợp lệ. ' + error.message);
    }
  });
}

function prepareRepository(db) {
  const leadColumns = 'id, name, contact, need, source, assignee, status, notes, created_at AS createdAt, updated_at AS updatedAt';
  const contentColumns = 'id, title, channel, body, status, published_url AS publishedUrl, created_at AS createdAt, updated_at AS updatedAt';
  const leadList = db.prepare('SELECT ' + leadColumns + ' FROM sales_leads ORDER BY updated_at DESC, id DESC');
  const leadGet = db.prepare('SELECT ' + leadColumns + ' FROM sales_leads WHERE id = ?');
  const leadAdd = db.prepare(
    'INSERT INTO sales_leads (name, contact, contact_key, need, source, assignee, status, notes) ' +
    'VALUES (@name, @contact, @contactKey, @need, @source, @assignee, @status, @notes) ' +
    'ON CONFLICT (contact_key) DO NOTHING RETURNING ' + leadColumns,
  );
  const leadEdit = db.prepare(
    'UPDATE sales_leads SET name = @name, contact = @contact, contact_key = @contactKey, need = @need, ' +
    'source = @source, assignee = @assignee, status = @status, notes = @notes, updated_at = ' + clock +
    ' WHERE id = @id RETURNING ' + leadColumns,
  );
  const leadDelete = db.prepare('DELETE FROM sales_leads WHERE id = ?');
  const contentList = db.prepare('SELECT ' + contentColumns + ' FROM sales_content ORDER BY updated_at DESC, id DESC');
  const contentGet = db.prepare('SELECT ' + contentColumns + ' FROM sales_content WHERE id = ?');
  const contentAdd = db.prepare(
    'INSERT INTO sales_content (title, channel, body, status, published_url) ' +
    'VALUES (@title, @channel, @body, @status, @publishedUrl) RETURNING ' + contentColumns,
  );
  const contentEdit = db.prepare(
    'UPDATE sales_content SET title = @title, channel = @channel, body = @body, status = @status, ' +
    'published_url = @publishedUrl, updated_at = ' + clock + ' WHERE id = @id RETURNING ' + contentColumns,
  );
  const contentDelete = db.prepare('DELETE FROM sales_content WHERE id = ?');

  return {
    listLeads: () => leadList.all(),
    addLead(input) {
      const lead = leadAdd.get(readLead(input));
      if (!lead) throw duplicateLead();
      return lead;
    },
    updateLead: db.transaction((id, input) => {
      const lead = readLead(input, requireRecord(leadGet.get(id)));
      try {
        return leadEdit.get({ id, ...lead });
      } catch (error) {
        if (error.code === 'SQLITE_CONSTRAINT_UNIQUE') throw duplicateLead();
        throw error;
      }
    }).immediate,
    removeLead: (id) => requireRecord(leadDelete.run(id).changes),
    importLeads: db.transaction((leads) => {
      let imported = 0;
      for (const lead of leads) if (leadAdd.get(lead)) imported++;
      return { imported, skipped: leads.length - imported };
    }).immediate,
    listContent: () => contentList.all(),
    addContent: (input) => contentAdd.get(readContent(input)),
    updateContent: db.transaction((id, input) => {
      return contentEdit.get({ id, ...readContent(input, requireRecord(contentGet.get(id))) });
    }).immediate,
    removeContent: (id) => requireRecord(contentDelete.run(id).changes),
  };
}

export function salesRoutes(db) {
  const sales = prepareRepository(db);
  const router = express.Router();

  router.get('/leads', (_request, response) => response.json(sales.listLeads()));
  router.post('/leads', requireJson, json, (request, response) => {
    response.status(201).json(sales.addLead(request.body));
  });
  router.post('/leads/import', requireJson, json, (request, response) => {
    response.json(sales.importLeads(readCsv(request.body)));
  });
  router.patch('/leads/:id', requireJson, json, (request, response) => {
    response.json(sales.updateLead(idValue(request.params.id), request.body));
  });
  router.delete('/leads/:id', (request, response) => {
    sales.removeLead(idValue(request.params.id));
    response.status(204).end();
  });

  router.get('/content', (_request, response) => response.json(sales.listContent()));
  router.post('/content', requireJson, json, (request, response) => {
    response.status(201).json(sales.addContent(request.body));
  });
  router.patch('/content/:id', requireJson, json, (request, response) => {
    response.json(sales.updateContent(idValue(request.params.id), request.body));
  });
  router.delete('/content/:id', (request, response) => {
    sales.removeContent(idValue(request.params.id));
    response.status(204).end();
  });
  return router;
}
