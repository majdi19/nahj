// فحص design-brief-hover-division.md بكروم headless على dist/: عزل علامات العمليات (الأرقام تُقرأ من اليمين)، القسمة المعكوسة
// وقاعدة «\», بطاقة التلميح. تشغيل: node scripts/hover-division-e2e.mjs [outDir لقطات]
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const T0 = Date.now();
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${((Date.now() - T0) / 1000).toFixed(0)}s ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const BS = String.fromCharCode(92);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const open = async (q = '', w = 1174) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 1, mobile: false });
    await ev(`window.__app && window.__app.loadText(__editor.state.doc.toString(), 'x.l0', null)`).catch(() => {});
    ev(`window.__stale = 1`).catch(() => {}); // علامة على الصفحة القديمة، بلا انتظار (التنقل بينبعت فورًا وراها)
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first${q}&t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!window.__stale && !!window.__lang`).catch(() => false)) break; }
    await sleep(500);
  };
  const shot = async (name) => { if (!shots) return; const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const loadEd = async (code) => { await ev(`window.__app.cons.stop(); window.__app.loadText(${JSON.stringify(code)}, 'ت.l0', null); __editor.focus()`); await sleep(300); };
  const waitFor = async (expr, ms = 4000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(60); };
  const move = (x, y) => c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });

  await open('&colours=b&theme=dark');

  // ═════════ 0. عزل العمليات: المعامل الأول على اليمين بكل الصيغ ═════════
  const CASES = ['اطبع 6/3', 'اطبع 6 / 3', 'اطبع س/2', 'اطبع ٦/٣', 'اطبع 7-2', 'اطبع 6//3', 'اطبع 6+3', 'اطبع 6*3', 'اطبع 6%3'];
  await loadEd(CASES.join('\n'));
  const order = await ev(`(() => { const d = __editor.state.doc, out = []; for (let n = 1; n <= d.lines; n++) { const l = d.line(n), t = l.text; const m = t.match(/(\\S+?)(\\/\\/|[-+*\\/%])(\\S+)$/) || t.match(/(\\S+) (\\/|[-+*%]) (\\S+)$/); const ia = t.indexOf(m[1], 3), ib = t.lastIndexOf(m[3]); const a = __editor.coordsAtPos(l.from + ia, 1), b = __editor.coordsAtPos(l.from + ib, 1); out.push({ t, a: Math.round(a.left), b: Math.round(b.left), ok: a.left > b.left }); } return out; })()`);
  for (const o of order) check(`first operand on the RIGHT: ${o.t}`, o.ok, `${o.a} vs ${o.b}`);
  const noInline = await ev(`![...document.querySelectorAll('.cm-line *')].some((e) => /isolate/.test(e.getAttribute('style') || '') || getComputedStyle(e).display === 'inline-block')`);
  check('no inline isolate styles / inline-block around numbers or operators', noInline);
  await shot('division-lines-dark');

  // ═════════ 1. القسمة المعكوسة ═════════
  await loadEd('اطبع 6 / 3\nاطبع 7 // 2\nاطبع "12/5"\n-- و/أو\nليكن س = 4\nس /= 2\nprint(1/2)');
  const mir = await ev(`(() => { const t = [...document.querySelectorAll('.cm-content .op-div')].map((e) => e.textContent + '@' + [...document.querySelectorAll('.cm-line')].findIndex((l) => l.contains(e))); return { t, family: getComputedStyle(document.querySelector('.cm-content .op-div')).fontFamily }; })()`);
  check('mirrored on operators in Arabic lines only: «/» «//» «/=» (lines 0, 1, 5), not strings/comments/Latin', mir.t.join(',') === '/@0,//@1,/=@5', mir.t.join(','));
  check('uses the custom slash font', mir.family.startsWith('"Noon Slash"'), mir.family);
  check('document text is still plain U+002F', await ev(`__editor.state.doc.toString().includes('6 / 3') && ![...document.querySelectorAll('.op-div')].some((e) => e.textContent.includes('\\u2215'))`));
  await shot('division-mirrored-dark');
  // ضغط المفتاح «\\»
  await loadEd('اطبع 6 ');
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`);
  await type(BS); await type(' 3');
  check('typing «\\» between operands in an Arabic line inserts «/»', (await ev(`__editor.state.doc.toString()`)) === 'اطبع 6 / 3', await ev(`__editor.state.doc.toString()`));
  await loadEd('اطبع "ab');
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`);
  await type(BS);
  check('inside a string «\\» stays «\\»', (await ev(`__editor.state.doc.toString()`)) === 'اطبع "ab' + BS, await ev(`__editor.state.doc.toString()`));
  await loadEd('-- ملاحظة ');
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`);
  await type(BS);
  check('inside a comment «\\» stays «\\»', (await ev(`__editor.state.doc.toString()`)) === '-- ملاحظة ' + BS);
  // لوحة بايثون والدليل واقتباس الخطأ
  await loadEd('اطبع 6 / 3'); await ev(`document.getElementById('topy').click()`);
  await sleep(1200);
  check('Python panel is never mirrored', await ev(`document.querySelector('#py-code .op-div') === null`));
  await ev(`document.getElementById('py-close').click()`);
  await loadEd('اطبع 6 / 0');
  await ev(`window.__app.runProgram()`);
  await waitFor(`!!document.querySelector('.err-src')`, 8000);
  check('error-card source quote mirrors the slash too (.err-src)', await ev(`!!document.querySelector('.err-src .op-div')`));
  await shot('division-error-quote-dark');
  await ev(`document.getElementById('btn-guide').click()`); await sleep(300);
  await ev(`(() => { const q = document.getElementById('g-q'); q.value = 'قسمة'; q.dispatchEvent(new Event('input', { bubbles: true })); })()`); await sleep(500);
  check('guide entry name «/» is mirrored', await ev(`!!document.querySelector('.g-name .op-div')`));
  await ev(`document.querySelector('.g-head').click()`); await sleep(300);
  check('guide «الصيغة» line is mirrored', await ev(`!!document.querySelector('.g-syn .op-div')`));
  await shot('division-guide-dark');
  await ev(`document.getElementById('btn-guide').click()`); await sleep(200);

  // الإعداد: إيقاف الانعكاس
  await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(100);
  await ev(`document.getElementById('opt-mirror').click()`); await sleep(200);
  await loadEd('اطبع 6 / 3\nاطبع 7 // 2');
  const off = await ev(`getComputedStyle(document.querySelector('.cm-content .op-div')).fontFamily`);
  check('setting off: the plain slash glyph is used', !off.startsWith('"Noon Slash"'), off);
  await ev(`window.__app.registry.commands.run('menu.look')`);
  await shot('division-mirror-off-dark');
  await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(100);
  await ev(`document.getElementById('opt-mirror').click()`); await sleep(100);
  await ev(`window.__app.registry.commands.run('menu.look')`);

  // ═════════ 2. بطاقة التلميح ═════════
  await loadEd('ليكن فواكه = قائمة "تفاح" و "موز"\nعرّف مربع ن\n    أرجع ن * ن\nليكن م = 5\nاطبع مربع م');
  const rectOf = (needle, line) => ev(`(() => { const d = __editor.state.doc, l = d.line(${line}), i = l.text.indexOf(${JSON.stringify(needle)}); const a = __editor.coordsAtPos(l.from + i, 1), b = __editor.coordsAtPos(l.from + i + ${[...needle].length}, -1); return { x: Math.round((a.left + b.left) / 2), y: Math.round((a.top + a.bottom) / 2), top: a.top, bottom: a.bottom }; })()`);
  const kw = await rectOf('عرّف', 2);
  await move(5, 5); await sleep(100);
  await move(kw.x, kw.y);
  await sleep(250);
  check('card is not shown before 400 ms', await ev(`!document.querySelector('.hover-card')`));
  await sleep(350);
  check('card appears after 400 ms of stillness (keyword)', await waitFor(`!!document.querySelector('.hover-card')`, 1000));
  const cardInfo = await ev(`(() => { const e = document.querySelector('.hover-card'); if (!e) return null; const r = e.getBoundingClientRect(), cs = getComputedStyle(e); return { w: r.width, top: r.top, bottom: r.bottom, br: cs.borderRadius, pe: cs.pointerEvents, text: e.innerText }; })()`);
  check('card: border-radius 6px, width 200-360, pointer-events none', cardInfo && cardInfo.br === '6px' && cardInfo.w >= 199 && cardInfo.w <= 361 && cardInfo.pe === 'none', JSON.stringify(cardInfo));
  check('card never covers the hovered line (below it)', cardInfo && (cardInfo.top >= kw.bottom + 4 || cardInfo.bottom <= kw.top - 4), `${cardInfo && cardInfo.top} vs ${kw.bottom}`);
  check('keyword card says «كلمة محجوزة»', cardInfo && cardInfo.text.includes('كلمة محجوزة'), cardInfo && cardInfo.text.replace(/\n/g, ' | '));
  await shot('hover-keyword-dark');
  await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Shift', code: 'ShiftLeft', windowsVirtualKeyCode: 16 });
  check('card disappears at once on any key', await ev(`!document.querySelector('.hover-card')`));
  const fn = await rectOf('مربع', 5);
  await sleep(1100);
  await move(fn.x + 3, fn.y); await sleep(100); await move(fn.x, fn.y);
  await sleep(700);
  const fnCard = await ev(`document.querySelector('.hover-card') && document.querySelector('.hover-card').innerText.replace(/\\n/g, ' | ')`);
  check('user function card: «دالة · السطر 2» + التوقيع + «تأخذ ن.»', fnCard && fnCard.includes('دالة · السطر 2') && fnCard.includes('عرّف مربع ن') && fnCard.includes('تأخذ ن.'), fnCard);
  await shot('hover-function-dark');
  const lst = await rectOf('فواكه', 1);
  await move(lst.x + 4, lst.y); await sleep(100); await move(lst.x, lst.y);
  await sleep(700);
  const vCard = await ev(`document.querySelector('.hover-card') && document.querySelector('.hover-card').innerText.replace(/\\n/g, ' | ')`);
  check('list variable card: «قائمة نصوص · السطر 1»', vCard && vCard.includes('قائمة نصوص · السطر 1'), vCard);
  await shot('hover-list-dark');
  await move(5, 5); await sleep(60);
  check('card disappears at once when the pointer leaves the word', await ev(`!document.querySelector('.hover-card')`));
  // نوع غير معروف: السطر يُحذف ولا نخمّن
  await loadEd('ليكن م = 5 + 1\nاطبع م');
  const un = await rectOf('م', 1);
  await move(un.x + 3, un.y); await sleep(100); await move(un.x, un.y); await sleep(700);
  const unCard = await ev(`document.querySelector('.hover-card') && document.querySelector('.hover-card .hc-kind').innerText`);
  check('unknown value type: kind is just «متغيّر · السطر 1» (no guess)', unCard === 'متغيّر · السطر 1', unCard);


  // ═════════ تعليق «---» فوق التعريف، وبطاقة مؤشر الكتابة (لوحة المفاتيح) ═════════
  await move(5, 5);
  await loadEd('--- تعيد مربع العدد. وهذا تفصيل لا يظهر.\nعرّف تربيع ن مع زيادة = 0\n    أرجع ن * ن + زيادة\n--- العمر بالسنوات\nليكن العمر = 20\nاطبع تربيع العمر');
  const cardText = () => ev(`document.querySelector('.hover-card')?.innerText.replace(/\\n/g, ' | ') || ''`);
  const call = await rectOf('تربيع', 6);
  await sleep(1100);
  await move(call.x + 3, call.y); await sleep(100); await move(call.x, call.y); await sleep(700);
  const docCard = await cardText();
  check('doc comment card: kind, signature with parameters, first sentence of «---»', docCard.includes('دالة · السطر 2') && docCard.includes('عرّف تربيع ن مع زيادة = 0') && docCard.includes('تعيد مربع العدد.') && !docCard.includes('تفصيل'), docCard);
  await shot('hover-doc-comment-dark');
  await move(5, 5);
  /** يضع المؤشر داخل الكلمة ثم يحرّكه حرفًا بالسهم */
  const arrowInto = async (needle, line) => {
    await ev(`(() => { const l = __editor.state.doc.line(${line}); __editor.focus(); __editor.dispatch({ selection: { anchor: l.from + l.text.indexOf(${JSON.stringify(needle)}) + 1 } }); })()`);
    for (const type of ['rawKeyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: 'ArrowLeft', code: 'ArrowLeft', windowsVirtualKeyCode: 37 });
  };
  await arrowInto('العمر', 5);
  await sleep(250);
  check('caret card is not shown at once (small delay)', await ev(`!document.querySelector('.hover-card')`));
  check('caret resting on a name shows its card (keyboard)', await waitFor(`!!document.querySelector('.hover-card.hc-caret')`, 2000));
  const caretCard = await cardText();
  check('caret card: «متغيّر · عدد · السطر 5» + the «---» meaning', caretCard.includes('متغيّر · عدد · السطر 5') && caretCard.includes('العمر بالسنوات'), caretCard);
  await shot('hover-caret-dark');
  await c.send('Input.insertText', { text: 'م' });
  check('caret card disappears at once on an edit', await ev(`!document.querySelector('.hover-card')`));
  await sleep(900);
  check('and typing alone never brings it back', await ev(`!document.querySelector('.hover-card')`));
  await loadEd('--- تعيد مربع العدد.\nعرّف تربيع ن\n    أرجع ن * ن\nاطبع تربيع 3');
  await arrowInto('أرجع', 3); await sleep(900);
  check('caret on a reserved word shows no card', await ev(`!document.querySelector('.hover-card')`));
  await arrowInto('تربيع', 4);
  await waitFor(`!!document.querySelector('.hover-card.hc-caret')`, 2000);
  check('caret on a call shows the function with its doc comment', (await cardText()).includes('تعيد مربع العدد.'), await cardText());
  await ev(`__editor.dispatch({ selection: { anchor: 0 } })`);
  await loadEd('عرّف تربيع عدد1\n    أرجع عدد1 * عدد1');
  await arrowInto('عدد1', 2);
  await waitFor(`!!document.querySelector('.hover-card.hc-caret')`, 2000);
  check('a parameter: «معامل» and which function it belongs to', (await cardText()).includes('معامل · السطر 1') && (await cardText()).includes('معامل للدالة «تربيع».'), await cardText());


  // ═════════ أخطاء: بطاقة بالنقر فقط، لا بالمرور ═════════
  await open('&colours=b&theme=dark');
  await loadEd('ليكن س = 5\nاطبع الاسن\nاطبع س');
  await ev(`window.__app.runProgram()`); await waitFor(`!!document.querySelector('.cm-wave')`, 8000); await sleep(1100);
  const wv = await ev(`(() => { const w = document.querySelector('.cm-wave').getBoundingClientRect(); return { x: Math.round((w.left + w.right) / 2), y: Math.round((w.top + w.bottom) / 2 - 4) }; })()`);
  await move(5, 5); await move(wv.x + 2, wv.y); await sleep(100); await move(wv.x, wv.y); await sleep(700);
  check('hovering a word with an error shows NO card', await ev(`!document.querySelector('.hover-card')`));
  await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: wv.x, y: wv.y, button: 'left', clickCount: 1 });
  await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: wv.x, y: wv.y, button: 'left', clickCount: 1 });
  check('clicking it shows the error card', await waitFor(`!!document.querySelector('.hover-card.hc-err')`, 1500), await ev(`document.querySelector('.hover-card')?.innerText`));
  await shot('error-card-click-dark');
  check('the error title is still under the line and the gutter marker is kept', await ev(`!!document.querySelector('.cm-errtitle') && !!document.querySelector('.cm-lineNumbers .cm-line-err')`));
  check('no error message in the bar header', await ev(`document.getElementById('done').textContent === ''`));
  // صناديق الأرقام انشالت (مجدي ما بدّه إياها): كان الفحص إن الخيار بيشيلها، وصار إنه ما في صندوق ولا خيار
  await loadEd('اطبع 12');
  const bg1 = await ev(`getComputedStyle(document.querySelector('#editor .tok-num')).backgroundColor`);
  check('numbers have no box behind them', bg1 === 'rgba(0, 0, 0, 0)', bg1);
  check('and «المظهر» has no number-box option', await ev(`!document.getElementById('opt-numbox')`));

  // ═════════ لقطات فاتحة ═════════
  await open('&colours=b&theme=light');
  await loadEd('اطبع 6/3\nاطبع 6 / 3\nاطبع س/2\nاطبع ٦/٣\nاطبع 7-2\nاطبع 6//3\nاطبع "12/5"  -- و/أو');
  await shot('division-lines-light');
  await loadEd('ليكن فواكه = قائمة "تفاح" و "موز"\nعرّف مربع ن\n    أرجع ن * ن\nاطبع مربع 3');
  const kw2 = await rectOf('عرّف', 2);
  await move(5, 5); await move(kw2.x + 2, kw2.y); await sleep(100); await move(kw2.x, kw2.y); await sleep(700);
  await shot('hover-keyword-light');
  await move(5, 5);
  await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(100);
  await ev(`document.getElementById('opt-mirror').click()`); await sleep(200);
  await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(100);
  await loadEd('اطبع 6/3\nاطبع 6 / 3\nاطبع 6//3');
  await shot('division-mirror-off-light');
} catch (e) {
  console.log('ERROR', e.stack || e); bad++;
} finally {
  await chrome.close(); server.kill();
  console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
  process.exit(bad ? 1 : 0);
}
