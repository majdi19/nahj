// فحص شامل لنسخة الويب (dist/) بكروم headless. تشغيل: node scripts/verify.mjs
//   كل المثال الظاهرة تشتغل بلا خطأ، أول إطلاق ينتهي بـ«تم»، الأخطاء بمكانين، النقر على «السطر N»، الفاصلة اللاتينية،
//   لا خط مائل ولا خط آلة كاتبة للعربي، أقصى عدد ألوان بارزة بالسطر، الأسماء المجهولة، زر الإيقاف (حلقة لا تنتهي).
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1174, height: 800, deviceScaleFactor: 1, mobile: false });
  const open = async (q = '') => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first${q}&t=${Date.now()}` });
    for (let i = 0; i < 80; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await ev(`window.__app.runProgram()`); // أول فتح ما بيشغّل لحاله: الفحص بيكبس «شغّل»
  };
  const waitDone = async (ms = 12000) => { for (let t = 0; t < ms; t += 100) { if (await ev(`!document.getElementById('run').hidden`)) return; await sleep(100); } };

  await open('&colours=b');
  await waitDone(); await sleep(500);
  check('first launch waits at the first question of example 01', !!(await ev(`document.querySelector('.ask-in')`)), await ev(`document.getElementById('done').textContent`));
  check('first launch loads example 01', (await ev(`window.__app.firstLaunch && __editor.state.doc.toString().includes('اسأل')`)));
  check('no answers dock (the console asks inline)', await ev(`!document.getElementById('dock')`));

  // كل مثال ظاهر
  const exs = await ev(`window.__app.EXAMPLES.map((e) => e.name)`);
  console.log('visible examples:', exs.join(' | '));
  const stats = [];
  const publicRelease = !(await ev('!!window.__app.lessons'));
  for (let i = 0; i < exs.length; i++) {
    // نوقف اللي شغّال ونستنى لحد ما يوقف فعلًا: الإيقاف بيخلص بعدين، وقبلها «شغّل» ما بتعمل إشي ونتيجة التشغيل القديم بتنحسب غلط
    await ev(`(() => { const e = window.__app.EXAMPLES[${i}]; window.__app.cons.stop(); window.__app.loadText(e.src, e.name, null); })()`);
    await waitDone();
    await ev(`(() => { window.__lastRun = null; window.__app.runProgram(); })()`);
    const isBall = publicRelease && exs[i].startsWith('06');
    const inputs = publicRelease && exs[i].startsWith('05') ? ['3', '9', '7'] : ['سامي', '20'];
    let answers = 0;
    if (isBall) {
      for (let t = 0; t < 120 && !(await ev('__app.game.shown >= 6')); t++) await sleep(100);
      check(`example ${exs[i]} draws a moving ball`, await ev('__app.game.shown >= 6'));
      await ev(`document.getElementById('stop').click()`);
      await waitDone();
    } else {
      for (let t = 0; t < 120 && !(await ev(`!!window.__lastRun`)); t++) {
        if (answers < inputs.length && await ev(`!!document.querySelector('.ask-in')`))
          await ev(`window.__app.cons.answerNow(${JSON.stringify(inputs[answers++])})`);
        await sleep(100);
      }
      const r = await ev(`window.__lastRun && ({ stopped: __lastRun.stopped, ok: __lastRun.ok, n: __lastRun.diags.length, cards: document.querySelectorAll('.err-item').length })`);
      check(`example ${exs[i]} runs without error`, r && r.ok && !r.stopped && r.n === 0 && r.cards === 0, JSON.stringify(r));
      if (exs[i].startsWith('01')) {
        const greeting = publicRelease ? 'مرحبًا يا سامي' : 'أهلًا بك يا سامي';
        check('example 01 asks and greets by name', answers === (publicRelease ? 1 : 2) && !!(await ev(`window.__lastRun?.stdout.includes(${JSON.stringify(greeting)})`)), `answers=${answers}`);
      }
    }
    // ألوان بارزة بالسطر + أسماء مجهولة (بالوضع ب)
    const s = await ev(`(() => { const lines = [...document.querySelectorAll('.cm-line')]; let max = 0, worst = '', unk = [];
      for (const l of lines) { const set = new Set(); l.querySelectorAll('span').forEach((s) => { const c = s.className;
        if (/\\btok-kw\\b/.test(c)) set.add('kw'); if (/sem-(def-fn|def-var|fn|var|lib)/.test(c) && !/sem-q/.test(c)) set.add('name'); if (/tok-str/.test(c)) set.add('str'); if (/tok-num/.test(c)) set.add('num'); if (/sem-unk/.test(c)) unk.push(s.textContent); });
        if (set.size > max) { max = set.size; worst = l.textContent.slice(0, 50) + ' ' + [...set]; } }
      return { max, worst, unk }; })()`);
    stats.push({ ex: exs[i], ...s });
  }
  console.log('per-example max prominent colours / unknown names:'); stats.forEach((s) => console.log('  ', s.ex, s.max, JSON.stringify(s.unk), s.max > 3 ? s.worst : ''));
  check('unknown-name underline: no false positives on examples', stats.every((s) => s.unk.length === 0));

  // التنبيه تحت السطر بعد التشغيل كمان (وبلا خطأ)، وما بيضل لما ينصلح السطر
  const warnState = () => ev(`({ t: document.querySelector('.cm-warntitle')?.textContent || '', w: !!document.querySelector('.cm-wave-warn'), dot: !!document.querySelector('.cm-line-warn'), red: !!document.querySelector('.cm-errtitle:not(.cm-warntitle)'), ok: window.__lastRun?.ok })`);
  for (const [name, src, word] of [['R001', 'لكل س من 5 إلى 1\\n    اطبع س\\n', 'فارغة'], ['R002', 'اطبع 3،5\\n', 'عددان']]) {
    await ev(`(() => { window.__app.loadText('${src}', 'تنبيه.nahj', null); window.__lastRun = null; window.__app.runProgram(); })()`);
    for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
    await sleep(600);
    const w = await warnState();
    check(`warning ${name} is under its line after a run, as a warning`, w.ok && w.t.includes(word) && w.w && w.dot && !w.red, JSON.stringify(w));
  }
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع 3، 5' } })`);
  await sleep(700);
  const w0 = await warnState();
  check('the warning goes when the line is fixed', !w0.t && !w0.w && !w0.dot, JSON.stringify(w0));

  // الأخطاء: بمكانين + القفز للسطر
  await ev(`(() => { window.__app.loadText('ليكن س = 5\\nاطبع الاسن\\nاطبع س', 'تجربة.l0', null); window.__lastRun = null; window.__app.runProgram(); })()`);
  for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  await sleep(300);
  const e1 = await ev(`({ card: !!document.querySelector('.err-item .err-title'), title: document.querySelector('.err-title')?.textContent, line: [...document.querySelectorAll('.err-item .link')].map((b) => b.textContent)[0],
    inline: !!document.querySelector('.cm-errtitle'), inlineText: document.querySelector('.cm-errtitle')?.textContent, bg: !!document.querySelector('.cm-err-line'), dot: !!document.querySelector('.cm-line-err'), wave: !!document.querySelector('.cm-wave')})`);
  console.log(JSON.stringify(e1));
  check('error shown in output card AND under the line (title + wave + dot + bg)', e1.card && e1.inline && e1.bg && e1.dot && e1.wave, JSON.stringify(e1));
  await ev(`__editor.dispatch({ selection: { anchor: 0 } }); document.querySelector('.err-item .link').click()`);
  await sleep(200);
  check('clicking «السطر N» moves the cursor to that line', (await ev(`__editor.state.doc.lineAt(__editor.state.selection.main.head).number`)) === 2);

  // الفاصلة اللاتينية → «،»
  await ev(`window.__app.loadText('اطبع 1', 'ف.l0', null); __editor.focus(); __editor.dispatch({ selection: { anchor: 6 } })`);
  await c.send('Input.insertText', { text: ',' }); await sleep(100);
  const ct = await ev(`__editor.state.doc.toString()`);
  console.log('after typing comma:', JSON.stringify(ct));
  check('Latin comma becomes «،» in code', ct === 'اطبع 1،');

  // الخطوط والمائل
  await ev(`window.__app.loadText('-- تعليق\\nليكن اسم = "نص" و 12\\nاطبع اسم', 'خ.l0', null)`); await sleep(300);
  const f = await ev(`(() => { const out = { italic: 0, fam: new Set() }; document.querySelectorAll('.cm-content *, #out, .err-item *').forEach((e) => { const cs = getComputedStyle(e); if (cs.fontStyle !== 'normal') out.italic++; }); out.fam = getComputedStyle(document.querySelector('.cm-line')).fontFamily; return out; })()`);
  check('no italic anywhere', f.italic === 0, JSON.stringify(f));
  const loaded = await ev(`[...document.fonts].filter((x) => x.status === 'loaded').map((x) => x.family + x.weight).join(',')`);
  check('Plex Arabic + Cascadia loaded locally', /IBM Plex Sans Arabic/.test(loaded) && /Cascadia Code Nahj/.test(loaded), loaded);

  // حلقة لا تنتهي: عامل الويب + زر الإيقاف
  await ev(`(() => { window.__app.loadText('ليكن س = 0\\nطالما صح\\n    س = س + 1', 'ح.l0', null); window.__lastRun = null; window.__app.runProgram(); })()`);
  await sleep(1200);
  const during = await ev(`({ stopVisible: !document.getElementById('stop').hidden, ui: (() => { const t = performance.now(); document.getElementById('btn-gear').focus(); return performance.now() - t; })() })`);
  check('infinite loop: UI alive and stop button shown', during.stopVisible && during.ui < 200, JSON.stringify(during));
  await ev(`document.getElementById('stop').click()`);
  for (let t = 0; t < 40 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  check('stop button ends the run', await ev(`__lastRun && __lastRun.stopped === true && !document.getElementById('run').hidden`));
  await ev(`window.__app.loadText('اطبع 1', 'ب.l0', null); window.__lastRun = null; window.__app.runProgram()`);
  for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  check('engine works again after stop (worker recreated)', await ev(`__lastRun && __lastRun.ok && __lastRun.stdout.trim() === '1'`));

  // الأمثلة: python مخفي بالويب
  check('python example hidden in browser build', !exs.some((n) => n.includes('بايثون')));
  c.close();
} finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
