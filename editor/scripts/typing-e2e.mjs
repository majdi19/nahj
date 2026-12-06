// «لون قديم أو تشخيص قديم؟» بملف كبير (التلوين الحي semantic-live.js والفحص بالخلفية lint-bg.js): بنغيّر تعريف بمكان
// وبنتأكد إنه اللون أو الخطأ بمكان تاني (ظاهر، أو لما نروح له) اتحدّث. وكتابة بالمفاتيح، وتبديل ألسنة، و«?lint=main».
// تشغيل: node scripts/typing-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 180000);
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable'); await c.send('Runtime.enable');
  // كروم ما بيعطي رابط العامل بقائمة الأهداف: بنسجّل كل عامل بينعمل بالصفحة
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: 'window.__workers = []; const W = window.Worker; window.Worker = class extends W { constructor(u, o) { super(u, o); window.__workers.push(String(u)); } };' });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  const ev = c.evaluate;
  const open = async (query) => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&${query}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear()');
  };
  const until = async (expr, ms = 6000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr); if (v) return v; await sleep(50); } return v; };

  // ملف كبير (فوق حد العامل): تعريف بأول سطر، حشو صحيح، واستعمال بالآخر
  const filler = Array.from({ length: 1500 }, (_, i) => `ليكن حشو${i} = ${i} + 1`);
  const lines = ['عرّف ضعف س', '    أرجع س * 2', ...filler, 'اطبع ضعف 4'];
  const USE = 'اطبع ضعف 4';
  const load = (src) => ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: ${JSON.stringify(src)} } }); v.focus(); })()`);
  const goLine = (n) => ev(`(() => { const v = window.__editor, l = v.state.doc.line(${n === 'end' ? 'v.state.doc.lines' : n}); v.focus(); v.dispatch({ selection: { anchor: l.to }, scrollIntoView: true }); })()`);
  const setLine = (n, text) => ev(`(() => { const v = window.__editor, l = v.state.doc.line(${n}); v.dispatch({ changes: { from: l.from, to: l.to, insert: ${JSON.stringify(text)} } }); })()`);
  /** صنف التلوين الدلالي لكلمة بسطر ظاهر ('' بلا تلوين، null السطر مش ظاهر) */
  const colour = (lineText, word) => ev(`(() => { const l = [...document.querySelectorAll('#editor .cm-line')].find((x) => x.textContent === ${JSON.stringify(lineText)}); if (!l) return null;
    return [...l.querySelectorAll('span')].filter((s) => s.textContent === ${JSON.stringify(word)} && /sem-/.test(s.className)).map((s) => s.className.match(/sem-[a-z-]+/)[0]).join(','); })()`);
  const expectColour = async (name, lineText, word, want) => {
    let got; for (let t = 0; t < 20; t++) { got = await colour(lineText, word); if (got === want) break; await sleep(50); }
    check(name, got === want, `got ${JSON.stringify(got)} want ${want}`);
  };
  const onLine1 = () => ev(`(() => { const v = window.__editor; return [...document.querySelectorAll('#editor .cm-line')].some((l) => l.textContent === v.state.doc.line(1).text); })()`);

  await open('typing');
  await load(lines.join('\n'));
  await goLine('end'); await sleep(400);
  check('the definition line is off screen while we look at the use', !(await onLine1()));
  await expectColour('use of a function is coloured as a function', USE, 'ضعف', 'sem-fn');
  await setLine(1, 'عرّف ثلث س');
  await expectColour('renaming the definition (off screen) turns the use unknown', USE, 'ضعف', 'sem-unk');
  await setLine(1, 'عرّف ضعف س');
  await expectColour('renaming back restores it', USE, 'ضعف', 'sem-fn');
  await setLine(1, 'ليكن ضعف = 1');
  await expectColour('the definition becomes a variable: the use follows', USE, 'ضعف', 'sem-var');
  await ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.line(2).from } }); })()`);
  await expectColour('deleting the definition line: the use is unknown', USE, 'ضعف', 'sem-unk');
  // وبالعكس: الاستعمال فوق والتعريف بينكتب تحت (برّا الشاشة)
  await setLine(2, 'اطبع ربع 1');
  await goLine(2); await sleep(300);
  await expectColour('a name with no definition is unknown', 'اطبع ربع 1', 'ربع', 'sem-unk');
  await ev(`(() => { const v = window.__editor, end = v.state.doc.length; v.dispatch({ changes: { from: end, insert: String.fromCharCode(10) + 'عرّف ربع س' + String.fromCharCode(10) + '    أرجع س' } }); })()`);
  await expectColour('a definition added far below colours the use above', 'اطبع ربع 1', 'ربع', 'sem-fn');
  // كتابة حقيقية بالمفاتيح على سطر التعريف
  await goLine('end'); await sleep(200);
  await load(lines.join('\n'));
  await goLine(1); await sleep(200);
  await ev(`(() => { const v = window.__editor, l = v.state.doc.line(1), at = l.from + l.text.indexOf('ضعف') + 3; v.dispatch({ selection: { anchor: at } }); })()`);
  await c.send('Input.insertText', { text: 'ين' });
  await goLine('end'); await sleep(300);
  await expectColour('typing on the definition updates the far use', USE, 'ضعف', 'sem-unk');

  // ───── التشخيص (ملف كبير: بالعامل) ─────
  const errTitles = () => ev(`[...document.querySelectorAll('#editor .cm-errtitle')].map((e) => e.textContent).join('|')`);
  const waves = () => ev(`document.querySelectorAll('#editor .cm-wave, #editor .cm-wave-warn').length`);
  await load(lines.join('\n'));
  await goLine(2); await sleep(900);
  check('a correct big file has no diagnostics', (await errTitles()) === '' && (await waves()) === 0, await errTitles());
  const workers = await ev('window.__workers');
  check('the big file is checked in the check worker', workers.includes('./check-worker.js'), JSON.stringify(workers));
  await setLine(1, ''); // التعريف راح: جسمه المزاح صار خطأ على السطر اللي بعده
  check('removing the definition header shows an error on the body line', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)), await errTitles());
  await setLine(1, 'عرّف ضعف س');
  check('restoring the header clears it', !!(await until(`!document.querySelector('#editor .cm-errtitle') && !document.querySelector('#editor .cm-wave')`)), await errTitles());
  // خطأ بآخر الملف، وبعدين خطأ أبكر (برّا الشاشة): المفسّر بيوقف عند الأول، فاللي تحت لازم يختفي، ويرجع لما ينصلح
  await goLine('end');
  await ev(`(() => { const v = window.__editor, end = v.state.doc.length; v.dispatch({ changes: { from: end, insert: String.fromCharCode(10) + 'اطبع (3' } }); })()`);
  await goLine('end');
  check('an error at the bottom of a big file is shown', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)));
  const n = await ev(`window.__editor.state.doc.lines`);
  await setLine(100, 'اطبع )');
  check('an earlier error (off screen) takes the one at the bottom away', !!(await until(`!document.querySelector('#editor .cm-errtitle')`)), await errTitles());
  await goLine(100);
  check('and it is shown where it is', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)));
  await setLine(100, 'ليكن حشو97 = 97 + 1');
  await goLine(n);
  check('fixing the earlier one brings the bottom error back', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)));
  // تعديل ورا تعديل أسرع من الفحص: النتيجة الأخيرة بس
  for (let i = 0; i < 6; i++) { await setLine(n, i % 2 ? 'اطبع (3' : 'اطبع 3'); await sleep(i < 3 ? 360 : 20); }
  await setLine(n, 'اطبع 3');
  await sleep(1200);
  check('after fast fix/break cycles the shown state is the last text', (await errTitles()) === '' && (await waves()) === 0, await errTitles());
  await ev(`(() => { const v = window.__editor, l = v.state.doc.line(v.state.doc.lines); v.dispatch({ selection: { anchor: l.to } }); })()`);
  await c.send('Input.insertText', { text: ' (' });
  check('an error typed with the keyboard appears', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)));
  // تبديل لسان: تشخيص الملف الكبير ما بيطلع على الصغير، وبيرجع معه
  await ev(`window.__app.tabs.open({ name: 'تاني.nahj', text: 'اطبع 1' })`);
  await sleep(900);
  check('another tab does not get the big file diagnostics', (await errTitles()) === '' && (await waves()) === 0, await errTitles());
  await ev(`window.__app.tabs.activate(window.__app.tabs.list()[0])`);
  check('back on the big file its error is there', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`)));
  // بدّل لسان قبل ما يوصل الجواب
  await ev(`(() => { const v = window.__editor, end = v.state.doc.length; v.dispatch({ changes: { from: end, insert: ' ' } }); window.__app.tabs.activate(window.__app.tabs.list()[1]); })()`);
  await sleep(900);
  check('a late result never lands on the other tab', (await errTitles()) === '', await errTitles());

  // مطفي: ?colour=full
  await open('colour=full');
  await load(lines.join('\n'));
  await goLine('end'); await sleep(300);
  await expectColour('?colour=full: same colour', USE, 'ضعف', 'sem-fn');
  await setLine(1, 'عرّف ثلث س');
  await expectColour('?colour=full: and it updates', USE, 'ضعف', 'sem-unk');
  // مطفي: ?lint=main
  await open('lint=main');
  await load([...lines, 'اطبع (3'].join('\n'));
  await goLine('end');
  check('?lint=main: same diagnostics, no check worker', !!(await until(`!!document.querySelector('#editor .cm-errtitle')`))
    && !(await ev(`window.__workers.includes('./check-worker.js')`)));
  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
