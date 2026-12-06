// «التتبّع خطوة خطوة» بكروم headless على dist/ وبضغطات ونقرات حقيقية: ولا إشي قبل «تتبّع»، القيم بكل خطوة (حلقة ودالة)،
// رجوع، نقطة توقف ومتابعة، إيقاف، التعديل بينهي الجلسة، خطأ وقت التشغيل، ورسالة البرنامج المرفوض.
// تشغيل: node scripts/debug-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        DEBUG_SHOTS=1 بيحفظ اللقطات بـقرارات/لقطات-المحرر-6/debug-*.png
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';
import { debugScenario } from './debug-scenario.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const eq = (name, got, want) => check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got));
const L = (...l) => l.join('\n');

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 240000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__workers = []; const W = window.Worker; window.Worker = class extends W {
    constructor(u, o) { super(u, o); this.rec = { url: String(u), dead: false }; window.__workers.push(this.rec); }
    terminate() { this.rec.dead = true; super.terminate(); } };` });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = (width, height) => c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await size(1280, 800);
  const open = async (query = '') => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first${query}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
  };
  const until = async (expr, ms = 6000) => { let v; for (let t = 0; t <= ms; t += 25) { v = await ev(expr); if (v) return v; await sleep(25); } return v; };
  const load = (src) => ev(`(() => { window.__app.loadText(${JSON.stringify(src)}, 'تتبع.nahj', null); window.__editor.focus(); })()`);
  const press = async (key, vk, modifiers = 0) => {
    const e = { key, code: key, windowsVirtualKeyCode: vk, modifiers };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(40);
  };
  const F10 = () => press('F10', 121), BACK = () => press('F10', 121, 8), F8 = () => press('F8', 119), ESC = () => press('Escape', 27);
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  const clickAt = async (x, y) => {
    for (const type of ['mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    await sleep(80);
  };
  const click = async (selector) => {
    const p = await ev(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
    await clickAt(p.x, p.y);
  };
  const lineY = (n) => ev(`(() => { const r = document.querySelectorAll('#editor .cm-content .cm-line')[${n - 1}].getBoundingClientRect(); return r.top + r.height / 2; })()`);
  const gutterX = (sel) => ev(`(() => { const r = document.querySelector('#editor ${sel}').getBoundingClientRect(); return r.left + r.width / 2; })()`);
  const count = () => ev(`document.querySelector('.dbg-count')?.textContent ?? ''`);
  const note = () => ev(`(() => { const n = document.querySelector('.dbg-note'); return n && !n.hidden ? n.textContent : ''; })()`);
  const workers = () => ev(`__workers.filter((w) => w.url.includes('debug-worker')).map((w) => w.dead)`);
  const has = (sel) => ev(`!!document.querySelector(${JSON.stringify(sel)})`);
  const start = async () => { await ev(`window.__app.registry.commands.run('debug.start')`); await until(`/ من |^$/.test(document.querySelector('.dbg-count')?.textContent ?? 'x')`); };
  /** حالة الخطوة المعروضة */
  const state = () => ev(`(() => {
    const lines = [...document.querySelectorAll('#editor .cm-content .cm-line')];
    const at = lines.findIndex((l) => l.classList.contains('cm-debug-line'));
    const rows = [...document.querySelectorAll('.dbg-vars tr')];
    const cell = (r) => r.querySelector('th bdi').textContent + '=' + r.querySelector('td').textContent;
    const tag = (r) => { const t = r.querySelector('th small')?.textContent; return t === 'معطى' ? '*' : t ? '^' : ''; };
    return { line: at + 1, vars: rows.map((r) => tag(r) + cell(r)).join(' '), changed: rows.filter((r) => r.classList.contains('changed')).map((r) => r.querySelector('th bdi').textContent).join(' '),
      fn: document.querySelector('.dbg-fn')?.textContent ?? '', out: [...document.querySelectorAll('.dbg-lines .ol')].map((l) => l.textContent).join('\\\\n') };
  })()`);
  const shot = async (name) => {
    if (!process.env.DEBUG_SHOTS) return;
    await sleep(400);
    const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    writeFileSync(fileURLToPath(new URL('../../قرارات/لقطات-المحرر-6/debug-' + name + '.png', import.meta.url)), Buffer.from(r.data, 'base64'));
  };

  const SRC = L('ليكن مج = 0', 'عرّف مربع س', '    ليكن ن = س * س', '    أرجع ن', 'لكل ع من 1 إلى 3', '    مج = مج + مربع ع', 'اطبع "المجموع:" و مج');

  // ───── بلا جلسة: ولا إشي ─────
  await open();
  check('the setting exists and is on by default', (await ev('window.__app.settings.state.debugger')) === true);
  await load(SRC); await typeKey('x'); await press('Backspace', 8); await F10(); await F8(); await sleep(500);
  check('idle: no worker, no bar, no panel, no gutter, no highlight', (await workers()).length === 0 && !(await has('.dbg-bar')) && !(await has('#debug')) && !(await has('.cm-bp-gutter')) && !(await has('.cm-debug-line')));
  check('idle: step commands are disabled', await ev(`['debug.step', 'debug.back', 'debug.continue', 'debug.stop'].every((id) => !window.__app.registry.commands.enabled(id)) && window.__app.registry.commands.enabled('debug.start')`));

  // ───── كل خطوة ─────
  await click('#btn-debug');
  await until(`(document.querySelector('.dbg-count')?.textContent ?? '').includes(' من ')`);
  eq('the button starts a session', await count(), 'خطوة 1 من 13');
  check('one worker, already terminated after the log arrived', JSON.stringify(await workers()) === '[true]', JSON.stringify(await workers()));
  check('the panel covers the output', await ev(`document.getElementById('out-body').hidden && !!document.getElementById('debug')`));
  const IN = 'داخل «مربع»';
  const WANT = [
    // line, vars, changed, fn, out
    [1, '', '', '', ''],
    [5, 'مج=0', 'مج', '', ''],
    [6, 'مج=0 ع=1', 'ع', '', ''],
    [3, '*س=1 ^مج=0', 'س', IN, ''],
    [4, '*س=1 ن=1 ^مج=0', 'ن', IN, ''],
    [6, 'مج=1 ع=2', 'مج ع', '', ''],
    [3, '*س=2 ^مج=1', 'س مج', IN, ''],
    [4, '*س=2 ن=4 ^مج=1', 'ن', IN, ''],
    [6, 'مج=5 ع=3', 'مج ع', '', ''],
    [3, '*س=3 ^مج=5', 'س مج', IN, ''],
    [4, '*س=3 ن=9 ^مج=5', 'ن', IN, ''],
    [7, 'مج=14', 'مج', '', ''],
    [0, 'مج=14', '', '', 'المجموع: 14'],
  ].map(([line, vars, changed, fn, out]) => ({ line, vars, changed, fn, out }));
  for (let i = 0; i < WANT.length; i++) {
    if (i) await F10();
    eq(`step ${i + 1}: line, variables, changed ones, function, output`, await state(), WANT[i]);
  }
  eq('last step: counter', await count(), 'خطوة 13 من 13');
  check('the finished step highlights no line', !(await has('.cm-debug-line')));
  check('last step: says it finished, step and continue disabled', (await note()).includes('انتهى') && (await ev(`document.querySelector('.dbg-step').disabled && document.querySelector('.dbg-continue').disabled && !document.querySelector('.dbg-back').disabled`)));
  await F10();
  eq('F10 at the end stays there', await count(), 'خطوة 13 من 13');

  // ───── رجوع ─────
  for (let i = WANT.length - 2; i >= 7; i--) { await BACK(); eq(`back to step ${i + 1}`, await state(), WANT[i]); }
  await click('.dbg-back');
  eq('the back button', await count(), 'خطوة 7 من 13');
  const looks = await ev(`(() => { const l = document.querySelector('#editor .cm-debug-line'), s = getComputedStyle(l); const other = getComputedStyle(l.nextElementSibling); return [s.backgroundColor !== other.backgroundColor, s.boxShadow !== 'none']; })()`);
  eq('the next line is really painted (background and edge bar)', looks, [true, true]);
  await click('.dbg-step');
  eq('the step button', await count(), 'خطوة 8 من 13');
  for (let i = 0; i < 12; i++) await BACK();
  eq('back stops at the first step', await count(), 'خطوة 1 من 13');
  check('the document text never changes', (await ev('__editor.state.doc.toString()')) === SRC);

  // ───── نقطة توقف ومتابعة ─────
  await ev(`window.__editor.dispatch({ selection: { anchor: 0 } })`);
  await clickAt(await gutterX('.cm-lineNumbers'), await lineY(4));
  const dots = () => ev(`[...document.querySelectorAll('#editor .cm-bp-gutter .cm-gutterElement')].filter((e) => e.style.visibility !== 'hidden').flatMap((e) => [...e.querySelectorAll('.cm-bp')]).map((e) => Math.round(e.getBoundingClientRect().top + e.getBoundingClientRect().height / 2))`);
  check('clicking the line number selects the line, no breakpoint', (await ev(`!__editor.state.selection.main.empty`)) && (await dots()).length === 0);
  await clickAt(await gutterX('.cm-bp-gutter'), await lineY(4));
  const d1 = await dots();
  check('a click in the narrow gutter puts a breakpoint on that line', d1.length === 1 && Math.abs(d1[0] - (await lineY(4))) < 6, JSON.stringify([d1, await lineY(4)]));
  await F8(); eq('continue: first hit', [await count(), (await state()).line], ['خطوة 5 من 13', 4]);
  await F8(); eq('continue: second hit', await count(), 'خطوة 8 من 13');
  await click('.dbg-continue'); eq('continue button: third hit', await count(), 'خطوة 11 من 13');
  await F8(); eq('continue past the last hit goes to the end', await count(), 'خطوة 13 من 13');
  await shotSetup();
  // ───── إيقاف ─────
  await ESC();
  check('Esc ends the session: no bar, panel or highlight, output back', !(await has('.dbg-bar')) && !(await has('#debug')) && !(await has('.cm-debug-line')) && (await ev(`!document.getElementById('out-body').hidden && !document.documentElement.dataset.debugging`)));
  check('the breakpoint gutter stays while there are points', (await dots()).length === 1);
  await F10(); await sleep(100);
  check('after stop F10 does nothing', !(await has('.dbg-bar')) && (await workers()).length === 1);
  await clickAt(await gutterX('.cm-bp-gutter'), await lineY(4));
  check('removing the last point removes the gutter', !(await has('.cm-bp-gutter')));
  await start(); await click('.dbg-stop');
  check('the stop button, and no gutter left without points', !(await has('.dbg-bar')) && !(await has('.cm-bp-gutter')));
  await ev(`(() => { const v = window.__editor; v.dispatch({ selection: { anchor: v.state.doc.line(6).from } }); window.__app.registry.commands.run('debug.point'); })()`);
  await start(); await F8();
  eq('a breakpoint set by the command (keyboard)', await count(), 'خطوة 3 من 13');
  await ev(`window.__app.registry.commands.run('debug.point')`); await ESC();

  // ───── التعديل بينهي الجلسة ─────
  await start(); await F10();
  await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length } }); })()`);
  await typeKey(' '); await sleep(100);
  check('typing ends the session', !(await has('.dbg-bar')) && !(await has('.cm-debug-line')) && (await ev(`!document.getElementById('out-body').hidden`)));
  eq('the typed character is in the document', await ev('__editor.state.doc.toString()'), SRC + ' ');

  // ───── تبديل اللسان، التشغيل، الدليل ─────
  await start();
  await ev(`window.__app.tabs.open({ name: 'تاني.nahj', text: 'ليكن تاني = 2' })`); await sleep(150);
  check('switching tabs ends the session', !(await has('.dbg-bar')) && !(await has('.cm-debug-line')));
  await ev(`window.__app.tabs.step(-1)`); await sleep(150);
  check('back on the first tab: no highlight and no leftovers', !(await has('.cm-debug-line')) && !(await has('.cm-bp-gutter')));
  await start();
  await ev(`window.__app.registry.commands.run('run')`); await sleep(300);
  check('running the program ends the session and shows its output', !(await has('.dbg-bar')) && (await ev(`!document.getElementById('out-body').hidden && document.getElementById('out').textContent.includes('14')`)));
  await start();
  await ev(`window.__app.registry.commands.run('guide')`); await sleep(150);
  check('opening the guide ends the session', !(await has('.dbg-bar')) && (await ev(`!document.getElementById('guide').hidden`)));
  await start();
  check('and tracing closes the guide', (await has('.dbg-bar')) && (await ev(`document.getElementById('guide').hidden`)));
  await ESC();

  // ───── خطأ وقت التشغيل ─────
  await load(L('ليكن س = 10', 'ليكن ص = 0', 'اطبع "قبل"', 'اطبع س / ص', 'اطبع "بعد"'));
  await start(); await F8();
  eq('runtime error: the last step is the failing line', [await count(), (await state()).line, (await state()).out], ['خطوة 4 من 4', 4, 'قبل']);
  check('runtime error: message and error highlight', (await note()).includes('السطر 4') && (await note()).includes('صفر') && (await has('.cm-debug-line.cm-debug-error')), await note());
  await BACK();
  check('one step back: no error shown', (await note()) === '' && !(await has('.cm-debug-error')), await note());
  await ESC();

  // ───── المرفوض ─────
  const refused = async (name, src, part) => {
    await load(src); await start();
    await until(`!!document.querySelector('.dbg-note:not([hidden])')`);
    const n = await note();
    check(`not traced: ${name}, with a message`, n.includes(part) && !(await has('.cm-debug-line')) && (await ev(`!window.__app.registry.commands.enabled('debug.step')`)), n);
    await ESC();
    check(`${name}: Esc closes the message`, !(await has('.dbg-bar')));
  };
  await refused('input', 'ليكن اسم = اسأل "اسمك؟"\nاطبع اسم', 'اسأل');
  await refused('file module', 'استخدم ملفات\nليكن س = 1', 'ملفات');
  await refused('errors', 'ليكن س = ', 'أخطاء');

  // ───── حلقة ما بتخلص ─────
  await load('ليكن س = 0\nطالما صح\n    س = س + 1'); await start();
  eq('endless loop: cut at the step limit', await count(), 'خطوة 1 من 2000');
  check('endless loop: the cut is said plainly', (await note()).includes('السجل غير كامل'), await note());
  await F8();
  check('endless loop: the last step says the log ends here', (await note()).includes('هذا آخره') && (await state()).vars === 'س=1997', JSON.stringify([await note(), await state()]));
  await ESC();
  await load('استخدم رياضيات\nليكن س = مضروب 400000'); await start(); // حساب طويل بلا ولا سطر بينطبع
  await until(`!!document.querySelector('.dbg-note:not([hidden])')`);
  check('a silent endless loop is stopped from outside', (await workers()).every(Boolean) && (await count()) !== 'جارٍ التحضير…', JSON.stringify([await count(), await note()]));
  await ESC();

  /** نقطة (أو شيلها) على السطر n بالأمر: بتشتغل حتى لو لسا ما في هامش */
  const point = (n) => ev(`(() => { const v = window.__editor; v.dispatch({ selection: { anchor: v.state.doc.line(${n}).from } }); window.__app.registry.commands.run('debug.point'); })()`);
  // ───── «وإلا إذا»، أمر على أكثر من سطر، أكثر من أمر بالسطر ─────
  const painted = () => ev(`[...document.querySelectorAll('#editor .cm-content .cm-line')].flatMap((l, i) => l.classList.contains('cm-debug-line') ? [i + 1] : [])`);
  await load(L('ليكن س = 3', 'إذا س أكبر من 5', '    اطبع "أ"', 'وإلا إذا (س أكبر من', '        1)', '    اطبع "ب". اطبع "ج"', 'وإلا', '    اطبع "د"'));
  await start(); await F10(); await F10();
  eq('else-if: a step on the condition, both its lines painted', [await count(), await painted()], ['خطوة 3 من 5', [4, 5]]);
  await F10();
  eq('two statements on a line: one step', [await count(), await painted()], ['خطوة 4 من 5', [6]]);
  await F10();
  eq('and the output of the unchanged program', (await state()).out, 'ب\\nج');
  await ESC();
  // نقطة على سطر مكمّل: متابعة بتوقف على أمره
  await point(5);
  await start(); await F8();
  eq('a breakpoint on a continuation line stops at its statement', [await count(), await painted()], ['خطوة 3 من 5', [4, 5]]);
  await point(5); await ESC();

  // ───── دالة «عدّل» ─────
  await load(L('ليكن أ = قائمة 1', 'عدّل ضف ق', '    أضف 9 إلى ق', '    اطبع ق', 'ضف أ'));
  await start(); await F10(); await F10(); await F10();
  const live = await ev(`[...document.querySelectorAll('.dbg-vars tr')].map((r) => [r.querySelector('th bdi').textContent, r.querySelector('th small')?.textContent ?? '', [...r.querySelectorAll('td bdi')].map((b) => b.textContent).join(' | '), r.classList.contains('changed')])`);
  eq('inside a modifying function: the outer variable is live, with what the program still reads', live, [['ق', 'معطى', '[1، 9]', true], ['أ', 'تُعدَّل', '[1، 9] | [1]', true]]);
  await shot('modify-1280');
  await ESC();

  // ───── نقاط التوقف بعد إعادة التحميل ─────
  const dotLines = () => ev(`(() => { const tops = [...document.querySelectorAll('#editor .cm-bp-gutter .cm-gutterElement')].filter((e) => e.style.visibility !== 'hidden').flatMap((e) => [...e.querySelectorAll('.cm-bp')]).map((d) => { const r = d.getBoundingClientRect(); return r.top + r.height / 2; });
    const lines = [...document.querySelectorAll('#editor .cm-content .cm-line')].map((l) => l.getBoundingClientRect());
    return tops.map((y) => lines.findIndex((r) => y >= r.top && y < r.bottom) + 1).sort((a, b) => a - b); })()`);
  const saved = () => ev(`JSON.parse(localStorage.getItem('nahj.bp') || '{}')`);
  const reload = async () => {
    await ev('window.__app.flush()');
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?t=${Date.now()}` });
    await sleep(300);
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('document.fonts.ready.then(() => true)'); await sleep(200);
  };
  await ev(`localStorage.removeItem('nahj.bp'); window.__app.tabs.open({ name: 'نقاط.nahj', text: ${JSON.stringify(SRC)} })`); await sleep(200);
  await point(4); await point(6); await sleep(100);
  eq('two breakpoints saved with the file name and the line text', (await saved())['نقاط.nahj'], [[4, 'أرجع ن'], [6, 'مج = مج + مربع ع']]);
  await reload();
  eq('after a reload they are back, with no session', [await dotLines(), await has('.dbg-bar'), await has('.cm-debug-line'), (await workers()).length], [[4, 6], false, false, 0]);
  await start(); await F8();
  const hit1 = (await state()).line;
  await F8();
  eq('and continue stops at them, in the order the program runs', [hit1, (await state()).line], [6, 4]);
  await ESC();
  await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(1).to } }); })()`);
  await press('Enter', 13); await sleep(500);
  eq('a new line above moves them', await dotLines(), [5, 7]);
  eq('and the saved lines follow', (await saved())['نقاط.nahj'].map((x) => x[0]), [5, 7]);
  await reload();
  eq('moved points after a reload', await dotLines(), [5, 7]);

  // لسان بلا اسم: نقاطه إله، ولسان جديد ما بياخدها
  await ev(`window.__app.registry.commands.run('file.new')`); await sleep(150);
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: ${JSON.stringify('ليكن أ = 1\nاطبع أ')} } })`); await sleep(100);
  await point(2); await sleep(100);
  const keys = Object.keys(await saved());
  check('an unnamed tab is saved by its own id', keys.length === 2 && keys.some((k) => k.startsWith('tab:')), JSON.stringify(keys));
  eq('only its own point shows', await dotLines(), [2]);
  await reload();
  eq('unnamed tab after a reload', await dotLines(), [2]);
  await ev(`window.__app.tabs.step(-1)`); await sleep(200);
  eq('the other tab has its own points', await dotLines(), [5, 7]);
  await ev(`window.__app.tabs.open({ name: window.__app.tabs.freshName(), text: ${JSON.stringify('ليكن أ = 1\nاطبع أ')} })`); await sleep(200);
  check('a new unnamed tab starts with none', !(await has('.cm-bp-gutter')));

  // ملف تاني فوق نفس اللسان، والملف الأول من جديد (بسطر زيادة من برّا)
  await load('ليكن غير = 1\nاطبع غير'); await sleep(200);
  check('another file loaded in the tab: no points carried over', !(await has('.cm-bp-gutter')));
  await ev(`window.__app.loadText(${JSON.stringify('-- سطرين\n-- زيادة\n' + '\n' + SRC)}, 'نقاط.nahj', null)`); await sleep(300);
  eq('the file opened again, changed outside: points found by their line text', await dotLines(), [7, 9]);

  // الإعداد بيخفيها وبيرجّعها، وشيلها كلها بيمسح المحفوظ
  await ev(`window.__app.settings.set({ debugger: false })`); await sleep(100);
  check('setting off: no gutter', !(await has('.cm-bp-gutter')));
  await ev(`window.__app.settings.set({ debugger: true })`); await sleep(200);
  eq('setting on again: the points are back', await dotLines(), [7, 9]);
  await point(7); await point(9); await sleep(100);
  check('all points removed: no gutter, nothing saved for the file', !(await has('.cm-bp-gutter')) && !('نقاط.nahj' in (await saved())), JSON.stringify(await saved()));

  // ───── السيناريو القصير (نفسه بيشغّله tauri-check على التطبيق) ─────
  await open();
  await debugScenario(ev, check, sleep);

  // ───── الإعداد ─────
  await ev(`window.__app.settings.set({ debugger: false })`); await sleep(100);
  check('setting off: button and menu item hidden, command disabled', await ev(`getComputedStyle(document.getElementById('btn-debug')).display === 'none' && getComputedStyle(document.getElementById('mi-debug')).display === 'none' && !window.__app.registry.commands.enabled('debug.start')`));
  await ev(`window.__app.settings.set({ debugger: true })`); await sleep(100);

  // ───── 400 بكسل وداكن ─────
  await ev(`window.__app.settings.set({ theme: 'dark' })`);
  await size(400, 800); await sleep(300);
  await load(SRC);
  await click('#btn-gear'); await sleep(150);
  check('400 px: the button is in the gear menu', await ev(`getComputedStyle(document.getElementById('btn-debug')).display === 'none' && document.getElementById('mi-debug').getBoundingClientRect().height > 0`));
  await click('#mi-debug');
  await until(`(document.querySelector('.dbg-count')?.textContent ?? '').includes(' من ')`);
  await clickAt(await gutterX('.cm-bp-gutter'), await lineY(4));
  await F8(); await F8();
  const narrow = await ev(`(() => { const box = (s) => document.querySelector(s).getBoundingClientRect(); const b = box('.dbg-bar'), p = box('#debug'), last = box('.dbg-stop');
    return { page: document.documentElement.scrollWidth, bar: Math.round(b.height), panel: Math.round(p.height), stopIn: last.left >= 0 && last.right <= 400, rows: [...document.querySelectorAll('.dbg-vars tr')].filter((r) => r.getBoundingClientRect().bottom <= p.bottom).length }; })()`);
  check('400 px: no sideways growth, all buttons on screen, variables visible', narrow.page <= 400 && narrow.stopIn && narrow.panel >= 200 && narrow.rows === 3, JSON.stringify(narrow));
  await shot('dark-400');
  await ESC();

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));

  /** لقطة العرض العريض الفاتح: وسط الحلقة، جوّا الدالة */
  async function shotSetup() {
    if (!process.env.DEBUG_SHOTS) return;
    await ev(`window.__app.settings.set({ theme: 'light' })`);
    for (let i = 0; i < 5; i++) await BACK();
    await shot('light-1280');
    for (let i = 0; i < 5; i++) await F10();
    await shot('light-1280-end');
    await ev(`window.__app.settings.set({ theme: 'auto' })`);
  }
} catch (e) {
  check('the suite ran to the end', false, String(e.stack || e));
} finally {
  clearTimeout(killer);
  await chrome.close();
  server.kill();
}
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
