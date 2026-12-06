// اتجاه سطر الكود بالوضع الافتراضي من الكود نفسه بس: حرف عربي برّا النصوص والتعليقات = من اليمين، وإلا من اليسار ومفروش
// على اليمين. سطر بلا كود (تعليق لحاله أو نص لحاله) بيتبع أول حرف، والسطر الفاضي من اليمين. ونفس القاعدة وإنت بتكتب، وبصدى
// «نهج›» ومقتطف الخطأ. والنص والتعليق معزولين. وضع «اتجاه مستقل لكل سطر» بيضل شغّال لما المستخدم يختاره.
// تشغيل: node scripts/linedir-e2e.mjs   (متصفح headless؛ LINEDIR_SHOT=ملف.png للقطة)
import { writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

// [النص، الاتجاه بالافتراضي، الاتجاه بوضع «لكل سطر»]
const CASES = [
  ['ليكن name = "مجدي"', 'rtl', 'rtl'],
  ['اطبع "Hello عالم"', 'rtl', 'rtl'],
  ['اطبع "Hello"', 'rtl', 'rtl'],
  ['total = 5 + 2', 'ltr', 'ltr'],
  ['print(total)', 'ltr', 'ltr'],
  ['print("مرحبا")', 'ltr', 'ltr'],
  ['    total = total - 1', 'ltr', 'ltr'],
  ['print(total) # تعليق عربي', 'ltr', 'ltr'],
  ['    print(total) # تعليق عربي', 'ltr', 'ltr'],
  ['x = 5 ليكن', 'rtl', 'ltr'],
  ['-- English comment (v2).', 'ltr', 'ltr'],
  ['# شرح: Hello عالم', 'rtl', 'rtl'],
  ['    # تعليق عربي', 'rtl', 'rtl'],
  ['# TODO: رتّب', 'ltr', 'ltr'],
  ['-- note عربي', 'ltr', 'ltr'],
  ['"Hello عالم"', 'ltr', 'ltr'],
  ['"مرحبا Hello"', 'rtl', 'rtl'],
  ['"مرحبا" + x', 'ltr', 'rtl'],
  ['print("abc', 'ltr', 'ltr'],
  ['print("مرحبا', 'ltr', 'ltr'],
  ['"مرحبا', 'rtl', 'rtl'],
  ['# 123 !', 'ltr', 'rtl'],
  ['"123 !"', 'ltr', 'rtl'],
  ['print("\\"# مرحبا")', 'ltr', 'ltr'],
  ['x = "-- عربي" # comment', 'ltr', 'ltr'],
  ['x = "{س}"', 'ltr', 'ltr'],
  ['[1, 2, 3]', 'ltr', 'rtl'],
  ['    )', 'ltr', 'rtl'],
  ['', 'rtl', 'rtl'],
  ['اطبع "Hello, World!" و name', 'rtl', 'rtl'],
];
const LINES = CASES.map((c) => c[0]);
const at = (t) => LINES.indexOf(t) + 1;

const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 180000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&pairs=off&suggest=off&hint=off&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await sleep(300);
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');

  const frame = () => ev('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))');
  const load = async (text) => { await ev(`window.__app.loadText(${JSON.stringify(text)}, 'اتجاه.nahj', null); window.__editor.focus()`); await sleep(700); await frame(); };
  // لكل سطر: dir، الاتجاه المحسوب، ومستطيل كل حرف بترتيب الكتابة
  const read = () => ev(`[...document.querySelectorAll('#editor .cm-line')].map((el) => {
    const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), g = []; let n;
    const r = document.createRange();
    while ((n = w.nextNode())) for (let i = 0; i < n.data.length; i++) { r.setStart(n, i); r.setEnd(n, i + 1); const b = r.getBoundingClientRect(); g.push({ s: n.data[i], l: b.left, r: b.right }); }
    const box = el.getBoundingClientRect(), pad = parseFloat(getComputedStyle(el).paddingRight);
    return { dir: el.getAttribute('dir'), css: getComputedStyle(el).direction, start: box.right - pad, g, text: g.map((x) => x.s).join(''),
      iso: [...el.querySelectorAll('.cm-ltr, .cm-rtl')].map((e) => ({ s: e.textContent, d: getComputedStyle(e).direction, u: getComputedStyle(e).unicodeBidi })) };
  })`);
  /** مستطيل مقطع من السطر */
  const span = (line, part) => { const i = line.text.indexOf(part), gs = line.g.slice(i, i + part.length); return { l: Math.min(...gs.map((x) => x.l)), r: Math.max(...gs.map((x) => x.r)) }; };
  const px = Math.round;

  await load(LINES.join('\n'));
  let L = await read();
  check('default setting is «كل الأسطر من اليمين»', await ev(`document.documentElement.dataset.lines === 'rtl'`));
  const dirs = (list) => JSON.stringify(list.map((l, i) => `${i + 1}:${l.css}`));
  check('direction follows the code only (strings and comments do not count); comment/string alone follows its first letter; empty is rtl', L.length === LINES.length && L.every((l, i) => l.dir === CASES[i][1] && l.css === CASES[i][1]), dirs(L));
  LINES.forEach((t, i) => {
    if (!t.trim()) return;
    const l = L[i], indent = /^\s*/.exec(t)[0].length, ink = l.g.slice(indent), right = Math.max(...ink.map((x) => x.r)), gap = l.start - right;
    check(`L${i + 1} «${t.trim()}» starts at the right edge, indentation (${indent}) on the right`, indent ? gap > 20 : Math.abs(gap) < 3, `gap ${px(gap)}`);
  });
  // السطر اللي كوده بلا عربي: حروفه من اليسار لليمين بترتيب كتابتها («print(total)» متل ما هو)
  for (const t of ['total = 5 + 2', 'print(total)', '    total = total - 1', '[1, 2, 3]']) {
    const l = L[at(t) - 1], ink = l.g.slice(/^\s*/.exec(t)[0].length);
    check(`«${t.trim()}» is drawn left to right, unchanged`, ink.every((g, k) => !k || g.l >= ink[k - 1].r - 1), JSON.stringify(ink.map((g) => g.s + px(g.l))));
  }
  for (const [t, word] of [['x = 5 ليكن', 'x'], ['اطبع "Hello"', 'اطبع'], ['ليكن name = "مجدي"', 'ليكن']]) {
    const l = L[at(t) - 1], first = span(l, word), right = Math.max(...l.g.slice(/^\s*/.exec(t)[0].length).map((x) => x.r));
    check(`«${t.trim()}»: the first word «${word}» is the rightmost`, Math.abs(first.r - right) < 2, `${px(first.r)} vs ${px(right)}`);
  }
  // سطر كوده إنجليزي وفيه نص أو تعليق عربي: الأجزاء بترتيب الكتابة من اليسار لليمين
  for (const [t, parts] of [['print("مرحبا")', ['print', '(', '"مرحبا"', ')']], ['print(total) # تعليق عربي', ['print', 'total', '# تعليق عربي']], ['"مرحبا" + x', ['"مرحبا"', '+', 'x']], ['x = "{س}"', ['x', '=', '"{س}"']], ['print("مرحبا', ['print', '(', '"مرحبا']]]) {
    const l = L[at(t) - 1], at2 = parts.map((s) => span(l, s));
    check(`«${t}»: ${parts.join(' ')} left to right`, at2.every((b, k) => !k || b.l >= at2[k - 1].r - 1), JSON.stringify(at2.map((b) => [px(b.l), px(b.r)])));
  }
  for (const [t, s, d] of [['اطبع "Hello عالم"', '"Hello عالم"', 'ltr'], ['اطبع "Hello, World!" و name', '"Hello, World!"', 'ltr'], ['ليكن name = "مجدي"', '"مجدي"', 'rtl'], ['# شرح: Hello عالم', '# شرح: Hello عالم', 'rtl'], ['-- note عربي', '-- note عربي', 'ltr'], ['# TODO: رتّب', '# TODO: رتّب', 'ltr'], ['    # تعليق عربي', '# تعليق عربي', 'rtl'], ['print("مرحبا")', '"مرحبا"', 'rtl'], ['print(total) # تعليق عربي', '# تعليق عربي', 'rtl'], ['"مرحبا" + x', '"مرحبا"', 'rtl'], ['اطبع "Hello"', '"Hello"', 'ltr']]) {
    const it = L[at(t) - 1].iso.find((x) => x.s === s);
    check(`«${s}» is one isolated run (${d})`, !!it && it.d === d && it.u === 'isolate', JSON.stringify(L[at(t) - 1].iso));
  }
  const q = L[at('اطبع "Hello, World!" و name') - 1], s9 = q.text.indexOf('"Hello, World!"');
  check('«"Hello, World!"» keeps its own order: quotes at both ends, «!» after «d»', q.g[s9].r <= q.g[s9 + 1].l + 1 && q.g[q.text.indexOf('!')].l >= q.g[q.text.indexOf('d!')].r - 1 && q.g[s9 + 14].l >= q.g[q.text.indexOf('!')].r - 1);
  if (process.env.LINEDIR_SHOT) { const s = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(process.env.LINEDIR_SHOT, Buffer.from(s.data, 'base64')); }

  // ───── وإنت بتكتب: السطر بيقلب حسب الكود وبيرجع لما ينمحي، والمؤشر لازق بآخر حرف انكتب ─────
  await load('');
  const state = async () => {
    await frame();
    const [l] = await read(), k = await ev(`(() => { const r = document.querySelector('#editor .cm-cursor-primary').getBoundingClientRect(), s = __editor.state.selection.main; return { x: r.left + 0.6, col: s.head, text: __editor.state.doc.toString() }; })()`);
    return { ...l, ...k, doc: k.text };
  };
  /** المؤشر لاصق بالحرف اللي قبله: يمين اللاتيني والرقم، يسار العربي؛ المسافة والرموز: أي طرف */
  const stuck = (p) => {
    if (!p.col) return Math.abs(p.x - p.start) < 3;
    const g = p.g[p.col - 1], ch = g.s;
    if (!/[A-Za-z0-9ء-ي]/.test(ch)) return Math.abs(p.x - g.l) < 3 || Math.abs(p.x - g.r) < 3;
    return Math.abs(p.x - (/[ء-ي]/.test(ch) ? g.l : g.r)) < 3;
  };
  const typeKey = async (ch) => { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); };
  const key = async (k, code) => { const e = { key: k, code: k, windowsVirtualKeyCode: code }; await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e }); };
  let p = await state();
  check('empty document: right to left, caret at the right', p.css === 'rtl' && Math.abs(p.x - p.start) < 3, JSON.stringify([p.css, p.x, p.start]));
  /** القاعدة المتوقعة: عربي بالكود = من اليمين؛ بلا كود = أول حرف */
  const want0 = (t) => { if (!t.trim()) return 'rtl'; const code = t.replace(/"(?:[^"\\]|\\.)*"?|(?:--|#).*$/g, ' '); return /[ء-ي]/.test(code.trim() ? code : (t.match(/\p{L}/u)?.[0] ?? '')) ? 'rtl' : 'ltr'; };
  for (const typed of ['print(5) سلام', '12 + س', 'مرحبا total', 'print("مرحبا")', 'اطبع "Hello"', 'x = س # شرح', '# شرح Hello', '-- note عربي', '"مرحبا" + x']) {
    await load('');
    const fails = [];
    let text = '';
    const step = async (what) => {
      p = await state();
      const want = want0(p.doc);
      if (p.doc !== text) fails.push(`${what}: text «${p.doc}», want «${text}»`);
      else if (p.css !== want) fails.push(`${what} «${text}»: ${p.css}, want ${want}`);
      else if (p.col !== text.length || !stuck(p)) fails.push(`${what} «${text}»: caret col ${p.col} x ${px(p.x)} not at the last char ${JSON.stringify(p.g[p.col - 1])}`);
    };
    for (const ch of typed) { await typeKey(ch); text += ch; await step(`type «${ch}»`); }
    while (text) { await key('Backspace', 8); text = text.slice(0, -1); await step('Backspace'); }
    check(`typing and erasing «${typed}»: direction follows the rule and the caret stays on the typed text`, !fails.length, fails.slice(0, 4).join(' ; ') + ` (+${Math.max(0, fails.length - 4)})`);
  }

  // سطر LTR: Home لأوله على اليسار، والأسهم بتمشي لليمين خانة خانة، وEnd على طرفه اليمين (حتى لو أوله أو وسطه نص عربي)
  for (const t of ['(5 + 20)', 'print(total)', 'print("مرحبا")', '"مرحبا" + x']) {
    await load(t);
    await key('Home', 36);
    const home = await state();
    const xs = [home.x], cols = [home.col];
    for (let i = 0; i < t.length; i++) { await key('ArrowRight', 39); const s = await state(); xs.push(s.x); cols.push(s.col); }
    const end = (await state()), left = Math.min(...end.g.map((g) => g.l)), right = Math.max(...end.g.map((g) => g.r));
    check(`«${t}»: from Home the right arrow walks every character left to right`, home.col === 0 && end.col === t.length && xs.every((x, i) => !i || x > xs[i - 1] + 1) && Math.abs(xs[0] - left) < 3 && Math.abs(xs.at(-1) - right) < 3, JSON.stringify([xs.map(px), cols, px(left), px(right)]));
    const back = [end.x];
    for (let i = 0; i < t.length; i++) { await key('ArrowLeft', 37); back.push((await state()).x); }
    check(`«${t}»: the left arrow walks the same places back`, back.reverse().every((x, i) => Math.abs(x - xs[i]) < 2), JSON.stringify([xs.map(px), back.map(px)]));
    const y = await ev(`(() => { const r = document.querySelector('#editor .cm-line').getBoundingClientRect(); return r.top + r.height / 2; })()`);
    const missed = [];
    for (const x of xs) {
      for (const type of ['mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
      await sleep(450);
      const got = (await state()).x;
      if (Math.abs(got - x) > 2) missed.push([px(x), px(got)]);
    }
    check(`«${t}»: clicking a caret place puts the caret there`, !missed.length, JSON.stringify(missed));
  }

  // «اتجاه مستقل لكل سطر» اختيار المستخدم: بيضل متل ما كان (أول حرف)، والرجوع للافتراضي بيرجّع قاعدته
  await load(LINES.join('\n'));
  await ev(`document.querySelector('#menu-look [data-lines="each"]').click()`); await sleep(400);
  L = await read();
  check('«اتجاه مستقل لكل سطر»: direction by the first letter, as before', L.every((l, i) => l.css === CASES[i][2]), dirs(L));
  await ev(`document.querySelector('#menu-look [data-lines="rtl"]').click()`); await sleep(400);
  L = await read();
  check('back to the default: the code-only rule again', L.every((l, i) => l.css === CASES[i][1]), dirs(L));

  // برّا المحرر: صدى «نهج›» ومقتطف الخطأ
  await ev(`window.__app.settings.set({ repl: true }); window.__app.cons.focusRepl()`);
  await sleep(300);
  await ev(`window.__replView.dispatch({ changes: { from: 0, to: window.__replView.state.doc.length, insert: 'اطبع "Hello عالم"' } })`);
  await frame();
  check('«نهج›» input line is right to left', await ev(`getComputedStyle(window.__replView.contentDOM.querySelector('.cm-line')).direction === 'rtl'`));
  await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await sleep(900);
  const echo = await ev(`(() => { const e = [...document.querySelectorAll('.repl-code')].at(-1); return e && { d: getComputedStyle(e).direction, u: getComputedStyle(e).unicodeBidi, s: e.textContent, bdi: [...e.querySelectorAll('bdi')].map((b) => b.dir + ':' + b.textContent) }; })()`);
  check('«نهج›» echo is right to left with the string isolated, text unchanged', !!echo && echo.d === 'rtl' && echo.u === 'isolate' && echo.s === 'اطبع "Hello عالم"' && echo.bdi.includes('ltr:"Hello عالم"'), JSON.stringify(echo));

  // صدى سطر إنجليزي صرف: من اليسار
  await ev(`window.__app.cons.focusRepl(); window.__replView.dispatch({ changes: { from: 0, to: window.__replView.state.doc.length, insert: 'total = 5' } })`);
  await key('Enter', 13);
  await sleep(900);
  const plain = await ev(`(() => { const e = [...document.querySelectorAll('.repl-code')].at(-1); return e && { d: getComputedStyle(e).direction, s: e.textContent }; })()`);
  check('«نهج›» echo of a pure English line is left to right', !!plain && plain.d === 'ltr' && plain.s === 'total = 5', JSON.stringify(plain));

  // صدى كود إنجليزي فيه نص عربي: من اليسار والنص معزول
  await ev(`window.__app.cons.focusRepl(); window.__replView.dispatch({ changes: { from: 0, to: window.__replView.state.doc.length, insert: 'print("مرحبا")' } })`);
  await frame();
  check('«نهج›» input line print("مرحبا") is left to right', await ev(`getComputedStyle(window.__replView.contentDOM.querySelector('.cm-line')).direction === 'ltr'`));
  await key('Enter', 13);
  await sleep(900);
  const mixed = await ev(`(() => { const e = [...document.querySelectorAll('.repl-code')].at(-1); return e && { d: getComputedStyle(e).direction, s: e.textContent, bdi: [...e.querySelectorAll('bdi')].map((b) => b.dir + ':' + b.textContent) }; })()`);
  check('«نهج›» echo of print("مرحبا") is left to right with the string isolated', !!mixed && mixed.d === 'ltr' && mixed.s === 'print("مرحبا")' && mixed.bdi.includes('rtl:"مرحبا"'), JSON.stringify(mixed));

  await load('total = غير_معرف');
  await ev(`document.querySelector('#run').click()`);
  let src;
  for (let i = 0; i < 60 && !src; i++) { await sleep(150); src = await ev(`(() => { const e = document.querySelector('.err-src'); return e && { d: getComputedStyle(e).direction, u: getComputedStyle(e).unicodeBidi, s: e.textContent }; })()`); }
  check('the error excerpt of a Latin-first line with Arabic code is right to left', !!src && src.d === 'rtl' && src.u === 'isolate' && src.s.startsWith('total'), JSON.stringify(src));

  await load('print(missing) # تعليق');
  await ev(`document.querySelector('#run').click()`);
  let src2;
  for (let i = 0; i < 60 && !src2?.s.startsWith('print'); i++) { await sleep(150); src2 = await ev(`(() => { const e = [...document.querySelectorAll('.err-src')].at(-1); return e && { d: getComputedStyle(e).direction, s: e.textContent }; })()`); }
  check('the error excerpt of English code with an Arabic comment is left to right', !!src2 && src2.d === 'ltr' && src2.s.startsWith('print'), JSON.stringify([src2, await ev(`[...document.querySelectorAll('.err-src')].map((e) => e.textContent)`), await ev(`document.querySelector('#console, .console, #out')?.textContent.slice(-300)`)]));

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
