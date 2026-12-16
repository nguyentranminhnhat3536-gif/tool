// Chuyển file HTML sang PDF. Dùng cho skill lam-ebook của Agent ⑤ /quatang.
//
//   node scripts/html-to-pdf.js <file.html> [file.pdf]
//
// Cần Google Chrome sẵn trên máy. Đường dẫn khác thì đặt biến CHROME_PATH.

const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');
const puppeteer = require('puppeteer-core');

const CHROME_CANDIDATES = [
  process.env.CHROME_PATH,
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
  process.env.LOCALAPPDATA ? path.join(process.env.LOCALAPPDATA, 'Google\\Chrome\\Application\\chrome.exe') : '',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium-browser',
].filter(Boolean);

function timNoiChrome() {
  for (const duongDan of CHROME_CANDIDATES) {
    if (fs.existsSync(duongDan)) return duongDan;
  }
  throw new Error(
    `Không tìm thấy Google Chrome/Edge tự động.\n` +
    `Đặt biến CHROME_PATH trỏ tới Chrome trên máy anh/chị rồi chạy lại.`
  );
}

async function main() {
  const [fileVao, fileRaThamSo] = process.argv.slice(2);

  if (!fileVao) {
    console.error('Cách dùng: node scripts/html-to-pdf.js <file.html> [file.pdf]');
    process.exit(1);
  }

  const duongDanVao = path.resolve(fileVao);
  if (!fs.existsSync(duongDanVao)) {
    console.error(`Không tìm thấy file HTML: ${duongDanVao}`);
    process.exit(1);
  }

  const duongDanRa = path.resolve(
    fileRaThamSo || duongDanVao.replace(/\.html?$/i, '') + '.pdf'
  );
  fs.mkdirSync(path.dirname(duongDanRa), { recursive: true });

  const trinhDuyet = await puppeteer.launch({
    executablePath: timNoiChrome(),
    headless: 'new',
  });

  try {
    const trang = await trinhDuyet.newPage();
    await trang.goto(pathToFileURL(duongDanVao).href, { waitUntil: 'networkidle0' });
    await trang.pdf({
      path: duongDanRa,
      format: 'A4',
      printBackground: true,
      margin: { top: '20mm', bottom: '20mm', left: '18mm', right: '18mm' },
    });
  } finally {
    await trinhDuyet.close();
  }

  const kichThuoc = (fs.statSync(duongDanRa).size / 1024).toFixed(0);
  console.log(`Xong: ${duongDanRa} (${kichThuoc} KB)`);
}

main().catch((loi) => {
  console.error(loi.message);
  process.exit(1);
});
