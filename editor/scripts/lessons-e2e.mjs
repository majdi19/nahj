// تختبر هذه الأداة التنقل في الدروس بلوحة المفاتيح، وقبول الحلول ورفضها، والتلميحات، واستعادة النص بعد التحديث.
// تستعمل الحلول المضمّنة وحالات independent.json، وتشغّل Chrome headless على dist/.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
// حزمة النشر العامة لا تتضمن محتوى الدروس؛ لا تبدأ المتصفح ولا تحاول توليدها.
if (!existsSync(here('../lessons'))) {
  console.log('SKIP private lessons: editor/lessons is absent from this checkout');
  process.exit(0);
}
const ALL = JSON.parse(spawnSync(process.execPath, [here('./gen-lessons.mjs'), '--all'], { windowsHide: true, encoding: 'utf8' }).stdout);
const IND = JSON.parse(readFileSync(here('../lessons/independent.json'), 'utf8')).steps;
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
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const size = (w, h) => c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await size(1280, 800);
  const go = async (q) => {
    const nav = c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${q}` }).catch(() => {});
    for (let i = 0; i < 10; i++) { await sleep(100); await Promise.race([c.send('Page.handleJavaScriptDialog', { accept: true }).catch(() => {}), sleep(200)]); }
    await Promise.race([nav, sleep(3000)]);
    await sleep(300);
    for (let i = 0; i < 100; i++) { if (await ev(`!!window.__lang`).catch(() => false)) break; await sleep(100); }
    await sleep(200);
  };
  const shot = async (name) => { if (!shots) return; await sleep(150); const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const waitFor = async (expr, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const key = async (k, code, modifiers = 0) => {
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: code, modifiers });
    if (k === 'Enter' && !modifiers) await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code, modifiers });
    await sleep(60);
  };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(40); };
  const doc = () => ev(`__editor.state.doc.toString()`);
  const setDoc = (t) => ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${JSON.stringify(t)} } })`);
  const res = () => ev(`document.querySelector('.l-res')?.textContent ?? ''`);
  const title = () => ev(`document.querySelector('.l-title')?.textContent ?? ''`);
  const ANSWER = { 3: 'سامي', 4: '60', 9: 'موز', 10: '7' }; // 11 و12 ما بيسألوا
  /** يشغّل نص المحرر بزر «شغّل» ويجاوب كل سؤال، ويستنى الفحص. */
  const runCheck = async (answer) => {
    await ev(`window.__lastRun = null, window.__lastCheck = null, document.getElementById('run').click()`);
    for (let t = 0; t < 15000; t += 50) {
      const s = await ev(`window.__lastCheck ? 'done' : window.__app.cons.asking ? 'ask' : ''`);
      if (s === 'done') break;
      if (s === 'ask') await ev(`window.__app.cons.answerNow(${JSON.stringify(answer || 'سامي')})`);
      await sleep(50);
    }
    return ev(`window.__lastCheck`);
  };

  // ═════ أول فتح ═════
  await go('?first&theme=dark&colours=b');
  check('first open: example 01 stays, with the start card in the left panel', await ev(`document.getElementById('fname').textContent.startsWith('01') && document.getElementById('start-lesson').getClientRects().length > 0 && document.getElementById('lesson').hidden`));
  await shot('1-first-open-dark');
  await ev(`document.getElementById('start-lesson').focus()`); await key('Enter', 13);
  check('the card link opens step 1 (no confirm for an untouched example)', (await waitFor(`window.__app.lessons.current === 1`)) && (await ev(`__editor.state.doc.length === 0 && __editor.hasFocus`)), await title());
  check('nothing is running', await waitFor(`!window.__app.cons.running`));
  check(`only step 1 is open; 2 to ${ALL.length} are locked`, ALL.length === 12 && (await ev(`[...document.querySelectorAll('.l-dot')].map((b) => +b.disabled).join('')`)) === '0' + '1'.repeat(ALL.length - 1));
  await ev(`window.__app.lessons.go(3)`); await sleep(100);
  check('a locked step does not open', (await ev(`window.__app.lessons.current`)) === 1);

  // ═════ محاولات غلط: الرسالة والتلميح والحل ═════
  await type('اطبع مرحبا'); await key('Enter', 13, 2);
  await waitFor(`document.querySelector('.l-res.bad')`);
  check('a language error: the panel only points at the line', (await res()).startsWith('أصلح السطر 1 ثم جرّب مجددًا'), await res());
  await setDoc('اطبع "مرحبا"'); await runCheck();
  check('a wrong output says what was printed and what is wanted', (await res()) === 'طبعت «مرحبا»، والمطلوب «مرحبا يا نهج».', await res());
  check('after two wrong tries: «تلميح», not the solution', await ev(`!!document.querySelector('.l-hint') && !document.querySelector('.l-sol')`));
  await shot('2-wrong-dark');
  await ev(`document.querySelector('.l-hint').click()`);
  check('the hint opens', (await ev(`document.querySelector('.l-help').textContent`)).includes('اطبع'));
  await runCheck(); await runCheck();
  check('after four: «فرجيني الحل»', await ev(`!!document.querySelector('.l-sol')`));
  await ev(`document.querySelector('.l-sol').click()`);
  check('showing the solution opens nothing and does not write in the editor', (await ev(`document.querySelector('.l-help').textContent.includes('مرحبا يا نهج') && document.querySelectorAll('.l-dot')[1].disabled && __editor.state.doc.toString() === 'اطبع "مرحبا"'`)));

  // ═════ مشي كامل بالكيبورد ═════
  const walk = {
    1: ['اطبع "مرحبا يا نهج"'], 2: ['ليكن العمر = 15', 'اطبع العمر + 10'], 3: ['ليكن الاسم = اسأل "ما اسمك؟ "', 'اطبع "أهلا" و الاسم'],
    4: ['ليكن العلامة = اسأل "كم علامتك؟ "', 'إذا العلامة لا يقل عن 50', 'اطبع "ناجح"', null, 'وإلا', 'اطبع "حاول مرة ثانية"'], 5: ['لكل عدد من 1 إلى 5', 'اطبع العدد'],
  };
  await setDoc(''); await ev(`__editor.focus()`);
  for (const id of [1, 2, 3, 4, 5]) {
    let first = true;
    for (const l of walk[id]) {
      if (l === null) { await key('Enter', 13); await key('Backspace', 8); first = true; continue; } // سطر جديد بلا إزاحة
      if (!first) await key('Enter', 13);
      await type(l); first = false;
    }
    if (id === 4) check('step 4 typed by keyboard has its indentation', (await doc()).includes('\n    اطبع "ناجح"\nوإلا\n    اطبع'), JSON.stringify(await doc()));
    await ev(`window.__lastCheck = null`);
    await key('Enter', 13, 2);
    if (ANSWER[id]) { await waitFor(`!!document.querySelector('.ask-in')`); await type(ANSWER[id]); await key('Enter', 13); }
    await waitFor(`!!window.__lastCheck`);
    const v = await ev(`window.__lastCheck`);
    check(`step ${id} by keyboard passes`, v?.ok === true, JSON.stringify(v));
    if (id === 2 || id === 5) await shot(`3-passed-${id}-dark`);
    if (id < ALL.length) {
      check(`the focus is on «الدرس ${id + 1} من 12» and Enter opens it`, await ev(`document.activeElement.classList.contains('l-next')`));
      await key('Enter', 13);
      check(`step ${id + 1} is open, empty, the caret in the editor`, (await waitFor(`window.__app.lessons.current === ${id + 1}`)) && (await ev(`__editor.hasFocus && __editor.state.doc.length === 0`)), await title());
      if (id === 3) await shot('4-step4-dark');
    }
  }
  // الخطوات 6 لـ10: الحل الأول مكتوب دفعة وحدة، وEnter على «الخطوة اللي بعدها»
  for (const s of ALL.slice(5)) {
    await setDoc(s.good[0]);
    const v = await runCheck(ANSWER[s.id]);
    check(`step ${s.id} passes`, v?.ok === true, JSON.stringify(v));
    if (s.id < ALL.length) {
      check(`the focus is on «الدرس ${s.id + 1} من 12» and Enter opens it`, await ev(`document.activeElement.classList.contains('l-next')`));
      await key('Enter', 13);
      check(`step ${s.id + 1} is open and empty or with its start`, (await waitFor(`window.__app.lessons.current === ${s.id + 1}`)) && (await doc()) === ALL[s.id].start, await title());
    }
  }
  check('the end: congratulations and three examples', (await res()).includes('مبارك') && (await ev(`document.querySelectorAll('.l-go').length`)) === 3, await res());
  check('the hidden check printed nothing in the output', !(await ev(`document.getElementById('out').textContent`)).match(/سلمى|زيد|38|حاول مرة ثانية/));
  await ev(`window.__app.settings.set({ repl: true })`);
  await ev(`__replView.dispatch({ changes: { from: 0, to: __replView.state.doc.length, insert: 'اطبع 7' } }); __replView.focus()`); await key('Enter', 13);
  check('the «نهج›» line still works after hidden runs', await waitFor(`document.getElementById('out').textContent.includes('7')`));

  // ═════ الرجوع بعد تحديث الصفحة، ونص كل خطوة لحاله ═════
  await ev(`document.querySelectorAll('.l-dot')[1].click()`); await waitFor(`window.__app.lessons.current === 2`);
  check('a finished step opens any time with its own text', (await doc()) === 'ليكن العمر = 15\nاطبع العمر + 10');
  await setDoc('ليكن العمر = 20'); await sleep(500);
  await go('?theme=dark&colours=b');
  check('after a reload: the same step, its text and the progress', (await ev(`window.__app.lessons.current`)) === 2 && (await doc()) === 'ليكن العمر = 20' && (await ev(`window.__app.lessons.progress.done.length`)) === ALL.length, await title());
  await ev(`document.querySelectorAll('.l-dot')[0].click()`); await waitFor(`window.__app.lessons.current === 1`);
  await ev(`document.querySelectorAll('.l-dot')[1].click()`); await waitFor(`window.__app.lessons.current === 2`);
  check('moving between steps keeps the edited text (no confirm, no backup entry)', (await doc()) === 'ليكن العمر = 20' && !(await ev(`localStorage.getItem('nahj.backups') || ''`)).includes('العمر = 20'));

  // ═════ نص المستخدم ما بيضيع ═════
  await ev(`window.__app.loadText('', 'شغلي.nahj', null)`);
  check('a file load closes the lesson panel', await ev(`document.getElementById('lesson').hidden && window.__app.lessons.current === 0`));
  await setDoc('اطبع "شغلي أنا"'); await sleep(400);
  await ev(`window.__asked = 0; window.confirm = () => { window.__asked++; return false; }; document.getElementById('btn-lessons').click()`);
  await waitFor(`window.__app.lessons.current > 0`);
  check('a lesson over unsaved text asks nothing: it opens in a tab of its own', (await ev(`window.__asked`)) === 0 && (await doc()) !== 'اطبع "شغلي أنا"' && (await ev(`window.__app.lessons.current`)) > 0);
  check('my text did not land in any step', !(await ev(`JSON.stringify(window.__app.lessons.progress.texts)`)).includes('شغلي أنا'));
  check('my text is still in its own tab, unsaved', await ev(`window.__app.tabs.list().some((t) => t.dirty && window.__app.tabs.textOf(t) === 'اطبع "شغلي أنا"')`));
  await ev(`window.__app.tabs.activate(window.__app.tabs.list().find((t) => window.__app.tabs.textOf(t) === 'اطبع "شغلي أنا"'))`); await sleep(150);
  check('going back to my tab hides the lesson panel and gives my text back', (await ev(`document.getElementById('lesson').hidden && window.__app.lessons.current === 0`)) && (await doc()) === 'اطبع "شغلي أنا"');
  await ev(`window.__app.tabs.activate(window.__app.tabs.list().find((t) => t.lesson))`); await waitFor(`window.__app.lessons.current > 0`);
  check('and back to the lesson tab brings the lesson back', await ev(`!document.getElementById('lesson').hidden`));
  check('the text of my tab did not land in any step either', !(await ev(`JSON.stringify(window.__app.lessons.progress.texts)`)).includes('شغلي أنا'));
  const before = await doc();
  await ev(`document.getElementById('btn-lessons').click()`);
  check('the button closes the panel and leaves the text', (await ev(`document.getElementById('lesson').hidden`)) && (await doc()) === before);
  await ev(`window.confirm = () => true; window.__app.lessons.go(1)`); await waitFor(`window.__app.lessons.current === 1`);
  await setDoc('اطبع "أي إشي"');
  await ev(`window.__app.lessons.go(5)`); await waitFor(`window.__app.lessons.current === 5`);
  check('a fast move saves the last letters too', (await ev(`window.__app.lessons.progress.texts[1]`)) === 'اطبع "أي إشي"');

  // ═════ تعديل أثناء الفحص، وإيقاف ═════
  await ev(`window.__app.lessons.go(3)`); await waitFor(`window.__app.lessons.current === 3`);
  await setDoc('ليكن الاسم = اسأل "ما اسمك؟ "\nاطبع "أهلا" و الاسم');
  await ev(`window.__lastCheck = null; document.getElementById('run').click()`); await waitFor(`window.__app.cons.asking`);
  await ev(`window.__app.cons.stop()`); await waitFor(`!!window.__lastCheck`);
  check('stopping the run is not a pass and not a wrong try', await ev(`!window.__lastCheck.ok && window.__lastCheck.skip === true`), await res());
  await ev(`window.__lastCheck = null; document.getElementById('run').click()`); await waitFor(`window.__app.cons.asking`);
  await ev(`window.__app.cons.answerNow('سامي'); window.__app.lessons.go(2)`); await waitFor(`window.__app.lessons.current === 2`); await sleep(700);
  check('leaving the step drops its check', (await ev(`window.__lastCheck === null || window.__lastCheck.skip === true`)), JSON.stringify(await ev(`window.__lastCheck`)));
  await ev(`window.__app.lessons.go(5)`); await waitFor(`window.__app.lessons.current === 5`);
  await setDoc('طالما صح\n    ليكن س = 1'); await ev(`window.__app.engine.setLimit(1500)`);
  const loopV = await runCheck();
  check('an endless loop is stopped and named', !loopV.ok && loopV.msg.includes('حلقة لا تنتهي'), loopV?.msg);

  // ═════ أمثلة الدروس، وكل الحلول ═════
  for (const s of ALL) {
    await ev(`window.__app.lessons.go(${s.id})`); await waitFor(`window.__app.lessons.current === ${s.id}`);
    await setDoc(s.example);
    const v = await runCheck(s.exampleAnswers[0]);
    const out = await ev(`__lastRun.stdout.trim()`);
    check(`step ${s.id}: the example gives its written output, and is not a solution`, out === s.exampleOut && !v.ok, JSON.stringify(out) + ' ' + v?.msg);
    for (const [k, code] of s.good.entries()) { await setDoc(code); const g = await runCheck(ANSWER[s.id]); check(`step ${s.id} accepted ${k + 1}`, g?.ok === true, g?.ok ? '' : code + ' ← ' + g?.msg); }
    for (const [k, b] of s.bad.entries()) { await setDoc(b.code); const g = await runCheck(ANSWER[s.id]); check(`step ${s.id} refused ${k + 1}`, !!g && !g.ok && g.msg.includes(b.msg), g?.msg); }
    const ind = IND.find((x) => x.step === s.id);
    check(`step ${s.id} has independent solutions`, !!ind);
    if (!ind) continue;
    for (const [k, x] of ind.right.entries()) { await setDoc(x.code); const g = await runCheck(ANSWER[s.id]); check(`step ${s.id} independent right ${k + 1}`, g?.ok === true, g?.ok ? '' : JSON.stringify(x.code) + ' ← ' + g?.msg); }
    for (const [k, x] of ind.wrong.entries()) { await setDoc(x.code); const g = await runCheck(ANSWER[s.id]); check(`step ${s.id} independent wrong ${k + 1}`, !!g && !g.ok && !!g.msg, `${g?.msg}   [${x.missing}]`); }
  }

  // ═════ لقطات: فاتح وضيق ═════
  if (shots) {
    for (const [name, w, h, q] of [['light', 1280, 800, 'light'], ['dark', 1280, 800, 'dark'], ['narrow-400', 400, 800, 'dark'], ['narrow-400-light', 400, 800, 'light']]) {
      await size(w, h); await go(`?theme=${q}&colours=b`);
      await ev(`window.confirm = () => true`);
      for (const id of [1, 4]) { await ev(`window.__app.lessons.go(${id})`); await waitFor(`window.__app.lessons.current === ${id}`); if (id === 4) { await setDoc(ALL[3].bad[0].code); await runCheck('60'); } await shot(`5-${name}-step${id}`); }
      await ev(`window.__app.lessons.go(5)`); await waitFor(`window.__app.lessons.current === 5`); await setDoc(ALL[4].good[0]); await runCheck(); await shot(`5-${name}-end`);
    }
  }
  await size(400, 800); await sleep(200);
  check('at 400 px nothing is wider than the page', (await ev(`document.documentElement.scrollWidth`)) <= 400 && (await ev(`document.getElementById('lesson').scrollWidth <= document.getElementById('lesson').clientWidth`)));
  for (const { id } of ALL) {
    await ev(`window.confirm = () => true; window.__app.lessons.go(${id})`); await waitFor(`window.__app.lessons.current === ${id}`);
    const lay = await ev(`(() => { const q = (s) => document.querySelector(s), b = q('.l-body'), f = q('.l-foot'), r = (e) => e.getBoundingClientRect(); b.scrollTop = 1e5; const cut = ['.l-src', '.l-out', '.l-task'].filter((s) => q(s).scrollHeight > q(s).clientHeight + 1); return { cut, over: r(b).bottom > r(f).top + 1, foot: r(f).bottom <= r(q('#lesson')).bottom + 1, outSeen: r(q('.l-out')).bottom <= r(b).bottom + 1, body: Math.round(r(b).height), editor: Math.round(r(q('#editor')).height) }; })()`);
    check(`400 px, step ${id}: no box is cut or covered, the task stays in view, the editor has room`, !lay.cut.length && !lay.over && lay.foot && lay.outSeen && lay.body >= 120 && lay.editor >= 70, JSON.stringify(lay));
  }
  await size(1280, 800);

  // ═════ بلا تخزين ═════
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(window, 'localStorage', { get() { throw new Error('off'); } }); Object.defineProperty(window, 'sessionStorage', { get() { throw new Error('off'); } });` });
  await go('?theme=dark');
  await ev(`window.confirm = () => true; document.getElementById('btn-lessons').click()`); await waitFor(`window.__app.lessons.current === 1`);
  await setDoc(ALL[0].good[0]);
  const ns = await runCheck();
  await ev(`document.querySelector('.l-next')?.click()`);
  check('without storage the steps still work', ns?.ok && (await waitFor(`window.__app.lessons.current === 2`)));
  c.close();
} finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
