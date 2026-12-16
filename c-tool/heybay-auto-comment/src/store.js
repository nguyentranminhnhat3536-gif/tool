'use strict';
// Kho "đã xử lý bài nào" — bền qua restart. File JSON-lines chỉ-ghi-thêm, ghi + fsync NGAY KHI giành quyền xử lý
// (trước khi gọi Graph), nên dù process chết giữa chừng cũng không bao giờ đăng 2 cmt cho 1 bài.
//
//   claimed -> commented -> done            (đường thường)
//   claimed -> failed                        (lỗi vĩnh viễn / hết lần thử)
//   claimed (còn sót lúc khởi động) -> interrupted   (KHÔNG tự đăng lại — xem README "Bug/edge case")
//
// Mỗi dòng chứa trạng thái đầy đủ của 1 post_id; khi nạp, dòng sau đè dòng trước.

const fs = require('fs');
const path = require('path');

const DAY_MS = 86400000;

class Store {
  constructor(file, { ttlDays = 90, now = Date.now } = {}) {
    this.file = file;
    this.ttlMs = ttlDays * DAY_MS;
    this.now = now;
    this.map = new Map();
    this.interrupted = [];
    this.loadInfo = { lines: 0, bad: 0, pruned: 0 };
    this.fd = null;
    this._load();
  }

  _load() {
    fs.mkdirSync(path.dirname(this.file), { recursive: true });
    const info = this.loadInfo;
    if (fs.existsSync(this.file)) {
      for (const line of fs.readFileSync(this.file, 'utf8').split('\n')) {
        if (!line.trim()) continue;
        info.lines += 1;
        try {
          const rec = JSON.parse(line);
          if (!rec || typeof rec.post_id !== 'string') throw new Error('thiếu post_id');
          this.map.set(rec.post_id, { ...this.map.get(rec.post_id), ...rec });
        } catch { info.bad += 1; } // dòng hỏng (vd ghi dở lúc mất điện) -> bỏ qua
      }
    }
    const cutoff = this.now() - this.ttlMs;
    for (const [id, rec] of [...this.map]) {
      if ((rec.ts || 0) < cutoff) { this.map.delete(id); info.pruned += 1; }
    }
    if (info.pruned || info.bad || info.lines > this.map.size * 3 + 200) this._rewrite();
    this.fd = fs.openSync(this.file, 'a');
    for (const [id, rec] of [...this.map]) {
      if (rec.status === 'claimed') { this.interrupted.push(id); this.update(id, { status: 'interrupted' }); }
    }
  }

  /** Ghi gọn lại file (bỏ dòng thừa/hết hạn): ghi file tạm rồi đổi tên — không bao giờ mất dữ liệu giữa chừng. */
  _rewrite() {
    const tmp = `${this.file}.tmp`;
    const body = [...this.map.values()].map((r) => JSON.stringify(r)).join('\n');
    fs.writeFileSync(tmp, body ? `${body}\n` : '');
    fs.renameSync(tmp, this.file);
  }

  has(postId) { return this.map.has(postId); }

  get(postId) { return this.map.get(postId); }

  get size() { return this.map.size; }

  /** Giành quyền xử lý bài. true = mình là người đầu tiên (đã ghi xuống đĩa); false = bài đã có (trùng). */
  claim(postId, extra = {}) {
    if (this.map.has(postId)) return false;
    this._write(postId, { status: 'claimed', ...extra });
    return true;
  }

  update(postId, patch) { this._write(postId, patch); }

  _write(postId, patch) {
    const rec = { ...(this.map.get(postId) || {}), ...patch, post_id: postId, ts: this.now() };
    fs.writeSync(this.fd, `${JSON.stringify(rec)}\n`);
    try { fs.fsyncSync(this.fd); } catch { /* một số FS không hỗ trợ fsync */ }
    this.map.set(postId, rec); // chỉ cập nhật bộ nhớ SAU khi ghi đĩa thành công
  }

  counts() {
    const c = {};
    for (const r of this.map.values()) c[r.status] = (c[r.status] || 0) + 1;
    return c;
  }

  close() {
    if (this.fd !== null) { fs.closeSync(this.fd); this.fd = null; }
  }
}

module.exports = { Store };
