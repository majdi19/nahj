// «قيم حيّة» بكروم headless على dist/ وبضغطات مفاتيح حقيقية: مطفية بالعادي، القيم جنب الأسطر، شو ما بينشغّل، حلقة ما بتخلص
// وطباعة بلا توقف ما بتعلّق المحرر، الكتابة بتلغي فورًا، القيم خلال 250 م.ث من آخر حرف، المؤشر ما بيتزحزح، والإطفاء بيشيل كل إشي.
// تشغيل: node scripts/live-values-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        LIVE_SHOTS=1 بيحفظ اللقطتين بـقرارات/لقطات-المحرر-6/
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const L = (...l) => l.join('\n');

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 240000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  // كل عامل بينعمل بالصفحة، ومتى انبعتله ومتى انقتل
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__workers = []; const W = window.Worker; window.Worker = class extends W {
    constructor(u, o) { super(u, o); this.rec = { url: String(u), dead: 0, sent: 0 }; window.__workers.push(this.rec); }
    postMessage(m) { this.rec.sent = performance.now(); super.postMessage(m); }
    terminate() { this.rec.dead = performance.now(); super.terminate(); } };` });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = (width, height) => c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await size(1280, 800);
  const open = async (query = '') => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first${query}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
  };
  const until = async (expr, ms = 4000) => { let v; for (let t = 0; t <= ms; t += 25) { v = await ev(expr); if (v) return v; await sleep(25); } return v; };
  const load = (src) => ev(`(() => { window.__app.loadText(${JSON.stringify(src)}, 'قيم.nahj', null); window.__editor.focus(); })()`);
  const doc = () => ev('__editor.state.doc.toString()');
  const goEnd = (n) => ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(${n}).to } }); })()`);
  const press = async (key, vk) => {
    const e = { key, code: key, windowsVirtualKeyCode: vk };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
  };
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  /** النص اللي جنب السطر بلا علامات العزل */
  const BARE = `((t) => t.replace(/[\\u2066-\\u2069]/g, ''))`;
  /** { رقم السطر: النص اللي جنبه } */
  const shown = () => ev(`Object.fromEntries([...document.querySelectorAll('#editor .cm-content .cm-line')].flatMap((l, i) =>
    l.dataset.live ? [[i + 1, ${BARE}(l.dataset.live)]] : []))`);
  const VALUES = `document.querySelectorAll('#editor .cm-line.cm-live').length`;
  const showsText = (text) => `[...document.querySelectorAll('#editor .cm-line.cm-live')].some((l) => ${BARE}(l.dataset.live) === ${JSON.stringify(text)})`;
  const count = () => ev(`document.querySelectorAll('.cm-line.cm-live').length`);
  const noteText = () => ev(`(() => { const n = document.getElementById('lv-note'); return n && !n.hidden ? n.textContent : ''; })()`);
  const liveWorkers = () => ev(`__workers.filter((w) => w.url.includes('live-worker')).length`);
  const setOn = (v) => ev(`window.__app.settings.set({ liveValues: ${v} })`);
  /** مربّعات ::after (ما بتنقاس من الصفحة: من بروتوكول المتصفح) ومربّع نص كل سطر */
  const boxes = async () => {
    const { root } = await c.send('DOM.getDocument', { depth: -1 });
    const { nodeIds } = await c.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: '#editor .cm-line.cm-live' });
    const texts = await ev(`[...document.querySelectorAll('#editor .cm-line.cm-live')].map((l) => { const r = document.createRange(); r.selectNodeContents(l); const b = r.getBoundingClientRect(); return { left: b.left, right: b.right }; })`);
    const out = [];
    for (const [i, nodeId] of nodeIds.entries()) {
      const { node } = await c.send('DOM.describeNode', { nodeId });
      const after = node.pseudoElements?.find((p) => p.pseudoType === 'after');
      if (!after) continue;
      const q = (await c.send('DOM.getBoxModel', { backendNodeId: after.backendNodeId })).model.border;
      out.push({ left: Math.min(q[0], q[6]), right: Math.max(q[2], q[4]), top: q[1], bottom: q[5], text: texts[i] });
    }
    return out;
  };

  const SRC = L('ليكن السعر = 25', 'ليكن العدد = 4', 'ليكن المجموع = السعر * العدد', 'اطبع "المجموع:" و المجموع', 'ليكن مج = 0',
    'لكل س من 1 إلى 10', '    مج = مج + س', 'ليكن فواكه = قائمة "تفاح" و "موز"', 'اطبع -3');
  const WANT = { 1: '= 25', 2: '= 4', 3: '= 100', 4: '← المجموع: 100', 5: '= 0', 6: 'س = 10 ×10', 7: '= 55 ×10', 8: '= ["تفاح"، "موز"]', 9: '← -3' };

  // ───── مطفية بالعادي ─────
  await open();
  check('the setting exists and is off by default', (await ev('window.__app.settings.state.liveValues')) === false);
  await load(SRC); await goEnd(1); await typeKey('0'); await press('Backspace', 8); await sleep(700);
  check('off: no live worker is created and nothing is shown', (await liveWorkers()) === 0 && (await count()) === 0 && (await noteText()) === '');
  check('the command is registered', await ev(`!!window.__app.registry.commands.get('values.toggle')`));

  /** مواضع المؤشر (كل موضع ومن الجهتين) ومربّعات الأسطر: لازم تضل هي هي لما تبان القيم */
  const geometry = () => ev(`new Promise((res) => requestAnimationFrame(() => requestAnimationFrame(() => { const v = window.__editor; const out = [];
    for (let n = 1; n <= v.state.doc.lines; n++) { const l = v.state.doc.line(n), el = v.contentDOM.querySelectorAll('.cm-line')[n - 1].getBoundingClientRect();
      out.push([n, 'box', Math.round(el.top), Math.round(el.height)]);
      for (let p = l.from; p <= l.to; p++) for (const side of [-1, 1]) { const r = v.coordsAtPos(p, side); out.push([n, p - l.from + ':' + side, r && Math.round(r.left), r && Math.round(r.top)]); } }
    res(out); })))`);
  /** المؤشر المرسوم بآخر السطر: بمفتاح End حقيقي، وبتحديد مباشر */
  const cursorAt = async (n) => {
    const rect = `new Promise((res) => setTimeout(() => { const r = window.__editor.dom.querySelector('.cm-cursor-primary')?.getBoundingClientRect(); res(r ? [Math.round(r.left), Math.round(r.top)] : null); }, 60))`;
    await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(${n}).from } }); })()`);
    await press('End', 35);
    const byKey = await ev(rect);
    await ev(`(() => { const v = window.__editor; v.dispatch({ selection: { anchor: v.state.doc.line(${n}).to } }); })()`);
    return [byKey, await ev(rect)];
  };
  const cursors = async () => { const out = []; for (let n = 1; n <= 9; n++) out.push(await cursorAt(n)); return out; };
  const cursorsOff = await cursors();
  await ev(`window.__editor.dispatch({ selection: { anchor: 0 } })`);
  const geoOff = await geometry();

  // ───── شغّالة ─────
  await setOn(true);
  await until(`${VALUES} === 9`);
  const got = await shown();
  check('on: values beside assignments, print lines and the loop', JSON.stringify(got) === JSON.stringify(WANT), JSON.stringify(got));
  check('the document text is unchanged', (await doc()) === SRC);
  check('no note for a normal program', (await noteText()) === '');
  const geoOn = await geometry();
  const moved = geoOn.flatMap((g, i) => (JSON.stringify(g) === JSON.stringify(geoOff[i]) ? [] : [[g, geoOff[i]]]));
  check('caret positions and line boxes are the same with values shown', moved.length === 0 && geoOn.length === geoOff.length, JSON.stringify(moved.slice(0, 4)));
  const cursorsOn = await cursors();
  check('the drawn caret at each line end does not move', JSON.stringify(cursorsOn) === JSON.stringify(cursorsOff), JSON.stringify(cursorsOn) + ' vs ' + JSON.stringify(cursorsOff));
  const after = await boxes();
  check('each value sits after its line (left of it in right-to-left)', after.length === 9 && after.every((b) => b.right <= b.text.left + 1 && b.right - b.left > 10), JSON.stringify(after.slice(0, 3)));
  // نقرة على القيمة: المؤشر بآخر سطرها
  const hit = after[2];
  for (const type of ['mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, x: (hit.left + hit.right) / 2, y: (hit.top + hit.bottom) / 2, button: 'left', clickCount: 1 });
  await sleep(80);
  const offEnd = await ev('__editor.state.selection.main.head - __editor.state.doc.line(3).to');
  check('clicking a value puts the caret at the end of its line', offEnd === 0 && (await ev('__editor.state.selection.main.empty')), String(offEnd));
  const copied = await ev(`(() => { const v = window.__editor; v.dispatch({ selection: { anchor: 0, head: v.state.doc.length } }); const dt = new DataTransfer();
    v.contentDOM.dispatchEvent(new ClipboardEvent('copy', { clipboardData: dt, bubbles: true, cancelable: true })); return dt.getData('text/plain'); })()`);
  check('copying the whole file does not copy the values', copied === SRC, JSON.stringify(copied.slice(0, 80)));

  // ───── من آخر حرف للقيمة ─────
  await ev(`(() => { window.__lat = { key: 0, shown: 0, want: '' };
    addEventListener('keydown', () => { __lat.key = performance.now(); __lat.shown = 0; }, true);
    new MutationObserver(() => { if (!__lat.shown && [...document.querySelectorAll('#editor .cm-line.cm-live')].some((l) => ${BARE}(l.dataset.live) === __lat.want)) __lat.shown = performance.now(); })
      .observe(document.getElementById('editor'), { subtree: true, childList: true, characterData: true, attributes: true }); })()`);
  await load('ليكن س = 1\nليكن ص = س * 2\nاطبع ص'); await goEnd(1);
  await until(`${VALUES} === 3`);
  const times = [];
  let want = '1', staleSeen = false;
  for (let i = 0; i < 10; i++) {
    const erase = want.length > 4;
    want = erase ? want.slice(0, -1) : want + String((i % 9) + 1);
    await ev(`__lat.want = ${JSON.stringify('= ' + want)}`);
    if (erase) await press('Backspace', 8); else await typeKey(want.at(-1));
    if (i === 0) staleSeen = (await shown())[2] === '= 2';
    await until('__lat.shown > 0', 2000);
    times.push(await ev('Math.round(__lat.shown - __lat.key)'));
    await sleep(150);
  }
  const sorted = [...times].sort((a, b) => a - b);
  console.log(`latency from last key to values (ms): median ${sorted[5]}, max ${sorted[9]}  [${times.join(' ')}]`);
  check('values appear within 250 ms of the last key', sorted[0] > 0 && sorted[9] <= 250, times.join(' '));
  check('old values disappear as soon as the text changes', !staleSeen);
  const during = await ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: v.state.doc.length, insert: ' ' } }); return document.querySelectorAll('.cm-line.cm-live').length; })()`);
  check('the values are gone in the same update as the change', during === 0, String(during));

  // ───── ما بينشغّل ─────
  const refused = async (name, src, part) => {
    await load('اطبع 1');
    await until(`${VALUES} === 1`);
    await load(src);
    const n = await until(`(() => { const n = document.getElementById('lv-note'); return n && !n.hidden && n.textContent.includes(${JSON.stringify(part)}) ? n.textContent : ''; })()`);
    check(`not run: ${name}, with a quiet note`, !!n && (await count()) === 0, JSON.stringify([n, await noteText(), await count()]));
  };
  await refused('input', 'ليكن اسم = اسأل "اسمك؟"\nاطبع اسم', 'اسأل');
  await refused('file module', 'استخدم ملفات\nليكن س = 1', 'ملفات');
  await refused('file write without import', 'ليكن س = 1\nاكتب "x" في "a.txt"', 'اكتب');
  await refused('python', 'ليكن م = بايثون "math"\nاطبع 1', 'بايثون');
  await refused('another module', 'استخدم إحصاء\nاطبع 1', 'إحصاء');
  await load('ليكن س = '); await sleep(500);
  check('a program with errors shows no values', (await count()) === 0);
  await load('ليكن س = 1\nاطبع 1 / 0');
  await until(`${VALUES} === 1`);
  check('a run-time error: values before it, and a note with the line', (await shown())[1] === '= 1' && (await noteText()).includes('السطر 2'), JSON.stringify([await shown(), await noteText()]));

  // ───── حلقة ما بتخلص، وطباعة بلا توقف ─────
  // صامتة (ولا سطر جوّاها بنطبع عنده): بس المهلة بتوقفها
  const SILENT = 'ليكن س = 0\nطالما س يساوي 0\n    إذا صح\n        تابع\nليكن ص = 1';
  /** أطول فجوة بين نبضتين على خيط الواجهة خلال ms */
  const stall = (ms) => ev(`new Promise((res) => { let last = performance.now(), worst = 0; const t0 = last; const tick = () => { const n = performance.now(); worst = Math.max(worst, n - last); last = n; if (n - t0 < ${ms}) setTimeout(tick, 5); else res(Math.round(worst)); }; setTimeout(tick, 5); })`);
  const cutOff = async (name, src) => {
    await load(src);
    const gap = await stall(900);
    const note = await noteText();
    check(`${name}: the interface keeps ticking`, gap < 100, gap + ' ms');
    check(`${name}: cut off, no values, a note`, note.includes('وقتًا طويلًا') && (await count()) === 0, note);
  };
  await cutOff('silent endless loop', SILENT);
  await goEnd(5);
  const t0 = Date.now(); for (const ch of '2345') await typeKey(ch);
  check('endless loop: typing still works', (await doc()).endsWith('ص = 12345') && Date.now() - t0 < 1500, JSON.stringify((await doc()).slice(-12)));
  await sleep(700);
  // الكتابة وهو شغّال: العامل بينقتل مع الحرف نفسه
  await ev(`__workers.forEach((w) => { w.sent = 0; })`);
  await load(SILENT); await goEnd(5);
  await until(`__workers.some((w) => w.url.includes('live-worker') && w.sent > 0 && !w.dead)`, 2000);
  await typeKey('7');
  const cut = await ev(`(() => { const w = __workers.filter((x) => x.url.includes('live-worker') && x.sent > 0)[0]; return { ran: Math.round(w.dead - w.sent), after: Math.round(w.dead - __lat.key) }; })()`);
  check('typing cancels the running program at once', cut.after >= 0 && cut.after < 30 && cut.ran < 200, JSON.stringify(cut));
  await cutOff('endless loop that changes a variable', 'ليكن س = 0\nطالما صح\n    س = س + 1');
  await cutOff('print flood', 'طالما صح\n    اطبع "صفحة طويلة من النص المكرر كثيرًا"');
  await load(SRC);
  await until(`${VALUES} === 9`);
  check('after all that a normal program shows its values again', JSON.stringify(await shown()) === JSON.stringify(WANT), JSON.stringify(await shown()));
  await load('ليكن مج = 0\nلكل س من 1 إلى 20000\n    مج = مج + س');
  await until(showsText('= 200010000 ×20000'));
  check('a long but finite loop still shows its last value and count', (await shown())[3] === '= 200010000 ×20000', JSON.stringify([await shown(), await noteText()]));

  // ───── ملف كبير ─────
  await load(Array.from({ length: 2100 }, (_, i) => `ليكن ق${i} = ${i}`).join('\n')); await sleep(500);
  check('a very large file is not run', (await count()) === 0 && (await noteText()).includes('الملف كبير'), await noteText());

  // ───── ألسنة، وإطفاء ─────
  await load('ليكن أول = 1');
  await until(`${VALUES} === 1`);
  await ev(`window.__app.tabs.open({ name: 'تاني.nahj', text: 'ليكن تاني = 2' })`);
  await until(showsText('= 2'));
  check('another tab gets its own values', (await shown())[1] === '= 2', JSON.stringify(await shown()));
  await ev(`window.__app.registry.commands.run('values.toggle')`);
  await sleep(100);
  check('toggle off (command) removes values and note and stops the worker', (await count()) === 0 && (await noteText()) === '' && (await ev(`__workers.filter((w) => w.url.includes('live-worker')).every((w) => w.dead > 0)`)));
  await ev(`window.__app.tabs.step(-1)`); await sleep(100);
  check('a tab visited before shows no old values after turning off', (await count()) === 0);
  const before = await liveWorkers();
  await goEnd(1); await typeKey('5'); await sleep(500);
  check('off again: typing creates no worker', (await liveWorkers()) === before && (await count()) === 0);

  // ───── من الرابط، واللقطتين ─────
  await open('&liveValues=on&theme=light');
  const DEMO = L('-- جرّب غيّر الأرقام', 'ليكن السعر = 25', 'ليكن العدد = 4', 'ليكن المجموع = السعر * العدد', 'اطبع "المجموع:" و المجموع', 'ليكن مج = 0',
    'لكل س من 1 إلى 10', '    مج = مج + س', 'ليكن فواكه = قائمة "تفاح" و "موز"', 'أضف "تين" إلى فواكه');
  await load(DEMO);
  await until(`${VALUES} === 9`);
  check('the URL flag turns it on', (await count()) === 9, String(await count()));
  const shot = async (name) => {
    if (!process.env.LIVE_SHOTS) return;
    await sleep(400);
    const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    writeFileSync(fileURLToPath(new URL('../../قرارات/لقطات-المحرر-6/live-values-' + name + '.png', import.meta.url)), Buffer.from(r.data, 'base64'));
  };
  await shot('light-1280');
  await ev(`window.__app.settings.set({ theme: 'dark' })`);
  await size(400, 800); await sleep(300);
  await load(DEMO);
  await until(`${VALUES} === 9`);
  const pane = await ev(`(() => { const s = window.__editor.scrollDOM.getBoundingClientRect(); return { left: s.left, right: s.right, page: document.documentElement.scrollWidth }; })()`);
  const seen = (await boxes()).filter((r) => Math.min(r.right, pane.right) - Math.max(r.left, pane.left) > 30).length;
  check('400 px wide: values are visible and the page does not grow sideways', seen >= 6 && pane.page <= 400, JSON.stringify([seen, pane]));
  await shot('dark-400');

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
} catch (e) {
  check('the suite ran to the end', false, String(e.stack || e));
} finally {
  clearTimeout(killer);
  await chrome.close();
  server.kill();
}
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
