// لوحة اليسار وأول فتح (WP-B): التبويبات و openLearn، بلا تشغيل تلقائي، بطاقة البداية، «أوقف» المحايد، سطر حالة واحد،
// وسطر الجلسة المخفي. تشغيل: node scripts/panel-e2e.mjs [مجلد لقطات]
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0, '1280,720');
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 150000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false });
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const until = async (e, ms = 8000) => { for (let t = 0; t <= ms; t += 50) { if (await ev(e).catch(() => false)) return true; await sleep(50); } return false; };
  const shot = async (name) => { if (!shots) return; await sleep(250); const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const click = async (sel) => { await ev(`document.querySelector(${JSON.stringify(sel)}).click()`); await sleep(200); };
  const shown = (sel) => ev(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden'; })()`);
  const text = (sel) => ev(`document.querySelector(${JSON.stringify(sel)})?.textContent ?? ''`);
  const selected = () => ev(`[...document.querySelectorAll('.out-tab[aria-selected="true"]')].map((b) => b.textContent).join()`);
  const setDoc = (t) => ev(`(__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${JSON.stringify(t)} } }), true)`);

  // ═════ أول فتح ═════
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/` });
  await until('!!window.__lang', 20000); await sleep(900);
  check('first launch: the welcome program is loaded', await ev(`__editor.state.doc.toString() === __app.EXAMPLES[0].src`));
  check('first launch: nothing ran by itself', await ev(`!__app.cons.running && !window.__lastRun && document.querySelectorAll('#out .run').length === 0`));
  check('first launch: «شغّل» is there, enabled, with its one pulse', await ev(`(() => { const b = document.getElementById('run'); return !b.hidden && !b.disabled && b.classList.contains('pulse'); })()`));
  check('first launch: the start card says what to do', (await shown('#empty')) && (await text('#empty-t')).includes('يسألك عن اسمك'), await text('#empty-t'));
  check('first launch: no invite bar at the top', await ev(`!document.getElementById('lesson-invite')`));
  check('first launch: the session line is hidden', !(await shown('#repl')));
  await shot('01-first-launch');
  const privateLessons = await ev('!!window.__app.lessons');
  if (privateLessons) {
    await click('#start-lesson');
    check('the card link opens lesson 1', await until(`__app.lessons.current === 1`));
    const card = () => ev(`(() => { const l = document.getElementById('lesson'), c = l.closest('.col'); const r = (e) => e.getBoundingClientRect(); return { out: c.classList.contains('col-out'), shown: l.getClientRects().length > 0, h: r(l).height, body: r(document.getElementById('out-body')).height, editor: r(document.getElementById('editor')).height, task: (() => { const t = r(document.querySelector('.l-task')); return t.top >= r(l).top && t.bottom <= r(l).bottom + 1; })(), wide: l.scrollWidth <= l.clientWidth }; })()`);
    let k = await card();
    check('the lesson card is pinned in the left column; the editor keeps its full height', k.out && k.shown && k.editor >= 560, JSON.stringify(k));
    check('the card shows its task, does not scroll sideways, and leaves room for the output', k.task && k.wide && k.body >= 190, JSON.stringify(k));
    check('inside a lesson the start card offers no «start lesson 1» link', !(await shown('#start-lesson')));
    await shot('07-lesson-card');
    await setDoc(await ev(`__app.lessons.LESSONS[0].solution`)); await ev(`(window.__lastRun = null, __app.runProgram(), true)`); await until(`!!document.querySelector('.l-res.ok')`);
    k = await card();
    check('after running: success line in the card and the output below it', k.shown && k.body >= 150 && (await shown('#out .run')), JSON.stringify(k));
    await shot('08-lesson-done');
    await click('#tab-guide');
    check('«الدليل» takes the whole column (card hidden)', !(await card()).shown);
    await click('#tab-output');
    check('back on «الناتج» the card is there', (await card()).shown);
    await ev(`__app.settings.set({ panel: 'bottom' })`); await sleep(200);
    check('with the output under the editor the card sits above the code', !(await card()).out);
    await ev(`__app.settings.set({ panel: 'side' })`); await sleep(200);
    check('and goes back to the side', (await card()).out);
    await ev(`__app.lessons.close()`);

  } else {
    check('public start exposes six examples and no lesson', await ev('window.__app.EXAMPLES.length === 6 && !document.querySelector("#start-lesson, #lesson")'));
  }
  const learnTitle = privateLessons ? 'تعلّم' : 'أمثلة';

  // ═════ التبويبات و openLearn ═════
  check('three tabs, «الناتج» selected', (await ev(`[...document.querySelectorAll('.out-tab')].map((b) => b.textContent).join()`)) === ['الناتج', learnTitle, 'الدليل'].join() && (await selected()) === 'الناتج', await selected());
  await click('#tab-learn');
  check('«تعلّم» covers the output', (await shown('#learn')) && !(await shown('#out-body')) && (await selected()) === learnTitle);
  await shot('02-learn');
  await click('#tab-guide');
  check('«الدليل» replaces it', (await shown('#guide')) && !(await shown('#learn')) && (await selected()) === 'الدليل');
  await click('#tab-guide');
  check('clicking the selected guide tab keeps it open', await shown('#guide'));
  await click('#tab-output');
  check('«الناتج» comes back', (await shown('#out-body')) && !(await shown('#guide')) && (await selected()) === 'الناتج');
  await ev(`(window.__built = 0, window.__again = 0, __app.learn.mount((box) => { __built++; box.textContent = 'محتوى'; return () => { __again++; }; }), true)`);
  await ev(`__app.openLearn()`); await sleep(100);
  await ev(`__app.openLearn()`); await click('#tab-output'); await ev(`__app.openLearn()`); await sleep(100);
  check('mount builds once, on first open, and refreshes on later opens', await ev(`__built === 1 && __again === 1 && document.getElementById('learn').textContent === 'محتوى'`), await ev(`JSON.stringify([__built, __again])`));
  await setDoc(await ev(`__app.EXAMPLES[0].src`));
  await ev(`__app.runProgram()`);
  check('running brings the output back', await until(`!document.getElementById('out-body').hidden && document.getElementById('learn').hidden`));

  // ═════ ناطر الجواب ═════
  check('the program asks', await until(`!!document.querySelector('.ask-in')`));
  check('while waiting: the answer box has focus', await until(`document.activeElement?.classList.contains('ask-in')`));
  check('while waiting: «أوقف» is neutral, not red', await ev(`(() => { const b = document.getElementById('stop'); const s = getComputedStyle(b); return !b.hidden && b.textContent.trim() === 'أوقف' && b.classList.contains('waiting') && s.color === getComputedStyle(document.body).color; })()`));
  check('the pulse is gone after the first run', await ev(`!document.getElementById('run').classList.contains('pulse')`));
  await shot('03-waiting');
  await ev(`(__app.cons.answerNow('سامي'), true)`); await until(`!!document.querySelector('.ask-in')`);
  await ev(`(__app.cons.answerNow('20'), true)`);
  check('the run finishes', await until(`!!window.__lastRun`));
  await sleep(150);
  check('after the run «أوقف» is no longer marked waiting', await ev(`!document.getElementById('stop').classList.contains('waiting')`));
  check('one status line per run: in the sheet, none in the header', (await ev(`[...document.querySelectorAll('body *')].filter((e) => !e.children.length && e.getClientRects().length && /^انتهى · /.test(e.textContent)).length`)) === 1 && !(await shown('#done')));
  await shot('04-after-run');

  // ═════ ملف فاضي ═════
  await ev(`(__app.cons.clearSheet(), true)`); await ev(`(__app.registry.commands.run('file.new'), true)`); await sleep(300);
  check('an empty file shows the same card, without the welcome sentence', (await shown('#empty')) && (await text('#empty-t')).startsWith('اكتب برنامجك') && (await shown('#start-lesson')) === privateLessons && (await shown('#start-examples')), await text('#empty-t'));
  await shot('05-empty-file');

  // ═════ سطر الجلسة ═════
  await setDoc('ليكن س = 5\nاطبع س\n'); await ev(`(window.__lastRun = null, __app.runProgram(), true)`); await until(`!!window.__lastRun`);
  check('the session line stays hidden after a run', !(await shown('#repl')));
  await ev(`(__app.registry.commands.run('console.toggle'), true)`); await sleep(200);
  check('switched on: a labelled «جرّب سطرًا» input', (await shown('#repl')) && (await text('.repl-prompt')).startsWith('جرّب سطرًا'));
  check('switched on: it takes a line', await ev(`(() => { __replView.dispatch({ changes: { from: 0, insert: 'س + 1' } }); __replView.contentDOM.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', keyCode: 13, bubbles: true })); return true; })()`) && (await until(`document.querySelector('.repl-val')?.textContent.includes('6')`)));
  await shot('06-repl-on');
  await c.send('Page.reload'); await sleep(500); await until('!!window.__lang', 20000);
  check('the choice survives a reload', await shown('#repl'));
  check('no page errors', errors.length === 0, errors.join(' | '));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASS');
process.exit(bad ? 1 : 0);
