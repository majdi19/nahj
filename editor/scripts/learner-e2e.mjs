// «جولة المبتدئ»: شخص أول مرة يفتح المحرر. ملف جديد، برنامج 30 سطر بأحداث مفاتيح حقيقية (Input.dispatchKeyEvent: دوال، قوائم، إذا/وإلا،
// غلطة مقصودة بكلمة، وخطأ تشغيل بقسمة على صفر)، Ctrl+Enter، وبعدين فحص كل بند بقائمة الجولة (قرارات/جولة-المبتدئ.md):
//  أ. الملف الجديد: تلميح بيقول شو تكتب وبأي مفتاح تشغّل، وبيروح أول حرف. ب. إزاحة تلقائية بعد سطر العنوان، والرجوع بـBackspace، وTab وShift+Tab أربع فراغات.
//  ج. الأقواس والاقتباس: «(» بتعمل «()»، و«)» بتعدّي فوق الإغلاق، والاقتباس مثلها، وBackspace بين الزوج بيمسح الاثنين.
//  د. الخطأ: رسالة تحت السطر + تحته خط + بالناتج بسطر الكود والاقتراح، والرابط «السطر N» بيروح للسطر.
//  هـ. قائمة «اقترح»: ما بتبلع Enter ولا Backspace، وTab بيقبل، وEsc بيسكّر، وTab على سطر مزاح بلا قائمة بيزيح.
//  و. التلميح بالمرور: كلمة محجوزة، دالة مدمجة (عدد)، دالة من الملف، متغير.
// تشغيل: node scripts/learner-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        LEARNER_SHOTS=مجلد بيحفظ لقطات الداكن (1280 و720 وقائمة الاقتراح).
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const SHOTS = process.env.LEARNER_SHOTS;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const PROGRAM = [
  '-- برنامج المبتدئ',
  'عرّف مربع س',
  '    أرجع س * س',
  '',
  'عرّف تقدير الدرجة',
  '    إذا الدرجة لا تقل عن 90',
  '        أرجع "ممتاز"',
  '    وإلا',
  '        أرجع "جيد"',
  '',
  'ليكن درجات = قائمة 95 و 70 و 40',
  'لكل د في درجات',
  '    اطبع د و تقدير د',
  'ليكن مجموع = 0',
  'لكل ع من 1 إلى 5',
  '    مجموع = مجموع + مربع ع',
  'اطبعع "مجموع المربعات" و مجموع', // غلطة مقصودة: «اطبعع» بدل «اطبع»
  'ليكن أسماء = قائمة "سلمى" و "عمر"',
  'لكل اسم في أسماء',
  '    اطبع "أهلا" و اسم',
  'اطبع "عدد الأسماء" و عدد الأسماء',
  'ليكن عداد = 3',
  'طالما العداد أكبر من 0',
  '    اطبع العداد',
  '    عداد = العداد - 1',
  'ليكن نصف = (مجموع + 1) * 2',
  'اطبع نصف',
  'اطبع "انتهى العد"',
  'اطبع 10 / 0', // خطأ تشغيل
  'اطبع "هذا لا يصل"',
];
const TYPO_LINE = 17, DIV_LINE = 29;

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 270000);
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable'); await c.send('Runtime.enable');
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const ev = c.evaluate;
  const size = (w, h = 800) => c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await size(1280);
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear()');

  const VK = { Enter: 13, Escape: 27, Tab: 9, Backspace: 8, End: 35 };
  const SHIFT = 8, CTRL = 2;
  const key = async (k, mods = 0) => {
    const e = { key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k] ?? k.toUpperCase().charCodeAt(0), modifiers: mods };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    if (k === 'Enter') await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(40);
  };
  // كتابة بأحداث مفاتيح حقيقية (keyDown بنص): هيك بتشتغل مفاتيح كودميرور ومعالجات الإدخال متل ما بتشتغل مع إنسان
  const type = async (t) => { for (const ch of t) { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); await sleep(12); } };
  const until = async (expr, ms = 4000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr); if (v) return v; await sleep(50); } return v; };
  const doc = () => ev('window.__editor.state.doc.toString()');
  const curLine = () => ev(`(() => { const v = window.__editor; return v.state.doc.lineAt(v.state.selection.main.head).text; })()`);
  const curIndent = async () => /^ */.exec(await curLine())[0].length;
  const popup = () => ev(`(() => { const t = document.querySelector('.cm-tooltip-autocomplete'); if (!t) return null; const r = t.getBoundingClientRect(); return { items: [...t.querySelectorAll('li .cm-completionLabel')].map((l) => l.textContent), l: r.left, t: r.top, r: r.right, b: r.bottom, vw: innerWidth, vh: innerHeight }; })()`);
  const waitPop = async () => { await until(`!!document.querySelector('.cm-tooltip-autocomplete li') && document.querySelector('.cm-tooltip-autocomplete').getBoundingClientRect().top > -1000`, 2500); return popup(); };
  const noPop = async (ms = 400) => { await sleep(ms); return (await popup()) === null; };
  /** سطر جديد بآخر الملف، فاضي تمامًا (بلا إزاحة موروثة): تهيئة بس، الاختبار نفسه بمفاتيح حقيقية */
  const freshLine = async () => { await toEnd(); await key('Enter'); await ev(`(() => { const v = window.__editor, l = v.state.doc.lineAt(v.state.selection.main.head); v.dispatch({ changes: { from: l.from, to: l.to, insert: '' } }); })()`); };
  const toEnd = () => ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.length }, scrollIntoView: true }); })()`);
  const errState = () => ev(`JSON.stringify({ titles: [...document.querySelectorAll('#editor .cm-errtitle')].map((e) => e.textContent), waves: document.querySelectorAll('#editor .cm-wave').length,
    errGutters: [...document.querySelectorAll('#editor .cm-lineNumbers .cm-line-err')].map((e) => e.textContent), items: [...document.querySelectorAll('#out .err-item')].map((e) => e.innerText), out: document.getElementById('out').innerText })`).then(JSON.parse);
  const shot = async (name) => { if (SHOTS) { const s = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(s.data, 'base64')); } };

  // ───── أ. الملف الجديد ─────
  await ev(`document.querySelector('#editor .cm-content').focus()`);
  await key('n', CTRL); await sleep(400);
  check('Ctrl+N opens an empty new file with the cursor in it', (await doc()) === '' && (await ev(`!!document.activeElement.closest('#editor')`)));
  const hint = await ev(`(() => { const h = document.querySelector('#editor .cm-placeholder'); return h ? { text: h.textContent, kbd: h.querySelector('kbd')?.textContent, vis: h.getBoundingClientRect().width > 0 } : null; })()`);
  check('an empty file shows a hint about what to type', !!hint && hint.vis && hint.text.includes('اكتب') && hint.text.includes('اطبع "مرحبا"'), JSON.stringify(hint));
  check('the hint names the run shortcut', hint?.kbd === 'Ctrl+Enter');
  check('the run button tooltip names the shortcut too', (await ev(`document.getElementById('run').title`)).includes('Ctrl+Enter'));
  await size(400);
  await sleep(200);
  check('the hint does not push the page sideways at 400px', await ev(`document.documentElement.scrollWidth <= innerWidth + 1`), await ev('document.documentElement.scrollWidth'));
  await size(1280);
  await sleep(200);
  await ev(`window.__app.settings.set({ theme: 'dark' })`);

  // ───── ب. الكتابة: أسطر مزاحة، Backspace للرجوع، Tab عند الحاجة ─────
  const log = [], headerBad = [], dedentBad = [], enterTrail = [];
  for (let i = 0; i < PROGRAM.length; i++) {
    const want = PROGRAM[i].match(/^ */)[0].length, body = PROGRAM[i].trimStart();
    let have = await curIndent();
    const prev = i ? PROGRAM[i - 1] : '';
    const prevIndent = prev.match(/^ */)[0].length;
    // السطر السابق عنوان (الجسم بعده أعمق منه): لازم يجي مزاح +4 لحاله
    const prevIsHeader = i && prev.trim() && PROGRAM[i].trim() && want === prevIndent + 4;
    if (prevIsHeader && have !== want) headerBad.push(`line ${i + 1}: got ${have} want ${want}`);
    while (have > want) { await key('Backspace'); const n = await curIndent(); if (n === have) break; if (have - n !== 4) dedentBad.push(`line ${i + 1}: ${have}->${n}`); have = n; }
    while (have < want) { await key('Tab'); const n = await curIndent(); if (n === have) break; if (n - have !== 4) dedentBad.push(`line ${i + 1}: tab ${have}->${n}`); have = n; }
    await type(body);
    if (i < PROGRAM.length - 1) await key('Enter');
  }
  await sleep(500);
  const typed = await doc();
  check('a 30-line program typed with real keys comes out exactly as written', typed === PROGRAM.join('\n'), JSON.stringify(typed.split('\n').find((l, i) => l !== PROGRAM[i])));
  check('Enter after a block header gives the next line 4 more spaces by itself', headerBad.length === 0, headerBad.join(' | '));
  check('Backspace at an indent removes exactly 4 spaces; Tab adds exactly 4', dedentBad.length === 0, dedentBad.join(' | '));
  check('the hint is gone once there is text', (await ev(`document.querySelector('#editor .cm-placeholder')`)) === null);
  check('no suggestion list is left open after typing the program', await noPop(300));

  // ───── د. الخطأ الأول: غلطة بكلمة. Ctrl+Enter ─────
  await key('Enter', CTRL);
  await until(`document.querySelectorAll('#out .err-item').length > 0`, 6000);
  await sleep(300);
  let es = await errState();
  check('typo: the editor shows the message under the wrong line', es.titles.length === 1 && es.titles[0].includes('اطبعع'), JSON.stringify(es.titles));
  check('typo: the word is underlined and the line number is marked', es.waves >= 1 && es.errGutters.some((t) => t.trim() === String(TYPO_LINE)), JSON.stringify([es.waves, es.errGutters]));
  check('typo: the output panel names the line, shows the code and the suggestion «اطبع»', es.items.length === 1 && es.items[0].includes('السطر ' + TYPO_LINE) && es.items[0].includes('هل تقصد') && es.items[0].includes('«اطبع»'), JSON.stringify(es.items)); // الاقتراح صار زر تصحيح بكبسة (بدل سطر «مثال:»)
  check('typo: the suggestion is a button (one click fixes the word)', await ev(`[...document.querySelectorAll('#out .err-item button.fix-btn')].some((b) => b.textContent === '«اطبع»')`));
  check('typo: what came before the error was printed', es.out.includes('95') && es.out.includes('ممتاز'));
  await shot('learner-typo-dark-1280');
  await ev(`(() => { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: 0 } }); })()`);
  await ev(`[...document.querySelectorAll('#out .err-item button.link')].pop().click()`);
  await sleep(150);
  check('the «السطر N» link takes the cursor to that line', (await ev(`(() => { const v = window.__editor; return v.state.doc.lineAt(v.state.selection.main.head).number; })()`)) === TYPO_LINE);
  // نصلّح: المؤشر آخر «اطبعع» وBackspace
  await ev(`(() => { const v = window.__editor, l = v.state.doc.line(${TYPO_LINE}); v.focus(); v.dispatch({ selection: { anchor: l.from + 5 } }); })()`);
  await key('Backspace');
  check('Backspace fixes the typo', (await ev(`window.__editor.state.doc.line(${TYPO_LINE}).text`)).startsWith('اطبع "'));
  await until(`document.querySelectorAll('#editor .cm-errtitle').length === 0`, 3000);
  check('the editor message goes away after the fix', (await errState()).titles.length === 0);

  // ───── د. الخطأ الثاني: خطأ تشغيل (قسمة على صفر) ─────
  await key('Enter', CTRL);
  await until(`document.getElementById('out').innerText.includes('انتهى العد')`, 6000);
  await sleep(500);
  es = await errState();
  check('run error: the editor shows «لا يمكنك القسمة على صفر» under line ' + DIV_LINE, es.titles.length === 1 && es.titles[0].includes('لا يمكنك القسمة على صفر') && es.errGutters.some((t) => t.trim() === String(DIV_LINE)), JSON.stringify([es.titles, es.errGutters]));
  const last = es.items[es.items.length - 1] || '';
  check('run error: the newest output item names the line and keeps the code line', last.includes('السطر ' + DIV_LINE) && last.includes('10'), JSON.stringify(es.items));
  check('run error: everything before it ran (112 from the parentheses line, loop, الخ)', es.out.includes('112') && es.out.includes('أهلا عمر') && es.out.includes('انتهى العد') && !es.out.includes('هذا لا يصل'), es.out.slice(0, 200));
  check('run error: the status line is not left saying «running»', !(await ev(`document.getElementById('done').textContent`)).includes('يعمل الآن'));

  // ───── و. التلميح بالمرور ─────
  const hover = async (line, word, lastOne = false) => {
    await ev(`(() => { const v = window.__editor, l = v.state.doc.line(${line}); v.dispatch({ effects: window.__views()[0].constructor.scrollIntoView(l.from, { y: 'center' }) }); })()`);
    await sleep(250);
    const pt = await ev(`(() => { const v = window.__editor, l = v.state.doc.line(${line}), i = l.text.${lastOne ? 'lastIndexOf' : 'indexOf'}(${JSON.stringify(word)}); const a = v.coordsAtPos(l.from + i, 1), b = v.coordsAtPos(l.from + i + ${[...word].length}, -1); return a && b ? { x: (a.left + b.left) / 2, y: (a.top + a.bottom) / 2 } : null; })()`);
    if (!pt) return null;
    await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 });
    await sleep(1100); // بعد آخر ضغطة مفتاح بثانية، وإلا ما بتطلع (البطاقة بتستنى الكتابة تهدى)
    await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x + 1, y: pt.y });
    const t = await until(`document.querySelector('.hover-card')?.innerText || ''`, 2500);
    await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 });
    return t || null;
  };
  let h = await hover(12, 'لكل');
  check('hover: a reserved word says so and gives a one-line example', !!h && h.includes('كلمة محجوزة') && h.includes('لكل'), JSON.stringify(h));
  h = await hover(21, 'عدد', true); // «عدد» الثانية: الأولى جوّا النص
  check('hover: a built-in function («عدد») gets a card with what it does', !!h && h.includes('دالة مدمجة') && h.includes('عدد العناصر'), JSON.stringify(h));
  h = await hover(16, 'مربع');
  check('hover: a function from the file says where it is defined', !!h && h.includes('دالة') && h.includes('السطر 2'), JSON.stringify(h));
  h = await hover(16, 'مجموع');
  check('hover: a variable says where it is defined', !!h && h.includes('السطر 14'), JSON.stringify(h));
  h = await hover(7, 'ممتاز');
  check('hover: text inside quotes gets no card', h === null, JSON.stringify(h));

  // ───── ج. الأقواس والاقتباس ─────
  await toEnd(); await key('Enter');
  await type('اطبع (1 + 2');
  check('«(» typed once gives «()» with the cursor inside', (await curLine()) === 'اطبع (1 + 2)', JSON.stringify(await curLine()));
  await type(')');
  check('typing «)» steps over the closer, no double', (await curLine()) === 'اطبع (1 + 2)', JSON.stringify(await curLine()));
  await key('Enter'); await type('اطبع "نص');
  check('«"» typed once gives a pair', (await curLine()) === 'اطبع "نص"', JSON.stringify(await curLine()));
  await type('"');
  check('typing the closing «"» steps over it', (await curLine()) === 'اطبع "نص"', JSON.stringify(await curLine()));
  await key('Enter'); await type('اطبع ('); await key('Backspace');
  check('Backspace between a fresh pair removes both', (await curLine()) === 'اطبع ', JSON.stringify(await curLine()));
  await type('"مرحبا (أهلا) و«'); // قوس داخل نص، وعلامة «» ما بتتزاوج (ما هي من أزواج اللغة)
  check('inside a string the line stays what was typed (the quote pair holds the end)', (await curLine()).startsWith('اطبع "مرحبا (أهلا) و«'), JSON.stringify(await curLine()));
  await key('End'); await key('Enter'); await type("ه'");
  check("an apostrophe is a plain character: no pair", (await curLine()) === "ه'", JSON.stringify(await curLine()));
  await key('End'); await key('Enter'); await type('ليكن ك = قائمة (1 , 2');
  check('the Latin comma still becomes «،» and the bracket pair holds', (await curLine()) === 'ليكن ك = قائمة (1 ، 2)', JSON.stringify(await curLine()));
  await key('Enter'); await type('اطبع'); // لا شيء مفتوح
  await key('Escape');

  await ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: v.state.doc.line(${PROGRAM.length}).to, to: v.state.doc.length, insert: '' } }); })()`); // تنظيف بقايا اختبار الأقواس
  // ───── ب. Tab وShift+Tab وBackspace على سطر فاضي ─────
  await freshLine(); await key('Enter'); await key('Enter');
  const blank = await curLine();
  check('Enter on an empty line does not drag spaces along', blank === '', JSON.stringify(blank));
  await key('Tab');
  check('Tab on an empty line (no list open) indents by 4', (await curLine()) === '    ', JSON.stringify(await curLine()));
  await key('Tab');
  check('Tab again goes to 8', (await curLine()) === '        ');
  await key('Tab', SHIFT);
  check('Shift+Tab takes 4 back', (await curLine()) === '    ');
  await key('Backspace');
  check('Backspace on a 4-space indent clears it in one press', (await curLine()) === '');
  await type('اطبع 5');
  await ev(`(() => { const v = window.__editor, l = v.state.doc.lineAt(v.state.selection.main.head); v.dispatch({ selection: { anchor: l.from + 2 } }); })()`);
  await key('Tab');
  check('Tab with the cursor inside a line indents the whole line and keeps the cursor on its word', (await curLine()) === '    اطبع 5' && (await ev(`(() => { const v = window.__editor, l = v.state.doc.lineAt(v.state.selection.main.head); return v.state.selection.main.head - l.from; })()`)) === 6);
  await key('Tab', SHIFT);

  // ───── هـ. قائمة الاقتراح ─────
  await freshLine();
  const lineStart = await curLine();
  await type('مج');
  let p = await waitPop();
  check('suggest: two letters open the list', !!p && p.items.includes('مجموع'), JSON.stringify(p?.items));
  await shot('learner-popup-dark-1280');
  check('suggest: the list sits inside the window', !!p && p.l >= 0 && p.r <= p.vw && p.t >= 0 && p.b <= p.vh, JSON.stringify(p));
  await key('Backspace');
  check('suggest: Backspace deletes a letter as usual', (await curLine()) === lineStart + 'م', JSON.stringify(await curLine()));
  await type('ج'); await waitPop();
  await key('Escape');
  check('suggest: Esc closes the list and leaves the text', (await noPop(250)) && (await curLine()) === lineStart + 'مج', JSON.stringify(await curLine()));
  await type('ج'); await waitPop();
  const before = await doc();
  await key('Enter');
  check('suggest: Enter makes a new line, it does not take a suggestion', (await doc()) === before + '\n' && (await noPop(250)));
  await type('    '); // سطر مزاح، لسا ما كتبنا بعده إشي
  check('suggest: a list does not open on a bare indent', await noPop(300));
  await key('Tab');
  check('suggest: Tab at an indent with no list indents', (await curLine()) === '        ');
  await key('Backspace');
  check('suggest: Backspace at an indent steps back by 4', (await curLine()) === '    ');
  await type('مج'); p = await waitPop();
  await key('Tab');
  check('suggest: Tab with a list open takes the first suggestion', (await curLine()).startsWith('    مجموع') && (await noPop(250)), JSON.stringify(await curLine()));

  // ───── الناتج تحت المحرر (720): خطأ التشغيل لازم يبان عنوانه، مش بس شرحه. وبعدها اللقطات النهائية ─────
  await ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: v.state.doc.line(${PROGRAM.length}).to, to: v.state.doc.length, insert: '' } }); })()`);
  for (const w of [1280, 720]) {
    await size(w);
    await sleep(300);
    await key('Enter', CTRL); await until(`document.getElementById('out').innerText.includes('انتهى العد')`, 6000); await sleep(600); // تشغيل بهالمقاس
    if (w === 720) {
      const vis = await ev(`(() => { const b = document.getElementById('out-body').getBoundingClientRect(), t = [...document.querySelectorAll('#out .err-title')].pop().getBoundingClientRect(); return { bodyTop: b.top, bodyBottom: b.bottom, top: t.top, bottom: t.bottom }; })()`);
      check('720px (output under the editor): the error headline is inside the output panel after a run', vis.top >= vis.bodyTop - 1 && vis.bottom <= vis.bodyBottom + 1, JSON.stringify(vis));
    }
    await ev(`(() => { const v = window.__editor, l = v.state.doc.line(${DIV_LINE}); v.dispatch({ selection: { anchor: l.to }, effects: window.__views()[0].constructor.scrollIntoView(l.from, { y: 'center' }) }); })()`);
    await sleep(500);
    await shot(`learner-dark-${w}`);
  }
  await size(1280);
  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
