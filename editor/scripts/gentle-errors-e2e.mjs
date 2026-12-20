// «بلا صراخ»: ما بيطلع إشي على السطر اللي عم ينكتب لحد ما يسكت المستخدم أو يترك السطر أو يشغّل أو يحفظ، والسطر الناقص
// تلميح هادئ، وكل تشخيص معه «كيف أصلحها» بمثال. بأحداث مفاتيح حقيقية. تشغيل: node scripts/gentle-errors-e2e.mjs
//        GENTLE_SHOTS=مجلد بيحفظ اللقطات.
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';
import { W } from '../src/generated-words.js';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const SHOTS = process.env.GENTLE_SHOTS;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const LET = W('kw.let'), AND = W('kw.and'), SAY = W('kw.say'), IF = W('kw.if'), TRUE = W('kw.true');
const TWO = `${LET} احمد ${AND} اسعد`;

const server = await startServer(), PORT = server.port;
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 150000);
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable'); await c.send('Runtime.enable');
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const ev = c.evaluate;
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear()');

  const VK = { Enter: 13, Backspace: 8, ArrowUp: 38, ArrowDown: 40, End: 35 };
  const CTRL = 2;
  const key = async (k, mods = 0) => {
    const e = { key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k] ?? k.toUpperCase().charCodeAt(0), modifiers: mods };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    if (k === 'Enter' && !mods) await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(40);
  };
  const type = async (t) => { for (const ch of t) { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); await sleep(40); } };
  const until = async (expr, ms = 4000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr); if (v) return v; await sleep(50); } return v; };
  const shot = async (name) => { if (SHOTS) { const s = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(s.data, 'base64')); } };

  const state = () => ev(`(() => { const q = (s) => [...document.querySelectorAll('#editor ' + s)];
    return { titles: q('.cm-errtitle').map((e) => e.textContent), soft: q('.cm-softtitle').length, wave: q('.cm-wave').length, softWave: q('.cm-wave-soft').length,
      gutter: q('.cm-lineNumbers .cm-line-err').map((e) => e.textContent.trim()), softGutter: q('.cm-lineNumbers .cm-line-soft').length,
      ex: q('.cm-errtitle .fix-line').map((e) => e.textContent) }; })()`);
  const quiet = (s) => !s.titles.length && !s.wave && !s.softWave && !s.gutter.length;
  const j = JSON.stringify;
  /** ملف فاضي والمؤشر فيه (تحميل بالبرنامج، مش كتابة) */
  const fresh = async (text = '') => {
    await ev(`(() => { window.__app.cons.stop(); window.__app.cons.clearSheet(); const v = window.__editor; window.__app.loadText(${j(text)}, 'تجربة.nahj', null); v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length } }); })()`);
    await sleep(500);
  };

  // ───── ١. سطر المستخدم بالصورة ─────
  await fresh();
  await type(TWO);
  await sleep(600); // الفحص خلص (350 م.ث) والسكوت لسا ما اكتمل
  let s = await state();
  check('while typing: nothing on the cursor line (no title, underline or gutter dot)', quiet(s), j(s));
  check('while typing: the output panel shows nothing', (await ev(`document.querySelectorAll('#out .err-item').length`)) === 0);
  await sleep(1400);
  s = await state();
  check('after the pause: the error shows (red: a real mistake)', s.titles.length === 1 && s.wave >= 1 && !s.soft && s.gutter.includes('1'), j(s));
  // (تعديل مقصود، الدفعة 2) تحت السطر الرسالة بس: «كيف أصلحها» بمثالها ببطاقة الناتج (ما نكررها بالسطر)
  check('after the pause: the message under the line, without «كيف أصلحها» (it is in the output card)', !!s.titles[0] && !s.titles[0].includes('كيف أصلحها') && s.ex.length === 0, j(s));
  check('the shown example is a correct program', await ev(`window.__app.engine.check(${j(s.ex.join('\n'))}).length === 0`), j(s.ex));
  await shot('two-names-after-pause');
  // ───── بطاقة الخطأ بالنقر ─────
  const pt = await ev(`(() => { const w = document.querySelector('#editor .cm-wave').getBoundingClientRect(); return { x: (w.left + w.right) / 2, y: (w.top + w.bottom) / 2 }; })()`);
  await sleep(1100);
  await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  const card = await until(`document.querySelector('.hover-card.hc-err')?.innerText || ''`, 1500);
  check('the error card carries the same fix', !!card && card.includes('كيف أصلحها'), j(card));
  await shot('two-names-card');
  await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length } }); })()`);
  // ───── يرجع يكتب: يختفي ─────
  await type('1');
  s = await state();
  check('typing again on that line hides it at once', quiet(s), j(s));
  check('and the hover has nothing for a held line', await ev(`!document.querySelector('.hover-card')`));
  // ───── Enter: ترك السطر، فبيبان فورًا ─────
  await key('Enter');
  await sleep(120);
  s = await state();
  check('Enter leaves the line: its error shows without waiting for the pause', s.titles.length === 1 && s.gutter.includes('1'), j(s));
  // ───── سطر تاني عم ينكتب: خطأ السطر الأول بيضل ─────
  await type(`${SAY} (1 + `);
  await sleep(600);
  s = await state();
  check('other lines keep their errors while a new line is typed', s.titles.length === 1 && s.gutter.join() === '1', j(s));

  // ───── ٢. السطر الناقص: تلميح هادئ ─────
  await fresh();
  await type(`${LET} س =`);
  await sleep(600);
  check('an unfinished line is quiet while typing', quiet(await state()), j(await state()));
  await sleep(1400);
  s = await state();
  check('after the pause an unfinished line is a soft hint, not a red error', s.soft === 1 && s.softWave >= 1 && !s.wave && s.softGutter === 1 && s.titles[0].includes('السطر لم يكتمل بعد') && s.titles[0].includes('كيف أصلحها'), j(s));
  const red = await ev(`(() => { const t = getComputedStyle(document.querySelector('#editor .cm-softtitle')).color, p = document.createElement('i'); p.style.color = 'var(--err)'; document.body.append(p); const e = getComputedStyle(p).color; p.remove(); return t === e; })()`);
  check('the soft hint is not painted with the error colour', !red);
  await shot('unfinished-soft');
  // ───── بعد Enter على سطر عنوان: ما بنصرخ على العنوان والمستخدم لسا ما كتب الجسم ─────
  await fresh();
  await type(`${IF} ${TRUE}`);
  await key('Enter');
  await sleep(600);
  s = await state();
  check('after Enter on a header the header is not flagged while the body is being started', quiet(s), j(s));
  await sleep(1400);
  s = await state();
  check('if nothing follows, the header gets the soft hint', s.soft === 1 && !s.wave, j(s));
  await type(`${SAY} 1`);
  await sleep(700);
  check('writing the body clears it', quiet(await state()), j(await state()));

  // ───── ٣. ترك السطر بالأسهم ─────
  await fresh(`${SAY} 1\n`);
  await type(TWO);
  await key('ArrowUp');
  await sleep(120);
  s = await state();
  check('moving to another line with the arrows shows it at once', s.titles.length === 1 && s.gutter.join() === '2', j(s));

  // ───── ٤. شغّل واحفظ ─────
  await fresh();
  await type(TWO);
  await key('Enter', CTRL);
  await until(`document.querySelectorAll('#out .err-item').length > 0`, 6000);
  await sleep(200);
  s = await state();
  check('run shows the held line at once', s.titles.length === 1 && s.gutter.includes('1'), j(s));
  const item = await ev(`document.querySelector('#out .err-item').innerText`);
  check('the output panel item has «كيف أصلحها» and the example', item.includes('كيف أصلحها') && item.includes('اسعد'), j(item));
  check('and not the misleading engine suggestion that drops the second name', !item.includes('مثال:'), j(item));
  await shot('two-names-run');
  await ev(`window.showSaveFilePicker = () => Promise.reject(new DOMException('', 'AbortError'))`);
  await fresh();
  await type(TWO);
  await ev(`window.__app.saveFile(false)`);
  await sleep(150);
  s = await state();
  check('save shows the held line at once', s.titles.length === 1, j(s));

  // ───── ٥. تحميل ملف فيه غلط: بيبان فورًا (ما حدا عم يكتب) ─────
  await fresh();
  await ev(`window.__app.loadText(${j(TWO)}, 'تجربة.nahj', null)`);
  check('a loaded file shows its error on the cursor line without waiting', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`, 900)));

  // ───── ٦. لوحة بايثون والكتابة ─────
  await fresh(`${SAY} 1\n`);
  await ev(`window.__app.registry.panels.open('py')`);
  await until(`!!window.__lastPython && window.__lastPython.ok`, 8000);
  await ev(`window.__editor.focus()`);
  await type(TWO);
  await sleep(600);
  check('the python panel does not shout about the line being typed', (await ev(`document.querySelectorAll('#py-errs .err-item').length`)) === 0);
  await sleep(1500);
  check('and shows it after the pause', (await ev(`document.querySelectorAll('#py-errs .err-item').length`)) === 1);

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
