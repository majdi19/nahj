// المؤشر أثناء الكتابة: بعد كل ضغطة (مفاتيح حقيقية حرف حرف) المؤشر المرسوم لازم يكون على نفس سطر الشاشة ولاصق بالحرف اللي
// انكتب (رقم ولاتيني: على يمينه؛ عربي: على يساره)، والحرف الجاي بيطلع عند المؤشر المرسوم. وكمان بعد End والنقر والمحو والتراجع.
// تشغيل: node scripts/caret-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        CARET_SHOTS=مجلد/بادئة لقطات مكبّرة حول المؤشر. CARET_ONLY=اسم,اسم حالات معيّنة. NAHJ_DIST بناء قديم للمقارنة.
//        CARET_ALL=1 بيطبع كل السقطات.
import { writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer, EDGE_X } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const TOL = 2;

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const DIGIT = /[0-9٠-٩۰-۹]/, LATIN = /[A-Za-z]/, ARABIC = /[ء-ي]/;
const kind = (ch) => (DIGIT.test(ch) ? 'digit' : LATIN.test(ch) ? 'latin' : ARABIC.test(ch) ? 'arabic' : 'other');

// ───── داخل الصفحة ─────
const PAGE = `window.__caret = {
  frame: () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  line(el) {
    const nodes = [], w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); let t = '', x;
    while ((x = w.nextNode())) { nodes.push([t.length, x]); t += x.data; }
    const at = (i, end) => { for (let k = nodes.length - 1; k >= 0; k--) if (end ? nodes[k][0] < i : nodes[k][0] <= i) return [nodes[k][1], i - nodes[k][0]]; return [nodes[0][1], 0]; };
    const rect = (i, j) => { const r = document.createRange(); r.setStart(...at(i, false)); r.setEnd(...at(j, true)); const b = r.getBoundingClientRect(); return { l: b.left, r: b.right, t: b.top, b: b.bottom }; };
    const g = [...new Intl.Segmenter('ar', { granularity: 'grapheme' }).segment(t)].map((s) => ({ i: s.index, j: s.index + s.segment.length, s: s.segment, ...rect(s.index, s.index + s.segment.length) }));
    const box = el.getBoundingClientRect();
    return { text: t, g, box: { t: box.top, b: box.bottom, l: box.left, r: box.right } };
  },
  caret(root) { const k = root.querySelector('.cm-cursor-primary'), r = k && k.getBoundingClientRect(); return r ? { x: r.left + r.width / 2, t: r.top, b: r.bottom } : null; },
  async now() {
    await this.frame();
    const v = window.__editor, s = v.state.selection.main, line = v.state.doc.lineAt(s.head);
    const n = v.domAtPos(line.from).node, el = (n.nodeType === 1 ? n : n.parentElement).closest('.cm-line');
    return { ...this.line(el), n: line.number, col: s.head - line.from, assoc: s.assoc, state: line.text, c: this.caret(v.dom),
      sl: v.scrollDOM.scrollLeft, view: (({ left, right }) => ({ l: left, r: right }))(v.scrollDOM.getBoundingClientRect()),
      edge: window.__edgeX(v), tip: !!document.querySelector('.cm-tooltip-autocomplete'), err: v.dom.querySelectorAll('.cm-errtitle').length };
  },
  async repl() {
    await this.frame();
    const root = document.querySelector('.repl'), el = root.querySelector('.cm-line');
    return { ...this.line(el), c: this.caret(root), edge: window.__edgeX(window.__replView) };
  },
}; true`;

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 540000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));

  const open = async ({ query = '', width = 1280, dpr = 1 } = {}) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height: 800, deviceScaleFactor: dpr, mobile: false });
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&${query}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await sleep(300);
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
    await ev(PAGE); await ev(EDGE_X);
  };
  const VK = { ArrowLeft: 37, ArrowRight: 39, ArrowUp: 38, Home: 36, End: 35, Backspace: 8, Delete: 46, Enter: 13, Escape: 27, Tab: 9, z: 90, y: 89 };
  const press = async (key, modifiers = 0) => {
    const e = { key, code: key === 'z' || key === 'y' ? 'Key' + key.toUpperCase() : key, windowsVirtualKeyCode: VK[key], modifiers };
    await c.send('Input.dispatchKeyEvent', { type: key === 'Enter' ? 'keyDown' : 'rawKeyDown', ...e, ...(key === 'Enter' ? { text: '\r' } : {}) });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
  };
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  const click = async (x, y) => {
    await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  };
  /** يحمّل نصًا؛ «‸» مكان المؤشر (وإلا آخر النص) */
  const load = async (src) => {
    const at = src.indexOf('‸'), text = src.replace('‸', '');
    await ev(`(() => { window.__app.loadText(${JSON.stringify(text)}, 'مؤشر.nahj', null); const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: ${at < 0 ? text.length : at} } }); })()`);
    await sleep(120);
  };
  const now = () => ev('__caret.now()');

  const near = (a, b, t = TOL) => Math.abs(a - b) <= t;
  const px = Math.round;
  const gBefore = (s, col = s.col) => s.g.find((g) => g.j === col);
  const describe = (s) => { const g = gBefore(s); return `L${s.n} col=${s.col} a=${s.assoc} x=${s.c && px(s.c.x)} after «${g?.s ?? ''}» ${g ? px(g.l) + '..' + px(g.r) : ''} «${s.state}»`; };
  /** المؤشر على سطر الشاشة تبع الحرف g */
  const sameRow = (s, g) => { const mid = (s.c.t + s.c.b) / 2; return mid > s.box.t - 1 && mid < s.box.b + 1 && (g.t + g.b) / 2 > s.c.t && (g.t + g.b) / 2 < s.c.b; };
  /** المؤشر لاصق بالحرف اللي قبله بالجهة الصح (ltrLine: السطر نفسه يسار-ليمين) */
  const atTyped = (s, ltrLine = false) => {
    if (!s.c) return 'no caret drawn';
    if (s.col === 0) return '';
    const g = gBefore(s);
    if (!g) return `no char before col ${s.col}`;
    if (!sameRow(s, g)) return `caret on another visual row (caret y ${px(s.c.t)}..${px(s.c.b)}, char y ${px(g.t)}..${px(g.b)}, line ${px(s.box.t)}..${px(s.box.b)})`;
    if (s.view && (s.c.x < s.view.l - 1 || s.c.x > s.view.r + 1)) return `caret x=${px(s.c.x)} outside the editor ${px(s.view.l)}..${px(s.view.r)}`;
    // آخر رقم أو لاتيني قبل حد اتجاهين: المؤشر على جهة اتجاه السطر (آخر السطر العربي = يسار العدد كله)
    if (s.edge !== null && s.edge !== undefined) return near(s.c.x, s.edge) ? '' : `caret x=${px(s.c.x)} not on the line-direction side ${px(s.edge)}`;
    const k = kind(g.s), right = near(s.c.x, g.r), left = near(s.c.x, g.l);
    const ok = k === 'digit' || k === 'latin' ? right : k === 'arabic' ? (ltrLine ? left || right : left) : left || right;
    return ok ? '' : `caret x=${px(s.c.x)} not at the ${k === 'arabic' ? 'left' : k === 'other' ? 'edge' : 'right edge'} of «${g.s}» ${px(g.l)}..${px(g.r)}`;
  };
  /** الحرف الجاي طلع عند المؤشر اللي كان مرسوم؟ بس لما الاتجاه ما بيتبدّل (رقم بعد رقم، أو حرف بعد مسافة أو بعد نفس نوعه) */
  const atCaret = (prev, s) => {
    const g = gBefore(s), p = prev.col ? gBefore(prev) : null;
    if (!g || prev.n !== s.n || prev.col !== s.col - 1 || !prev.c) return '';
    const k = kind(g.s);
    if (k === 'other') return '';
    // المؤشر كان على حد اتجاهين (يسار العدد بآخر السطر): الرقم التالي بينضم لطرف العدد الأيمن، وatTyped بيفحص المؤشر بعده
    if (prev.edge !== null && prev.edge !== undefined) return '';
    // أول حرف بتعليق أو نص (أو بسطر فاضي) هو اللي بيحدد اتجاهه، فالمقطع بينقلب عنده
    if (k !== 'digit' && (/(--|#|")[^A-Za-zء-ي]*$/.test(prev.state.slice(0, prev.col)) || !prev.state.trim())) return '';
    // عربي بعد عربي: شكل الحرف اللي قبل وعرضه بيتغيّروا مع الوصل، وatTyped بيكفي
    if (k === 'arabic' && p && kind(p.s) === 'arabic') return '';
    if (p) {
      const pk = kind(p.s), before = prev.g.find((x) => x.j === prev.col - 1);
      // «3.1»: الفاصلة لحالها بتنرسم يسار العدد، وأول رقم بعدها بيضمّها للعدد (يونيكود، زي وورد)
      if (k === 'digit' && /[.٫,:]/.test(p.s) && before && kind(before.s) === 'digit') return '';
      if (!(pk === k || p.s === ' ' || /[("\[{]/.test(p.s))) return '';
      // بعد مسافة تلت رقم أو لاتيني: لاتيني بعد لاتيني بيضمّ المسافة للمقطع («Hello World»)
      if (p.s === ' ' && before && k === 'latin' && ['latin', 'digit'].includes(kind(before.s))) return '';
    }
    const was = prev.c.x - (s.sl - prev.sl); // سطر أعرض من المحرر بيتمرّر بين الضغطتين
    return near(g.r, was, TOL + 1) || near(g.l, was, TOL + 1) ? '' : `«${g.s}» appeared at ${px(g.l)}..${px(g.r)}, caret was at ${px(was)}`;
  };

  const shots = process.env.CARET_SHOTS;
  const shot = async (name) => {
    if (!shots) return;
    const s = await now();
    const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true, clip: { x: Math.max(0, s.c.x - 90), y: Math.max(0, s.c.t - 14), width: 180, height: 62, scale: 5 } });
    writeFileSync(`${shots}-${name}.png`, Buffer.from(r.data, 'base64'));
  };

  const report = (name, fails) => check(name, fails.length === 0, (process.env.CARET_ALL ? fails : fails.slice(0, 3)).join(' ; ') + (!process.env.CARET_ALL && fails.length > 3 ? ` (+${fails.length - 3})` : ''));

  /** الخطوات: نص (بينكتب حرف حرف)، أو {key, mod} أو {click: 'past'|'right-of-last'} أو {wait} أو {expect: وصف} */
  const run = async (tag, name, init, steps, opts = {}) => {
    await load(init);
    const fails = [];
    let prev = await now();
    for (const step of steps) {
      if (typeof step === 'string') {
        for (const ch of step) {
          await typeKey(ch);
          const s = await now();
          if (!s.state.includes(ch) && !',\\)]"'.includes(ch)) fails.push(`typed «${ch}» not in line «${s.state}»`);
          const a = atTyped(s, opts.ltr); if (a) fails.push(`typing «${ch}»: ${a} [${describe(s)}]`);
          const b = atCaret(prev, s); if (b) fails.push(`typing «${ch}»: ${b} [${describe(s)}]`);
          prev = s;
        }
      } else if (step.key) {
        await press(step.key, step.mod || 0);
        const s = await now();
        // أي ضغطة: المؤشر ما بيطلع من سطره (حتى لو تحت السطر عنوان خطأ)
        if (s.c && s.col && gBefore(s) && !sameRow(s, gBefore(s))) fails.push(`${step.key}: caret on another visual row, y ${px(s.c.t)}..${px(s.c.b)}, line ${px(s.box.t)}..${px(s.box.b)} (errors=${s.err})`);
        if (!['ArrowLeft', 'ArrowRight', 'Home', 'ArrowUp'].includes(step.key)) {
          const a = atTyped(s, opts.ltr); if (a) fails.push(`${step.mod ? 'Ctrl+' : ''}${step.key}: ${a} [${describe(s)}]`);
        }
        prev = s;
      } else if (step.click) {
        const s = await now(), last = s.g[s.g.length - 1], y = (s.box.t + s.box.b) / 2;
        await sleep(420); // وإلا بتنحسب نقرة مزدوجة
        const left = Math.min(...s.g.map((g) => g.l));
        if (step.click === 'past') await click(left - 120, y);
        else if (step.click === 'just-past') await click(left - 4, y);
        else await click(left + 2, y);
        const q = await now();
        if (q.col !== q.state.length) fails.push(`click ${step.click}: col=${q.col} of ${q.state.length}`);
        const a = atTyped(q, opts.ltr); if (a) fails.push(`click ${step.click}: ${a} [${describe(q)}]`);
        prev = q;
      } else if (step.shot) await shot(step.shot);
      else if (step.wait) {
        await sleep(step.wait);
        const s = await now();
        // الفحص بالخلفية بيضيف عنوان الخطأ تحت السطر: المؤشر لازم يضل على سطره
        if (prev.c && s.c && s.col) { const g = gBefore(s); if (g && !sameRow(s, g)) fails.push(`after ${step.wait}ms (errors=${s.err}): caret left its row [${describe(s)}]`); }
        const a = atTyped(s, opts.ltr); if (a) fails.push(`after ${step.wait}ms: ${a} [${describe(s)}]`);
        prev = s;
      }
    }
    if (opts.last !== undefined) { const s = await now(); if (s.state !== opts.last) fails.push(`line is «${s.state}», want «${opts.last}»`); }
    report(`${tag} ${name}`, fails);
  };

  const CASES = [
    ['let', '', ['ليكن احمد = 0', { shot: 'let' }, { wait: 700 }], { last: 'ليكن احمد = 0' }],
    ['plus-assign', '', ['احمد += 1', { shot: 'plus' }, { wait: 700 }], { last: 'احمد += 1' }],
    ['if', '', ['اذا احمد = 5', { wait: 700 }]],
    ['digits', '', ['ليكن احمد = 12345', { shot: 'digits' }, { wait: 700 }], { last: 'ليكن احمد = 12345' }],
    ['decimal', '', ['ليكن س = 3.14', { shot: 'decimal' }]],
    ['number-first', '', ['12 + 3']],
    ['spaces-after-number', '', ['ليكن س = 12 + 3 + س']],
    ['mid-line', 'ليكن عمر = ‸ + سنة', ['18', { shot: 'mid' }], { last: 'ليكن عمر = 18 + سنة' }],
    ['mid-number', 'ليكن عمر = 1‸5 + سنة', ['234'], { last: 'ليكن عمر = 12345 + سنة' }],
    ['latin', '', ['اطبع total', { shot: 'latin' }, { wait: 500 }]],
    ['latin-digits', '', ['ليكن x1 = 25']],
    ['latin-comment', '', ['ليكن س = 3 -- note v2']],
    ['arabic-comment', '', ['-- رقم 12', { shot: 'comment' }]],
    ['arabic-indic', '', ['ليكن س = ٤٥٦', { shot: 'indic' }]],
    ['persian-digits', '', ['ليكن س = ۴۵۶']],
    ['parens', '', ['اطبع (5', { shot: 'paren' }, ')', ' + [12', ']']],
    ['quotes', '', ['اطبع "ص 3', { shot: 'quote' }, '4"']],
    ['enter', '', ['ليكن س = 12', { key: 'Enter' }, 'اطبع س + 34', { wait: 700 }, { key: 'Enter' }, '5']],
    ['indent', '', ['لكل ع من 1 إلى 10', { key: 'Enter' }, 'اطبع 7', { shot: 'indent' }, { key: 'Enter' }, '89']],
    ['error-line', 'ليكن س = 1\n‸\nاطبع س', ['احمد += 12', { wait: 900 }, '3', { wait: 900 }]],
    ['popup', 'ليكن مجموع = 1\n‸', ['اطبع مج', { wait: 300 }, { key: 'Escape' }, 'موع + 12']],
    ['end-key', 'ليكن عمر = 18‸', [{ key: 'ArrowRight' }, { key: 'End' }, { shot: 'end' }, '97'], { last: 'ليكن عمر = 1897' }],
    ['end-from-start', '‸ليكن السعر = 125.5 + 7', [{ key: 'End' }, '5'], { last: 'ليكن السعر = 125.5 + 75' }],
    ['end-latin-comment', '‸ليكن total = 3 -- note (v2)', [{ key: 'End' }, { shot: 'end-latin' }, 'zz']],
    ['ctrl-end', '‸ليكن س = 1\nليكن ص = 42', [{ key: 'End', mod: 2 }, '3'], { last: 'ليكن ص = 423' }],
    ['click-past-end', '‸ليكن عمر = 18', [{ click: 'past' }, { shot: 'click' }, '9'], { last: 'ليكن عمر = 189' }],
    ['click-just-past-end', '‸ليكن عمر = 18', [{ click: 'just-past' }, '9'], { last: 'ليكن عمر = 189' }],
    ['click-left-of-number', '‸ليكن عمر = 18', [{ click: 'number-left' }, '9'], { last: 'ليكن عمر = 189' }],
    ['backspace', '', ['ليكن س = 1234', { key: 'Backspace' }, { shot: 'backspace' }, { key: 'Backspace' }, '56', { key: 'Backspace' }, { key: 'Backspace' }, { key: 'Backspace' }, { key: 'Backspace' }, '7'], { last: 'ليكن س = 7' }],
    ['delete', 'ليكن س = 1‸234', [{ key: 'Delete' }, '9'], { last: 'ليكن س = 1934' }],
    ['undo', '', ['ليكن س = 12', { wait: 800 }, '34', { key: 'z', mod: 2 }, '5']],
    ['redo', '', ['ليكن س = 12', { wait: 800 }, '34', { key: 'z', mod: 2 }, { key: 'y', mod: 2 }, '5'], { last: 'ليكن س = 12345' }],
    // سطر تحته عنوان خطأ: المؤشر ما بينزل عليه
    ['error-backspace', '', ['ليكن س = 12', { key: 'Backspace' }, { key: 'Backspace' }, { wait: 900 }, { shot: 'error-backspace' }, '7'], { last: 'ليكن س = 7' }],
    ['error-end', 'ليكن عمر = ‸\nاطبع 1', [{ wait: 900 }, { key: 'Home' }, { key: 'End' }, { shot: 'error-end' }, '5']],
    ['error-arrow', 'ليكن عمر = ‸\nاطبع 1', [{ wait: 900 }, { key: 'ArrowRight' }, { key: 'ArrowLeft' }, '5']],
    ['tab-accept', 'ليكن total = 1\n‸', ['اطبع to', { wait: 300 }, { key: 'Tab' }, { wait: 100 }, ' + 2']],
    ['slash-comma', '', ['اطبع 6\\', '3', ' + 12,']],
    // علامة الإغلاق المكتوبة فوق اللي انضافت لحالها (بلا تغيير بالنص)، وEnd بعد نص لاتيني
    ['latin-string', '', ['اطبع "ab', '"', { shot: 'latin-string' }]],
    ['latin-parens', '', ['اطبع مربع(ab', ')']],
    ['end-latin-string', '‸اطبع "Hello"', [{ key: 'End' }]],
  ];

  const only = (process.env.CARET_ONLY || '').split(',').filter(Boolean);
  const runAll = async (tag, names, extra = {}) => {
    for (const [name, init, steps, opts] of CASES) {
      if ((names && !names.includes(name)) || (only.length && !only.includes(name))) continue;
      await run(tag, name, init, steps.filter((s) => shots && tag === '[1280]' ? true : !s.shot), { ...opts, ...extra });
    }
  };

  await open();
  await runAll('[1280]');

  // الخطوط والأحجام وكثافة الشاشة (ويندوز 125٪ و150٪) والعرض الضيق والإعدادات
  const SOME = ['error-backspace', 'error-end', 'let','digits', 'decimal', 'mid-line', 'parens', 'quotes', 'enter', 'end-key', 'click-past-end', 'backspace', 'error-line', 'latin'];
  for (const [tag, o] of [
    ['[dpr 1.25]', { dpr: 1.25 }],
    ['[dpr 1.5, 900]', { dpr: 1.5, width: 900 }],
    ['[400]', { width: 400 }],
    ['[naskh 26 plex-digits]', { query: 'font=naskh&latin=plex&fs=26' }],
    ['[kufi 14 lh2.3]', { query: 'font=kufi&fs=14&lh=2.3' }],
    ['[no suggest, no pairs]', { query: 'suggest=off&pairs=off' }],
    ['[each line]', { query: 'lines=each' }],
  ]) { if (only.length) break; await open(o); await runAll(tag, SOME); }

  if (!only.length) {
    // «اتجاه كل سطر لحاله»: سطر لاتيني (يسار-ليمين) فيه رقم وعربي
    await open({ query: 'lines=each' });
    await run('[each line]', 'ltr-line', '', ['total = 125', { key: 'Enter' }, 'x = 7'], { ltr: true });
    await run('[each line]', 'ltr-line-end', '‸total = 125', [{ key: 'End' }, '6'], { ltr: true, last: 'total = 1256' });

    // سطر طويل أعرض من المحرر (المحرر بلا التفاف: بيتمرّر أفقيًا)
    await open({ width: 500 });
    await run('[500]', 'long-line', '', ['ليكن المجموع الكلي لكل الطلاب بالصف = 100 + 2000 + 30000'], {});

    // سطر «نهج›» (التفاف): المؤشر بعد الرقم على نفس القطعة المرئية
    await open({ width: 700 });
    await ev('window.__app.settings.set({ repl: true }), window.__app.cons.focusRepl()'); // سطر الجلسة مطفي افتراضيًا
    const fails = [];
    let rows = new Set();
    for (const ch of 'اطبع 1234567 + 7654321 + 1111111 + 2222222 + 3333333 + 4444444 + 5555555 + 66') {
      await typeKey(ch);
      const s = await ev('__caret.repl()'), g = s.g[s.g.length - 1];
      s.col = s.text.length; s.n = 1; s.box = { t: g.t - 6, b: g.b + 6 };
      rows.add(px(g.t / 10));
      if (ch === ' ') continue; // المسافة عند طرف الالتفاف ما إلها عرض
      const a = atTyped(s); if (a) fails.push(`typing «${ch}»: ${a} [«${s.text}»]`);
    }
    report('[700 repl]', fails);
    check('[700 repl] the line really wrapped', rows.size > 1, `rows=${rows.size}`);
  }

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
