// Minimal CDP driver for Facebook profile editing on the VPS.
// Usage: node cdp.mjs <port> <script.json>  -- script = [{action, ...}, ...]
// Actions: goto{url}, shot{file}, click{x,y} (fractions), jsclick{text|aria},
//          wait{ms}, eval{code,file?}, upload{file} (arms file chooser interception then
//          clicks jsclick target), key{key,code}, type{text}
import fs from 'node:fs';

const port = process.argv[2];
const scriptFile = process.argv[3];
const steps = JSON.parse(fs.readFileSync(scriptFile, 'utf8'));

const sleep = (ms) => new Promise(r => setTimeout(r, ms));

async function getWsUrl() {
  for (let i = 0; i < 30; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      const list = await res.json();
      const pages = list.filter(t => t.type === 'page');
      const page = pages.find(t => (t.url || '').includes('facebook.com')) || pages[0];
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await sleep(1000);
  }
  throw new Error('no page target');
}

const wsUrl = await getWsUrl();
const ws = new WebSocket(wsUrl);
let seq = 0;
const pending = new Map();
const listeners = [];
ws.onmessage = (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.id && pending.has(msg.id)) { pending.get(msg.id)(msg); pending.delete(msg.id); }
  else if (msg.method) listeners.forEach(f => f(msg));
};
await new Promise(r => ws.onopen = r);

function send(method, params = {}) {
  return new Promise(res => { const id = ++seq; pending.set(id, res); ws.send(JSON.stringify({ id, method, params })); });
}
async function evaluate(expression) {
  const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (r.result?.exceptionDetails) return { error: JSON.stringify(r.result.exceptionDetails).slice(0, 400) };
  return r.result?.result?.value;
}
async function shot(file) {
  const r = await send('Page.captureScreenshot', { format: 'png' });
  if (r.result?.data) { fs.writeFileSync(file, Buffer.from(r.result.data, 'base64')); console.log('shot ->', file); }
  else console.log('shot failed', JSON.stringify(r).slice(0, 200));
}
async function clickFrac(fx, fy) {
  const metrics = await evaluate('({w: innerWidth, h: innerHeight})');
  const x = Math.round(metrics.w * fx), y = Math.round(metrics.h * fy);
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await sleep(120);
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  console.log('clicked', x, y);
}
const jsClickByText = (text) => `(() => {
  const els = [...document.querySelectorAll('div[role="button"], button, a, span')];
  const el = els.find(e => (e.textContent || '').trim() === ${JSON.stringify(text)}) ||
             els.find(e => (e.textContent || '').includes(${JSON.stringify(text)}));
  if (!el) return 'NOT FOUND: ' + ${JSON.stringify(text)};
  (el.closest('div[role="button"], button, a') || el).click();
  return 'clicked: ' + (el.textContent || '').trim().slice(0, 60);
})()`;

await send('Page.enable');
await send('Runtime.enable');
await send('DOM.enable');

let chooserArmed = null;
listeners.push(async (msg) => {
  if (msg.method === 'Page.fileChooserOpened' && chooserArmed) {
    const { backendNodeId } = msg.params;
    const file = chooserArmed; chooserArmed = null;
    const r = await send('DOM.setFileInputFiles', { files: [file], backendNodeId });
    console.log('setFileInputFiles', file, JSON.stringify(r.result || r.error || {}).slice(0, 200));
  }
});

for (const step of steps) {
  console.log('STEP', JSON.stringify(step).slice(0, 160));
  if (step.action === 'goto') { await send('Page.navigate', { url: step.url }); await sleep(step.wait || 5000); }
  else if (step.action === 'wait') await sleep(step.ms);
  else if (step.action === 'shot') await shot(step.file);
  else if (step.action === 'click') { await clickFrac(step.fx, step.fy); await sleep(step.after || 2500); }
  else if (step.action === 'jsclick') { console.log(await evaluate(jsClickByText(step.text))); await sleep(step.after || 2500); }
  else if (step.action === 'eval') { const v = await evaluate(step.code); console.log('eval =>', JSON.stringify(v)?.slice(0, 500)); if (step.file) fs.writeFileSync(step.file, JSON.stringify(v, null, 1)); }
  else if (step.action === 'arm_upload') { await send('Page.setInterceptFileChooserDialog', { enabled: true }); chooserArmed = step.file; console.log('chooser armed for', step.file); }
  else if (step.action === 'scroll') { await evaluate(`window.scrollBy(0, ${step.dy || 400})`); await sleep(1200); }
  else if (step.action === 'insertText') { await send('Input.insertText', { text: step.text }); await sleep(step.after || 1500); console.log('inserted', step.text.length, 'chars'); }
  else if (step.action === 'evalClickText') {
    const v = await evaluate(`(() => { const els=[...document.querySelectorAll('[role="button"], [role="option"], [role="listbox"] *, button, a, li')].filter(e => { const r=e.getBoundingClientRect(); return r.width>0 && r.height>0 && (e.textContent||'').includes(${JSON.stringify(step.text)}); }); if(!els.length) return 'NOT FOUND'; els.sort((a,b)=>(a.textContent||'').length-(b.textContent||'').length); const el=els[0]; el.scrollIntoView({block:'center'}); el.click(); return 'clicked: ' + (el.textContent||'').trim().slice(0,50); })()`);
    console.log('evalClickText', step.text, '=>', JSON.stringify(v)?.slice(0, 120));
    await sleep(step.after || 2500);
  }
  else if (step.action === 'focusEval') {
    const v = await evaluate(step.code);
    console.log('focusEval =>', JSON.stringify(v)?.slice(0, 160));
    await sleep(step.after || 800);
  }
  else if (step.action === 'gotoSk') {
    const base = await evaluate('location.href.split("&sk=")[0].split("?")[0] + "?id=" + (new URLSearchParams(location.search).get("id") || "")');
    await send('Page.navigate', { url: `${base}&sk=${step.sk}` });
    await sleep(step.wait || 5500);
    console.log('gotoSk', step.sk);
  }
  else if (step.action === 'clickText') {
    await evaluate(`(() => { const els=[...document.querySelectorAll('[role="button"], button, a')].filter(e => { const r=e.getBoundingClientRect(); return r.width>0 && r.height>0 && (e.textContent||'').includes(${JSON.stringify(step.text)}); }); if(els.length) els[0].scrollIntoView({block:'center'}); return els.length; })()`);
    await sleep(900);
    const rect = await evaluate(`(() => { const els=[...document.querySelectorAll('[role="button"], button, a')].filter(e => { const r=e.getBoundingClientRect(); return r.width>0 && r.height>0 && (e.textContent||'').includes(${JSON.stringify(step.text)}); }); if(!els.length) return null; const r=els[0].getBoundingClientRect(); return {fx:(r.x+r.width/2)/innerWidth, fy:(r.y+r.height/2)/innerHeight}; })()`);
    if (!rect) { console.log('clickText NOT FOUND:', step.text); }
    else { await clickFrac(rect.fx, rect.fy); console.log('clickText', step.text, rect.fx.toFixed(3), rect.fy.toFixed(3)); }
    await sleep(step.after || 2500);
  }
}
await sleep(500);
ws.close();
console.log('DONE');
process.exit(0);
