// اختبارات واجهة المحرر عبر Chrome headless على dist/: الأرقام والمؤشر، الناتج وصدى الأجوبة، «الأجوبة»، «الدليل»،
// الإعدادات، الحفظ والفتح (بدائل حوار الملفات)، الضرب والقسمة، «حوّل لبايثون». تشغيل: node scripts/e2e.mjs
import { readFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const T0 = Date.now();
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${((Date.now() - T0) / 1000).toFixed(0)}s ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const size = (w, h = 800) => c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await size(1174);
  const open = async (q = '', w = 1174, keepRun = false) => {
    await size(w);
    await ev(`window.__app && window.__app.loadText(__editor.state.doc.toString(), 'x.l0', null)`).catch(() => {}); // لا نافذة «مغادرة الصفحة؟»
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&repl=on${q}&t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await sleep(300);
    await ev(`window.__app.runProgram()`); // أول فتح ما بيشغّل لحاله: الفحص بيكبس «شغّل»
    await sleep(300);
    if (!keepRun) { await ev(`window.__app.cons.stop()`); await sleep(50); await ev(`window.__lastRun = null`); } // المثال 01 يشتغل تلقائيًا ويقف عند «اسأل»
  };
  const waitRun = async (ms = 12000) => { for (let t = 0; t < ms; t += 100) { if (await ev(`!!window.__lastRun`)) return; await sleep(100); } };
  const run = async (code, answers = []) => {
    await ev(`window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText(${JSON.stringify(code)}, 'تجربة.l0', null); window.__app.runProgram()`);
    for (const a of answers) { for (let t = 0; t < 4000 && !(await ev(`!!document.querySelector('.ask-in')`)); t += 50) await sleep(50); await ev(`window.__app.cons.answerNow(${JSON.stringify(a)})`); }
    await waitRun(); await sleep(100);
    return ev(`({ ok: __lastRun.ok, stdout: __lastRun.stdout, n: __lastRun.diags.length, status: ([...document.querySelectorAll('.run-end')].pop()?.textContent ?? '') })`);
  };
  const VK = { ArrowLeft: 37, ArrowRight: 39, F1: 112, Enter: 13, Escape: 27 };
  const key = async (k, mods = 0, vk = VK[k]) => {
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: vk, modifiers: mods });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: vk, modifiers: mods });
    await sleep(70);
  };
  const click = async (x, y) => {
    await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
    await sleep(120);
  };
  const cur = () => ev(`(() => { const k = document.querySelector('.cm-cursor'); const s = __editor.state.selection.main; return { head: s.head, x: k ? Math.round(k.getBoundingClientRect().left) : null, doc: __editor.state.doc.toString() }; })()`);
  const loadEd = async (code) => { await ev(`window.__app.loadText(${JSON.stringify(code)}, 'ت.l0', null); __editor.focus()`); await sleep(250); };
  const numRect = (i = 0) => ev(`(() => { const r = [...document.querySelectorAll('.tok-num')][${i}].getBoundingClientRect(); const l = document.querySelector('.cm-line').getBoundingClientRect(); return { l: r.left, r: r.right, y: l.top + l.height / 2, ll: l.left, lr: l.right }; })()`);

  // ═════════ 1. الأرقام: النقر والأسهم ═════════
  await open('&colours=b');
  await loadEd('ليكن س = 125 + 7');
  let nr = await numRect();
  await click(nr.l - 2, nr.y);                       // نقرة على يسار «125» (قبله): الرقم المكتوب بيطلع هناك، أول العدد
  await c.send('Input.insertText', { text: '0' }); await sleep(100);
  let s = await cur();
  check('click on the left side of 125, type 0 -> 0125 (appears where clicked)', s.doc === 'ليكن س = 0125 + 7', s.doc);
  await loadEd('ليكن س = 125 + 7'); nr = await numRect();
  await click(nr.r + 2, nr.y);                       // نقرة على يمين «125» (بعده)
  await c.send('Input.insertText', { text: '9' }); await sleep(100);
  s = await cur();
  check('click on the right side of 125 (after it), type 9 -> 1259', s.doc === 'ليكن س = 1259 + 7', s.doc);
  check('no isolate spans / inline-block around numbers', await ev(`![...document.querySelectorAll('.cm-line *')].some((e) => /isolate/.test(e.getAttribute('style') || '') || getComputedStyle(e).display === 'inline-block')`));
  const LINES = ['ليكن س = 125 + 7', 'ليكن عمر = 18', 'اطبع ٣٫١٤ × 2', 'اطبع 2 * 3 و 4.5', 'ليكن اسم = "نص 12 و ab" و 9'];
  for (const code of LINES) {
    await loadEd(code);
    const L = await ev(`(() => { const l = document.querySelector('.cm-line').getBoundingClientRect(); return { y: l.top + l.height / 2, left: l.left, right: l.right }; })()`);
    for (const dir of ['ArrowLeft', 'ArrowRight']) {
      // نبدأ من الطرف المعاكس (بصريًا) ونمشي للطرف الآخر: x لازم يتحرك باتجاه واحد وبخطوات صغيرة
      await click(dir === 'ArrowLeft' ? L.right - 3 : L.left + 3, L.y);
      const xs = [(await cur()).x];
      const n = [...code].length + 4;
      for (let i = 0; i < n; i++) { await key(dir); xs.push((await cur()).x); }
      const sgn = dir === 'ArrowLeft' ? -1 : 1;
      let mono = true, maxJump = 0;
      for (let i = 1; i < xs.length; i++) { const d = (xs[i] - xs[i - 1]) * sgn; if (d < -1) mono = false; maxJump = Math.max(maxJump, Math.abs(xs[i] - xs[i - 1])); }
      const total = (xs[xs.length - 1] - xs[0]) * sgn;
      check(`${dir} sweeps visually monotonic in «${code}»`, mono && total > 60 && maxJump < 90, `jump=${maxJump} total=${total} xs=${xs.join(',')}`);
    }
  }
  // ←/→ حول الرقم تحديدًا: من قبل الرقم
  await loadEd('ليكن س = 125 + 7'); nr = await numRect();
  await click(nr.l + 1, nr.y);
  let xs = [(await cur()).x];
  for (let i = 0; i < 5; i++) { await key('ArrowLeft'); xs.push((await cur()).x); }
  check('ArrowLeft from the number start moves left only', xs.every((x, i) => i === 0 || x <= xs[i - 1] + 1) && xs[5] < xs[0] - 20, xs.join(','));
  await click(nr.l + 1, nr.y); xs = [(await cur()).x];
  for (let i = 0; i < 5; i++) { await key('ArrowRight'); xs.push((await cur()).x); }
  check('ArrowRight from the number start moves right only, digit by digit', xs.every((x, i) => i === 0 || x >= xs[i - 1] - 1) && xs[5] > xs[0] + 20, xs.join(','));

  // ═════════ 2. الناتج: الكونسول ═════════
  await open('&colours=b', 1174);
  const questionSample = readFileSync(new URL('../test/سؤالان.nahj', import.meta.url), 'utf8');
  await ev(`window.__app.cons.clearSheet(); window.__app.loadText(${JSON.stringify(questionSample)}, 'أسئلة.nahj', null); window.__app.runProgram()`);
  for (let t = 0; t < 100 && !(await ev(`!!document.querySelector('.ask-in')`)); t++) await sleep(100);
  await ev(`window.__app.cons.answerNow('مجدي')`); await sleep(300); await ev(`window.__app.cons.answerNow('20')`);
  for (let t = 0; t < 100 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  await sleep(300);
  const o1 = await ev(`(() => { const ls = [...document.querySelectorAll('#out .ol')]; return { lines: ls.map((l) => l.textContent), ans: [...document.querySelectorAll('#out .ans')].map((a) => a.textContent), col: [...document.querySelectorAll('#out .ans')].map((a) => getComputedStyle(a).color), status: ([...document.querySelectorAll('.run-end')].pop()?.textContent ?? '') }; })()`);
  check('each question on its own line, answer after it', o1.lines.length >= 3 && o1.ans.length === 2 && o1.lines[0].includes(o1.ans[0]) && o1.lines[1].includes(o1.ans[1]), JSON.stringify(o1.lines));
  check('answers coloured differently from the output text', o1.col.length === 2 && o1.col[0] !== (await ev(`getComputedStyle(document.querySelector('#out .ol')).color`)));
  check('status line says انتهى', o1.status.startsWith('انتهى'), o1.status);
  check('no private-use markers left in the DOM text', !(await ev(`/[\uE000\uE001]/.test(document.getElementById('out').textContent)`)));
  const f = await ev(`(() => { const p = document.createElement('div'); p.style.fontFamily = 'var(--code)'; document.body.append(p); const same = getComputedStyle(p).fontFamily === getComputedStyle(document.getElementById('out')).fontFamily; p.remove();
    const out = document.getElementById('out'); const mk = (t) => { const s = document.createElement('span'); s.textContent = t; out.append(s); const w = s.getBoundingClientRect().width; s.remove(); return w; }; return { same, w70: mk('70'), w85: mk('85') }; })()`);
  check('#out uses --code font and «70» is as wide as «85»', f.same && Math.abs(f.w70 - f.w85) < 0.01, JSON.stringify(f));
  const rs = await ev(`(() => { const bad = []; for (const e of document.querySelectorAll('.col-out, .col-out *')) { const cs = getComputedStyle(e); if (cs.boxShadow !== 'none') bad.push(e.id || e.className + ':shadow');
    for (const k of ['borderTopLeftRadius', 'borderTopRightRadius', 'borderBottomLeftRadius', 'borderBottomRightRadius']) { const v = parseFloat(cs[k]); if (v > 6) bad.push((e.id || e.className) + ':' + k + '=' + cs[k]); } } return bad; })()`);
  check('no box-shadow and no radius > 6px in the output column', rs.length === 0, rs.join(' '));
  check('output column is flat (bg = editor bg)', await ev(`getComputedStyle(document.getElementById('out-body')).backgroundColor === getComputedStyle(document.getElementById('editor')).backgroundColor`));
  check('no textarea / resize handle in the page', await ev(`document.querySelectorAll('textarea').length === 0`));
  check('no answers dock element exists', await ev(`!document.getElementById('dock') && !document.getElementById('dock-rows') && !document.getElementById('dock-add')`));
  // «اسأل» بين تعليق ونص: ما يوقف (التشغيل بلا سؤال حقيقي ينتهي)
  const rq1 = await run('-- اسأل\nليكن ن = "اسأل"\nاطبع ن');
  check('«اسأل» inside comments/strings does not stop the run', rq1.ok && rq1.stdout.includes('اسأل'));
  const rq2 = await run('ليكن أ = اسأل "أول"\nليكن ب = اسأل "ثاني"\nاطبع أ و ب', ['س', 'ص']);
  check('answers arrive in order', rq2.ok && rq2.stdout.includes('س ص'), JSON.stringify(rq2.stdout));

  // ═════════ 3. الناتج: أخطاء وإيقاف ═════════
  const re = await run('ليكن س = 5\nاطبع الاسن\nاطبع س');
  check('error: item with start border, no box (no bg, no radius)', await ev(`(() => { const e = document.querySelector('.err-item'); const cs = getComputedStyle(e); return cs.backgroundColor === 'rgba(0, 0, 0, 0)' && cs.borderTopLeftRadius === '0px' && parseFloat(cs.borderInlineStartWidth) === 3; })()`));
  check('error: no message in the bar header; «خطأ بالسطر 2» in the sheet under the output', (await ev(`document.getElementById('done').textContent`)) === '' && (await ev(`document.querySelector('.run-end.err')?.textContent`)) === 'خطأ بالسطر 2', await ev(`document.getElementById('done').textContent`));
  check('empty program output note', (await run('ليكن س = 1')).ok && (await ev(`document.getElementById('out').textContent`)).includes('عمل البرنامج ولم يطبع شيئًا'));
  await ev(`document.getElementById('clear').hidden`);
  await run('اطبع "ا"\nاطبع "ب"');
  check('copy/clear visible only with output', await ev(`!document.getElementById('copy').hidden && !document.getElementById('clear').hidden`));
  await ev(`document.getElementById('clear').click()`);
  check('«مسح» empties the output and shows the hint', await ev(`document.querySelectorAll('#out .ol').length === 0 && document.getElementById('empty-t').textContent.includes('يظهر الناتج هنا') && document.getElementById('copy').hidden`));
  // طويل
  const long = await run('لكل ي من 1 إلى 300\n    اطبع ي');
  await sleep(200);
  check('long output sticks to the end like a terminal, run is finished', long.ok && (await ev(`(() => { const b = document.getElementById('out-body'); return b.scrollTop + b.clientHeight >= b.scrollHeight - 30; })()`)));
  await ev(`document.getElementById('out-body').scrollTop = 0`); await sleep(150);
  check('scrolled up: «لآخر الناتج» bar appears and scrolls to the end', await ev(`!document.getElementById('more').hidden`));
  await ev(`document.getElementById('to-end').click()`); await sleep(150);
  check('«لآخر الناتج» scrolls to the end', await ev(`(() => { const b = document.getElementById('out-body'); return b.scrollTop + b.clientHeight >= b.scrollHeight - 30; })()`));
  // إيقاف
  await ev(`(() => { window.__app.loadText('ليكن س = 0\\nطالما صح\\n    س = س + 1', 'ح.l0', null); window.__lastRun = null; window.__app.runProgram(); })()`);
  await sleep(700);
  check('running: «يعمل الآن…» + stop button', await ev(`document.getElementById('done').textContent === 'يعمل الآن…' && !document.getElementById('stop').hidden`));
  const t0 = Date.now();
  await ev(`document.getElementById('stop').click()`);
  for (let t = 0; t < 40 && !(await ev(`!!window.__lastRun`)); t++) await sleep(25);
  check('stop: «شغّل» is back fast, status «أُوقف»', Date.now() - t0 < 600 && (await ev(`!document.getElementById('run').hidden && ([...document.querySelectorAll('.run-end')].pop()?.textContent ?? '').startsWith('أُوقف')`)));

  // ═════════ 4. الضرب والقسمة ═════════
  for (const [code, want] of [['اطبع 2 * 3', '6'], ['اطبع 2 × 3', '6'], ['اطبع 6 / 3', null], ['اطبع 6 ÷ 3', null], ['ليكن س = 4\nاطبع س * س', '16'], ['اطبع 2*3', '6']]) {
    const r = await run(code);
    const lintN = await ev(`window.__app.engine.check(${JSON.stringify(code)}).length`);
    check(`«${code.replace('\n', ' ; ')}» runs (${r.stdout.trim()})`, r.ok && r.n === 0 && lintN === 0 && (want ? r.stdout.trim() === want : r.stdout.trim().length > 0), JSON.stringify(r));
  }
  const d1 = await run('اطبع 6 / 3'), d2 = await run('اطبع 6 ÷ 3');
  check('«/» and «÷» give the same result', d1.stdout === d2.stdout, d1.stdout.trim() + ' vs ' + d2.stdout.trim());
  await loadEd('اطبع 2 ');
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`);
  await ev(`[...document.querySelectorAll('#symbols button')].find((b) => b.textContent === '×').click()`);
  await c.send('Input.insertText', { text: ' 3 * 4' }); await sleep(500);
  check('symbols bar × inserts it, typing * stays *', (await cur()).doc === 'اطبع 2 × 3 * 4', (await cur()).doc);
  check('no lint error / wave on multiplication lines', (await ev(`document.querySelectorAll('.cm-wave').length`)) === 0);
  check('no unknown-name underline on operators', (await ev(`document.querySelectorAll('.sem-unk').length`)) === 0);

  // ═════════ 5. «الدليل» ═════════
  await open('&colours=b');
  await loadEd('لكل س في قائمة 1 و 2\n    اطبع س');
  await ev(`__editor.dispatch({ selection: { anchor: 2 } }); __editor.focus()`);
  await key('F1');
  const g1 = await ev(`({ shown: !document.getElementById('guide').hidden, outHidden: document.getElementById('out-body').hidden, first: document.querySelector('.g-row .g-name')?.textContent, open: !!document.querySelector('.g-row .g-body'), q: document.getElementById('g-q').value, focus: document.activeElement?.id, runVisible: document.getElementById('run').getBoundingClientRect().width > 0, editorVisible: document.getElementById('editor').getBoundingClientRect().width > 0 })`);
  check('F1 on «لكل» opens the guide with its entry first, expanded', g1.shown && g1.outHidden && g1.first === 'لكل في' && g1.open && g1.q === 'لكل' && g1.focus === 'g-q', JSON.stringify(g1));
  check('guide keeps «شغّل» and the code visible', g1.runVisible && g1.editorVisible);
  await key('Escape');
  check('Esc closes the guide and returns focus to the editor', await ev(`document.getElementById('guide').hidden && !document.getElementById('out-body').hidden && document.activeElement.closest('#editor') !== null`));
  await ev(`document.getElementById('btn-guide').click()`); await sleep(100);
  await ev(`(() => { const i = document.getElementById('g-q'); i.value = ''; i.dispatchEvent(new Event('input')); })()`); // البحث السابق محفوظ عمدًا
  { const n = await ev(`document.querySelectorAll('.g-row').length`); check('guide lists every entry when empty (count label matches rows)', n > 100 && (await ev(`document.getElementById('g-count').textContent`)) === n + ' مدخل', String(n)); }
  const typeQ = async (t) => { await ev(`(() => { const i = document.getElementById('g-q'); i.value = ''; i.focus(); })()`); await c.send('Input.insertText', { text: t }); await sleep(150); };
  await typeQ('حلقه');
  const gh = await ev(`[...document.querySelectorAll('.g-row .g-name')].map((e) => e.textContent)`);
  check('«حلقه» (typed without ة) finds «حلقة» entries (لكل في / كرر / طالما)', gh.includes('لكل في') && gh.length >= 2, gh.join('|'));
  await typeQ('الحقول');
  check('search ignores «ال»', (await ev(`document.querySelector('.g-row .g-name')?.textContent`)) === 'الحقول');
  await typeQ('zzzz');
  check('no results: Arabic hint', (await ev(`document.getElementById('g-count').textContent`)).includes('لا نتائج لـ«zzzz»') && (await ev(`document.querySelectorAll('.g-row').length`)) === 0);
  await typeQ('اطبع');
  check('count text for results', /^\d+ (نتيجة|نتائج)$/.test(await ev(`document.getElementById('g-count').textContent`)));
  await key('ArrowDown'); await key('Enter');
  check('↓ then Enter opens the second row', await ev(`document.querySelectorAll('.g-row')[1].querySelector('.g-body') !== null && document.querySelectorAll('.g-row .g-body').length === 1`));
  check('opened row has syntax, example (highlighted) and output', await ev(`(() => { const b = document.querySelector('.g-body'); return !!b.querySelector('.g-syn') && !!b.querySelector('.g-ex .cm-editor') && b.querySelectorAll('.g-ex .cm-line span').length > 0 && !!b.querySelector('.g-res'); })()`));
  // إدراج المثال: خطوة تراجع واحدة
  await ev(`document.getElementById('btn-guide').click()`); await sleep(100); // يغلق
  await loadEd('ليكن ن = 3\n'); await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`);
  await sleep(800);
  const before = (await cur()).doc;
  await ev(`window.__app.guide.open('لكل')`); await sleep(150);
  await ev(`[...document.querySelectorAll('.g-body .txt')].find((b) => b.textContent === 'أدرج بالمحرر').click()`); await sleep(200);
  const after = (await cur()).doc;
  check('insert example: added after the current line', after.startsWith(before.trimEnd()) && after.length > before.length && after.includes('لكل'), JSON.stringify(after));
  await ev(`__editor.focus()`); await key('z', 2, 90); await sleep(150);
  check('Ctrl+Z removes the inserted example in one step', (await cur()).doc === before, JSON.stringify((await cur()).doc));
  await ev(`window.__app.guide.close(false)`);
  check('no disabled «قريبًا» guide button', await ev(`!document.getElementById('btn-guide').disabled && !/قريبًا/.test(document.body.textContent)`));

  // ═════════ 6. الإعدادات ═════════
  await open('&colours=b');
  await ev(`window.__app.registry.commands.run('menu.look')`);
  const stepClick = async (id, n) => { for (let i = 0; i < n; i++) await ev(`document.getElementById('${id}').click()`); };
  await stepClick('fs-dec', 10);
  const s14 = await ev(`({ fs: document.getElementById('fs-val').textContent, px: getComputedStyle(document.querySelector('.cm-scroller')).fontSize, out: getComputedStyle(document.getElementById('out')).fontSize, menuOpen: !document.getElementById('menu-look').hidden, dis: document.getElementById('fs-dec').disabled })`);
  check('font size min is 14 (editor 14px, output 12px), menu stays open', s14.fs === '14' && s14.px === '14px' && s14.out === '12px' && s14.menuOpen && s14.dis, JSON.stringify(s14));
  await stepClick('lh-dec', 10);
  check('line spacing min 1.7', (await ev(`document.getElementById('lh-val').textContent`)) === '1.7');
  await stepClick('lh-inc', 20);
  check('line spacing max 2.3', (await ev(`document.getElementById('lh-val').textContent`)) === '2.3');
  await ev(`document.getElementById('look-reset').click()`);
  check('reset restores 18 / 1.9 / plex / b', await ev(`document.getElementById('fs-val').textContent === '18' && document.getElementById('lh-val').textContent === '1.9' && document.documentElement.dataset.font === 'plex' && document.documentElement.dataset.colours === 'b'`));
  await ev(`document.querySelector('[data-font="naskh"]').click()`);
  check('font option applies instantly', await ev(`document.documentElement.dataset.font === 'naskh' && /Naskh/.test(getComputedStyle(document.querySelector('.cm-scroller')).fontFamily)`));
  check('each font name is written in its own font', await ev(`[...document.querySelectorAll('#menu-look [data-font]')].map((b) => b.style.fontFamily).every((f, i, a) => f && new Set(a).size === 3)`));
  await ev(`window.__app.registry.commands.run('menu.look')`);
  await ev(`document.body.focus()`);
  await key('=', 2, 187); await key('=', 2, 187);
  check('Ctrl+= twice -> 20', (await ev(`document.getElementById('fs-val').textContent`)) === '20');
  await key('-', 2, 189);
  check('Ctrl+- -> 19', (await ev(`document.getElementById('fs-val').textContent`)) === '19');
  await key('0', 2, 48);
  check('Ctrl+0 -> 18', (await ev(`document.getElementById('fs-val').textContent`)) === '18');
  // الحفظ بين الجلسات
  await ev(`window.__app.registry.commands.run('menu.look')`);
  await stepClick('fs-inc', 8); await stepClick('lh-inc', 2);
  await ev(`document.querySelector('[data-colours="a"]').click()`);
  await ev(`window.__app.registry.commands.run('menu.look')`);
  await ev(`window.__app.loadText(__editor.state.doc.toString(), 'x.l0', null)`);
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
  const per = await ev(`({ fs: document.documentElement.style.getPropertyValue('--fs'), lh: document.documentElement.style.getPropertyValue('--lh'), font: document.documentElement.dataset.font, col: document.documentElement.dataset.colours, hasInline: [...document.head.querySelectorAll('script:not([src])')].some((s) => s.textContent.includes('nahj.')) })`);
  check('settings persist after reload (26px, 2.1, naskh, a) via the head script', per.fs === '26px' && per.lh === '2.1' && per.font === 'naskh' && per.col === 'a' && per.hasInline, JSON.stringify(per));
  for (const fs of [14, 26]) {
    for (const w of [900, 1174, 1600]) {
      await open(`&fs=${fs}`, w);
      for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
      await sleep(250);
      const m = await ev(`({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, bsw: document.body.scrollWidth, bcw: document.body.clientWidth, outSw: document.getElementById('out-body').scrollWidth, outCw: document.getElementById('out-body').clientWidth })`);
      check(`no horizontal overflow at fs=${fs}, width=${w}`, m.sw === m.cw && m.bsw === m.bcw && m.outSw === m.outCw, JSON.stringify(m));
    }
  }
  // تنظيف التخزين
  await ev(`localStorage.clear()`);

  // ═════════ 7. الحفظ والفتح (بدائل حوار الملفات بالمتصفح) ═════════
  await open('&colours=b');
  const rt = await ev(`(async () => {
    const original = 'ليكن س = 125 + 7\\r\\nاطبع "مرحبا يا مجدي" و س\\r\\n';
    window.__app.loadText(original, 'برنامج مجدي.l0', null);
    const store = { blob: null, name: null };
    window.showSaveFilePicker = async (o) => { store.name = o.suggestedName; return { name: o.suggestedName, createWritable: async () => ({ write: async (b) => { store.blob = b; }, close: async () => {} }) }; };
    window.showOpenFilePicker = async () => [{ name: store.name, getFile: async () => new File([store.blob], store.name) }];
    await window.__app.saveFile(true);
    const bytes = new Uint8Array(await store.blob.arrayBuffer());
    const hasBom = bytes[0] === 0xEF && bytes[1] === 0xBB, hasCr = bytes.includes(13);
    window.__app.loadText('-- غيّرنا', 'x.l0', null);
    await window.__app.openFile();
    const reopened = __editor.state.doc.toString();
    await window.__app.saveFile(true);
    const bytes2 = new Uint8Array(await store.blob.arrayBuffer());
    return { name: store.name, hasBom, hasCr, same: bytes.length === bytes2.length && bytes.every((b, i) => b === bytes2[i]), reopened, expected: window.__app.normalizeText(original), fname: document.getElementById('fname').textContent };
  })()`);
  check('save: UTF-8 without BOM, LF only, .l0 name kept', rt.name === 'برنامج مجدي.l0' && !rt.hasBom && !rt.hasCr, JSON.stringify({ n: rt.name, bom: rt.hasBom, cr: rt.hasCr }));
  check('reopen gives the same text; saving again is byte-identical', rt.reopened === rt.expected && rt.same && rt.fname === 'برنامج مجدي.l0', JSON.stringify(rt));
  const ext = await ev(`(async () => { let n = null; window.showSaveFilePicker = async (o) => { n = o.suggestedName; throw Object.assign(new Error('x'), { name: 'AbortError' }); }; window.__app.loadText('اطبع 1', 'بدون امتداد', null); await window.__app.saveFile(true); return n; })()`);
  check('default extension .nahj is suggested', ext === 'بدون امتداد.nahj', ext);

  // ═════════ 9. محاذاة أرقام السطور مع النص، عند كل تباعد وحجم ═════════
  await open('&colours=b');
  const SAMPLE = ['ليكن فواكه = قائمة "تفاح" و "موز"', 'أضف "برتقال" إلى الفواكه', 'اطبع "عندي" و عدد الفواكه', 'لكل فاكهة في الفواكه', '    اطبع "بحب" و الفاكهة', '', 'ليكن أرقام = قائمة 1 و 2 و 3', 'اطبع أرقام', 'اطبع 5'].join(String.fromCharCode(10));
  await ev(`window.__app.loadText(${JSON.stringify(SAMPLE)}, 'ت.l0', null); __editor.focus()`);
  const gutterGap = () => ev(`(() => {
    const lines = [...document.querySelectorAll('#editor .cm-content .cm-line')];
    const els = [...document.querySelectorAll('.cm-lineNumbers .cm-gutterElement')].filter((e) => e.style.height !== '0px');
    let worst = 0;
    els.forEach((e, i) => { const l = lines[i]; if (!l) { worst = 999; return; } const a = e.getBoundingClientRect(), b = l.getBoundingClientRect(); worst = Math.max(worst, Math.abs(a.top - b.top), Math.abs(a.height - b.height)); });
    return { n: els.length, lines: lines.length, worst: Math.round(worst * 10) / 10, h: Math.round(lines[1].getBoundingClientRect().height * 10) / 10 };
  })()`);
  for (const [fs, lh] of [[14, 1.7], [18, 1.9], [21, 1.7], [21, 2.0], [26, 2.3], [14, 2.3], [26, 1.7]]) {
    await ev(`window.__app.settings.set({ fs: ${fs}, lh: ${lh} })`); await sleep(350);
    const g = await gutterGap();
    check(`gutter lines up with text at font ${fs} / spacing ${lh}`, g.n === g.lines && g.worst <= 1, JSON.stringify(g));
  }
  await ev(`window.__app.settings.set({ fs: 18, lh: 1.9 })`);

  // ═════════ 10. تباعد محفوظ أقل من الحد الأدنى يُرفع إلى 1.7 ═════════
  await ev(`localStorage.setItem('nahj.lh', '1.5')`);
  await open('&colours=b');
  const mig = await ev(`(() => {
    const t = (s) => [...document.querySelectorAll(s)].map((e) => e.getBoundingClientRect().top);
    const gl = t('.cm-lineNumbers .cm-gutterElement').slice(1), ln = t('.cm-content .cm-line');
    return { lh: document.documentElement.style.getPropertyValue('--lh'), val: document.getElementById('lh-val').textContent, stored: localStorage.getItem('nahj.lh'), gStep: gl[2] - gl[1], lStep: ln[2] - ln[1] };
  })()`);
  check('saved spacing 1.5 loads as 1.7; gutter step == line step', mig.lh === '1.7' && mig.val === '1.7' && mig.stored === '1.7' && Math.abs(mig.gStep - mig.lStep) < 0.6 && mig.lStep > 20, JSON.stringify(mig));
  await ev(`localStorage.clear()`);

  // ═════════ 11. تحرير بأسلوب VS Code: سحب على أرقام السطور، حذف/نقل أسطر، مؤشرات متعددة، تحديد عمودي ═════════
  await open('&colours=b');
  const mouse = async (type, x, y, extra = {}) => { await c.send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: 1, ...extra }); await sleep(60); };
  const gutterY = (n) => ev(`(() => { const e = [...document.querySelectorAll('.cm-lineNumbers .cm-gutterElement')].filter((x) => x.style.height !== '0px')[${n - 1}].getBoundingClientRect(); return { x: e.left + e.width / 2, y: e.top + e.height / 2 }; })()`);
  const L6 = ['سطر أول', 'سطر ثاني', 'سطر ثالث', 'سطر رابع', 'سطر خامس', 'سطر سادس'].join(String.fromCharCode(10));
  const doc = () => ev(`__editor.state.doc.toString()`);
  const sel = () => ev(`__editor.state.selection.ranges.map((r) => [r.anchor, r.head])`);
  await loadEd(L6);
  let g2 = await gutterY(2), g4 = await gutterY(4);
  await mouse('mousePressed', g2.x, g2.y); await mouse('mouseMoved', g2.x, (g2.y + g4.y) / 2, { buttons: 1 }); await mouse('mouseMoved', g4.x, g4.y, { buttons: 1 }); await mouse('mouseReleased', g4.x, g4.y);
  const sl = await ev(`(() => { const s = __editor.state.selection.main, d = __editor.state.doc; return { a: d.lineAt(s.from).number, b: d.lineAt(s.to).number, fromCol: s.from - d.lineAt(s.from).from, toCol: s.to - d.lineAt(s.to).from }; })()`);
  check('gutter drag 2 -> 4 selects whole lines 2..4 (to start of line 5)', sl.a === 2 && sl.fromCol === 0 && sl.b === 5 && sl.toCol === 0, JSON.stringify(sl));
  await key('Delete', 0, 46);
  const afterDel = await doc();
  check('Delete removes exactly those 3 lines', afterDel === ['سطر أول', 'سطر خامس', 'سطر سادس'].join(String.fromCharCode(10)), afterDel);
  await loadEd(L6);
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.line(2).from + 2 } })`);
  await key('ArrowDown', 1, 40);                       // Alt+↓
  check('Alt+Down moves the line down (RTL text)', (await doc()).split(String.fromCharCode(10)).slice(0, 3).join('|') === 'سطر أول|سطر ثالث|سطر ثاني', await doc());
  await key('ArrowUp', 1, 38); await key('ArrowUp', 1, 38);
  check('Alt+Up moves it back up and above', (await doc()).split(String.fromCharCode(10))[0] === 'سطر ثاني', await doc());
  await loadEd(L6);
  await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.line(2).from + 3 } })`);
  await key('ArrowDown', 3, 40);                       // Ctrl+Alt+↓
  const two = await sel();
  await c.send('Input.insertText', { text: 'X' }); await sleep(100);
  const dd = (await doc()).split(String.fromCharCode(10));
  check('Ctrl+Alt+Down adds a second cursor; typing inserts in both lines', two.length === 2 && dd[1].includes('X') && dd[2].includes('X') && !dd[0].includes('X') && !dd[3].includes('X'), JSON.stringify({ two, dd }));
  await key('ArrowUp', 3, 38); await key('ArrowUp', 3, 38);
  check('Ctrl+Alt+Up adds cursors above', (await sel()).length >= 3);
  await loadEd('اطبع س\nاطبع س\nليكن س = 1\nاطبع س');
  await ev(`__editor.dispatch({ selection: { anchor: 3, head: 4 } })`);        // «س» الأولى
  await key('d', 2, 68); await key('d', 2, 68);        // Ctrl+D مرتين
  check('Ctrl+D selects the next occurrences', (await sel()).length === 3, JSON.stringify(await sel()));
  await loadEd('اطبع 1\nاطبع 2\nاطبع 3');
  const p1 = await ev(`(() => { const e = __editor, a = e.coordsAtPos(e.state.doc.line(1).from + 1), b = e.coordsAtPos(e.state.doc.line(3).from + 1); return { ax: a.left, ay: (a.top + a.bottom) / 2, by: (b.top + b.bottom) / 2 }; })()`);
  await mouse('mousePressed', p1.ax, p1.ay); await mouse('mouseReleased', p1.ax, p1.ay);
  await mouse('mousePressed', p1.ax, p1.by, { modifiers: 1 }); await mouse('mouseReleased', p1.ax, p1.by, { modifiers: 1 });
  check('Alt+click adds a cursor', (await sel()).length === 2, JSON.stringify(await sel()));
  await loadEd('اطبع 1\nاطبع 2\nاطبع 3');
  await mouse('mousePressed', p1.ax - 2, p1.ay, { modifiers: 9 }); await mouse('mouseMoved', p1.ax - 20, p1.by, { modifiers: 9, buttons: 1 }); await mouse('mouseMoved', p1.ax - 26, p1.by, { modifiers: 9, buttons: 1 }); await mouse('mouseReleased', p1.ax - 26, p1.by, { modifiers: 9 });
  check('Alt+Shift+drag makes a column (box) selection across 3 lines', (await sel()).filter((r) => r[0] !== r[1]).length === 3, JSON.stringify(await sel()));

  // ═════════ 12. الاتجاه: قاعدة السطر، الوضعان، النص العربي/اللاتيني المختلط ═════════
  const rectOf = (from, to) => ev(`(() => { const e = __editor; const a = e.coordsForChar(${from}), b = e.coordsForChar(${to - 1}); return a && b ? { l: Math.min(a.left, b.left), r: Math.max(a.right, b.right) } : null; })()`);
  const caretX = () => ev(`(() => { const k = document.querySelector('.cm-cursor'); return k ? k.getBoundingClientRect().left : null; })()`);
  const lineOf = (n) => ev(`(() => { const l = __editor.state.doc.line(${n}); return { from: l.from, to: l.to }; })()`);
  await open('&colours=b');
  check('lineDir rule: Arabic/none -> rtl, Latin -> ltr (skips spaces, digits, symbols)', await ev(`(() => { const d = window.__app.lineDir; return d('اطبع x') === 'rtl' && d('    x = 1') === 'ltr' && d('[2، 4]') === 'rtl' && d('') === 'rtl' && d('-- note') === 'ltr' && d('"Hello"') === 'ltr' && d('12 + 3') === 'rtl' && d('اطبع "Hello"') === 'rtl'; })()`));
  // (2) سطر لاتيني بمسافة بادئة داخل كتلة «لكل»: حافته اليمنى = حافة السطر العربي المجاور
  await loadEd(['لكل س في قائمة', '    اطبع س', '    x = x + 1', 'print(x)', 'اطبع 1'].join(String.fromCharCode(10)));
  const l2 = await lineOf(2), l3 = await lineOf(3);
  const r2 = await rectOf(l2.from + 4, l2.to), r3 = await rectOf(l3.from + 4, l3.to);
  check('Latin line `    x = x + 1` keeps its indent on the right: right edge == neighbouring Arabic line', r2 && r3 && Math.abs(r2.r - r3.r) <= 1, JSON.stringify({ r2, r3 }));
  const l4 = await lineOf(4), lineBox = await ev(`(() => { const l = document.querySelectorAll('.cm-line')[3].getBoundingClientRect(); return { l: l.left, r: l.right }; })()`);
  const r4 = await rectOf(l4.from, l4.to);
  check('Latin line sits at the right edge, not the left', Math.abs(lineBox.r - 10 - r4.r) <= 1.5, JSON.stringify({ lineBox, r4 }));
  // (4) print(x): الأقواس سليمة وترتيب الحروف صحيح، والسهم الأيسر يتحرك يسارًا بلا قفزات
  const xsL = [];
  for (let i = l4.from; i < l4.to; i++) xsL.push((await rectOf(i, i + 1)).l);
  check('print(x) draws left-to-right in order (no garbling)', xsL.every((v, i) => i === 0 || v > xsL[i - 1]), JSON.stringify(xsL));
  await ev(`__editor.focus(); __editor.dispatch({ selection: { anchor: ${l4.to - 1} } })`); await sleep(150);
  const walk = [await caretX()];
  for (let i = 0; i < 6; i++) { await key('ArrowLeft'); walk.push(await caretX()); }
  const steps = walk.slice(1).map((v, i) => walk[i] - v), pos8 = await ev(`__editor.state.selection.main.head`);
  const cw = xsL[1] - xsL[0];
  check('ArrowLeft along a Latin line moves left exactly one char width per press (visual, no jumps)', steps.length === 6 && steps.every((s) => Math.abs(s - cw) < 1.5) && pos8 === l4.to - 7, JSON.stringify({ steps, cw, pos8, from: l4.from }));
  await ev(`__editor.dispatch({ selection: { anchor: ${l4.from + 3} } })`); await key('Home', 0, 36);
  check('Home goes to the first char of a Latin line', (await ev(`__editor.state.selection.main.head`)) === l4.from);
  // (3) الناتج: [2، 4، 6، 8] عند الحافة اليمنى و2 أقصى اليمين
  const rr = await run('ليكن أرقام = قائمة 2 و 4 و 6 و 8\nاطبع أرقام');
  const outBox = await ev(`(() => { const d = document.querySelector('#out .ol'); const body = document.getElementById('out').getBoundingClientRect(); const t = document.createRange(); t.selectNodeContents(d); const tb = t.getBoundingClientRect(); const pos = (ch) => { const w = document.createTreeWalker(d, NodeFilter.SHOW_TEXT); let n, o = 0; while ((n = w.nextNode())) { const i = n.data.indexOf(ch); if (i >= 0) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 1); return r.getBoundingClientRect().left; } } return null; }; return { dir: d.dir, text: d.textContent, textRight: tb.right, boxRight: body.right - 20, x2: pos('2'), x8: pos('8') }; })()`);
  check('output [2، 4، 6، 8] is right-aligned with 2 rightmost', rr.ok && outBox.dir === 'rtl' && Math.abs(outBox.textRight - outBox.boxRight) <= 2 && outBox.x2 > outBox.x8, JSON.stringify(outBox));
  const rl = await run('اطبع "Hello, world!"\nاطبع "مرحبا"');
  check('output lines take direction from lineDir, no plaintext', await ev(`(() => { const o = [...document.querySelectorAll('#out .ol')]; return getComputedStyle(o[0]).unicodeBidi !== 'plaintext' && o[0].dir === 'ltr' && o[1].dir === 'rtl' && getComputedStyle(o[0]).textAlign === 'right'; })()`));
  // الوضع الثاني: اتجاه كل سطر لحاله
  await open('&colours=b&lines=each');
  await loadEd(['لكل س في قائمة', '    x = x + 1', '    اطبع س', 'print(x)'].join(String.fromCharCode(10)));
  const each = await ev(`(() => { const ls = [...document.querySelectorAll('.cm-line')]; return { dirs: ls.map((l) => l.getAttribute('dir')), left: ls[3].getBoundingClientRect().left, textLeft: __editor.coordsForChar(__editor.state.doc.line(4).from).left, gutterRight: document.querySelector('.cm-gutters').getBoundingClientRect().left > ls[0].getBoundingClientRect().left, editorDir: document.querySelector('.cm-editor').getAttribute('dir') }; })()`);
  check('"each line its own direction": Latin lines dir=ltr and start at the left; gutter stays right; .cm-editor dir untouched', each.dirs[1] === 'ltr' && each.dirs[3] === 'ltr' && each.dirs[0] === 'rtl' && each.dirs[2] === 'rtl' && Math.abs(each.textLeft - each.left - 10) <= 1.5 && each.gutterRight && each.editorDir === null, JSON.stringify(each));
  // التبديل من القائمة يعمل فورًا ويُحفظ
  await open('&colours=b');
  await ev(`window.__app.registry.commands.run('menu.look')`);
  { const r = await ev(`JSON.stringify([...document.querySelectorAll('#menu-look [data-lines]')].map((b) => b.dataset.lines + ':' + b.getAttribute('aria-checked')))`); check('direction setting defaults to «كل الأسطر من اليمين»', r === '["rtl:true","each:false"]', r); }
  await ev(`window.__app.loadText('x = 1', 'x.l0', null)`);
  await ev(`document.querySelector('#menu-look [data-lines="each"]').click()`); await sleep(250);
  check('switching to «اتجاه كل سطر لحاله» applies at once and is saved', await ev(`document.querySelector('.cm-line').getAttribute('dir') === 'ltr' && localStorage.getItem('nahj.lines') === 'each' && document.documentElement.dataset.lines === 'each'`));
  await ev(`document.querySelector('#menu-look [data-lines="rtl"]').click()`); await sleep(250);
  // بوضع «من اليمين» السطر اللاتيني LTR كمان بس مفروش على اليمين (صنف cm-ltrline)
  check('and back', await ev(`document.querySelector('.cm-line').classList.contains('cm-ltrline') && getComputedStyle(document.querySelector('.cm-line')).textAlign === 'right' && localStorage.getItem('nahj.lines') === 'rtl'`));
  await ev(`localStorage.clear()`);
  // (5) لوحة بايثون: كل الأسطر من اليسار، تبدأ على بعد 20px
  await open('&colours=b');
  await ev(`window.__app.loadText('ليكن س = 2 * 3\\nاطبع س', 'ت.l0', null)`); await sleep(200);
  await ev(`document.getElementById('btn-gear').click(); document.getElementById('topy').click()`); await sleep(400);
  const pyl = await ev(`(() => { const host = document.querySelector('#py-code .cm-content').getBoundingClientRect(); const ls = [...document.querySelectorAll('#py-code .cm-line')].filter((l) => l.textContent.trim()); return ls.map((l) => { const r = document.createRange(); r.selectNodeContents(l); return Math.round(r.getBoundingClientRect().left - host.left); }); })()`);
  check('every Python line starts 20px from the left', pyl.length >= 3 && pyl.every((x) => x === 20), JSON.stringify(pyl));
  const pyc = await ev(`(() => { const l = [...document.querySelectorAll('#py-code .cm-line')].find((x) => x.textContent.includes('#')); return l ? !!l.querySelector('.cm-rtl, .cm-ltr') : null; })()`);
  check('Python comments are isolated (own direction)', pyc === true, String(pyc));
  await ev(`document.getElementById('py-close').click()`);

  // ═════════ 13. كتابة خليط عربي/إنجليزي داخل سطر عربي: ترتيب العرض والمؤشر ═════════
  await open('&colours=b');
  const typeChars = async (text) => { for (const ch of text) { await c.send('Input.insertText', { text: ch }); await sleep(60); } };
  const rect = (a, b) => rectOf(a, b);
  // أ) «hi» داخل نص بين علامتي اقتباس
  await loadEd('اطبع ""');
  await ev(`__editor.dispatch({ selection: { anchor: 6 } })`);
  const stepsA = [];
  for (const ch of ['h', 'i']) {
    await typeChars(ch);
    const head = await ev(`__editor.state.selection.main.head`), r = await rect(head - 1, head), cx = await caretX();
    stepsA.push({ ch, head, cx: Math.round(cx), right: Math.round(r.r), left: Math.round(r.l) });
  }
  const hiR = await rect(6, 7), iR = await rect(7, 8);
  check('typing h then i inside quotes: text in order, "hi" reads left-to-right, caret stays after the typed char', (await doc()) === 'اطبع "hi"' && hiR.l < iR.l && stepsA.every((s) => Math.abs(s.cx - s.right) <= 2), JSON.stringify({ stepsA, hiR, iR }));
  await typeChars(' يا مجدي');
  const dA = await doc(), headA = await ev(`__editor.state.selection.main.head`), lastR = await rect(headA - 1, headA), cxA = await caretX();
  check('then Arabic after it: doc correct, caret at the end of the typed Arabic', dA === 'اطبع "hi يا مجدي"' && Math.abs(cxA - lastR.l) <= 2, JSON.stringify({ dA, cxA, lastR }));
  // ب) «مرحبا hello»: لاتيني داخل نص عربي
  await loadEd('اطبع "مرحبا"');
  await ev(`__editor.dispatch({ selection: { anchor: 11 } })`);
  await typeChars(' hello');
  const hB = await ev(`__editor.state.selection.main.head`), rB = await rect(hB - 1, hB), cxB = await caretX();
  const wB = await rect(12, 17), aB = await rect(6, 11);
  check('«مرحبا hello»: doc correct, "hello" is left of «مرحبا» and reads left-to-right, caret after the last typed letter', (await doc()) === 'اطبع "مرحبا hello"' && wB.r <= aB.l + 8 && Math.abs(cxB - rB.r) <= 2, JSON.stringify({ doc: await doc(), cxB, rB, wB, aB }));
  // ج) معرّف إنجليزي داخل سطر عربي: «ليكن name = 5»
  await loadEd('ليكن  = 5');
  await ev(`__editor.dispatch({ selection: { anchor: 5 } })`);
  const stepsC = [];
  for (const ch of 'name') {
    await typeChars(ch);
    const head = await ev(`__editor.state.selection.main.head`), r = await rect(head - 1, head), cx = await caretX();
    stepsC.push(Math.abs(cx - r.r) <= 2);
  }
  const nameR = await rect(5, 9), fiveR = await rect(12, 13), kwR = await rect(0, 4);
  check('«ليكن name = 5»: keyword rightmost, then name, then = and 5 (logical order right-to-left), caret follows each typed letter', (await doc()) === 'ليكن name = 5' && stepsC.every(Boolean) && kwR.l > nameR.r && nameR.l > fiveR.l, JSON.stringify({ stepsC, kwR, nameR, fiveR }));
  // د) تعليق إنجليزي داخل سطر عربي
  await loadEd('اطبع 1 ');
  await ev(`__editor.dispatch({ selection: { anchor: 7 } })`);
  await typeChars('-- note here');
  const hD = await ev(`__editor.state.selection.main.head`), cxD = await caretX(), rD = await rect(hD - 1, hD);
  const dashR = await rect(7, 9), noteR = await rect(10, 14), hereR = await rect(15, 19), kwD = await rect(0, 4);
  check('English comment: reads left-to-right (-- note here) and sits left of the Arabic code, caret after the last letter', (await doc()) === 'اطبع 1 -- note here' && dashR.l < noteR.l && noteR.l < hereR.l && hereR.r < kwD.l && Math.abs(cxD - rD.r) <= 2, JSON.stringify({ dashR, noteR, hereR, kwD, cxD, rD }));
  // انتقال المؤشر عبر الحد بين العربي واللاتيني: كل ضغطة سهم تحرّك المؤشر بصريًا في اتجاه واحد دون قفزات كبيرة
  await loadEd('اطبع "hi يا مجدي" و name');
  await ev(`__editor.focus(); __editor.dispatch({ selection: { anchor: 0 } })`); await sleep(100);
  const wk = [await caretX()];
  for (let i = 0; i < 22; i++) { await key('ArrowLeft'); wk.push(await caretX()); }
  const big = wk.slice(1).map((v, i) => Math.abs(v - wk[i])).filter((d) => d > 70).length;
  check('arrowing across Arabic/Latin boundaries has no large jumps (<=1 boundary jump)', big <= 2 && wk.every((v) => v !== null), JSON.stringify({ big, wk: wk.map(Math.round) }));
  check('selection across the boundary highlights sanely (Shift+Left x3 selects 3 chars)', await (async () => { await ev(`__editor.dispatch({ selection: { anchor: 10 } })`); for (let i = 0; i < 3; i++) await key('ArrowLeft', 8); const s = await ev(`(() => { const r = __editor.state.selection.main; return Math.abs(r.head - r.anchor); })()`); return s === 3; })());

  // ═════════ 14. «*» و«/» أولًا بشريط الرموز، والأربعة متساوية بالتلوين ═════════
  await open('&colours=b');
  const bar = await ev(`[...document.querySelectorAll('#symbols button')].map((b) => b.textContent)`);
  check('symbols bar starts with * and / then × ÷', bar.indexOf('*') >= 0 && bar.indexOf('/') >= 0 && bar.indexOf('*') < bar.indexOf('×') && bar.indexOf('/') < bar.indexOf('÷'), JSON.stringify(bar));
  await loadEd('ليكن س = 6 * 3 / 2 × 4 ÷ 2');
  check('all four operators are highlighted alike (same colour and weight)', await ev(`(() => { const w = document.createTreeWalker(document.querySelector('.cm-content'), NodeFilter.SHOW_TEXT); const seen = {}; for (let n; (n = w.nextNode());) for (const ch of n.data) if ('*/×÷'.includes(ch)) { const s = getComputedStyle(n.parentElement); seen[ch] = s.color + '|' + s.fontWeight; } return Object.keys(seen).length === 4 && new Set(Object.values(seen)).size === 1; })()`));

  // ═════════ 8. «حوّل لبايثون» ═════════
  await open('&colours=b');
  await ev(`window.__app.loadText('ليكن س = 2 * 3\\nاطبع س', 'ت.l0', null)`); await sleep(200);
  await ev(`document.getElementById('btn-gear').click()`);
  await ev(`document.getElementById('topy').click()`); await sleep(300);
  const py1 = await ev(`({ shown: !document.getElementById('py').hidden, outHidden: document.getElementById('out-body').hidden, code: document.querySelector('#py-code .cm-content')?.textContent, full: window.__lastPython?.python || '', hl: document.querySelectorAll('#py-code .tok-kw, #py-code .tok-num, #py-code .sem-def-fn').length, ro: document.querySelector('#py-code .cm-content')?.getAttribute('contenteditable'), dir: getComputedStyle(document.getElementById('py-code')).direction })`);
  check('«حوّل لبايثون» shows read-only highlighted Python in place of the output', py1.shown && py1.outHidden && /print\(/.test(py1.full) && py1.code.length > 0 && py1.hl > 0 && py1.ro === 'false' && py1.dir === 'ltr', JSON.stringify(py1).slice(0, 600)); // «print» من النص الكامل: المحرر ما بيرسم إلا الأسطر الظاهرة، ومقدمة الملف طولت
  const pyBefore = py1.code;
  await ev(`document.getElementById('py-contest').click()`); await sleep(200);
  const py2 = await ev(`({ code: document.querySelector('#py-code .cm-content').textContent, on: document.getElementById('py-contest').getAttribute('aria-checked') })`);
  check('contest-mode switch regenerates the code (def main)', py2.on === 'true' && py2.code !== pyBefore && /def main/.test(py2.code), py2.code);
  await ev(`document.getElementById('py-contest').click()`);
  await ev(`window.__app.loadText('استخدم إحصاء\\nاطبع 1', 'ت.l0', null)`); await sleep(500);
  check('unsupported program shows the converter error, not code', await ev(`document.querySelectorAll('#py-errs .err-item').length === 1 && document.getElementById('py-save').disabled`));
  await ev(`document.getElementById('py-close').click()`);
  check('closing returns the output column', await ev(`document.getElementById('py').hidden && !document.getElementById('out-body').hidden`));
  c.close();
} finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
