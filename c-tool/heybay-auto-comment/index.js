#!/usr/bin/env node
'use strict';
// Điểm vào mỏng — toàn bộ logic nằm trong src/. Bản v1 một-file được giữ ở legacy/index.v1.js.
require('./src/main').main(process.argv.slice(2)).then(
  (code) => { if (code) process.exitCode = code; },
  (err) => {
    console.error(`Lỗi không mong đợi: ${err && err.message ? err.message : err}`);
    process.exitCode = 1;
  },
);
