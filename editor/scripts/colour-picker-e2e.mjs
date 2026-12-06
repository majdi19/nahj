// مربعات الألوان ومنتقيها (src/colour-picker.js) بكروم headless على dist/، بأحداث فأرة ومفاتيح ولمس حقيقية:
// المربعات، الكبس، المعاينة الحيّة، الإلغاء، خطوة تراجع وحدة، لوحة المفاتيح، المؤشر (نفسه مع المربعات وبلاها)، و360px باللمس.
// تشغيل: node scripts/colour-picker-e2e.mjs   (COLOUR_SHOTS=مجلد بيحفظ اللقطات)
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const SHOTS = process.env.COLOUR_SHOTS;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const j = JSON.stringify;

const PROGRAM = [
  'استخدم لوحة',
  '-- التعليق ما له مربع: "#ff0000" وأحمر',
  'ليكن خلفية = "#ffd166"',
  'ليكن قلم = ذهبي',
  'ليكن ظل = لون "#1a2b3c"',
  'ليكن مزج = مزيج 30 مع 136 على 229',
  'قل "@دائرة 100 100 20 #ff8800"',
  'قل قلم و كحلي',
].join('\n');

const server = await startServer(), PORT = server.port;
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 240000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const until = async (expr, ms = 5000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const size = async (width, height, phone = false) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: phone, screenWidth: width, screenHeight: height });
    await c.send('Emulation.setTouchEmulationEnabled', { enabled: phone, ...(phone ? { maxTouchPoints: 5 } : {}) });
    await sleep(300);
  };
  const open = async (query = '') => {
    await ev('localStorage.clear(); sessionStorage.clear()').catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&pairs=off&suggest=off&hint=off${query}&t=${Date.now()}` });
    await sleep(400);
    await until('!!window.__lang', 20000);
    await ev('window.__app.cons.stop(); document.fonts.ready.then(() => true)');
    await sleep(250);
    await ev('window.__app.cons.clearSheet()');
  };
  const load = async (text) => {
    await ev(`(() => { const v = window.__editor; window.__app.loadText(${j(text)}, 'ألوان.nahj', null); v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length } }); })()`);
    await sleep(500);
  };
  const doc = () => ev('window.__editor.state.doc.toString()');
  const line = (n) => ev(`window.__editor.state.doc.line(${n}).text`);
  const head = () => ev('window.__editor.state.selection.main.head');
  const VK = { Escape: 27, Enter: 13, Tab: 9, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Home: 36, End: 35 };
  const key = async (k, mods = 0) => {
    const e = { key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k] ?? k.toUpperCase().charCodeAt(0), modifiers: mods };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    if (k === 'Enter' && !mods) await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(60);
  };
  const typeText = async (t) => { for (const ch of t) { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); await sleep(30); } };
  const CTRL = 2, ALT = 1;
  const undoKey = async () => { await key('z', CTRL); await sleep(150); };
  let lastClick = 0;
  const click = async (x, y) => {
    await sleep(Math.max(0, 450 - (Date.now() - lastClick)));
    await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
    await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
    lastClick = Date.now();
    await sleep(120);
  };
  const tap = async (x, y) => {
    await c.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await c.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await sleep(350);
  };
  const shot = async (name) => { if (SHOTS) { const s = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(s.data, 'base64')); } };

  /** نقطة وسط المربع رقم i (الحاشية على جهة بداية الحرف) */
  const swatchPoint = (i) => ev(`(() => { const n = document.querySelectorAll('#editor .cm-swatch')[${i}], r = n.getBoundingClientRect(), s = getComputedStyle(n), pad = parseFloat(s.paddingInlineStart);
    return { x: s.direction === 'ltr' ? r.left + pad / 2 : r.right - pad / 2, y: r.top + r.height / 2 }; })()`);
  const swatchList = () => ev(`[...document.querySelectorAll('#editor .cm-swatch')].map((n) => [n.closest('.cm-line').textContent.slice(0, 40), n.dataset.sw, n.dataset.kind])`);
  const picker = () => ev(`(() => { const b = document.querySelector('.cpick'); if (!b) return null; const r = b.getBoundingClientRect();
    return { hex: b.querySelector('.cp-hex').value, sheet: b.classList.contains('sheet'), l: r.left, t: r.top, r: r.right, b: r.bottom, w: innerWidth, h: innerHeight, focus: document.activeElement?.className || '', names: b.querySelectorAll('.cp-name').length }; })()`);
  const centre = (sel) => ev(`(() => { const r = document.querySelector(${j(sel)}).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height, l: r.left, t: r.top }; })()`);

  // ═════ سطح المكتب، فاتح ═════
  await size(1280, 800);
  await open('&theme=light');
  await load(PROGRAM);
  let s = await swatchList();
  check('one swatch per colour, none in the comment', s.length === 6, j(s));
  check('swatch colours and kinds', j(s.map((x) => [x[1], x[2]])) === j([['#ffd166', 'hex'], ['#ffd166', 'name'], ['#1a2b3c', 'call'], ['#1e88e5', 'mix'], ['#ff8800', 'hex'], ['#151b3d', 'name']]), j(s));
  check('the swatch adds no character to the line', (await ev(`[...document.querySelectorAll('#editor .cm-line')].map((l) => l.textContent).join('\\n')`)) === PROGRAM);
  check('the swatch has a visible box', await ev(`(() => { const n = document.querySelector('#editor .cm-swatch'), s = getComputedStyle(n, '::before'); return parseFloat(s.width) > 10 && parseFloat(n ? getComputedStyle(n).paddingInlineStart : 0) > 14; })()`));
  await shot('1-swatches-light');

  // كبس على الحرف نفسه (مش المربع): مؤشر عادي، بلا نافذة
  const letter = await ev(`(() => { const v = window.__editor, l = v.state.doc.line(4), p = l.from + l.text.indexOf('ذهبي') + 2, r = v.coordsAtPos(p); return { x: r.left, y: (r.top + r.bottom) / 2, p }; })()`);
  await click(letter.x, letter.y);
  check('clicking inside the colour word only moves the caret', !(await picker()) && Math.abs((await head()) - letter.p) <= 1, j([await head(), letter.p]));

  // تعديل مكتوب قبل المنتقي: لازم يضل خطوة تراجع لحاله
  await ev('window.__editor.focus(); window.__editor.dispatch({ selection: { anchor: window.__editor.state.doc.length } })');
  await typeText(' و 7');
  const typed = await doc();
  await sleep(100);

  // ───── كبس على مربع الـhex ─────
  let p = await swatchPoint(0);
  await click(p.x, p.y);
  let box = await picker();
  check('clicking the swatch opens the picker with its value', box?.hex === '#ffd166' && box.names === 14, j(box));
  check('the picker is inside the window', box && box.l >= 0 && box.t >= 0 && box.r <= box.w && box.b <= box.h, j(box));
  check('opening changes nothing', (await doc()) === typed);
  /** النافذة جنب المربع وما بتغطّي نص السطر المعدَّل */
  const clear = (n) => ev(`(() => { const v = window.__editor, l = v.state.doc.line(${n}), at = v.domAtPos(l.from).node, el = (at.nodeType === 1 ? at : at.parentElement).closest('.cm-line');
    const t = document.createRange(); t.selectNodeContents(el); const a = t.getBoundingClientRect(), b = document.querySelector('.cpick').getBoundingClientRect(), s = el.querySelector('.cm-swatch').getBoundingClientRect();
    const dx = Math.max(0, s.left - b.right, b.left - s.right), dy = Math.max(0, s.top - b.bottom, b.top - s.bottom);
    return { over: !(b.right <= a.left || b.left >= a.right || b.bottom <= a.top || b.top >= a.bottom), dx, dy }; })()`);
  let near = await clear(3);
  check('the picker sits by the swatch and does not cover the edited line', !near.over && near.dy <= 40 && near.dx <= 400, j(near));
  await shot('2-picker-open-light');

  // سحب على مربع التشبع: معاينة حيّة
  const sv = await centre('.cpick .cp-sv');
  await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: sv.l + sv.w * 0.2, y: sv.t + sv.h * 0.2, button: 'left', buttons: 1, clickCount: 1 });
  for (let i = 1; i <= 6; i++) { await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: sv.l + sv.w * (0.2 + 0.1 * i), y: sv.t + sv.h * 0.4, button: 'left', buttons: 1 }); await sleep(50); }
  await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: sv.l + sv.w * 0.8, y: sv.t + sv.h * 0.4, button: 'left', clickCount: 1 });
  await sleep(200);
  box = await picker();
  const live = await line(3);
  check('dragging rewrites the code live', box && live === `ليكن خلفية = "${box.hex}"` && box.hex !== '#ffd166', j([live, box?.hex]));
  check('the swatch follows the new value', (await swatchList())[0][1] === box.hex);
  await key('Escape');
  check('Esc closes and restores the original', !(await picker()) && (await doc()) === typed, j(await line(3)));
  check('focus returns to the editor', await ev('window.__editor.hasFocus'));

  // اختيار بحقل الرمز ثم «تم»: خطوة تراجع وحدة
  p = await swatchPoint(0);
  await click(p.x, p.y);
  await ev(`(() => { const h = document.querySelector('.cp-hex'); for (const v of ['#00', '#00aa', '#00aaff', '#3366cc']) { h.value = v; h.dispatchEvent(new Event('input')); } })()`);
  await sleep(150);
  const ok = await centre('.cpick .cp-ok');
  await click(ok.x, ok.y);
  check('typed hex is written and the picker closes', !(await picker()) && (await line(3)) === 'ليكن خلفية = "#3366cc"', j(await line(3)));
  await shot('3-after-picking-light');
  await undoKey();
  check('one undo restores the original colour only', (await doc()) === typed, j(await doc()));
  await undoKey();
  check('the next undo takes back the earlier typing', (await doc()) !== typed && (await line(3)) === 'ليكن خلفية = "#ffd166"', j(await doc()));

  // ───── الأسماء ─────
  await load(PROGRAM);
  const pickName = async (i, name) => {
    const at = await swatchPoint(i);
    await click(at.x, at.y);
    const b = await centre(`.cpick .cp-name[data-name="${name}"]`);
    await click(b.x, b.y);
  };
  await pickName(1, 'أخضر');
  check('a name stays a name', (await line(4)) === 'ليكن قلم = أخضر' && !(await picker()), j(await line(4)));
  await pickName(2, 'وردي');
  check('a name replaces لون "…"', (await line(5)) === 'ليكن ظل = وردي', j(await line(5)));
  await pickName(3, 'بني');
  check('a name replaces مزيج', (await line(6)) === 'ليكن مزج = بني', j(await line(6)));
  await pickName(4, 'أبيض');
  check('inside a drawing command the value stays hex', (await line(7)) === 'قل "@دائرة 100 100 20 #ffffff"', j(await line(7)));
  const custom = async (i, value) => {
    const at = await swatchPoint(i);
    await click(at.x, at.y);
    await ev(`(() => { const h = document.querySelector('.cp-hex'); h.value = ${j(value)}; h.dispatchEvent(new Event('input')); h.focus(); })()`);
    await sleep(100);
    await key('Enter');
  };
  await custom(5, '#123456');
  check('a custom colour on a name argument is written as (لون "#…")', (await line(8)) === 'قل قلم و (لون "#123456")', j(await line(8)));
  await custom(1, '#654321');
  check('a custom colour after = is written without parentheses', (await line(4)) === 'ليكن قلم = لون "#654321"', j(await line(4)));

  // ───── لوحة المفاتيح ─────
  await load(PROGRAM);
  await ev(`(() => { const v = window.__editor, l = v.state.doc.line(3); v.focus(); v.dispatch({ selection: { anchor: l.from + l.text.indexOf('#') + 3 } }); })()`);
  await key('c', ALT);
  await sleep(150);
  box = await picker();
  check('Alt+C opens the picker for the colour at the cursor, focus inside', box?.hex === '#ffd166' && box.focus === 'cp-sv', j(box));
  for (let i = 0; i < 4; i++) await key('ArrowDown');
  await sleep(150);
  box = await picker();
  check('arrow keys change the colour live', box.hex !== '#ffd166' && (await line(3)).includes(box.hex), j([box.hex, await line(3)]));
  const seen = [];
  for (let i = 0; i < 22; i++) { await key('Tab'); seen.push(await ev(`!!document.activeElement?.closest('.cpick')`)); }
  check('Tab stays inside the picker', seen.every(Boolean), j(seen));
  await key('Escape');
  check('Esc restores and returns focus', (await doc()) === PROGRAM && (await ev('window.__editor.hasFocus')) && !(await picker()));
  await key('c', ALT);
  await sleep(150);
  await ev(`document.querySelector('.cpick .cp-name[data-name="أسود"]').focus()`);
  await key('Enter');
  await sleep(150);
  check('a palette colour can be chosen with Enter', (await line(3)) === 'ليكن خلفية = "#000000"' && !(await picker()), j(await line(3)));
  await key('c', ALT);
  await sleep(100);
  await click(1000, 760);
  check('clicking outside closes it', !(await picker()));
  await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(1).from } }); })()`);
  await key('c', ALT);
  check('no picker on a line without a colour', !(await picker()));

  // سطر بنص نافذة قصيرة: لا تحت بيكفي ولا فوق
  await size(1280, 600);
  await load(`${Array(8).fill('قل 1').join(String.fromCharCode(10))}${String.fromCharCode(10)}ليكن ل = "#ffd166"`);
  p = await swatchPoint(0);
  await click(p.x, p.y);
  near = await clear(9);
  box = await picker();
  check('short window: beside the line, inside the window', !near.over && box.t >= 0 && box.b <= box.h && box.l >= 0 && box.r <= box.w, j([near, box]));
  await key('Escape');
  // تعديل من برّا والنافذة مفتوحة وفي معاينة معلّقة: بتتسكّر بلا ما تكتب إشي
  await click(p.x, p.y);
  await ev(`(() => { const h = document.querySelector('.cp-hex'); h.value = '#010203'; h.dispatchEvent(new Event('input')); window.__editor.dispatch({ changes: { from: 0, insert: '-- x' + String.fromCharCode(10) } }); })()`);
  await sleep(200);
  check('an outside edit closes the picker and drops the pending preview', !(await picker()) && (await line(10)) === 'ليكن ل = "#ffd166"', j(await doc()));
  await size(1280, 800);

  // اسم عرّفه المستخدم: بلا مربع. وبلا «استخدم لوحة»: بس الـhex
  await load('استخدم لوحة\nليكن ذهبي = 5\nقل ذهبي');
  check('a user variable gets no swatch', (await swatchList()).length === 0, j(await swatchList()));
  await load('قل أحمر و "#00ff00"');
  check('without the pack only the hex gets a swatch', j((await swatchList()).map((x) => x[1])) === j(['#00ff00']), j(await swatchList()));
  await load('قل أحمر');
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: 'استخدم لوحة\\n' } })`);
  await sleep(200);
  check('adding «استخدم لوحة» brings the swatch at once', (await swatchList()).length === 1);

  // ───── المؤشر: نفس الحركة مع المربعات وبلاها ─────
  const CARET = ['استخدم لوحة', 'ليكن ل = "#ffd166"', 'قل "@دائرة 100 100 20 #ff8800"', 'قل "#001122" و 50', 'ارسم أحمر مع 5', 'ليكن س = لون "#123456"', 'مزيج 1 مع 2 على 3', 'x = "#abcdef" + 12', 'قل ذهبي'].join('\n');
  const walk = async (query) => {
    await open(query);
    await load(CARET);
    const out = [];
    for (let n = 2; n <= 9; n++) {
      for (const [start, k] of [['Home', 'ArrowLeft'], ['End', 'ArrowRight'], ['Home', 'ArrowRight'], ['End', 'ArrowLeft']]) {
        await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(${n}).from } }); })()`);
        await key(start);
        const path = [await head()], xs = [];
        for (let i = 0; i < 34; i++) {
          await key(k);
          path.push(await head());
          xs.push(await ev(`(() => { const v = window.__editor, m = v.state.selection.main, r = v.coordsAtPos(m.head, m.assoc || 1); return v.state.doc.lineAt(m.head).number === ${n} ? Math.round(r.left) : null; })()`));
          if (xs.at(-1) === null) break;
        }
        // اتجاه كل خطوة على الشاشة (بغض النظر عن عرض المربع)
        const on = xs.filter((x) => x !== null), turns = on.slice(1).map((x, i) => Math.sign(x - on[i])).filter(Boolean);
        out.push({ n, k: start + '+' + k, path, turns: turns.join('') });
      }
    }
    // المواضع اللي بتوصلها نقرة بأي مكان على السطر
    const missed = await ev(`(() => { const v = window.__editor, out = [];
      for (let n = 2; n <= 9; n++) { const l = v.state.doc.line(n), dom = v.domAtPos(l.from).node, box = (dom.nodeType === 1 ? dom : dom.parentElement).closest('.cm-line').getBoundingClientRect(), got = new Set();
        for (let x = box.left; x < box.right; x += 1) got.add(v.posAtCoords({ x, y: box.top + box.height / 2 }, false));
        for (let p = l.from; p <= l.to; p++) if (!got.has(p)) out.push([n, p - l.from]); }
      return out; })()`);
    // نقرات فأرة حقيقية على كل حد بين خانات الـhex
    const real = [];
    for (let col = 12; col <= 16; col++) {
      const pt = await ev(`(() => { const v = window.__editor, p = v.state.doc.line(2).from + ${col - 1}, r = v.coordsAtPos(p, 1); return { x: r.left, y: (r.top + r.bottom) / 2, p }; })()`);
      await click(pt.x, pt.y);
      real.push((await head()) - pt.p);
    }
    // الكتابة جوّا الـhex بتروح لمكانها
    await ev(`(() => { const v = window.__editor, l = v.state.doc.line(2); v.focus(); v.dispatch({ selection: { anchor: l.from + l.text.indexOf('#') } }); })()`);
    await key('End'); await key('Home');
    await ev(`(() => { const v = window.__editor, l = v.state.doc.line(2); v.dispatch({ selection: { anchor: l.from + l.text.indexOf('#') + 4 } }); })()`);
    await typeText('0');
    return { out, missed, real, typed: await line(2), swatches: await ev(`document.querySelectorAll('#editor .cm-swatch').length`) };
  };
  const without = await walk('&swatch=off'), withS = await walk('');
  check('the comparison really compares: swatches off then on', without.swatches === 0 && withS.swatches >= 7, j([without.swatches, withS.swatches]));
  const diff = (f) => withS.out.map((r, i) => (j(r[f]) === j(without.out[i][f]) ? null : { n: r.n, k: r.k, on: r[f], off: without.out[i][f] })).filter(Boolean);
  check('arrow keys visit the same positions with and without swatches', !diff('path').length, j(diff('path').slice(0, 2)));
  check('and move on screen in the same directions', !diff('turns').length, j(diff('turns').slice(0, 3)));
  check('every position a click could reach without swatches is still reachable', withS.missed.every((m) => without.missed.some((w) => j(w) === j(m))), j([withS.missed, without.missed]));
  check('real clicks between the hex digits land on the same positions', j(withS.real) === j(without.real) && withS.real.every((d) => d === 0), j([withS.real, without.real]));
  check('typing inside a hex string lands in place', withS.typed === 'ليكن ل = "#ffd0166"' && without.typed === withS.typed, j([withS.typed, without.typed]));

  // ═════ داكن ═════
  await open('&theme=dark');
  await load(PROGRAM);
  await shot('4-swatches-dark');
  p = await swatchPoint(3);
  await click(p.x, p.y);
  check('dark theme: the picker uses the dark panel', await ev(`(() => { const m = /(\\d+), (\\d+), (\\d+)/.exec(getComputedStyle(document.querySelector('.cpick')).backgroundColor); return m && +m[1] < 80; })()`));
  await shot('5-picker-open-dark');
  await key('Escape');

  // ═════ هاتف 360 باللمس ═════
  await size(360, 740, true);
  await open('&theme=light');
  await load(PROGRAM);
  await ev('document.activeElement?.blur()');
  await sleep(300);
  await shot('6-phone-swatches');
  p = await swatchPoint(0);
  await tap(p.x, p.y);
  box = await picker();
  check('360px: a tap on the swatch opens a bottom sheet', box?.sheet && box.l === 0 && Math.round(box.r) === 360 && Math.round(box.b) === 740 && box.t >= 150, j(box));
  check('360px: no keyboard (focus is not on the code or the hex field)', await ev(`!document.activeElement?.closest('.cm-content') && document.activeElement?.className !== 'cp-hex'`), j(box?.focus));
  check('360px: no horizontal scrolling', await ev('document.documentElement.scrollWidth <= 360 && document.querySelector(".cpick").scrollWidth <= 360'));
  check('360px: the edited line stays visible above the sheet', await ev(`(() => { const v = window.__editor, r = v.coordsAtPos(v.state.selection.main.head), top = document.querySelector('.cpick').getBoundingClientRect().top; return r.bottom <= top && r.top >= 0; })()`));
  check('360px: «تم» is on screen and touch targets are large', await ev(`(() => { const ok = document.querySelector('.cp-ok').getBoundingClientRect(); const names = [...document.querySelectorAll('.cp-name')].map((b) => b.getBoundingClientRect()); return ok.bottom <= innerHeight && ok.height >= 40 && names.every((r) => r.height >= 44 && r.width >= 44); })()`));
  await shot('7-phone-picker');
  const svp = await centre('.cpick .cp-sv');
  await tap(svp.l + svp.w * 0.7, svp.t + svp.h * 0.3);
  check('360px: touching the shade square previews', (await line(3)) !== 'ليكن خلفية = "#ffd166"', j(await line(3)));
  const nameP = await ev(`(() => { const b = document.querySelector('.cpick .cp-name[data-name="سماوي"]'); b.scrollIntoView({ block: 'center' }); const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  await tap(nameP.x, nameP.y);
  check('360px: tapping a named colour writes it and closes', (await line(3)) === 'ليكن خلفية = "#4cc9f0"' && !(await picker()), j(await line(3)));
  check('360px: closing does not open the keyboard', await ev(`!document.activeElement?.closest('.cm-content')`));
  await shot('8-phone-after');

  check('no page errors', !errors.length, j(errors.slice(0, 3)));
} catch (e) {
  check('the run completed', false, e.stack || String(e));
} finally {
  clearTimeout(killer);
  await chrome.close();
  server.kill();
}
process.exit(bad ? 1 : 0);
