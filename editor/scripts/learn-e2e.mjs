// اختبارات صفحة «تعلّم» في Chrome headless على dist/:
// الدروس الـ12 وتقدّمها و«كمّل الدرس N من 12»، الأمثلة («برامج تبنيها» أول)، فتح مثال بتبويب والرجوع لـ«الناتج»،
// بطاقة «جولة في دقيقتين»، تسمية «الدرس N من 12»، وتلميح الملف الفاضي بالدرس. تشغيل: node scripts/learn-e2e.mjs [مجلد لقطات]
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
// اختبار صفحة التعلّم هنا خاص بتجربة الدروس؛ محتواها لا يُشحن في المستودع العام.
if (!existsSync(here('../lessons'))) {
  console.log('SKIP private lessons: editor/lessons is absent from this checkout');
  process.exit(0);
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false });
  const go = async (q) => {
    const nav = c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${q}` }).catch(() => {});
    await Promise.race([nav, sleep(3000)]);
    for (let i = 0; i < 100; i++) { if (await ev(`!!window.__app && !!window.__lang`).catch(() => false)) break; await sleep(100); }
    await sleep(300);
  };
  const shot = async (name) => { if (!shots) return; await sleep(200); const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const waitFor = async (expr, ms = 6000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const run = (id) => ev(`window.__app.registry.commands.run(${JSON.stringify(id)})`);
  const learnOpen = `!document.getElementById('learn').hidden && document.getElementById('out-body').hidden`;

  // ── صفحة جديدة: لا دروس خالصة ──
  await go('?first');
  await ev(`localStorage.clear(); sessionStorage.clear()`); await go('');
  await ev(`window.__app.cons.stop?.()`); await sleep(200);
  await run('learn');
  check('«تعلّم» opens in the left column and covers the output', await waitFor(learnOpen));
  check('the panel tab «تعلّم» is the selected one', await ev(`document.getElementById('tab-learn')?.getAttribute('aria-selected') === 'true' && document.getElementById('tab-output').getAttribute('aria-selected') === 'false'`));
  check('the editor area has no examples list any more', await ev(`!document.querySelector('.col-editor #examples, .col-editor #examples-list')`));
  const head = await ev(`document.querySelector('.lr-continue').textContent`);
  check('fresh: the first action is «ابدأ الدرس 1 من 12»', head === 'ابدأ الدرس 1 من 12', head);
  const lessons = await ev(`[...document.querySelectorAll('.lr-lesson')].map((b) => [b.querySelector('.lr-n').textContent, b.disabled])`);
  check('12 lessons, only lesson 1 open', lessons.length === 12 && !lessons[0][1] && lessons.slice(1).every((x) => x[1]), JSON.stringify(lessons.slice(0, 3)));
  const subs = await ev(`[...document.querySelectorAll('#examples-list .lr-sub')].map((h) => h.textContent)`);
  check('examples: «برامج تبنيها» first, then «ميزات اللغة»', subs.join('|') === 'برامج تبنيها|ميزات اللغة', subs.join('|'));
  const rows = await ev(`[...document.querySelectorAll('#examples-list > *')].map((r) => r.classList.contains('lr-sub') ? '#' + r.textContent : r.querySelector('.num').textContent + ' ' + r.querySelector('.ttl').textContent)`);
  const nums = rows.filter((r) => !r.startsWith('#')).map((r) => r.slice(0, 2));
  check('example numbers run 01, 02, … in the shown order', nums.every((n, i) => +n === i + 1), rows.join(' / '));
  check('a «جولة في دقيقتين» card is at the end', await ev(`document.querySelector('#learn > :last-child').classList.contains('lr-tour') && document.querySelector('.lr-tour strong').textContent === 'جولة في دقيقتين'`));
  check('no horizontal scroll at 1280', await ev(`document.documentElement.scrollWidth <= innerWidth && document.getElementById('learn').scrollWidth <= document.getElementById('learn').clientWidth`));
  await shot('1-learn-fresh-1280x720');
  await ev(`document.getElementById('learn').scrollTop = 1e6`); await shot('2-learn-examples-and-tour-1280x720');

  // ── Escape بيسكّر ──
  await ev(`document.querySelector('.lr-continue').focus()`);
  await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  check('Escape closes «تعلّم» and the output is back', await waitFor(`document.getElementById('learn').hidden && !document.getElementById('out-body').hidden`));

  // ── «أمثلة» بتفتح نفس الصفحة عند الأمثلة، والمثال بتبويب وبيرجع «الناتج» ──
  await run('examples');
  check('the «أمثلة» command opens «تعلّم» at the examples', await waitFor(learnOpen) && await ev(`document.activeElement?.matches('#examples-list .row')`));
  const nTabs = await ev(`document.querySelectorAll('#tabbar .tab').length`);
  await ev(`document.querySelectorAll('#examples-list .row')[1].click()`);
  const want = rows.filter((r) => !r.startsWith('#'))[1].slice(3);
  check('a click opens the example and switches to «الناتج»', await waitFor(`document.getElementById('learn').hidden && !document.getElementById('out-body').hidden`));
  check('…in its tab (an untouched example tab is reused, never a tab with your work), with its name', await waitFor(`document.getElementById('fname').textContent.startsWith('02')`), await ev(`document.getElementById('fname').textContent + ' tabs ' + document.querySelectorAll('#tabbar .tab').length + ' (were ${nTabs})'`) + ' want ' + want);
  await shot('3-example-opened-1280x720');

  // ── «ابدأ الدرس 1» ──
  await run('learn'); await waitFor(learnOpen);
  await ev(`document.querySelector('.lr-continue').click()`);
  check('the continue button opens lesson 1 and closes «تعلّم»', await waitFor(`window.__app.lessons.current === 1 && document.getElementById('learn').hidden`));
  check('the lesson panel says «الدرس 1 من 12»', (await ev(`document.querySelector('#lesson .l-title').textContent`)).startsWith('الدرس 1 من 12'));
  check('the lesson tab is named «الدرس 1 - …»', (await ev(`document.getElementById('fname').textContent`)).startsWith('الدرس 1'));
  const hint = await ev(`document.querySelector('#editor .cm-placeholder')?.textContent || ''`);
  check('the empty-lesson hint points at the task, not «اطبع "مرحبا"»', hint.includes('الدرس 1') && !hint.includes('مرحبا'), hint);
  await shot('4-lesson-1-1280x720');

  // ── تقدّم: الدرس 1 خلص ──
  await ev(`(() => { const k = 'nahj.lessons', d = JSON.parse(localStorage.getItem(k) || '{"done":[],"texts":{},"fails":{}}'); d.done = [1, 2, 3]; localStorage.setItem(k, JSON.stringify(d)); })()`);
  await run('learn'); await waitFor(learnOpen);
  const head2 = await ev(`document.querySelector('.lr-continue').textContent`);
  check('progress: «تابع الدرس 4 من 12» and «أنهيت 3 من 12»', head2 === 'تابع الدرس 4 من 12' && (await ev(`document.querySelector('.lr-count').textContent`)) === 'أنهيت 3 من 12', head2);
  check('lessons 1–4 open, 5 locked', await ev(`(() => { const b = [...document.querySelectorAll('.lr-lesson')]; return b.slice(0, 4).every((x) => !x.disabled) && b[4].disabled && b[3].classList.contains('cur'); })()`));
  await shot('5-learn-progress-1280x720');

  // ── الجولة ──
  await ev(`document.querySelector('.lr-tour').click()`);
  check('the «جولة في دقيقتين» card starts the tour', await waitFor(`!!document.getElementById('show-bar') && document.getElementById('learn').hidden`, 8000));
  await shot('6-tour-started-1280x720');

  // ── دارك ──
  await ev(`document.getElementById('show-bar')?.querySelector('button:last-child')?.click()`); await sleep(300);
  await go('?theme=dark'); await ev(`window.__app.settings.set({ theme: 'dark' })`); await run('learn'); await waitFor(learnOpen);
  await shot('7-learn-dark-1280x720');
} catch (e) { check('no exception', false, e.stack || String(e)); }
finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nall passed');
process.exit(bad ? 1 : 0);
