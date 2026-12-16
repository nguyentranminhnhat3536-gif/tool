const headers = ['ten_hien_thi', 'ma_ho_so', 'vai_tro'];
const fileLimit = 64 * 1024;
const profileRoles = {crawl: 'Crawl', comment: 'Bình luận', share: 'Chia sẻ', review: 'Chờ phân vai'};

export function parseProfilesList(text, allowTabs = false) {
  const lines = text.replace(/^\uFEFF/, '').split(/\r\n|\n|\r/);
  const delimiter = allowTabs && lines[0].includes('\t') ? '\t' : ',';
  const cell = '(?:"((?:[^"]|"")*)"|([^"' + delimiter + ']*))';
  const row = new RegExp('^' + [cell, cell, cell].join(delimiter) + '$');
  function readColumns(line) {
    const parts = row.exec(line);
    return parts && [1, 3, 5].map(index => (parts[index] ?? parts[index + 1]).replaceAll('""', '"').trim());
  }
  const heading = readColumns(lines.shift());
  if (!heading || heading.join(',') !== headers.join(',')) {
    throw new Error('File cần đúng ba cột trong mẫu. Nếu file chứa thông tin đăng nhập, hãy dùng một file danh sách hồ sơ riêng.');
  }
  const parsed = [];
  for (const [index, line] of lines.entries()) {
    if (!line.trim()) continue;
    const columns = readColumns(line);
    if (!columns) throw new Error('Sai số cột hoặc dấu ngoặc kép ở dòng ' + (index + 2) + '.');
    const [ten_hien_thi, code, role] = columns;
    const ma_ho_so = code.toLowerCase();
    const vai_tro = role.toLowerCase();
    const idMatch = /^acc([0-9]{2,6})$/.exec(ma_ho_so);
    const idValid = ma_ho_so === 'main' || (idMatch && Number(idMatch[1]) >= 2 &&
      ma_ho_so === 'acc' + String(Number(idMatch[1])).padStart(2, '0'));
    if (!idValid || !Object.hasOwn(profileRoles, vai_tro) ||
        !/^[\p{L}\p{N}\p{M} ._(),’'-]{1,100}$/u.test(ten_hien_thi)) {
      throw new Error('Tên, mã hồ sơ hoặc vai trò không hợp lệ ở dòng ' + (index + 2) + '.');
    }
    parsed.push({ten_hien_thi: ten_hien_thi.normalize('NFC'), ma_ho_so, vai_tro});
  }
  if (parsed.length < 1 || parsed.length > 100) throw new Error('Nhập từ 1 đến 100 hồ sơ mỗi lần.');
  return parsed;
}

const dialog = globalThis.document?.getElementById('acc-import-dialog');
if (dialog) {
  const element = id => document.getElementById(id);
  const field = element('acc-import-file');
  const save = element('acc-import-save');
  const status = element('acc-import-status');
  const preview = element('acc-import-preview');
  const table = element('acc-import-rows');
  let rows = [];
  let pending = false;
  let revision = 0;

  function render(value, classification) {
    const row = document.createElement('tr');
    for (const text of [value.ten_hien_thi, value.ma_ho_so, profileRoles[value.vai_tro], classification]) {
      const cell = document.createElement('td');
      cell.textContent = text;
      row.append(cell);
    }
    return row;
  }

  const template = delimiter => encodeURIComponent(
    '\uFEFF' + headers.join(delimiter) + '\r\n' + ['Hồ sơ mẫu', 'acc42', 'review'].join(delimiter) + '\r\n'
  );
  element('acc-import-template').href = 'data:text/csv;charset=utf-8,' + template(',');
  element('acc-import-template-txt').href = 'data:text/plain;charset=utf-8,' + template('\t');
  element('acc-import-open').onclick = () => {
    revision++;
    field.value = '';
    rows = [];
    preview.hidden = true;
    save.disabled = true;
    status.textContent = '';
    dialog.showModal();
  };
  element('acc-import-close').onclick = () => { if (!pending) dialog.close(); };
  dialog.addEventListener('cancel', event => { if (pending) event.preventDefault(); });
  field.onchange = async () => {
    const request = ++revision;
    rows = [];
    table.replaceChildren();
    preview.hidden = true;
    save.disabled = true;
    status.textContent = '';
    const file = field.files[0];
    if (!file) return;
    try {
      const isTxt = file.name.toLowerCase().endsWith('.txt');
      if (file.size > fileLimit || (!isTxt && !file.name.toLowerCase().endsWith('.csv'))) {
        throw new Error('Chọn CSV hoặc TXT UTF-8, tối đa 64 KB.');
      }
      const parsed = parseProfilesList(new TextDecoder('utf-8', {fatal: true}).decode(await file.arrayBuffer()), isTxt);
      const response = await fetch('api/profiles');
      if (!response.ok) throw new Error('Chưa đọc được danh sách hồ sơ để kiểm tra trùng.');
      const known = new Set((await response.json()).map(profile => profile.id));
      if (request !== revision) return;
      for (const value of parsed) {
        const duplicate = known.has(value.ma_ho_so);
        known.add(value.ma_ho_so);
        if (!duplicate) rows.push(value);
        table.append(render(value, duplicate ? 'Đã có hoặc trùng dòng' : 'Sẽ tạo hồ sơ'));
      }
      preview.hidden = false;
      status.textContent = rows.length + ' hồ sơ mới, ' + (parsed.length - rows.length) + ' dòng trùng.';
      save.disabled = rows.length === 0;
    } catch (error) {
      if (request !== revision) return;
      status.textContent = error instanceof TypeError ? 'Không đọc được file hoặc mất kết nối với panel.' : error.message;
    }
  };
  element('acc-import-form').onsubmit = async event => {
    event.preventDefault();
    if (pending || !rows.length) return;
    pending = true;
    save.disabled = field.disabled = true;
    status.textContent = 'Đang lưu hồ sơ…';
    try {
      const response = await fetch('api/profiles/import', {
        method: 'POST', headers: {'content-type': 'application/json'}, body: JSON.stringify({rows}),
      });
      if (!response.ok) throw new Error('Chưa lưu được hồ sơ. Kiểm tra lại dữ liệu hoặc kết nối.');
      const {added, duplicates, unavailable} = await response.json();
      const outcomes = new Map([
        ...added.map(id => [id, 'Chờ đăng nhập']),
        ...duplicates.map(id => [id, 'Đã có hồ sơ']),
        ...unavailable.map(id => [id, 'Đã có dữ liệu cũ · chọn mã khác']),
      ]);
      for (const tableRow of table.rows) {
        const result = outcomes.get(tableRow.cells[1].textContent);
        if (result && tableRow.cells[3].textContent === 'Sẽ tạo hồ sơ') tableRow.cells[3].textContent = result;
      }
      rows = [];
      status.textContent = 'Đã thêm ' + added.length + ' hồ sơ. Mở từng hồ sơ để đăng nhập Facebook.';
      await globalThis.loadProfiles();
    } catch (error) {
      status.textContent = error.message;
    } finally {
      pending = field.disabled = false;
      save.disabled = rows.length === 0;
    }
  };
}
