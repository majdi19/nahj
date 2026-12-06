// الأقسام الملوّنة (src/blocks.js) بكروم headless على dist/: الأصناف والأسماء، التلوين، الطي (والسهم على الجهة الصح)، الخريطة
// والقفز، التحديث مع الكتابة، البرنامج الصغير، الإعداد، التباين بكل الأوضاع، الهاتف 375 و360، وسرعة الكتابة على 5000 سطر.
// تشغيل: node scripts/blocks-e2e.mjs [مجلد لقطات]
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info !== '' ? '  ' + info : ''}`); if (!ok) bad++; };
const q = JSON.stringify;

const SAMPLE = `-- إعدادات اللعبة
ليكن عرض_المربع = 40
ليكن لون_المربع = "#ff8800"

نوع طالب له اسم و علامة

-- حساب المعدل
عرّف معدل علامات_الصف
    ليكن المجموع_كله = 0
    لكل علامة في علامات_الصف
        المجموع_كله = المجموع_كله + علامة
    أرجع المجموع_كله / طول علامات_الصف

عرّف مربع_ س مع ص
    اطبع "@مستطيل {س} {ص} {عرض_المربع} {عرض_المربع} {لون_المربع}"

عرّف ارسم_المشهد ص
    مربع_ 10 مع ص
    مربع_ 60 مع ص

عرّف رحّب تحية
    ليكن اسمك = اسأل "شو اسمك؟"
    اطبع "{تحية} يا {اسمك}"

-- علامات الصف
ليكن الصف = قائمة 90 و 80 و 70
اطبع معدل الصف
`;
const WANT = [['إعدادات اللعبة', 'calc'], ['طالب', 'data'], ['معدل', 'calc'], ['مربع_', 'draw'], ['ارسم_المشهد', 'draw'], ['رحّب', 'input'], ['علامات الصف', 'data']];
const filler = (n) => Array.from({ length: n }, (_, i) => `عرّف دالة${i} س\n    ليكن ن = س + ${i}\n    ليكن م = ن * 2\n    أرجع م\n`).join('\n');
const LONG = SAMPLE + '\n' + filler(30) + '\n-- آخر قسم\nاطبع دالة0 1\n';

const server = await startServer(), PORT = server.port;
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 420000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = async (width, height, phone = false) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: phone, screenWidth: width, screenHeight: height });
    await c.send('Emulation.setTouchEmulationEnabled', { enabled: phone, ...(phone ? { maxTouchPoints: 5 } : {}) });
    await sleep(300);
  };
  const until = async (expr, ms = 5000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const open = async (theme = 'light') => {
    await ev('localStorage.clear(); sessionStorage.clear()').catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&theme=${theme}&t=${Date.now()}` });
    await sleep(300);
    await until('!!window.__lang', 20000);
    await ev('document.fonts.ready.then(() => true)');
    await ev('window.__app.cons.stop()'); await sleep(200); await ev('window.__app.cons.clearSheet()');
  };
  const load = async (src) => { await ev(`window.__app.loadText(${q(src)}, 'تجربة.nahj', null)`); await sleep(600); };
  const items = () => ev(`[...document.querySelectorAll('#blockmap .bm-item')].map((e) => [e.textContent, [...e.classList].find((x) => x.startsWith('bm-') && x !== 'bm-item').slice(3)])`);
  const mapShown = () => ev(`(() => { const m = document.getElementById('blockmap'); return !m.hidden && getComputedStyle(m).display !== 'none'; })()`);
  const lineEl = (text) => `[...document.querySelectorAll('#editor .cm-line')].find((l) => l.textContent.startsWith(${q(text)}))`;
  const kindOf = (text) => ev(`(() => { const l = ${lineEl(text)}; if (!l) return null; return [...l.classList].find((x) => x.startsWith('cm-blk-'))?.slice(7) ?? ''; })()`);
  const lines = () => ev(`document.querySelectorAll('#editor .cm-line').length`);
  const rect = (expr) => ev(`(() => { const e = ${expr}; if (!e) return null; const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom, w: r.width, h: r.height, x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  const click = async (x, y) => {
    for (const type of ['mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
    await sleep(200);
  };
  const tapAt = async (x, y) => {
    await c.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await c.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await sleep(250);
  };
  /** سهم الطي اللي على نفس ارتفاع السطر */
  const arrowOf = (text) => rect(`(() => { const l = ${lineEl(text)}.getBoundingClientRect(); return [...document.querySelectorAll('#editor .blk-arrow')].find((a) => { const r = a.getBoundingClientRect(); return r.height && Math.abs(r.top - l.top) < 6; }); })()`);
  const itemRect = (name) => rect(`[...document.querySelectorAll('#blockmap .bm-item')].find((e) => e.textContent === ${q(name)})`);
  const cursorLine = () => ev(`(() => { const v = __editor; return v.state.doc.lineAt(v.state.selection.main.head).text; })()`);
  const visible = (text) => ev(`(() => { const l = ${lineEl(text)}; if (!l) return false; const r = l.getBoundingClientRect(), s = document.querySelector('#editor .cm-scroller').getBoundingClientRect(); return r.top >= s.top - 1 && r.bottom <= s.bottom + 1; })()`);
  const shot = async (name) => { if (!shots) return; await sleep(300); const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };

  // ═════ 1. الأصناف والأسماء والتلوين ═════
  await size(1280, 860);
  await open();
  await load(SAMPLE);
  check('the sample has no lint errors', (await ev(`document.querySelectorAll('#editor .cm-wave, #editor .cm-wave-warn').length`)) === 0, await ev(`[...document.querySelectorAll('#editor .cm-errtitle')].map((e) => e.textContent).join(' | ')`));
  check('the map is shown', await mapShown());
  check('block names and kinds', q(await items()) === q(WANT), q(await items()));
  check('function line is tinted by kind (input)', (await kindOf('عرّف رحّب')) === 'input', await kindOf('عرّف رحّب'));
  check('a comment above a function belongs to it', (await kindOf('-- حساب المعدل')) === 'calc');
  check('indented body lines are tinted', (await kindOf('    مربع_ 60')) === 'draw');
  check('blank line between blocks is not tinted', await ev(`[...document.querySelectorAll('#editor .cm-line')].filter((l) => !l.textContent).every((l) => !l.classList.contains('cm-blk'))`));
  const ed = await rect(`document.querySelector('#editor')`), map = await rect(`document.getElementById('blockmap')`);
  check('the map sits to the left of the editor (RTL end side)', map.r <= ed.l + 1 && map.w <= 140, q({ ed, map }));
  const legend = await ev(`[...document.querySelectorAll('.bm-key')].map((e) => e.textContent)`);
  check('the legend names the four kinds', legend.length === 4, q(legend));
  await shot('desktop-light');

  // ═════ 2. الطي ═════
  const arrow = await arrowOf('عرّف معدل');
  const num = await rect(`[...document.querySelectorAll('#editor .cm-lineNumbers .cm-gutterElement')].find((e) => e.textContent === '8')`);
  const text = await rect(lineEl('عرّف معدل'));
  check('the fold arrow is on the right, between the line numbers and the text', !!arrow && arrow.l >= text.r - 1 && arrow.r <= num.l + 1, q({ arrow, num, text }));
  check('only block headers have an arrow', (await ev(`[...document.querySelectorAll('#editor .blk-arrow')].filter((a) => a.getBoundingClientRect().height && a.closest('.cm-gutterElement').style.visibility !== 'hidden').length`)) === 6);
  const before = await lines();
  if (arrow) await click(arrow.x, arrow.y);
  check('clicking the arrow folds the function body', (await until(`!!document.querySelector('#editor .cm-foldPlaceholder')`)) && (await lines()) === before - 4, `${before} -> ${await lines()}`);
  check('the folded header stays, with a line count', (await ev(`document.querySelector('#editor .cm-foldPlaceholder').textContent`)) === '⋯ 4' && !!(await rect(lineEl('عرّف معدل'))));
  check('the folded arrow points to the reading direction', (await ev(`document.querySelector('#editor .blk-arrow.shut')?.textContent`)) === '◂');
  check('folding does not change the text', (await ev('__editor.state.doc.toString()')) === SAMPLE);
  await shot('desktop-folded');
  const ph = await rect(`document.querySelector('#editor .cm-foldPlaceholder')`);
  await click(ph.x, ph.y);
  check('clicking the placeholder unfolds', (await lines()) === before);

  // ═════ 3. الخريطة والقفز ═════
  await load(LONG);
  check('a long program lists every block', (await items()).length === WANT.length + 31, String((await items()).length));
  const target = await itemRect('دالة20');
  await ev(`[...document.querySelectorAll('#blockmap .bm-item')].find((e) => e.textContent === 'دالة20').scrollIntoView({ block: 'center' })`);
  const t2 = await itemRect('دالة20');
  check('the map item exists', !!target && !!t2);
  await click(t2.x, t2.y);
  check('clicking a map item jumps to its block', (await cursorLine()) === 'عرّف دالة20 س' && (await until(`!!(${lineEl('عرّف دالة20')})`)) && (await until(`(() => { const l = ${lineEl('عرّف دالة20')}; if (!l) return false; const r = l.getBoundingClientRect(), s = document.querySelector('#editor .cm-scroller').getBoundingClientRect(); return r.top >= s.top - 1 && r.bottom <= s.bottom + 1; })()`, 2000)), q({ line: await rect(lineEl('عرّف دالة20')), box: await rect(`document.querySelector('#editor .cm-scroller')`) }));
  check('the current block is marked in the map', (await ev(`document.querySelector('#blockmap [aria-current]')?.textContent`)) === 'دالة20');
  check('the editor has focus after the jump', await ev('__editor.hasFocus'));
  // قسم مطوي: القفز إله بيفتحه
  const a20 = await arrowOf('عرّف دالة20');
  await click(a20.x, a20.y);
  check('folded before the jump', await ev(`!!document.querySelector('#editor .cm-foldPlaceholder')`));
  const t3 = await itemRect('دالة20');
  await click(t3.x, t3.y);
  check('jumping to a folded block opens it', await ev(`!document.querySelector('#editor .cm-foldPlaceholder')`));

  // ═════ 4. التحديث مع الكتابة ═════
  await load(SAMPLE);
  await ev(`(() => { const v = __editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length } }); })()`);
  await c.send('Input.insertText', { text: '\nعرّف جديدة س\n    أرجع س + 1\n' });
  check('a new function shows up in the map', await until(`[...document.querySelectorAll('#blockmap .bm-item')].some((e) => e.textContent === 'جديدة' && e.classList.contains('bm-calc'))`), q(await items()));
  await ev(`(() => { const v = __editor, at = v.state.doc.toString().indexOf('    أرجع س + 1'); v.dispatch({ changes: { from: at, insert: '    ليكن ج = اسأل "؟"\\n' } }); })()`);
  check('adding «input» to a function changes its colour', (await until(`[...document.querySelectorAll('#blockmap .bm-item')].some((e) => e.textContent === 'جديدة' && e.classList.contains('bm-input'))`)) && (await kindOf('عرّف جديدة')) === 'input');
  await ev(`__editor.dispatch({ changes: { from: 0, insert: '\\n\\n' } })`);
  await sleep(50);
  check('colours follow the lines right away (before the recompute)', (await kindOf('عرّف رحّب')) === 'input' && (await kindOf('عرّف معدل')) === 'calc');
  await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'z', code: 'KeyZ', windowsVirtualKeyCode: 90, modifiers: 2 });
  await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'z', code: 'KeyZ', windowsVirtualKeyCode: 90, modifiers: 2 });

  // ═════ 5. البرنامج الصغير، والألسنة، والإعداد ═════
  await load('ليكن س = 1\nاطبع س\n');
  check('a tiny program has no map, no tint, no fold gutter', !(await mapShown()) && (await ev(`!document.querySelector('#editor .cm-blk') && !document.querySelector('#editor .cm-has-blocks') && !document.querySelector('#editor .cm-foldGutter')?.getClientRects().length`)));
  await load('عرّف أ س\n    ليكن ب = س\n    ليكن ج = ب\n    ليكن د = ج\n    ليكن ه1 = د\n    ليكن و1 = ه1\n    ليكن ز = و1\n    أرجع ز\n');
  check('one single block stays plain', !(await mapShown()) && (await ev(`!document.querySelector('#editor .cm-blk')`)));
  await load(SAMPLE);
  await ev(`window.__app.registry.commands.run('file.new')`); await sleep(500);
  check('a new empty tab hides the map', !(await mapShown()));
  await ev(`window.__app.registry.commands.run('tab.prev')`); await sleep(500);
  check('back to the program: the map returns', (await mapShown()) && q(await items()) === q(WANT), q(await items()));
  await ev(`window.__app.settings.set({ blocks: false })`); await sleep(300);
  check('the setting hides tint, map and fold arrows', !(await mapShown()) && (await ev(`!document.querySelector('#editor .cm-blk') && !document.querySelector('#editor .cm-foldGutter')`)));
  await ev(`window.__app.settings.set({ blocks: true })`); await sleep(300);
  check('turning it on brings them back', (await mapShown()) && (await kindOf('عرّف رحّب')) === 'input');
  await ev(`window.__app.settings.set({ blocks: false })`);
  await ev(`window.__app.registry.commands.run('tab.next')`); await sleep(300);
  await ev(`window.__app.settings.set({ blocks: true })`); await sleep(100);
  await ev(`window.__app.registry.commands.run('tab.prev')`); await sleep(500);
  check('a tab that was away while the setting changed follows it', (await mapShown()) && (await kindOf('عرّف رحّب')) === 'input');
  await ev(`window.__app.registry.commands.run('settings.open')`); await sleep(300);
  check('the setting is listed in the settings dialog', await ev(`[...document.querySelectorAll('.st-lab')].some((e) => e.textContent === 'أقسام ملوّنة وخريطة البرنامج')`));

  // ═════ 6. التباين بكل الأوضاع ═════
  for (const theme of ['light', 'dark', 'sepia', 'contrast', 'contrast-light']) {
    await open(theme);
    await load(SAMPLE);
    const r = await ev(`(() => {
      const cv = document.createElement('canvas'); cv.width = cv.height = 1;
      const g = cv.getContext('2d', { willReadFrequently: true });
      const rgb = (color, under) => { g.clearRect(0, 0, 1, 1); if (under) { g.fillStyle = under; g.fillRect(0, 0, 1, 1); } g.fillStyle = color; g.fillRect(0, 0, 1, 1); return [...g.getImageData(0, 0, 1, 1).data].slice(0, 3); };
      const lum = (c) => { const [r, g2, b] = c.map((v) => v / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g2 + 0.0722 * b; };
      const cr = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
      const css = getComputedStyle(document.documentElement), bg = css.getPropertyValue('--bg').trim();
      let worst = 99, worstDrop = 1, fg = 99, bar = 99, n = 0, lost = 0;
      for (const line of document.querySelectorAll('#editor .cm-line.cm-blk:not(.cm-activeLine)')) {
        const tint = getComputedStyle(line).backgroundColor, plain = rgb(bg), tinted = rgb(tint, bg);
        for (const s of [line, ...line.querySelectorAll('span')]) {
          if (!s.textContent.trim()) continue;
          const col = rgb(getComputedStyle(s).color, bg);
          const now = cr(col, tinted), was = cr(col, plain);
          worst = Math.min(worst, now); worstDrop = Math.min(worstDrop, now / was); n++;
          if (now < Math.min(was * 0.9, 7)) lost++; // يا أغلب تباينه الأصلي، يا فوق 7 (AAA)
        }
        fg = Math.min(fg, cr(rgb(css.getPropertyValue('--fg').trim()), tinted));
        bar = Math.min(bar, cr(rgb(/(rgb|color)\\([^)]*\\)|#[0-9a-f]+/i.exec(getComputedStyle(line).boxShadow)?.[0] ?? bg), plain));
      }
      return { n, lost, fg: +fg.toFixed(2), worst: +worst.toFixed(2), drop: +worstDrop.toFixed(3), bar: +bar.toFixed(2) };
    })()`);
    console.log(`  ${theme}: text on tint ${r.fg}, weakest token ${r.worst} (kept ${Math.round(r.drop * 100)}% of its plain contrast), side bar ${r.bar}`);
    check(`${theme}: tint keeps text contrast`, r.n > 20 && r.fg >= 7 && r.lost === 0, q(r));
    check(`${theme}: the side bar is visible against the background`, r.bar >= 3, q(r));
    await shot(`theme-${theme}`);
  }

  // ═════ 7. الهاتف ═════
  for (const [w, h] of [[375, 667], [360, 640]]) {
    await size(w, h, true);
    await open('dark');
    await load(SAMPLE);
    await ev('document.activeElement?.blur()');
    const fit = await ev(`({ sw: document.documentElement.scrollWidth, vw: innerWidth, ed: document.getElementById('editor').getBoundingClientRect().width })`);
    check(`${w}: no horizontal overflow, the editor keeps the full width`, fit.sw <= fit.vw && fit.ed >= w - 1, q(fit));
    const btn = await rect(`document.querySelector('.bm-toggle')`);
    check(`${w}: the map is one small button, list closed`, !!btn && btn.w >= 40 && btn.h >= 40 && btn.w <= 48 && btn.l >= 0 && (await ev(`!document.querySelector('.bm-panel').getClientRects().length`)), q(btn));
    check(`${w}: the button does not cover the start of the lines`, btn.r < w / 3);
    await shot(`phone-${w}`);
    await tapAt(btn.x, btn.y);
    const panel = await rect(`document.querySelector('.bm-panel')`);
    check(`${w}: tapping opens the list inside the screen`, !!panel && panel.w > 100 && panel.w <= w * 0.76 && panel.l >= 0 && panel.b <= h, q(panel));
    check(`${w}: rows are touch size`, await ev(`[...document.querySelectorAll('.bm-item')].every((e) => e.getBoundingClientRect().height >= 40)`));
    await shot(`phone-${w}-map`);
    const it = await itemRect('رحّب');
    await tapAt(it.x, it.y);
    check(`${w}: tapping a block jumps, closes the list and keeps the keyboard down`, (await cursorLine()) === 'عرّف رحّب تحية' && (await ev(`!document.querySelector('.bm-panel').getClientRects().length && !__editor.hasFocus`)) && (await visible('عرّف رحّب')), await cursorLine());
    const a = await arrowOf('عرّف رحّب');
    check(`${w}: the fold arrow is tappable`, !!a && a.w >= 24 && a.h >= 28, q(a));
    if (a) await tapAt(a.x, a.y);
    check(`${w}: tapping the arrow folds`, await ev(`!!document.querySelector('#editor .cm-foldPlaceholder')`));
    await shot(`phone-${w}-folded`);
  }

  // ═════ 8. سرعة الكتابة على 5000 سطر (ألف دالة) ═════
  await size(1280, 800);
  await open();
  const big = filler(1000); // 5000 سطر
  const measure = async (on) => {
    await ev(`window.__app.settings.set({ blocks: ${on} })`);
    await load(big);
    await ev(`(() => { const v = __editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(2502).to }, scrollIntoView: true }); })()`);
    await sleep(1200);
    await ev(`window.__long = []; new PerformanceObserver((l) => window.__long.push(...l.getEntries().map((e) => Math.round(e.duration)))).observe({ type: 'longtask' })`);
    const times = [];
    for (let i = 0; i < 80; i++) {
      times.push(await ev(`new Promise((res) => { const t0 = performance.now(), v = __editor, at = v.state.selection.main.head; v.dispatch({ changes: { from: at, insert: 'x' }, selection: { anchor: at + 1 }, userEvent: 'input.type' }); requestAnimationFrame(() => requestAnimationFrame(() => res(performance.now() - t0))); })`));
      await sleep(i % 20 === 19 ? 600 : 40); // وقفات: إعادة التقسيم بتشتغل
    }
    times.sort((a, b) => a - b);
    return { median: +times[40].toFixed(1), p95: +times[76].toFixed(1), long: await ev('window.__long') };
  };
  const off = await measure(false), on = await measure(true);
  console.log(`  5000 lines, keystroke to frame: off ${q(off)}  on ${q(on)}`);
  check('typing stays fast on 5000 lines with 1000 blocks', on.median <= off.median + 8 && on.p95 <= off.p95 + 16, q({ off, on }));
  check('the big program is mapped', (await items()).length === 1000);
  // كلفة الخطوة المؤجّلة لحالها: من تغيير اسم لحد ما تتحدّث الخريطة، ناقص الانتظار
  const lag = await ev(`new Promise((res) => { const v = __editor, l = v.state.doc.line(1), t0 = performance.now(); v.dispatch({ changes: { from: l.from, to: l.to, insert: 'عرّف أولى س' } }); const tick = () => (document.querySelector('#blockmap .bm-item').textContent === 'أولى' ? res(Math.round(performance.now() - t0)) : setTimeout(tick, 5)); tick(); })`);
  console.log(`  map update after an edit (includes the 250 ms wait): ${lag} ms`);
  check('the map updates soon after an edit', lag < 700, String(lag));

  check('no exceptions in the page', !errors.length, errors.join(' | '));
  c.close();
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'all passed');
process.exit(bad ? 1 : 0);
