// «شغّل» لبرنامج «نافذة» (x64-run.js): (1) أي البرامج تذهب لمترجم x64، (2) بالمتصفح والتليفون رسالة بدل خطأ «الوحدة غير موجودة»،
// والبرنامج العادي كما كان. تطبيق سطح المكتب نفسه يُفحص بـx64-run-desktop.mjs (على سطح مكتب مخفي).
// تشغيل: node scripts/x64-run-e2e.mjs [مجلد اللقطات]   (يحتاج dist/ مبني: node scripts/build.mjs)
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';
import { x64Libs } from '../src/x64-run.js';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const game = (name) => readFileSync(new URL('../test/x64-games/' + name, import.meta.url), 'utf8');
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
for (const [name, src, want] of [
  ['the window snake', game('الأفعى-بنافذة.nahj'), ['نافذة']],
  ['the process example', 'استخدم عملية\n', ['عملية']],
  ['the workers example (with the shadda)', 'استخدم عمّال\n', ['عمّال']],
  ['BOM, CRLF and a comment on the line', '﻿استخدم نافذة -- رسم\r\nاطبع 1\r\n', ['نافذة']],
  ['the console snake stays in the editor', game('الأفعى.nahj'), []],
  ['a comment or a string is not an import', '-- استخدم نافذة\nاطبع "استخدم نافذة"\n', []],
  ['libraries the interpreter has', 'استخدم ملفات\nاستخدم طرفية\n', []],
  ['a longer name', 'استخدم نافذة_الرسم\n', []],
]) check('detect: ' + name, same(x64Libs(src), want), JSON.stringify(x64Libs(src)));

const server = await startServer(), PORT = server.port;
const chrome = await launchChrome('about:blank', 0);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  const waitFor = async (expr, ms = 15000) => { for (let t = 0; t < ms; t += 100) { if (await ev(expr).catch(() => false)) return true; await sleep(100); } return false; };
  for (const [label, width, height, mobile] of [['web', 1280, 800, false], ['phone', 390, 800, true]]) {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile });
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?t=${label}${Date.now()}` });
    check(`[${label}] the editor loads`, await waitFor('!!window.__lang'));
    const run = (code) => ev(`(() => { window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText(${JSON.stringify(code)}, 'نافذتي.nahj', null); window.__app.runProgram(); })()`);
    await run('استخدم نافذة\nافتح_نافذة "تجربة" مع 300 مع 200\n');
    check(`[${label}] the run ends`, await waitFor('!!window.__lastRun'));
    const out = await ev(`document.getElementById('out').innerText`);
    check(`[${label}] the message says it needs the Windows desktop editor`, out.includes('هذا البرنامج لا يعمل في المتصفح') && out.includes('«نافذة»') && out.includes('سطح مكتب ويندوز'), out);
    check(`[${label}] no «module not found» error`, !out.includes('X017') && (await ev('window.__lastRun.diags.length')) === 0, out);
    check(`[${label}] there is a save button, inside the screen`, await ev(`(() => { const b = [...document.querySelectorAll('#out .err-item button')].find((x) => x.textContent === 'احفظ الملف'); if (!b) return false; const r = b.getBoundingClientRect(); return r.width > 0 && r.left >= 0 && r.right <= innerWidth; })()`));
    check(`[${label}] «شغّل» is back`, await ev(`!document.getElementById('run').hidden && document.getElementById('stop').hidden`));
    if (shots) writeFileSync(`${shots}/${label}-message.png`, Buffer.from((await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true })).data, 'base64'));
    await run('اطبع "برنامج عادي"\n');
    await waitFor('!!window.__lastRun');
    check(`[${label}] a normal program still runs`, await ev(`window.__lastRun.ok && document.getElementById('out').innerText.includes('برنامج عادي')`));
  }
  c.close();
} catch (e) {
  check('the run finished', false, String(e?.stack || e));
} finally {
  await chrome.close();
  server.kill();
}
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
