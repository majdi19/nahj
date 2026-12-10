// المحرر على الهاتف بكروم headless على dist/ بمحاكاة موبايل (375×667 و375×812) وأحداث لمس حقيقية:
// ضغط «شغّل» وشوفة الناتج، سؤال «اسأل»، الكتابة وأزرار الإزاحة، لوحة المفاتيح (بتصغير الارتفاع)، فتح درس وإنجاز خطوة،
// القوائم والبحث والدليل والتتبّع و«انشر» و«العرض» (ومعه اللعبة بأزرار اللمس) والخطوة 12، على 375 و360، بلا تمرير أفقي،
// وأهداف اللمس جوّا الشاشة، و«تحقّق» ما بيبان بالمتصفح. وآخرًا: الشاشة العريضة ما تغيّرت.
// تشغيل: node scripts/phone-e2e.mjs [مجلد لقطات] المنافذ حرّة.
// ما بينفحص هون: جهاز حقيقي ولوحة مفاتيح حقيقية (وسفاري آيفون).
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const DL = mkdtempSync(join(tmpdir(), 'nahj-phone-dl-'));
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0, '500,900');
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 420000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: DL }); // «انشر»: التنزيل لمجلد مؤقت، مش لتنزيلات المستخدم
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = async (width, height, phone = true) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: phone, screenWidth: width, screenHeight: height });
    await c.send('Emulation.setTouchEmulationEnabled', { enabled: phone, ...(phone ? { maxTouchPoints: 5 } : {}) });
    await sleep(350);
  };
  const until = async (expr, ms = 8000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const open = async (keep = false) => {
    await ev('localStorage.clear(); sessionStorage.clear()').catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&theme=dark&t=${Date.now()}` });
    await sleep(400);
    await until('!!window.__lang', 20000);
    await ev('document.fonts.ready.then(() => true)');
    await sleep(300);
    if (!keep) { await ev('window.__app.cons.stop()'); await sleep(200); await ev('window.__app.cons.clearSheet(); window.__lastRun = null'); }
  };
  const tapAt = async (x, y) => {
    await c.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await c.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await sleep(220);
  };
  const q = JSON.stringify;
  /** ضغطة إصبع بنص العنصر، بس إذا هو فعلًا اللي تحت الإصبع (مش مغطّى ولا برّا الشاشة) */
  const tap = async (sel, text = null) => {
    const p = await ev(`(() => {
      const e = [...document.querySelectorAll(${q(sel)})].find((x) => x.getBoundingClientRect().width && (${q(text)} === null || x.textContent.includes(${q(text)})));
      if (!e) return { why: 'missing' };
      e.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      const r = e.getBoundingClientRect(), x = r.left + Math.min(r.width / 2, 60), y = r.top + r.height / 2;
      const at = document.elementFromPoint(x, y);
      return at && (e === at || e.contains(at)) ? { x, y } : { why: 'covered by ' + (at ? at.tagName + '.' + at.className : 'nothing') };
    })()`);
    if (p.why) { check(`can tap ${sel} ${text || ''}`, false, p.why); return false; }
    await tapAt(p.x, p.y);
    return true;
  };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(150); };
  const enter = async () => {
    const e = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'char', ...e, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(120);
  };
  const load = (src) => ev(`(() => { window.__app.cons.stop(); window.__app.cons.clearSheet(); window.__lastRun = null; window.__app.loadText(${q(src)}, 'تجربة.nahj', null); })()`);
  const doc = () => ev('__editor.state.doc.toString()');
  const rect = (sel) => ev(`(() => { const e = document.querySelector(${q(sel)}); if (!e) return null; const r = e.getBoundingClientRect(); return { t: r.top, b: r.bottom, l: r.left, r: r.right, w: r.width, h: r.height, vw: innerWidth, vh: innerHeight }; })()`);
  const inside = (r) => !!r && r.w > 0 && r.h > 0 && r.l >= -0.5 && r.r <= r.vw + 0.5 && r.t >= -0.5 && r.b <= r.vh + 0.5;
  /** بلا تمرير أفقي بالصفحة، وكل زر ظاهر جوّا الشاشة (إلا اللي بشريط بيتمرّر عن قصد: الرموز والألسنة) */
  const fits = async (name) => {
    const r = await ev(`(() => {
      const out = [...document.querySelectorAll('button, input, select')].filter((e) => {
        const b = e.getBoundingClientRect();
        return b.width && b.height && getComputedStyle(e).visibility !== 'hidden' && !e.closest('.symbols, .tabs-list') && (b.left < -0.5 || b.right > innerWidth + 0.5);
      }).map((e) => (e.id || e.className) + ' ' + e.textContent.slice(0, 10));
      return { sw: document.documentElement.scrollWidth, bw: document.body.scrollWidth, vw: innerWidth, app: Math.round(document.getElementById('app').getBoundingClientRect().width), out };
    })()`);
    check(`${name}: no horizontal overflow`, r.sw <= r.vw && r.bw <= r.vw && r.app <= r.vw && !r.out.length, q(r));
  };
  const tall = async (name, sels, min = 40) => {
    const small = [];
    for (const s of sels) { const r = await rect(s); if (!r || r.h < min - 0.5 || r.w < 31.5) small.push(s + (r ? ` ${Math.round(r.w)}x${Math.round(r.h)}` : ' missing')); }
    check(`${name}: touch targets at least ${min}px high`, !small.length, small.join(', '));
  };
  const shot = async (name) => { if (!shots) return; await sleep(200); const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/phone-${name}.png`, Buffer.from(r.data, 'base64')); };
  /** سطر ناتج ظاهر فعلًا: جوّا الشاشة وجوّا لوحة الناتج */
  const seen = (text) => ev(`(() => { const body = document.getElementById('out-body').getBoundingClientRect(); return [...document.querySelectorAll('#out .ol')].some((e) => { const r = e.getBoundingClientRect(); return e.textContent === ${q(text)} && r.height && r.top >= body.top - 1 && r.bottom <= Math.min(body.bottom, innerHeight) + 1; }); })()`);

  // ═════ 1. أول فتح ═════
  await size(375, 667);
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first` });
  await until('!!window.__lang', 20000);
  await open(true);
  const privateLessons = await ev('!!window.__app.lessons');
  check('the emulated phone is a touch device', await ev(`matchMedia('(pointer: coarse)').matches && innerWidth === 375`));
  check('first launch does not run by itself, and the start card shows', await ev(`!window.__app.cons.running && !document.querySelector('.ask-in') && document.getElementById('start-examples').getClientRects().length > 0`));
  await tall('start card', ['#run', '#start-examples', ...(await ev('!!__app.lessons') ? ['#start-lesson'] : [])]);
  await tap('#run');
  check('first launch waits for an answer', await until(`!!document.querySelector('.ask-in')`));
  check('the answer box is on screen', inside(await rect('.ask-in')), q(await rect('.ask-in')));
  await fits('first launch');
  await tall('first launch', ['#btn-file', '#btn-learn', '#btn-gear', '#stop', '.tab.on .tab-x', '#tab-new', '#symbols button', '#clear', '#copy', '.ask-in']);
  await shot('1-first');
  await tap('.ask-in'); await type('سامي'); await enter();
  if (privateLessons) {
    await until(`document.querySelectorAll('.ans').length === 1 && !!document.querySelector('.ask-in')`);
    await tap('.ask-in'); await type('20'); await enter();
  }
  await until('!!window.__lastRun');
  const salutation = privateLessons ? 'أهلًا بك يا سامي' : 'مرحبًا يا سامي';
  check('answering by touch finishes the run', await ev(`__lastRun.ok && __lastRun.stdout.includes(${q(salutation)})`), q(await ev('window.__lastRun?.stdout')));
  await sleep(200);
  check('after the run the session line does not grab focus (the keyboard would cover the output)', await ev(`!document.activeElement?.closest('.repl')`));

  // ═════ 2. تشغيل وشوفة الناتج ═════
  await open();
  await load('لكل س من 1 إلى 3\n    اطبع "سطر {س}"\n');
  await tall('run button', ['#run']);
  await tap('#run');
  await until('!!window.__lastRun'); await sleep(250);
  check('tapping run runs the program', await ev('__lastRun.ok'));
  check('the output is visible after the run (first and last line)', (await seen('سطر 1')) && (await seen('سطر 3')), q(await rect('#out-body')));
  check('the editor keeps a usable height next to the output', (await rect('#editor')).h >= 150, q(await rect('#editor')));
  await shot('2-output');

  // ═════ 3. الخطأ ═════
  await load('اطبع مجهول\n');await tap('#run'); await until('!!window.__lastRun'); await sleep(300);
  check('the error shows in the output', await until(`!!document.querySelector('.err-title')`), q(await ev(`({ r: window.__lastRun, out: document.getElementById('out').innerText, ask: !!document.querySelector('.ask-in') })`)));
  check('the error title is visible in the output',await ev(`(() => { const b = document.getElementById('out-body').getBoundingClientRect(), r = document.querySelector('.err-title').getBoundingClientRect(); return r.top >= b.top - 1 && r.bottom <= b.bottom + 1; })()`));
  await tall('error', ['.err-where .link']);
  await fits('error');

  // ═════ 4. الكتابة وأزرار الإزاحة ═════
  await open();
  await load('');
  await tap('#editor .cm-content'); await type('اطبع 1');
  check('typing after a tap goes to the editor', (await doc()) === 'اطبع 1', q(await doc()));
  await tap('#symbols .sym-act', 'إزاحة +');
  check('the indent button indents the line and keeps focus', (await doc()) === '    اطبع 1' && await ev('__editor.hasFocus'), q(await doc()));
  await tap('#symbols .sym-act', 'إزاحة −');
  check('the outdent button removes it', (await doc()) === 'اطبع 1', q(await doc()));
  await sleep(600);
  await tap('#symbols .sym-act', 'إزاحة +');
  await tap('#symbols .sym-act', 'تراجع');
  check('the undo button undoes', (await doc()) === 'اطبع 1', q(await doc()));
  await tap('#symbols button', '×');
  check('a symbol button inserts', (await doc()).includes('×'), q(await doc()));
  await fits('typing');

  // ═════ 5. قائمة الاقتراح بالإصبع ═════
  await load(''); await tap('#editor .cm-content');
  for (const ch of 'اط') await type(ch);
  check('the suggestion list opens', await until(`!!document.querySelector('.nahj-complete li')`, 3000));
  const li = await rect('.nahj-complete li');
  check('the suggestion list is on screen, rows tall enough', inside(li) && li.h >= 40, q(li));
  await tap('.nahj-complete li');
  check('tapping a suggestion accepts it', (await doc()).startsWith('اطبع'), q(await doc()));

  // ═════ 6. لوحة المفاتيح (الارتفاع بينقص) ═════
  await open();
  await load(Array.from({ length: 12 }, (_, i) => `ليكن س${i} = ${i}`).join('\n') + '\n');
  await tap('#editor .cm-content');
  await ev('__editor.dispatch({ selection: { anchor: __editor.state.doc.length }, scrollIntoView: true })');
  await size(375, 360);
  const caret = await rect('.cm-cursor'), ed = await rect('#editor');
  check('with the keyboard up the editor gets the space and the caret stays visible', await ev(`document.documentElement.hasAttribute('data-kb')`) && ed.h >= 150 && !!caret && caret.b <= ed.b + 1 && caret.t >= ed.t - 1, q({ caret, ed }));
  check('run stays reachable with the keyboard up', inside(await rect('#run')));
  await shot('3-keyboard');
  await size(375, 667);
  check('closing the keyboard brings the output back', await ev(`!document.documentElement.hasAttribute('data-kb') && getComputedStyle(document.querySelector('.col-out')).visibility === 'visible'`) && (await rect('#out-body')).h > 80);
  await load('ليكن ا = اسأل "ما اسمك؟ "\nاطبع ا\n'); await tap('#run');
  await until(`!!document.querySelector('.ask-in')`); await tap('.ask-in');
  await size(375, 360);
  check('with the keyboard up the answer box is still visible', inside(await rect('.ask-in')), q(await rect('.ask-in')));
  await shot('4-keyboard-ask');
  await size(375, 667);
  await ev('window.__app.cons.stop()');

  // ═════ 7. درس: فتح، خطوة، التالية ═════
  await open();
  await tap('#btn-file');
  await tall('file menu', ['#mi-new', '#open', '#save']);
  await fits('file menu');
  await tap('#btn-file');
  await tap('#btn-learn');
  await tall('learn', ['#examples-list .row', ...(await ev('!!__app.lessons') ? ['#learn .lr-continue', '#learn .lr-lesson', '#learn .lr-tour'] : [])]);
  await fits('learn');
  if (privateLessons) {
    await tap('#learn .lr-continue');
    await until(`!document.getElementById('lesson').hidden`); await sleep(300);
    check('opening a lesson does not raise the keyboard', await ev('!__editor.hasFocus'));
    check('the task of the step is on screen', inside(await rect('.l-task')), q(await rect('.l-task')));
    check('the editor still shows under the lesson', (await rect('#editor')).h >= 90, q(await rect('#editor')));
    await tall('lesson', ['.l-head > .txt']); // النقاط الاثنتا عشرة: فحصها لحالها بالقسم 10 (على 360 عرض الواحدة حوالي 27px)
    await fits('lesson');
    const ex = await ev(`(() => { const r = (s) => { const b = document.querySelector(s).getBoundingClientRect(); return [Math.round(b.top), Math.round(b.bottom)]; }; return { body: r('.l-body'), src: r('.l-src'), foot: r('.l-foot'), lesson: r('#lesson'), top: document.querySelector('.l-body').scrollTop }; })()`);
    check('lesson 1: the whole example box shows without scrolling', ex.top === 0 && ex.src[0] >= ex.body[0] && ex.src[1] <= ex.body[1] + 0.5, q(ex));
    await shot('5-lesson');
    await tap('#editor .cm-content');
    await ev('__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length }, selection: { anchor: 0 } })');
    await type(await ev('window.__app.lessons.LESSONS[0].solution'));
    await ev('window.__lastRun = null');
    await tap('#run');
    check('doing the step passes it', await until(`!!document.querySelector('.l-res.ok')`), q(await ev(`document.querySelector('.l-res')?.textContent`)));
    await sleep(200);
    const next = await rect('.l-next');
    check('the next step button is on screen and big enough', inside(next) && next.h >= 40, q(next));
    check('the output of the step is visible too', (await rect('#out-body')).h >= 100, q(await rect('#out-body')));
    await shot('6-lesson-done');
    await tap('.l-next');
    check('tapping it opens step two', await until('window.__app.lessons.current === 2'));
    await size(375, 812);
    await fits('lesson 375x812');
    check('tall phone: task and editor both on screen', inside(await rect('.l-task')) && (await rect('#editor')).h >= 150, q(await rect('#editor')));
    await size(375, 667);
    await tap('.l-head > .txt');
    check('closing the lesson works', await until(`document.getElementById('lesson').hidden`));
  }

  // ═════ 8. البحث والدليل والإعدادات ═════
  await open();
  await load('اطبع 1\nاطبع 2');
  await tap('#btn-gear'); await tap('#menu-gear button[data-cmd="find"]'); await sleep(200);
  await fits('find panel');
  await tall('find panel', ['.cm-search-panel input', '.cm-search-panel .close']);
  await tap('.cm-search-panel .close');
  await ev(`window.__app.registry.commands.run('guide')`); await sleep(400);
  check('the guide gets most of the screen', (await rect('#g-list')).h >= 350, q(await rect('#g-list')));
  await fits('guide');
  await ev('window.__app.guide.close(true)');
  await ev(`window.__app.registry.commands.run('settings.open')`); await sleep(300);
  await fits('settings');
  await tall('settings', ['.st select', '.stp button']);

  // ═════ 9. التتبّع ═════
  await open();
  await load('ليكن م = 1\nم = م + 1\nاطبع م\n');
  await tap('#btn-gear'); await tap('#mi-debug');
  await until(`/ من /.test(document.querySelector('.dbg-count')?.textContent ?? '')`);
  await tall('debugger', ['.dbg-step', '.dbg-back', '.dbg-continue', '.dbg-stop']);
  await tap('.dbg-step');
  check('a debugger step by touch shows the variable', await until(`!!document.querySelector('.dbg-vars tr')`));
  await fits('debugger');
  await shot('7-debug');
  await tap('.dbg-stop');

  // ═════ 10. أزرار master الجديدة: «انشر» و«تتبّع» من قائمة «ملف»، و«تحقّق» مخفي بالمتصفح ═════
  const publishByTouch = async (name) => {
    check(`${name}: publishing shows the toast`, await until(`!!document.querySelector('.pub-toast')`, 20000));
    const box = await rect('.pub-toast'), x = await rect('.pub-toast button');
    check(`${name}: the toast and its close button are on screen, close at least 40px`, inside(box) && inside(x) && x.h >= 39.5 && x.w >= 39.5, q({ box, x }));
    await tap('.pub-toast button');
    check(`${name}: the toast closes by touch`, await until(`!document.querySelector('.pub-toast')`));
  };
  /** الشريط والقائمة والتتبّع على عرضين */
  for (const [w, h] of [[375, 667], [360, 640]]) {
    await size(w, h);
    await open();
    await load('ليكن م = 1\nم = م + 1\nاطبع م\n');
    await fits(`${w} editor`);
    await tall(`${w} bar`, ['#btn-file', '#run', '#tab-new', '#symbols .sym-act']);
    await tap('#run'); await until('!!window.__lastRun'); await sleep(250);
    check(`${w}: the output of a run is on screen`, await seen('2'));
    await fits(`${w} output`);
    await tap('#btn-gear');
    await tall(`${w} gear menu`, ['#mi-debug', '#menu-gear button[data-cmd="settings.open"]']);
    await fits(`${w} gear menu`);
    await tap('#btn-gear');
    await tap('#btn-file');
    await tall(`${w} menu`, ['#mi-publish', '#open']);
    check(`${w}: no «تحقّق» in the browser (button, menu line, command)`, await ev(`!document.getElementById('btn-verify') && !document.getElementById('mi-verify') && !window.__app.registry.commands.get('verify.file')`));
    await fits(`${w} menu`);
    await tap('#mi-publish');
    await publishByTouch(`${w}`);
    await tap('#btn-gear'); await tap('#mi-debug');
    await until(`/ من /.test(document.querySelector('.dbg-count')?.textContent ?? '')`);
    await sleep(250);
    for (const s of ['.dbg-step', '.dbg-back', '.dbg-continue', '.dbg-stop', '.dbg-count']) check(`${w} debugger: ${s} is on screen`, inside(await rect(s)), q(await rect(s)));
    await tall(`${w} debugger`, ['.dbg-step', '.dbg-back', '.dbg-continue', '.dbg-stop']);
    await tap('.dbg-step'); await tap('.dbg-step'); await sleep(200);
    check(`${w} debugger: the variables panel has room and shows the variable`, (await rect('#debug')).h >= 150 && inside(await rect('.dbg-vars tr')), q({ d: await rect('#debug'), r: await rect('.dbg-vars tr') }));
    check(`${w} debugger: the editor keeps the current line visible`, (await rect('#editor')).h >= 120 && inside(await rect('.cm-debug-line')), q(await rect('#editor')));
    await fits(`${w} debugger`);
    await tap('.dbg-stop');

    if (privateLessons) {
      // ═════ الدرس 12 (آخر خطوة): النقاط الاثنتا عشرة جوّا الشاشة ═════
      await open();
      await ev(`localStorage.setItem('nahj.lessons', JSON.stringify({ done: [1,2,3,4,5,6,7,8,9,10,11], texts: {}, fails: {}, at: 12 })); window.__app.registry.commands.run('lessons'), true`);
      await until('window.__app.lessons.current === 12'); await sleep(300);
      const dots = await ev(`[...document.querySelectorAll('.l-dot')].map((e) => { const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, w: r.width, h: r.height, t: r.top }; })`);
      check(`${w} lesson: all 12 dots are 40px targets in two rows of six, inside the screen`, dots.length === 12 && dots.every((d) => d.l >= -0.5 && d.r <= w + 0.5 && d.h >= 39.5 && d.w >= 39.5) && dots.every((d, i) => Math.abs(d.t - dots[i < 6 ? 0 : 6].t) < 1) && dots[6].t >= dots[0].t + 39.5, q(dots));
      check(`${w} lesson: the panel does not scroll sideways (no clipped dots)`, await ev(`(() => { const b = document.querySelector('.l-body'), d = document.querySelector('.l-dots').getBoundingClientRect(), r = b.getBoundingClientRect(); return b.scrollWidth <= b.clientWidth && d.left >= r.left - 0.5 && d.right <= r.right + 0.5; })()`), q(await ev(`(() => { const b = document.querySelector('.l-body'); return [b.scrollWidth, b.clientWidth]; })()`)));
      check(`${w} lesson 12: the task is on screen and the editor shows`, inside(await rect('.l-task')) && (await rect('#editor')).h >= 90, q({ t: await rect('.l-task'), e: await rect('#editor') }));
      await fits(`${w} lesson 12`);
      await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: window.__app.lessons.LESSONS[11].solution } })`);
      await ev('window.__lastRun = null'); await tap('#run');
      check(`${w} lesson 12: the solution passes`, await until(`!!document.querySelector('.l-res.ok')`, 15000), q(await ev(`document.querySelector('.l-res')?.textContent`)));
    }

    // ═════ ملاحظة «القيم الحيّة» على الهاتف (برنامج وقف بخطأ) ═════
    await open();
    await load('ليكن م = 1\nاطبع م / 0\n');
    await ev('window.__app.settings.set({ liveValues: true }), true');
    check(`${w}: the live-values note is not hidden by the phone layout`, await until(`(() => { const n = document.getElementById('lv-note'); return !!n && !n.hidden && n.getBoundingClientRect().width > 40; })()`), q(await ev(`document.getElementById('lv-note')?.textContent`)));
    await ev('window.__app.settings.set({ liveValues: false }), true');

    if (await ev("!!window.__app.registry.commands.get('show.start')")) {
      // ═════ «العرض» بالإصبع: القيم، بايثون، النشر، الوعد، اللعبة ═════
      await open();
      await ev(`window.__app.registry.commands.run('show.start'), true`);
      check(`${w} show: starts`, await until(`!!document.getElementById('show-bar')`));
      const barOk = async (step) => {
        await sleep(900);
        const r = await ev(`(() => ({ step: document.getElementById('show-bar').dataset.step, bar: document.getElementById('show-bar').getBoundingClientRect().height, buttons: [...document.querySelectorAll('#show-bar button')].map((b) => { const r = b.getBoundingClientRect(); return { id: b.dataset.show, ok: r.left >= -0.5 && r.right <= innerWidth + 0.5 && r.top >= 0 && r.bottom <= innerHeight && r.height >= 39.5 && r.width >= 40 }; }), col: document.querySelector('.col-out').getBoundingClientRect().height, ed: document.getElementById('editor').getBoundingClientRect().height }))()`);
        check(`${w} show ${step}: on this step, bar buttons are tappable and the bar leaves room`, r.step === step && r.bar <= h * 0.34 && r.buttons.length >= 3 && r.buttons.every((b) => b.ok), q(r));
        await fits(`${w} show ${step}`);
        return r;
      };
      const next = () => tap('#show-bar [data-show="next"]');
      let r = await barOk('live');
      check(`${w} show live: code and output both visible`, r.ed >= 120 && r.col >= 150, q(r));
      check(`${w} show live: the values are beside the code lines`, await until(`document.querySelectorAll('#editor .cm-line.cm-live').length >= 4`), q(await ev(`document.querySelectorAll('#editor .cm-line.cm-live').length`)));
      const whole = await ev(`(() => { const v = document.querySelector('#editor .cm-scroller').getBoundingClientRect(); const lines = [...document.querySelectorAll('#editor .cm-line')].slice(0, 11); return { n: lines.length, seen: lines.filter((l) => { const b = l.getBoundingClientRect(); return b.top >= v.top - 1 && b.bottom <= v.bottom + 1; }).length }; })()`);
      check(`${w} show live: all 11 lines of the program (values included) are visible without scrolling`, whole.n === 11 && whole.seen === 11, q(whole));
      // القيمة كاملة: المحرر ما بيتمرّر أفقيًا، وعرض كل شارة قد نصها (ما في «…»)
      const badges = await ev(`(() => { const sc = document.querySelector('#editor .cm-scroller'), s = document.body.appendChild(document.createElement('span')); const cut = [...sc.querySelectorAll('.cm-line.cm-live')].filter((l) => { const a = getComputedStyle(l, '::after'); s.style.cssText = 'position:absolute;visibility:hidden;white-space:pre;direction:rtl;font:' + a.font; s.textContent = l.dataset.live; return parseFloat(a.width) < s.getBoundingClientRect().width - 1; }).map((l) => l.dataset.live); s.remove(); return { sw: sc.scrollWidth, cw: sc.clientWidth, cut }; })()`);
      check(`${w} show live: every value badge shows whole, no sideways scroll in the editor`, badges.sw <= badges.cw + 1 && !badges.cut.length, q(badges));
      check(`${w} show live: the result line of the run is on screen`, await seen('سامي 70، ليلى 50'), q(await ev(`document.getElementById('out').innerText`)));
      await shot(`8-show-${w}`);
      await next(); await barOk('py');
      await tap('#show-bar [data-show="py"]');
      check(`${w} show py: python code is visible`, await until(`!!document.querySelector('#py-code .cm-line')`, 15000) && (await rect('#py-code')).h >= 150, q(await rect('#py-code')));
      await next(); await barOk('publish');
      await tap('#show-bar [data-show="publish"]');
      await publishByTouch(`${w} show`);
      await next(); await barOk('verify');
      await shot(`8-show-verify-${w}`);
      const errBox = await until(`!!document.querySelector('#out .err-item')`) && await rect('#out .err-item');
      check(`${w} show verify: the broken contract shows in the output, on screen`, inside(errBox), q(errBox));
      // المتصفح بلا برهان: الشرح بيقول هيك، وآخره بينوصل بالتمرير، ولا زر ولا نتيجة
      const cap = await ev(`(() => { const e = document.querySelector('#show-bar .sb-cap'); e.scrollTop = e.scrollHeight; const b = e.getBoundingClientRect(), g = document.createRange(), t = e.firstChild, i = t.textContent.indexOf('سطح المكتب'); if (i < 0) return { why: t.textContent }; g.setStart(t, i); g.setEnd(t, i + 'سطح المكتب'.length); const r = g.getBoundingClientRect(); return { ok: r.height > 0 && r.top >= b.top - 2 && r.bottom <= b.bottom + 2 && b.bottom <= innerHeight, r: [r.top, r.bottom], b: [b.top, b.bottom] }; })()`);
      check(`${w} show verify: the honest browser note can be read, no verify button and no result`, cap.ok && await ev(`!document.querySelector('#show-bar [data-show="verify"]') && !document.querySelector('.sv-badge')`), q(cap));
      await next(); await barOk('build');
      check(`${w} show game: the game runs`, await until('window.__app.game.active && window.__app.game.shown > 3', 15000));
      const stage = await rect('#stage-canvas'), pad = await ev(`[...document.querySelectorAll('#stage-pad button')].map((b) => { const r = b.getBoundingClientRect(); return r.left >= -0.5 && r.right <= innerWidth + 0.5 && r.bottom <= innerHeight + 0.5 && r.height >= 39.5 && r.width >= 40; })`);
      check(`${w} show game: the canvas and the five touch keys are on screen`, inside(stage) && stage.w >= 250 && pad.length === 5 && pad.every(Boolean), q({ stage, pad }));
      await ev(`window.__keys = []; for (const t of ['keydown', 'keyup']) document.getElementById('stage-canvas').addEventListener(t, (e) => window.__keys.push(t + ':' + e.key))`);
      await tap('#stage-pad button', '▶');
      check(`${w} show game: a touch key reaches the game as press and release`, await ev(`window.__keys.join() === 'keydown:ArrowRight,keyup:ArrowRight'`), q(await ev('window.__keys')));
      await shot(`9-show-game-${w}`);
      await tap('#show-bar [data-show="exit"]');
      check(`${w} show: exit restores the screen`, await until(`!document.getElementById('show-bar') && !document.documentElement.dataset.show`) && await ev(`document.getElementById('stage').hidden`));
    }

  }

  // ═════ 11. الشاشة العريضة ما تغيّرت ═════
  await size(1280, 800, false);
  await open();
  check('desktop shows the new toolbar buttons and no touch keys', await ev(`['btn-learn', 'btn-gear', 'btn-debug'].every((id) => document.getElementById(id).getBoundingClientRect().width > 0) && !document.getElementById('stage-pad')`));
  const wide = await ev(`({ bar: document.querySelector('.bar').offsetHeight, run: document.getElementById('run').offsetHeight, extra: document.querySelectorAll('.sym-act').length,
    head: document.querySelector('.out-head').offsetHeight, cols: getComputedStyle(document.getElementById('app')).gridTemplateColumns.split(' ').length })`);
  check('desktop keeps its sizes and gets no phone buttons', wide.bar === 40 && wide.run === 30 && wide.extra === 0 && wide.head === 30 && wide.cols === 3, q(wide));
  check('no page errors', !errors.length, errors.slice(0, 3).join(' | '));
} catch (e) {
  check('the checks ran to the end', false, String(e?.stack || e).slice(0, 500));
} finally {
  clearTimeout(killer);
  await chrome.close();
  server.kill();
  try { rmSync(DL, { recursive: true, force: true }); } catch { /* المتصفح لسا ماسك ملف */ }
}
console.log(bad ? `${bad} FAILED` : 'all passed');
process.exit(bad ? 1 : 0);
