// قائمة الاقتراح («اقترح»، src/complete.js) بمتصفح حقيقي: بتنفتح بعد حرفين وبـCtrl+Space، الأسهم وTab وEscape، Enter سطر جديد إلا بعد الأسهم،
// ما بتظهر بنص أو تعليق أو بعد رقم أو مع مؤشرين أو بسطر الكونسول أو بلوحة البحث، أسماء النطاق أولًا، همزة وتاء وتشكيل وال،
// داخل الشاشة بـ1280 و720 و400 (ومع الشاشة المقسومة)، الإعداد بيطفيها بالكامل، وملف 5000 سطر.
// تشغيل: node scripts/complete-e2e.mjs [مجلد_اللقطات] المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const SHOTS = process.argv[2] || process.env.COMPLETE_SHOTS || '';
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 300000);
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable'); await c.send('Runtime.enable');
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const ev = c.evaluate;
  const size = (w, h = 800) => c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await size(1280);
  const open = async (query = '', w = 1280) => {
    await size(w);
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first${query}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear()');
    await sleep(200);
  };
  const VK = { Enter: 13, Escape: 27, Tab: 9, ArrowUp: 38, ArrowDown: 40, ' ': 32, f: 70 };
  const key = async (k, mods = 0) => {
    const e = { key: k, code: k === ' ' ? 'Space' : k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k], modifiers: mods };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    if (k === 'Enter') await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(80);
  };
  const CTRL = 2;
  // كتابة بأحداث مفاتيح حقيقية (keyDown بنص): Input.insertText بيحاكي إدخال IME وبعده أول Tab ما بيوصل لمفاتيح كودميرور
const type = async (t) => { for (const ch of t) { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); await sleep(35); } };
  const until = async (expr, ms = 3000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr); if (v) return v; await sleep(50); } return v; };
  const POP = `(() => { const t = document.querySelector('.cm-tooltip-autocomplete'); if (!t) return null; const r = t.getBoundingClientRect(), ls = [...t.querySelectorAll('li')];
    return { items: ls.map((l) => l.querySelector('.cm-completionLabel')?.textContent), sel: ls.findIndex((l) => l.getAttribute('aria-selected') === 'true'), dir: getComputedStyle(t).direction,
      rect: { l: r.left, t: r.top, r: r.right, b: r.bottom }, vw: innerWidth, vh: innerHeight, desc: ls.map((l) => l.querySelector('.nc-desc')?.textContent || ''), ex: ls.map((l) => { const e = l.querySelector('.nc-ex'); return e ? getComputedStyle(e).display : ''; }) }; })()`;
  const pop = () => ev(POP);
  // كودميرور بيحط القائمة برّا الشاشة (-10000) لحد ما يقيس مكانها: بنستنّى تنحط قبل ما نفحص
  const waitPop = async (ms = 3000) => { await until(`(() => { const t = document.querySelector('.cm-tooltip-autocomplete'); return !!t?.querySelector('li') && t.getBoundingClientRect().top > -1000; })()`, ms); return pop(); };
  const noPop = async (ms = 500) => { await sleep(ms); return (await pop()) === null; };
  const setDoc = (text) => ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: ${JSON.stringify(text)} }, selection: { anchor: ${text.length} } }); v.focus(); })()`);
  const doc = () => ev('window.__editor.state.doc.toString()');
  const reset = async (text) => { await key('Escape'); await setDoc(text); await sleep(150); };

  await open();
  // ───── الفتح ─────
  await reset('');
  await type('ل');
  check('one letter does not open the list', await noPop());
  await type('ك');
  let p = await waitPop();
  check('two letters open the list', !!p && p.items.includes('لكل'), JSON.stringify(p?.items));
  check('the first item is selected', p?.sel === 0);
  await reset('');
  await type('م');
  await key(' ', CTRL);
  p = await waitPop();
  check('Ctrl+Space opens the list with one letter', !!p && p.items.length > 0);
  await key('Escape');
  check('Escape closes the list', await noPop(300));
  check('Escape did not change the text', (await doc()) === 'م');

  // ───── الأسهم وTab ─────
  const base = 'ليكن أعداد = قائمة 3 و 5\nاطبع ';
  await reset(base);
  await type('مج');
  p = await waitPop();
  check('«مج» shows مجموع first', p?.items[0] === 'مجموع', JSON.stringify(p?.items));
  check('a built-in carries description and (selected) example', !!p && p.desc[0].length > 0 && p.ex[0] === 'block', JSON.stringify({ d: p?.desc?.[0], e: p?.ex?.[0] }));
  const st0 = await ev('globalThis.__completeStatus(window.__editor)');
  await ev('window.__marker = 1; window.__klog = []; document.addEventListener("keydown", (e) => { const k = e.key; setTimeout(() => window.__klog.push(k + ":" + e.defaultPrevented), 0); }, true); document.addEventListener("keydown", (e) => { const k = e.key; setTimeout(() => window.__klog.push(k + "-bubble:" + e.defaultPrevented), 0); });');
  await key('Tab');
  check('Tab accepts the first item when no arrow was used', (await doc()) === base + 'مجموع', JSON.stringify(await doc()) + ' status-before=' + st0 + ' status-after=' + (await ev('globalThis.__completeStatus(window.__editor)')) + ' active=' + (await ev('document.activeElement.className')) + ' marker=' + (await ev('window.__marker')) + ' klog=' + (await ev('JSON.stringify(window.__klog)')));
  check('the list is closed after accepting', await noPop(300));
  await reset(base);
  await type('عد');
  await waitPop();
  await key('ArrowDown');
  p = await pop();
  check('ArrowDown moves the selection', p?.sel === 1 && p.items.length > 1, JSON.stringify(p?.items));
  const second = p?.items[1];
  await key('ArrowUp');
  check('ArrowUp moves it back', (await pop())?.sel === 0);
  await key('ArrowDown');
  await key('Tab');
  check('Tab accepts the selected item after arrows', (await doc()) === base + second, JSON.stringify(await doc()) + ' want ' + second);

  // ───── Enter ─────
  await reset(base);
  await type('عد');
  await waitPop();
  await key('Enter');
  check('Enter without arrows is a plain new line', (await doc()) === base + 'عد\n', JSON.stringify(await doc()));
  await reset(base);
  await type('عد');
  p = await waitPop();
  await key('ArrowDown');
  await key('Enter');
  check('Enter after moving with arrows accepts', (await doc()) === base + p.items[1], JSON.stringify(await doc()) + ' want ' + p.items[1]);
  await reset('');
  await type('كرر 3 مرات');
  await waitPop();
  await key('Enter');
  check('Enter keeps the auto-indent of a header (indentAfterHeader)', (await doc()) === 'كرر 3 مرات\n    ', JSON.stringify(await doc()));

  // ───── أماكن ما بتظهر فيها ─────
  await reset('اطبع "');
  await type('مجم');
  check('not inside a string', await noPop());
  await reset('-- ');
  await type('مجم');
  check('not inside a comment', await noPop());
  await reset('ليكن س = 5');
  await type('مر');
  check('not right after a digit', await noPop());
  await reset('ليكن ');
  await type('مجم');
  check('not where a new name is invented', await noPop());
  await reset('ليكن م = قائمة 1\nاطبع ');
  await ev(`(() => { const v = window.__editor, S = v.state.selection.constructor, n = v.state.doc.length; v.dispatch({ selection: S.create([S.cursor(n), S.cursor(4)], 0) }); v.focus(); })()`);
  await c.send('Input.insertText', { text: 'مج' });
  check('not with more than one cursor', await noPop());
  await reset('');
  await ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, insert: 'مجموع' } }); })()`);
  check('no list from programmatic edits', await noPop(300));

  // ───── البحث والكونسول ─────
  await reset('ليكن مجموعي = 1\n');
  await key('f', CTRL);
  await sleep(300);
  const inSearch = await ev(`(() => { const i = document.querySelector('.cm-search-panel input'); if (!i) return false; i.focus(); return document.activeElement === i; })()`);
  await c.send('Input.insertText', { text: 'مجم' });
  check('search panel opened and focused', inSearch);
  check('not in the search panel', await noPop());
  await key('Escape');
  await ev(`(() => { const r = window.__replView; if (r) r.focus(); })()`);
  await c.send('Input.insertText', { text: 'اطب' });
  check('not in the console line', await noPop());
  await ev(`window.__replView && window.__replView.dispatch({ changes: { from: 0, to: window.__replView.state.doc.length } })`);

  // ───── ترتيب أسماء النطاق ─────
  await reset('ليكن مجموعي = 0\nاطبع ');
  await type('مجم');
  p = await waitPop();
  check('a name in scope comes before the built-in', p?.items[0] === 'مجموعي' && p.items.includes('مجموع'), JSON.stringify(p?.items));
  await reset('عرّف حساب\n    ليكن سري = 1\nليكن سطر_ثاني = 2\nاطبع ');
  await type('سر');
  await sleep(500);
  p = await pop();
  check('a name of another block is not offered', !p || !p.items.includes('سري'), JSON.stringify(p?.items));
  await reset('عرّف ربع عدد_كبير\n    أرجع ');
  await type('عد');
  p = await waitPop();
  check('a parameter is offered inside its function, with its kind', p?.items[0] === 'عدد_كبير', JSON.stringify(p?.items));

  // ───── همزة وتاء وتشكيل وال ─────
  const find = async (text, typed, want, name) => {
    await reset(text); await type(typed);
    const q = await waitPop();
    check(name, !!q && q.items.slice(0, 3).includes(want), JSON.stringify(q?.items));
  };
  await find('عرّف جمع أ ب\n    ', 'ارج', 'أرجع', 'hamza: «ارج» finds أرجع');
  await find('ليكن مدرسة = "الفجر"\nاطبع ', 'مدرسه', 'مدرسة', 'taa marbuta: «مدرسه» finds مدرسة');
  await find('ليكن أعداد = قائمة 5 و 3\n', 'رتب', 'رتّب', 'tashkeel: «رتب» finds رتّب');
  await find('عرّف جمع أ ب\n    أرجع أ + ب\nاطبع ', 'الجمع', 'جمع', 'ال: «الجمع» finds جمع');
  await find('ليكن المبلغ = 0\nاطبع ', 'مبل', 'المبلغ', 'ال: «مبل» finds المبلغ');
  await find('', 'اذ', 'إذا', 'hamza: «اذ» finds إذا');

  // ───── الموضع داخل الشاشة ─────
  const inside = (q) => q && q.rect.l >= 0 && q.rect.r <= q.vw + 0.5 && q.rect.t >= 0 && q.rect.b <= q.vh + 0.5;
  const long = 'ليكن ' + 'أعداد_طويلة_جدا_جدا_جدا' + ' = قائمة 1\nاطبع ';
  for (const w of [1280, 720, 400]) {
    await open('', w);
    await reset(long);
    await type('مج');
    p = await waitPop();
    check(`popup inside the viewport at ${w}`, inside(p), JSON.stringify(p && { ...p.rect, vw: p.vw, vh: p.vh }));
    check(`popup is right-to-left at ${w}`, p?.dir === 'rtl');
    if (w === 400) {
      await key('Escape'); await reset('ليكن مبلغ = 0\n'.repeat(3) + 'اطبع '); await type('م'); await key(' ', CTRL); p = await waitPop();
      check('popup inside the viewport at 400 (several names)', inside(p), JSON.stringify(p?.rect));
      // مع الشاشة المقسومة: المحرر الثاني
      await ev(`window.__app.toggleSplit()`);
      await sleep(400);
      await ev(`(() => { const v = window.__editor; v.focus(); })()`);
      await reset('ليكن م = قائمة 1\nاطبع ');
      await type('مج');
      p = await waitPop();
      check('popup inside the viewport in split view at 400', inside(p), JSON.stringify(p?.rect));
      await ev(`window.__app.toggleSplit()`);
    }
    if (w === 720) {
      await ev(`window.__app.toggleSplit()`); await sleep(400);
      await reset('ليكن م = قائمة 1\nاطبع '); await type('مج');
      p = await waitPop();
      check('popup inside the viewport in split view at 720', inside(p), JSON.stringify(p?.rect));
      await ev(`window.__app.toggleSplit()`);
    }
  }
  const symbols = await ev(`!!document.getElementById('symbols')`);
  check('the symbol bar exists in these checks', symbols);

  // ───── الإعداد ─────
  await open('&suggest=off');
  await reset(base);
  await type('مجم');
  check('suggest=off in the URL: no list', await noPop(600));
  check('suggest=off: the source never ran', (await ev('globalThis.__completeCalls || 0')) === 0);
  await ev('window.__app.settings.set({ suggest: true })');
  await reset(base);
  await type('مجم');
  p = await waitPop();
  check('turned on from settings at run time: the list shows', !!p && p.items[0] === 'مجموع');
  await ev('window.__app.settings.set({ suggest: false })');
  await reset(base);
  await type('مجم');
  check('turned off again: no list', await noPop(600));
  await ev('window.__app.settings.set({ suggest: true })');
  check('the toggle is a command and a settings row', await ev(`!!window.__app.registry.commands.get('suggest.toggle') && !!window.__app.registry.commands.get('suggest.open') && window.__app.registry.settings.get('suggest').default === true`));

  // ───── ملف كبير ─────
  await open('');
  const filler = Array.from({ length: 5000 }, (_, i) => `ليكن حشو${i} = ${i} + 1`);
  await reset(filler.join('\n') + '\nاطبع ');
  const t0 = Date.now();
  await type('حشو49');
  p = await waitPop(4000);
  check('5000-line file: typing shows the list', !!p && p.items.some((x) => x.startsWith('حشو49')), JSON.stringify(p?.items) + ' doc=' + (await ev('window.__editor.state.doc.line(window.__editor.state.doc.lines).text')) + ' calls=' + (await ev('globalThis.__completeCalls')));
  check('5000-line file: the text is exactly what was typed', (await ev('window.__editor.state.doc.line(window.__editor.state.doc.lines).text')) === 'اطبع حشو49');
  console.log(`  (typing 5 letters at 5000 lines took ${Date.now() - t0} ms including waits)`);
  await key('Escape');
  await type('0');
  check('5000-line file: still typing after Escape', (await ev('window.__editor.state.doc.line(window.__editor.state.doc.lines).text')) === 'اطبع حشو490');

  // ───── لقطات ─────
  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    const shot = async (name) => { const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(r.data, 'base64')); };
    await open('&theme=light', 1280);
    await reset('ليكن أعداد = قائمة 3 و 5\nليكن مجموعي = 0\nاطبع '); await type('مجم'); await waitPop(); await ev(`window.__editor.focus()`); await key('ArrowDown'); await sleep(200);
    await shot('complete-light-1280');
    await open('&theme=dark', 400);
    await reset('ليكن أعداد = قائمة 3 و 5\nليكن مجموعي = 0\nاطبع '); await type('مجم'); await waitPop(); await sleep(200);
    await shot('complete-dark-400');
    check('screenshots taken', true);
  }
  check('no page exceptions', errors.length === 0, errors.join(' | ').slice(0, 300));
} catch (e) { console.log('FAIL exception', e.stack || e.message); bad++; }
clearTimeout(killer);
await chrome.close(); server.kill();
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
