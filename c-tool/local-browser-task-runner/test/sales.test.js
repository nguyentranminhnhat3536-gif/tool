import assert from 'node:assert/strict';
import { once } from 'node:events';
import test from 'node:test';
import { createApp } from '../server/app.js';
import { openDatabase } from '../server/db.js';

async function salesApi(t) {
  const db = openDatabase(':memory:');
  let server;
  t.after(async () => {
    try {
      if (server?.listening) await new Promise((resolve) => server.close(resolve));
    } finally {
      db.close();
    }
  });
  server = createApp({ db }).listen(0, '127.0.0.1');
  await once(server, 'listening');
  const base = `http://127.0.0.1:${server.address().port}/api/sales`;

  return async (method, path, { body, statuses = [200] } = {}) => {
    const response = await fetch(base + path, {
      method,
      headers: body === undefined ? undefined : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const responseText = await response.text();
    assert.ok(statuses.includes(response.status), `${method} ${path}: ${response.status} ${responseText}`);
    return responseText ? JSON.parse(responseText) : null;
  };
}

test('sales leads support intake, CSV deduplication and handoff to a salesperson', async (t) => {
  const request = await salesApi(t);
  assert.deepEqual(await request('GET', '/leads'), []);
  await request('POST', '/leads', { body: { name: 'Thiếu liên hệ' }, statuses: [400] });

  const contact = 'ngoc@example.invalid';
  const lead = await request('POST', '/leads', {
    body: { name: 'Ngọc thử nghiệm', contact, need: 'Tìm máy phù hợp', source: 'Form tư vấn' },
    statuses: [201],
  });
  assert.equal(lead.status, 'NEW');
  assert.equal(lead.contact, contact);
  const duplicate = await request('POST', '/leads', {
    body: { name: 'Bản trùng', contact: contact.toUpperCase() }, statuses: [409],
  });
  assert.equal(duplicate.error, 'DUPLICATE_LEAD');

  const csv = [
    'Name,Contact,Need,Source,Assignee',
    'Bản trùng,NGOC@example.invalid,Không ghi đè,CSV,Khoa',
    'Hoà thử nghiệm,hoa@example.invalid,"Màu xanh, giao tuần này",Form,Lan',
    'Bản trùng trong tệp,hoa@example.invalid,Không ghi đè,CSV,Khoa',
  ].join('\n');
  const importLead = () => request('POST', '/leads/import', { body: { csv }, statuses: [200, 201] });
  assert.deepEqual(await importLead(), { imported: 1, skipped: 2 });
  assert.deepEqual(await importLead(), { imported: 0, skipped: 3 });
  await request('POST', '/leads/import', {
    body: { csv: 'Name,Contact\nChờ lưu,rollback@example.invalid\nThiếu liên hệ,' }, statuses: [400],
  });

  const handoff = await request('PATCH', `/leads/${lead.id}`, {
    body: { assignee: 'Lan', status: 'IN_PROGRESS', notes: 'Khách muốn được tư vấn vào buổi sáng' },
  });
  assert.deepEqual([handoff.assignee, handoff.status, handoff.need], ['Lan', 'IN_PROGRESS', lead.need]);
  assert.equal(handoff.notes, 'Khách muốn được tư vấn vào buổi sáng');
  const leads = await request('GET', '/leads');
  assert.equal(leads.length, 2);
  assert.equal(leads.find((item) => item.contact === 'hoa@example.invalid').need, 'Màu xanh, giao tuần này');
  assert.equal((await request('PATCH', `/leads/${lead.id}`, { body: { status: 'WON' } })).status, 'WON');
  await request('DELETE', `/leads/${lead.id}`, { statuses: [204] });
  assert.ok((await request('GET', '/leads')).every((item) => item.id !== lead.id));
});

test('owned-channel content tracks drafts, approval and a manually recorded publication', async (t) => {
  const request = await salesApi(t);
  await request('POST', '/content', { body: { title: 'Thiếu nội dung' }, statuses: [400] });
  const fields = { title: 'Giới thiệu sản phẩm', channel: 'Trang của đội', body: 'Mô tả sản phẩm\nLiên hệ để được tư vấn.' };
  const draft = await request('POST', '/content', { body: fields, statuses: [201] });
  const path = `/content/${draft.id}`;
  assert.equal(draft.status, 'DRAFT');
  assert.equal(draft.body, fields.body);

  const skippedApproval = await request('PATCH', path, { body: { status: 'PUBLISHED' }, statuses: [409] });
  assert.equal(skippedApproval.error, 'INVALID_CONTENT_TRANSITION');
  const approved = await request('PATCH', path, { body: { status: 'APPROVED' } });
  assert.equal(approved.status, 'APPROVED');
  await request('PATCH', path, { body: { status: 'PUBLISHED', publishedUrl: 'javascript:void(0)' }, statuses: [400] });
  const publishedUrl = 'https://owned.example.invalid/post-1';
  const published = await request('PATCH', path, { body: { status: 'PUBLISHED', publishedUrl } });
  assert.equal(published.status, 'PUBLISHED');
  assert.equal(published.publishedUrl, publishedUrl);
  assert.equal((await request('GET', '/content'))[0].id, draft.id);
  await request('DELETE', path, { statuses: [204] });
  assert.deepEqual(await request('GET', '/content'), []);
});
