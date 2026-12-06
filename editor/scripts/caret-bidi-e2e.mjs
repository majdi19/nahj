// المؤشر والأعداد بسطر عربي (بلاغ: «52» وBackspace ما بتمسح متل ما بيتوقّع). العدد صندوق من اليسار لليمين والمؤشر دايمًا لازق
// بخانة: بعد العدد على يمينه، وقبله على يساره. الشروط اللي بتنفحص: (أ) Backspace بعد الكتابة بيمسح آخر حرف انكتب،
// (ب) اللي بيمسحه Backspace ملاصق للمؤشر المرسوم، (ج) الأسهم بتمشي على الشاشة باتجاه واحد وما بتنط عن العدد.
// وعلى الطرف الأيسر للعدد (قبله): Backspace بيمسح الخانة اللي على اليمين، وDelete اللي على اليسار، والمكتوب بيطلع محل المؤشر.
// تشغيل: node scripts/caret-bidi-e2e.mjs   (كروم headless على dist/، مفاتيح وفأرة حقيقية). NAHJ_DIST لبناء قديم.
import { launchChrome, connect, startServer, EDGE_X } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const report = (name, fails) => check(name, fails.length === 0, fails.slice(0, 3).join(' ; ') + (fails.length > 3 ? ` (+${fails.length - 3})` : ''));
const near = (a, b, t = 2) => a !== null && Math.abs(a - b) <= t;

const PAGE = `window.__cb = {
  frame: () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  async now() {
    await this.frame();
    const v = window.__editor, s = v.state.selection.main, line = v.state.doc.lineAt(s.head);
    const k = v.dom.querySelector('.cm-cursor-primary'), r = k && k.getBoundingClientRect();
    return { head: s.head - line.from, anchor: s.anchor - line.from, line: line.number, text: line.text, x: r ? r.left + r.width / 2 : null };
  },
  glyphs() {
    const v = window.__editor, at = v.domAtPos(0).node, el = (at.nodeType === 1 ? at : at.parentElement).closest('.cm-line');
    const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), out = []; let n;
    while ((n = w.nextNode())) for (let k = 0; k < n.data.length; k++) { const r = document.createRange(); r.setStart(n, k); r.setEnd(n, k + 1); const b = r.getBoundingClientRect(); out.push({ s: n.data[k], l: b.left, r: b.right }); }
    const b = el.getBoundingClientRect();
    return { g: out, y: b.top + b.height / 2 };
  },
}; true`;

const server = await startServer(), chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 560000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&pairs=off&suggest=off&hint=off&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await sleep(300);
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
  await ev(PAGE); await ev(EDGE_X);

  const VK = { ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, Backspace: 8, Delete: 46, Enter: 13, ArrowUp: 38, ArrowDown: 40 };
  const press = async (key, modifiers = 0) => {
    const e = { key, code: key, windowsVirtualKeyCode: VK[key], modifiers };
    if (key === 'Enter') e.text = '\r';
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
  };
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  let lastClick = 0;
  const click = async (x, y) => {
    await sleep(Math.max(0, 450 - (Date.now() - lastClick))); // وإلا بتنحسب نقرة مزدوجة
    await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
    lastClick = Date.now();
  };
  const load = async (text, at = text.length) => {
    await ev(`(() => { window.__app.loadText(${JSON.stringify(text)}, 'مؤشر.nahj', null); const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: ${at} } }); })()`);
    await sleep(80);
  };
  const now = () => ev('__cb.now()');
  const glyphs = () => ev('__cb.glyphs()');
  const extent = (G) => ({ l: Math.min(...G.g.map((g) => g.l)), r: Math.max(...G.g.map((g) => g.r)) });
  /** حدود الأعمدة a..b على الشاشة */
  const box = (G, a, b) => ({ l: Math.min(...G.g.slice(a, b).map((g) => g.l)), r: Math.max(...G.g.slice(a, b).map((g) => g.r)) });
  const px = (v) => (v === null ? null : Math.round(v));

  const show = (s) => `«${s.text}» col=${s.head} x=${px(s.x)}`;
  // ───── سطر البلاغ ─────
  const USER = 'احمد و اسعد = 50', N = USER.length, A = N - 2;
  {
    await load('');
    const fails = [];
    let first = null;
    for (const ch of USER) {
      await typeKey(ch);
      if (!/[0-9]/.test(ch)) continue;
      const s = await now(), G = await glyphs(), r = G.g[G.g.length - 1].r;
      if (!near(s.x, r)) fails.push(`after «${ch}»: x=${px(s.x)}, want right of the typed digit ${px(r)}`);
      if (first !== null && !near(s.x, first)) fails.push(`caret moved while typing digits: ${px(first)} -> ${px(s.x)}`);
      first = s.x;
    }
    report('user line: while typing 50 the caret is right of the last digit and stays put', fails);

    const G = await glyphs(), num = box(G, A, N), mid = G.g[N - 1].l;
    const f1 = [];
    await load('');
    for (const ch of USER) await typeKey(ch);
    for (const [text, col] of [['احمد و اسعد = 5', N - 1], ['احمد و اسعد = ', A], ['احمد و اسعد =', A - 1]]) {
      await press('Backspace');
      const s = await now();
      if (s.text !== text || s.head !== col) f1.push(`got ${show(s)}, want «${text}» col=${col}`);
    }
    report('user line: Backspace after typing removes 0, then 5, then the space', f1);

    const f2 = [];
    await load(USER, 0); await press('End');
    let s = await now();
    if (s.head !== N || !near(s.x, num.r)) f2.push(`End: ${show(s)}, want col=${N} right of the number ${px(num.r)}`);
    for (const [key, col, x] of [['ArrowLeft', N - 1, mid], ['ArrowLeft', A, num.l], ['ArrowLeft', A, num.l], ['ArrowRight', N - 1, mid],
      ['ArrowRight', N, num.r], ['ArrowRight', A - 1, G.g[A - 1].r], ['ArrowLeft', N, num.r]]) {
      await press(key); s = await now();
      if (s.head !== col || !near(s.x, x)) f2.push(`${key}: ${show(s)}, want col=${col} x=${px(x)}`);
    }
    await press('Home'); s = await now();
    if (s.head !== 0 || !near(s.x, extent(G).r)) f2.push(`Home: ${show(s)}`);
    report('user line: End and the arrows walk the number without jumping', f2);

    const f3 = [];
    const toLeft = async () => { await load(USER, 0); await press('End'); await press('ArrowLeft'); await press('ArrowLeft'); };
    await toLeft(); await press('Backspace'); s = await now();
    if (s.text !== 'احمد و اسعد = 0' || s.head !== A || !near(s.x, (await glyphs()).g[A].l)) f3.push(`Backspace at the left edge: ${show(s)}`);
    await press('Backspace'); s = await now();
    if (s.text !== 'احمد و اسعد = ' || s.head !== A) f3.push(`second Backspace: ${show(s)}`);
    await press('Backspace'); s = await now();
    if (s.text !== 'احمد و اسعد =') f3.push(`third Backspace: ${show(s)}`);
    await toLeft(); await press('Delete'); s = await now();
    if (s.text !== USER) f3.push(`Delete at the left edge of the line: ${show(s)}`);
    await toLeft(); await typeKey('7'); s = await now();
    if (s.text !== 'احمد و اسعد = 750' || s.head !== A + 1) f3.push(`type 7 at the left edge: ${show(s)}`);
    await toLeft(); await typeKey(' '); await typeKey('+'); s = await now();
    if (s.text !== 'احمد و اسعد = 50 +' || !near(s.x, extent(await glyphs()).l)) f3.push(`type « +» at the left edge: ${show(s)}`);
    await toLeft(); await press('Enter'); s = await now();
    const doc = await ev('window.__editor.state.doc.toString()');
    if (doc !== `${USER}\n` || s.line !== 2) f3.push(`Enter at the left edge: ${JSON.stringify(doc)} line ${s.line}`);
    report('user line: at the left edge Backspace takes the digit on the right, typing appears at the caret', f3);

    const f4 = [];
    await load(USER, 0); await press('End');
    for (const [want, x] of [['0', mid], ['50', num.l]]) {
      await press('ArrowLeft', 8); s = await now();
      const sel = USER.slice(Math.min(s.anchor, s.head), Math.max(s.anchor, s.head));
      if (sel !== want || !near(s.x, x)) f4.push(`Shift+Left: selected «${sel}» x=${px(s.x)}, want «${want}» x=${px(x)}`);
    }
    await load(USER, 0); await press('End'); await press('ArrowRight', 8); s = await now();
    if (USER.slice(Math.min(s.anchor, s.head), Math.max(s.anchor, s.head)) !== ' 50') f4.push(`End Shift+Right: ${s.anchor}..${s.head}`);
    report('user line: Shift+arrows select the digits', f4);

    const f5 = [];
    for (const [x, col, typed, what] of [
      [num.l + 1, N, 'احمد و اسعد = 507', 'left edge of the number (line end)'],
      [num.l - 30, N, 'احمد و اسعد = 507', 'blank past the line'],
      [num.r - 1, N, 'احمد و اسعد = 507', 'right edge of the number'],
      [mid, N - 1, 'احمد و اسعد = 570', 'between the digits'],
    ]) {
      await load(USER, 0);
      await click(x, G.y); s = await now();
      const at = col === N ? num.r : mid;
      if (s.head !== col || !near(s.x, at)) f5.push(`click ${what}: ${show(s)}, want col=${col} x=${px(at)}`);
      await typeKey('7'); s = await now();
      if (s.text !== typed) f5.push(`click ${what} then 7: «${s.text}», want «${typed}»`);
    }
    report('user line: clicks around the number', f5);

    const f6 = [];
    await load(USER, A); await press('Delete'); s = await now();
    if (s.text !== 'احمد و اسعد = 0' || s.head !== A) f6.push(`Delete before 50: ${show(s)}`);
    await load(USER, 0); await press('End'); await press('ArrowLeft'); await press('Delete'); s = await now();
    if (s.text !== 'احمد و اسعد = 5' || !near(s.x, (await glyphs()).g[A].r)) f6.push(`Delete between the digits: ${show(s)}`);
    report('user line: Delete', f6);
  }

  // ───── العدد بنص السطر ─────
  {
    const T = 'س = 52 + 1';
    await load(T, 0);
    const G = await glyphs(), num = box(G, 4, 6);
    const toLeft = async () => { await load(T, 0); await click(num.l + 1, G.y); };
    const f = [];
    await toLeft(); let s = await now();
    if (s.head !== 4 || !near(s.x, num.l)) f.push(`click left edge: ${show(s)}`);
    for (const [what, go, want] of [
      ['Backspace', () => press('Backspace'), 'س = 2 + 1'], ['Delete', () => press('Delete'), 'س = 52+ 1'],
      ['type 7', () => typeKey('7'), 'س = 752 + 1'], ['type space', () => typeKey(' '), 'س = 52  + 1'], ['type -', () => typeKey('-'), 'س = 52- + 1'],
    ]) {
      await toLeft(); await go(); s = await now();
      if (s.text !== want) f.push(`${what}: «${s.text}», want «${want}»`);
    }
    await load(T, 0); await click(num.r - 1, G.y); s = await now();
    if (s.head !== 6 || !near(s.x, num.r)) f.push(`click right edge: ${show(s)}`);
    await press('Backspace'); s = await now();
    if (s.text !== 'س = 5 + 1') f.push(`right edge Backspace: «${s.text}»`);
    report('number inside the line: both edges', f);
  }

  // ───── الشروط (أ) و(ب) و(ج) على حالات الأرقام الباقية ─────
  const CASES = ['احمد و اسعد = 50', 'س = 52', 'س = 52 + 1', '50 + س', 'س = 3.14', 'قائمة[10]', '(5 + 20) + س', 'س = -5', 'س = -5 + 20', 'عمر = 18 + سنة', 'س = ٥٠',
    'اطبع 1000000', 'اطبع "ص 3"', 'اطبع "كود 42" و 7', 'س = 6 / 3', 'اطبع "1,000 دينار" و 7', 'س1 = 5 + عدد2', 'اطبع س1'];
  /** (ب): Backspace من الحالة اللي بيعملها go: الحرف اللي انمسح لازم يكون ملاصق للمؤشر */
  const touches = async (go) => {
    await go();
    const a = await now(), G = await glyphs();
    await press('Backspace');
    const b = await now();
    if (b.text === a.text || b.text.length !== a.text.length - 1) return null;
    const g = G.g[b.head];
    return near(a.x, g.l, 1.5) || near(a.x, g.r, 1.5) ? null : `caret x=${px(a.x)} col=${a.head}, Backspace removed «${a.text[b.head]}» at ${px(g.l)}..${px(g.r)}`;
  };
  for (const line of CASES) {
    const typing = [], undo = [];
    await load('');
    for (const ch of line) {
      const before = (await now()).text;
      await typeKey(ch);
      const s = await now(), want = await ev('__edgeX()');
      if (want !== null && !near(s.x, want)) typing.push(`after «${s.text}»: x=${px(s.x)}, want ${px(want)}`);
      await press('Backspace');
      const u = await now();
      if (u.text !== before) undo.push(`typed «${ch}» then Backspace: «${u.text}», want «${before}»`);
      await typeKey(ch);
    }
    const typed = (await now()).text;
    if (typed !== line) typing.push(`line is «${typed}»`);
    report(`typing «${line}»`, typing);
    report(`(a) Backspace removes what was just typed «${line}»`, undo);

    // (ج) من طرف السطر الأيسر (End ثم ← لحد ما يوقف) → لحد أول السطر، وبالعكس
    const walk = [];
    const leftEnd = async () => { await load(line, 1); await press('End'); for (let i = 0; i < 8; i++) await press('ArrowLeft'); };
    for (const [start, key, dir, what] of [[async () => { await load(line, 1); await press('Home'); }, 'ArrowLeft', -1, 'Home+Left'], [leftEnd, 'ArrowRight', 1, 'left end+Right']]) {
      await start();
      let a = await now(), steps = 0;
      const E = extent(await glyphs());
      if (!near(a.x, dir < 0 ? E.r : E.l)) walk.push(`${what}: start x=${px(a.x)}, line edge ${px(dir < 0 ? E.r : E.l)}`);
      for (let i = 0; i < line.length + 4; i++) {
        await press(key);
        const b = await now();
        if (b.head === a.head && near(b.x, a.x, 0.5)) break;
        if ((b.x - a.x) * dir <= 0.5) { walk.push(`${what}: col ${a.head}->${b.head} x ${px(a.x)}->${px(b.x)}`); break; }
        a = b; steps++;
      }
      if (!walk.length && steps !== line.length) walk.push(`${what}: ${steps} steps, want ${line.length}`);
    }
    report(`(c) arrows walk every place in one direction «${line}»`, walk);

    // (ب) بكل موضع بالأسهم، وبنقرة على طرفين ونص كل خانة
    const bad_ = [];
    for (let i = 0; i <= line.length; i++) {
      const r = await touches(async () => { await load(line, 1); await press('Home'); for (let k = 0; k < i; k++) await press('ArrowLeft'); });
      if (r) bad_.push(`Home+Left x${i}: ${r}`);
    }
    await load(line, 0);
    const G = await glyphs();
    for (let k = 0; k < line.length; k++) {
      if (!/\p{Nd}/u.test(line[k])) continue;
      for (const x of [G.g[k].l + 1, (G.g[k].l + G.g[k].r) / 2 - 1, G.g[k].r - 1]) {
        const r = await touches(async () => { await load(line, 0); await click(x, G.y); });
        if (r) bad_.push(`click x=${px(x)}: ${r}`);
      }
    }
    const r = await touches(async () => { await load(line, 0); await press('End'); });
    if (r) bad_.push(`End: ${r}`);
    report(`(b) Backspace removes a character touching the caret «${line}»`, bad_);
  }

  // ───── ↑ و↓ على طرف عدد: المؤشر بيلزق بخانة ─────
  {
    const f = [];
    for (const at of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) {
      const r = await touches(async () => { await load('س = 52 + 1\nس = 52 + 1', at); await press('ArrowDown'); });
      if (r) f.push(`Down from col ${at}: ${r}`);
    }
    report('(b) after ArrowDown', f);
  }

  // ───── جوّا تعليق: المؤشر تابع لاتجاه التعليق ─────
  for (const [line, side, what] of [
    ['-- رقم 12', 'afterLast', 'Arabic comment ending in digits: right of the last digit'],
    ['س = 1 -- note v2', 'afterLast', 'Latin comment: right after the typed letter'],
    ['-- note 12', 'lineRight', 'Latin line: right end'],
  ]) {
    await load('');
    for (const ch of line) await typeKey(ch);
    const s = await now(), G = await glyphs(), E = extent(G);
    const want = side === 'lineLeft' ? E.l : side === 'lineRight' ? E.r : G.g[G.g.length - 1].r;
    check(`comment «${line}»: ${what}`, near(s.x, want), `x=${px(s.x)} want ${px(want)}`);
  }

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
