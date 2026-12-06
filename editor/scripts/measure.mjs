// قياس قبل/بعد (قرارات/07 «ميزانيات»): فتح لأول كتابة، ضغطة لحرف (المئين 95، ملف 5000 سطر)، ذاكرة الصفحة، حجم main.js.
// تشغيل: node scripts/measure.mjs [مجلد dist بديل]. NAHJ_DIST بيشير للنسخة القديمة المبنية لمقارنتها.
import { statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const dist = process.argv[2] || process.env.NAHJ_DIST || fileURLToPath(new URL('../dist/', import.meta.url));
const server = await startServer({ ...process.env, NAHJ_DIST: dist });
const chrome = await launchChrome('about:blank', 0);
const out = { dist, mainJsKB: +(statSync(dist.replace(/[\\/]?$/, '/') + 'main.js').size / 1024).toFixed(1) };
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable'); await c.send('Performance.enable');
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  // فتح لأول كتابة: من بدء التنقل لحد ما يصير المحرر جاهز ومعه المفسّر (window.__lang) — 5 مرات، الوسيط
  const opens = [];
  for (let i = 0; i < 5; i++) {
    const t0 = Date.now();
    await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&t=${Date.now()}` });
    for (let k = 0; k < 400; k++) { if (await c.evaluate('!!window.__lang').catch(() => false)) break; await sleep(25); }
    opens.push(Date.now() - t0);
  }
  opens.sort((a, b) => a - b);
  out.openMs = { median: opens[2], all: opens };
  // ضغطة لحرف على ملف 5000 سطر
  await c.evaluate(`window.__app.cons.stop(); (() => { const t = Array.from({ length: 5000 }, (_, i) => 'ليكن س' + i + ' = ' + i + ' + 1').join('\\n'); const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: t } }); v.focus(); v.dispatch({ selection: { anchor: 2000 } }); })()`);
  await sleep(1500);
  const times = [];
  for (let i = 0; i < 60; i++) {
    const t = await c.evaluate(`new Promise((res) => { const t0 = performance.now(); const v = window.__editor; v.dispatch({ changes: { from: v.state.selection.main.head, insert: 'x' }, selection: { anchor: v.state.selection.main.head + 1 }, userEvent: 'input.type' }); requestAnimationFrame(() => requestAnimationFrame(() => res(performance.now() - t0))); })`);
    times.push(t); await sleep(40);
  }
  times.sort((a, b) => a - b);
  out.keystrokeMs = { median: +times[30].toFixed(1), p95: +times[Math.floor(times.length * 0.95)].toFixed(1) };
  const heap = await c.send('Runtime.getHeapUsage');
  out.heapMB = +(heap.usedSize / 1048576).toFixed(1);
  const m = await c.send('Performance.getMetrics');
  out.jsHeapUsedMB = +(m.metrics.find((x) => x.name === 'JSHeapUsedSize').value / 1048576).toFixed(1);
  c.close();
} finally { await chrome.close(); server.kill(); }
console.log(JSON.stringify(out));
process.exit(0);
