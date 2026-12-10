// فحص المرحلة أ (قرارات/جرد-30-نوفمبر.md) بكروم headless على dist/: مربع الجواب، طي التشغيلات القديمة، الحفظ التلقائي والنسخ السابقة،
// الإزاحة بعد العنوان، ترتيب الأمثلة، أول الدليل. تشغيل: node scripts/beginner-e2e.mjs [مجلد لقطات]
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  // سؤال «بتسكّر الصفحة؟» بيوقف التنقل: نقبله لحاله
  const go = async (q) => {
    ev(`window.__stale = 1`).catch(() => {}); // علامة على الصفحة القديمة، بلا انتظار (التنقل بينبعت فورًا وراها)
    const nav = c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${q}` }).catch(() => {});
    for (let i = 0; i < 10; i++) { await sleep(100); await Promise.race([c.send('Page.handleJavaScriptDialog', { accept: true }).catch(() => {}), sleep(200)]); }
    await Promise.race([nav, sleep(3000)]);
    await sleep(300);
    for (let i = 0; i < 100; i++) { if (await ev(`!window.__stale && !!window.__lang`).catch(() => false)) break; await sleep(100); }
    await sleep(200);
  };
  const shot = async (name) => { if (!shots) return; const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const waitFor = async (expr, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const key = async (k, code) => {
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: code });
    if (k === 'Enter') await c.send('Input.dispatchKeyEvent', { type: 'char', key: k, text: '\r' });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code });
    await sleep(60);
  };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(40); };
  const run = async (src) => {
    await ev(`(() => { window.__app.cons.stop(); window.__app.loadText(${JSON.stringify(src)}, 'تجربة.nahj', null); })()`);
    await waitFor(`!document.getElementById('run').hidden`);
    await ev(`(() => { window.__lastRun = null; window.__app.runProgram(); })()`);
  };

  // ═════ 2. مربع الجواب تحت السؤال ═════
  await go('?first&theme=dark&colours=b');
  check('first launch does not run by itself', await ev(`!window.__app.cons.running && !document.querySelector('.ask-in')`));
  await run(readFileSync(new URL('../test/سؤالان.nahj', import.meta.url), 'utf8'));
  check('the first question waits', await waitFor(`!!document.querySelector('.ask-in')`, 15000));
  await sleep(300);
  const box = () => ev(`(() => { const a = document.querySelector('.ask-in'), d = a.parentNode, r = a.getBoundingClientRect(), cs = getComputedStyle(a); const g = document.createRange(); g.selectNodeContents(d.firstChild); const q = g.getBoundingClientRect();
    return { w: Math.round(r.width), h: Math.round(r.height), under: r.top >= q.bottom - 1, gap: Math.round(r.top - q.bottom), border: parseFloat(cs.borderTopWidth), focus: document.activeElement === a, hint: getComputedStyle(d, '::after').content, q: d.firstChild.textContent }; })()`);
  const b1 = await box();
  check('the box is directly under its question, bordered, with the caret in it', b1.under && b1.gap < 20 && b1.border >= 1 && b1.h >= 28 && b1.w >= 150 && b1.focus && b1.q.startsWith('ما اسمك؟'), JSON.stringify(b1));
  check('the hint says to press Enter', b1.hint.includes('Enter'), b1.hint);
  await shot('1-first-launch');
  await type('سامي'); await key('Enter', 13);
  await waitFor(`document.querySelectorAll('.ans').length === 1 && !!document.querySelector('.ask-in')`);
  check('after Enter the answer is text on its question line and the box moves to the next question', await ev(`(() => { const d = document.querySelector('.ans').parentNode; return d.textContent === 'ما اسمك؟ سامي' && !d.classList.contains('asking') && document.querySelectorAll('.ol.asking').length === 1; })()`), await ev(`document.querySelector('.ans').parentNode.textContent`));
  await type('20'); await key('Enter', 13);
  await waitFor(`!!window.__lastRun`);
  check('the run ends, no box or hint stays, the output is unchanged', await ev(`!document.querySelector('.ask-in, .asking') && __lastRun.ok && __lastRun.stdout === 'ما اسمك؟ سامي\\nكم عمرك؟ 20\\nأهلًا بك يا سامي\\nأنت بالغ\\n'`), JSON.stringify(await ev(`__lastRun.stdout`)));
  await shot('2-run');
  await run('ليكن س = اسأل ""'+String.fromCharCode(10)+'اطبع س');
  await waitFor(`!!document.querySelector('.ask-in')`);
  check('a question without text has the box too', await ev(`(() => { const r = document.querySelector('.ask-in').getBoundingClientRect(); return r.height >= 28 && r.width >= 150; })()`));
  await ev(`window.__app.cons.stop()`); await waitFor(`!!window.__lastRun`);
  check('stopping removes the box and the hint', await ev(`!document.querySelector('.ask-in, .asking')`));

  // ═════ 3. التشغيلات القديمة بتنطوي ═════
  await ev(`window.__app.cons.clearSheet()`);
  for (const n of [1, 2, 3]) { await run(`اطبع "ناتج ${n}"`); await waitFor(`!!window.__lastRun`); }
  const sec = () => ev(`(() => { const s = [...document.querySelectorAll('#out > .run')]; return { n: s.length, closed: s.filter((x) => x.classList.contains('closed')).length, text: document.getElementById('out').innerText, copy: window.__app.cons.plainText() }; })()`);
  const s1 = await sec();
  check('a new run folds the old ones; only its own output shows', s1.n === 3 && s1.closed === 2 && s1.text.includes('ناتج 3') && !s1.text.includes('ناتج 1') && !s1.text.includes('ناتج 2'), JSON.stringify(s1.text));
  check('«نسخ» copies what shows', s1.copy.includes('ناتج 3') && !s1.copy.includes('ناتج 1'), JSON.stringify(s1.copy));
  await shot('3-old-runs');
  await ev(`document.querySelector('#out > .run .run-head').click()`);
  check('clicking an old run opens it, and again folds it', (await sec()).text.includes('ناتج 1') && (await ev(`(document.querySelector('#out > .run .run-head').click(), document.getElementById('out').innerText)`)).includes('ناتج 1') === false);

  for (let n = 4; n <= 9; n++) { await run(`اطبع "ناتج ${n}"`); await waitFor(`!!window.__lastRun`); }
  const s9 = await sec();
  check('only the last five old runs stay', s9.n === 6 && s9.closed === 5 && s9.text.includes('ناتج 9'), `${s9.n} ${s9.closed}`);

  // ═════ 5. الإزاحة بعد سطر العنوان ═════
  const enter = async (src) => {
    await ev(`(() => { window.__app.loadText(${JSON.stringify(src)}, 'تجربة.nahj', null); __editor.focus(); __editor.dispatch({ selection: { anchor: __editor.state.doc.length } }); })()`);
    await key('Enter', 13);
    return ev(`__editor.state.doc.toString()`);
  };
  const heads = ['إذا 3 > 2', 'طالما صح', 'كرر 3 مرات', 'لكل س من 1 إلى 3', 'لكل س في قائمة 1', 'عرّف مربع س', 'عدّل زد س', 'حسب 3', 'وإلا', 'وإلا إذا 2 > 1', 'حالة 3', 'إذا 3 > 2 -- تعليق', 'لكل س من 10 نزولا إلى 1'];
  const bad1 = [];
  for (const h of heads) { const g = await enter(h); if (g !== h + '\n    ') bad1.push(g); }
  check(`Enter after a header line indents the next line (${heads.length} forms)`, !bad1.length, JSON.stringify(bad1));
  check('inside a block the new block goes one step deeper', (await enter('عرّف ف س\n    إذا س > 2')) === 'عرّف ف س\n    إذا س > 2\n        ');
  const plain = ['اطبع 1', 'ليكن س = 3', 'إذا 3 > 2 فأرجع 1', 'نوع طالب له اسم', '-- إذا 3 > 2', 'اطبع "إذا"', 'إذا'];
  const bad2 = [];
  for (const p of plain) { const g = await enter(p); if (g !== p + '\n') bad2.push(g); }
  check(`Enter after any other line adds no indentation (${plain.length} forms)`, !bad2.length, JSON.stringify(bad2));
  check('a line inside a block keeps its indentation', (await enter('إذا صح\n    اطبع 1')) === 'إذا صح\n    اطبع 1\n    ');
  await enter('إذا صح'); await key('Backspace', 8);
  check('one Backspace leaves the indentation', (await ev(`__editor.state.doc.toString()`)) === 'إذا صح\n');
  await ev(`(() => { window.__app.loadText('إذا 3 > 2 وأكثر', 'ت.nahj', null); __editor.focus(); __editor.dispatch({ selection: { anchor: 9 } }); })()`);
  await key('Enter', 13);
  check('Enter in the middle of a line only breaks it', (await ev(`__editor.state.doc.toString()`)).replace(/\n */, '\n') === 'إذا 3 > 2\nوأكثر', JSON.stringify(await ev(`__editor.state.doc.toString()`)));
  await shot('4-indent');

  // ═════ 4. الحفظ التلقائي والاسترجاع ═════
  const setText = (t) => ev(`(() => { __editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${JSON.stringify(t)} } }); })()`);
  const doc = () => ev(`__editor.state.doc.toString()`);
  await ev(`localStorage.removeItem('nahj.backups')`);
  await setText('اطبع "شغلي المهم"');
  await go(''); // فورًا: قبل ما تخلص مهلة الحفظ
  check('text typed right before the page goes away is back', (await doc()) === 'اطبع "شغلي المهم"', await doc());
  check('it comes back as unsaved, and says so', await ev(`!document.getElementById('dirty').hidden && document.getElementById('done').textContent.includes('استُعيد')`), await ev(`document.getElementById('done').textContent`));
  check('it does not run by itself', await ev(`!document.querySelector('#out .run')`));
  // صفحة انسكرت (بلا sessionStorage) وانفتحت من جديد
  await ev(`sessionStorage.clear()`);
  await go('');
  check('a closed and reopened page gets it too', (await doc()) === 'اطبع "شغلي المهم"');
  // الحفظ بعد الاسترجاع بيسأل وين، وما بيكتب على ملف قديم
  check('saving restored text asks for a file', await ev(`(async () => { let asked = 0; window.showSaveFilePicker = async () => { asked++; const e = new Error('x'); e.name = 'AbortError'; throw e; }; await window.__app.saveFile(false); return asked; })()`) === 1);
  // فتح مثال فوق شغل ما انحفظ: بالألسنة ما بيضيع ولا بنسأل (قبلها: سؤال ثم استبدال ونسخة سابقة)
  await ev(`(() => { window.__q = 0; window.confirm = () => { window.__q++; return true; }; (window.__app.openLearn(), document.querySelector('#examples-list .row')).click(); })()`);
  await waitFor(`__editor.state.doc.toString().trim() === window.__app.EXAMPLES[0].src.trim()`);
  const backups = () => ev(`JSON.parse(localStorage.getItem('nahj.backups') || '[]').map((b) => b.text)`);
  const texts = () => ev(`window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))`);
  check('opening an example over unsaved work asks nothing and keeps the work in its own tab', (await ev(`window.__q`)) === 0 && (await texts()).includes('اطبع "شغلي المهم"'), JSON.stringify(await texts()));
  await ev(`window.__app.tabs.activate(window.__app.tabs.list().find((t) => window.__app.tabs.textOf(t) === 'اطبع "شغلي المهم"'))`);
  check('going back to that tab gives the text back, still unsaved', (await doc()) === 'اطبع "شغلي المهم"' && (await ev(`!document.getElementById('dirty').hidden`)));
  // إغلاق تبويب ما انحفظ بـ«لا تحفظ»: نصه بيصير نسخة سابقة
  const discardActive = async () => {
    await ev(`(window.__p = window.__app.tabs.close(window.__app.tabs.active), 0)`);
    await waitFor(`!!document.querySelector('.dlg [data-choice=discard]')`);
    await ev(`document.querySelector('.dlg [data-choice=discard]').click()`);
    await waitFor(`!document.querySelector('.dlg')`);
    await sleep(150);
  };
  await setText('اطبع 7');
  // الرفض: «إلغاء» بيخلّي التبويب ونصه زي ما هم (قبلها: «refusing keeps the text»)
  const nTabs = (await texts()).length;
  await ev(`(window.__p = window.__app.tabs.close(window.__app.tabs.active), 0)`);
  await waitFor(`!!document.querySelector('.dlg [data-choice=cancel]')`);
  await ev(`document.querySelector('.dlg [data-choice=cancel]').click()`); await sleep(150);
  check('refusing keeps the text', (await doc()) === 'اطبع 7' && (await texts()).length === nTabs, JSON.stringify(await texts()));
  await discardActive();
  check('closing an unsaved tab with «لا تحفظ» keeps its text as an earlier copy', (await backups())[0] === 'اطبع 7', JSON.stringify(await backups()));
  await ev(`document.getElementById('btn-file').click()`);
  await sleep(100);
  check('«ملف» lists the earlier copies', await ev(`[...document.querySelectorAll('#backups .bk span')].some((s) => s.textContent.includes('اطبع 7'))`));
  await shot('5-backups');
  const held = await texts();
  await ev(`[...document.querySelectorAll('#backups .bk')].find((b) => b.textContent.includes('اطبع 7')).click()`);
  await waitFor(`__editor.state.doc.toString() === 'اطبع 7'`);
  const now = await texts();
  const examples = await ev(`window.__app.EXAMPLES.map((e) => e.src)`);
  const mineHeld = held.filter((x) => x.trim() && !examples.includes(x));
  check('a copy opens as unsaved text; only an empty or untouched-example tab may be reused', (await doc()) === 'اطبع 7' && (await ev(`!document.getElementById('dirty').hidden`)) && now.length >= held.length && mineHeld.every((x) => now.includes(x)), JSON.stringify([held, now]));
  // تبويب ثاني كتب بعدنا: ما بنكتب فوقه بسكوت
  await ev(`localStorage.setItem('nahj.draft', JSON.stringify({ text: 'اطبع "من تبويب ثاني"', name: 'ث.nahj', dirty: true, tab: 'other' }))`);
  await setText('اطبع 8'); await sleep(600);
  check('unsaved text of another tab is copied before it is replaced', (await backups()).includes('اطبع "من تبويب ثاني"') && (await ev(`JSON.parse(localStorage.getItem('nahj.draft')).text`)) === 'اطبع 8');
  const before = (await backups()).length;
  await go(''); await setText('اطبع 9'); await sleep(600);
  check('a plain reload makes no extra copies', (await backups()).length === before, `${before} → ${(await backups()).length}`);
  for (let i = 0; i < 12; i++) { await setText(`اطبع ${100 + i}`); await discardActive(); }
  check('at most 8 copies, newest first', (await backups()).length === 8 && (await backups())[0] === 'اطبع 111', JSON.stringify(await backups()));
  check('a browser that refuses storage is told once, and nothing breaks', await ev(`(async () => { Storage.prototype.setItem = () => { throw new Error('full'); }; __editor.dispatch({ changes: { from: 0, insert: ' ' } }); await new Promise((r) => setTimeout(r, 600)); return document.getElementById('done').textContent; })()`).then((t) => t.includes('لا يعمل')));

  // ═════ 6. الأمثلة ═════
  await go('?first');
  const rows = await ev(`[...(window.__app.openLearn(), document.querySelectorAll('#examples-list .row'))].map((r) => [r.querySelector('.num').textContent, r.querySelector('.ttl').textContent])`);
  check('example numbers have no gaps', rows.every((r, i) => +r[0] === i + 1), JSON.stringify(rows.map((r) => r[0])));
  const at = (t) => rows.findIndex((r) => r[1] === t);
  // «تعلّم»: «برامج تبنيها» أول (ترحيب، معدل العلامات، وميض)، وبعدها ميزات اللغة من الأسهل، والتكرار الذاتي (المضروب) آخر إشي
  if (await ev('!!window.__app.lessons')) {
    check('build programs first; then features from the easiest, recursion last', at('ترحيب') === 0 && at('معدل العلامات') === 1 && at('وميض') === 2 && at('الحلقات') === 3 && at('القوائم') === 4 && at('المضروب') === rows.length - 1, JSON.stringify(rows.map((r) => r[1])));
  } else {
    check('six public examples ordered from greeting to drawing', JSON.stringify(rows.map((r) => r[1])) === JSON.stringify(['الترحيب', 'فاتورة', 'قائمة قراءة', 'سعر التوصيل', 'احزر الرقم', 'كرة متحركة']), JSON.stringify(rows.map((r) => r[1])));
  }
  check('the file name carries the number that shows', await ev(`window.__app.EXAMPLES.every((e, i) => e.name.startsWith(String(i + 1).padStart(2, '0') + '-'))`));
  await ev(`(() => { window.__app.cons.stop(); window.__app.registry.commands.run('examples'); })()`); await sleep(200);
  await shot('6-examples');
  await ev(`window.__app.registry.commands.run('examples')`);

  // ═════ 7. الدليل ═════
  await ev(`document.getElementById('btn-guide').click()`); await sleep(200);
  const g = await ev(`[...document.querySelectorAll('.g-row .g-name')].slice(0, 5).map((e) => e.textContent)`);
  check('the guide opens on اطبع، ليكن، اسأل، إذا، لكل', g.length === 5 && ['اطبع', 'ليكن', 'اسأل', 'إذا', 'لكل'].every((w, i) => g[i].startsWith(w)), g.join(' | '));
  await shot('7-guide');
  const gaps = await ev(`[...document.querySelectorAll('.g-head')].map((h) => { const a = h.querySelector('.g-name').getBoundingClientRect(), k = h.querySelector('.g-kind').getBoundingClientRect(); return [h.querySelector('.g-name').textContent, Math.round(a.left - k.right), Math.round(h.getBoundingClientRect().right - a.right)]; })`);
  check('the kind never touches the name, and every name starts at the right', gaps.every((x) => x[1] >= 12 && x[2] <= 24), JSON.stringify(gaps.filter((x) => x[1] < 12 || x[2] > 24).slice(0, 4)));
  await ev(`[...document.querySelectorAll('.g-row')].find((r) => r.querySelector('.g-name').textContent === 'X004').scrollIntoView()`); await sleep(100);
  await shot('8-guide-codes');
  check('every entry is listed once', await ev(`(() => { const n = document.querySelectorAll('.g-row').length; return document.getElementById('g-count').textContent.startsWith(String(n)); })()`));
  // مثال «اسأل» بالدليل: بيطلّع ناتجه المكتوب لما الجواب «سامي»
  const ask = await ev(`(() => { document.getElementById('g-q').value = 'اسأل'; window.__app.guide.search('اسأل', true); const r = document.querySelector('.g-row'); return { name: r.querySelector('.g-name').textContent, code: [...r.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\\n'), out: r.querySelector('.g-res').textContent }; })()`);
  await ev(`window.__app.guide.close(false)`);
  await run(ask.code);
  await waitFor(`!!document.querySelector('.ask-in')`);
  await ev(`window.__app.cons.answerNow('سامي')`);
  await waitFor(`!!window.__lastRun`);
  check('the guide example of «اسأل» gives its written output', ask.name === 'اسأل' && (await ev(`__lastRun.stdout.trim()`)) === ask.out, JSON.stringify(ask));
  c.close();
} finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
