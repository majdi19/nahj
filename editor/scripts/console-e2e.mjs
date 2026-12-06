// فحص الكونسول بكروم headless على dist/ (محرّك WASM بإعادة التشغيل): معايير النجاح السبعة من design-brief-console.md.
// تشغيل: node scripts/console-e2e.mjs [outDir لقطات]
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const T0 = Date.now();
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${((Date.now() - T0) / 1000).toFixed(0)}s ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const open = async (q = '', w = 1174) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 1, mobile: false });
    await ev(`window.__app && window.__app.loadText(__editor.state.doc.toString(), 'x.l0', null)`).catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&repl=on${q}&t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await sleep(300);
    const src = readFileSync(new URL('../test/سؤالان.nahj', import.meta.url), 'utf8');
    await ev(`window.__app.loadText(${JSON.stringify(src)}, 'سؤالان.nahj', null); window.__app.runProgram()`);
  };
  const shot = async (name) => { if (!shots) return; const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const VK = { Enter: 13, Escape: 27, ArrowUp: 38, ArrowDown: 40, c: 67, l: 76 };
  const key = async (k, mods = 0) => {
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k], modifiers: mods });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k.length === 1 ? 'Key' + k.toUpperCase() : k, windowsVirtualKeyCode: VK[k], modifiers: mods });
    await sleep(60);
  };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(40); };
  const waitFor = async (expr, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const asking = () => waitFor(`!!document.querySelector('.ask-in')`);
  const outText = () => ev(`document.getElementById('out').innerText`);
  const CTRL = 2;

  // ═════════ 1. سؤال ثم سؤال، المؤشر بعد السؤال ═════════
  await open('&colours=b&theme=dark');
  await ev(`window.__lastRun = null`);
  await waitFor(`!!document.querySelector('.ask-in')`, 15000);
  check('first question with caret', await asking());
  const t1 = await outText();
  check('«ما اسمك؟» printed, «كم عمرك؟» NOT in the DOM yet', t1.includes('ما اسمك؟') && !t1.includes('كم عمرك'), JSON.stringify(t1));
  check('caret is in the question line, after the text', await ev(`(() => { const a = document.querySelector('.ask-in'); return document.activeElement === a && a.parentElement.textContent.startsWith('ما اسمك؟') && a.previousSibling && a.previousSibling.nodeType === 3; })()`));
  check('status says «في انتظار جوابك»', (await ev(`document.getElementById('done').textContent`)).includes('في انتظار جوابك'));
  check('no answers dock and no «انتهى الإدخال» anywhere', await ev(`!document.getElementById('dock') && !document.body.innerText.includes('انتهى الإدخال') && !document.getElementById('dock-rows')`));
  if (shots) writeFileSync(`${shots}/out-example01-wasm.html`, await ev(`document.getElementById('out').innerHTML`));
  await shot('01-mid-question-dark');
  // الانتظار 5 ثوانٍ عند السؤال: ما يوقف البرنامج، والوقت المعروض ما يعدّ الانتظار
  await sleep(5000);
  check('waiting 5 s at the question does not stop the program', await ev(`!!document.querySelector('.ask-in') && !document.getElementById('stop').hidden`));
  await type('مجدي'); await key('Enter');
  check('second question appears after the first Enter', await waitFor(`document.getElementById('out').innerText.includes('كم عمرك')`) && await asking());
  await type('20'); await key('Enter');
  check('program finishes with the greeting', await waitFor(`document.querySelector('.run-end') !== null`) && (await outText()).includes('أنت بالغ'), JSON.stringify(await outText()));
  const lr = await ev(`({ ms: __lastRun.ms, st: ([...document.querySelectorAll('.run-end')].pop()?.textContent ?? ''), end: document.querySelector('.run-end').textContent, ans: [...document.querySelectorAll('.ans')].map((a) => a.textContent) })`);
  check('displayed time < 100 ms (the wait is not counted) and says «انتهى»', lr.ms < 100 && lr.end.startsWith('انتهى') && lr.st.startsWith('انتهى'), JSON.stringify(lr));
  check('answers are in the user voice (.ans) in order', lr.ans.join('|') === 'مجدي|20', lr.ans.join('|'));
  await shot('01-done-dark');

  // ═════════ 6. إعادة التشغيل ثم ↑ بترجّع الجواب ═════════
  await ev(`window.__app.runProgram()`);
  check('re-run asks again', await asking());
  check('previous run is dimmed (older run opacity)', +(await ev(`getComputedStyle(document.querySelector('#out > .run:first-child')).opacity`)) < 0.7);
  await key('ArrowUp');
  check('↑ brings back the previous answer', (await ev(`document.querySelector('.ask-in').textContent`)) === '20', await ev(`document.querySelector('.ask-in').textContent`));
  await key('ArrowUp');
  await key('ArrowUp');
  await key('ArrowDown');
  await type(''); await key('Enter');
  await waitFor(`!!document.querySelector('.ask-in')`);
  await key('ArrowUp'); await key('ArrowUp');
  check('history keeps both answers (↑↑ = «مجدي»)', (await ev(`document.querySelector('.ask-in').textContent`)) === 'مجدي', await ev(`document.querySelector('.ask-in').textContent`));
  await key('Enter');
  await waitFor(`document.querySelectorAll('.run-end').length >= 2`);

  // ═════════ 4. حلقة لا تنتهي: Ctrl+C يرجّع «شغّل» خلال 100ms ═════════
  await ev(`window.__app.loadText('ليكن ع = 0\\nطالما صح\\n    ع = ع + 1', 'حلقة.l0', null); __editor.focus()`);
  await ev(`window.__app.runProgram()`);
  await sleep(400);
  check('infinite loop is running (stop button visible)', await ev(`!document.getElementById('stop').hidden`));
  const tc = await ev(`new Promise((res) => { const t0 = performance.now(); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true, cancelable: true })); const poll = () => { if (!document.getElementById('run').hidden) res(Math.round(performance.now() - t0)); else setTimeout(poll, 2); }; poll(); setTimeout(() => res(9999), 3000); })`);
  check('Ctrl+C brings back «شغّل» within 100 ms', tc < 100, tc + ' ms');
  check('status says «أُوقف»', (await ev(`([...document.querySelectorAll('.run-end')].pop()?.textContent ?? '')`)).startsWith('أُوقف'), await ev(`([...document.querySelectorAll('.run-end')].pop()?.textContent ?? '')`));

  // ═════════ Ctrl+L يمسح الورقة فقط ═════════
  await ev(`document.getElementById('out-body').focus?.()`);
  await ev(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', ctrlKey: true, bubbles: true, cancelable: true }))`);
  check('Ctrl+L clears the sheet only (editor text stays)', (await ev(`document.querySelectorAll('#out .run').length`)) === 0 && (await ev(`__editor.state.doc.length`)) > 10);

  // ═════════ 7. «نهج›»: 5 * 5 → = 25 (يحتاج الجلسة بالمحرّك) ═════════
  await ev(`window.__app.loadText('ليكن اسم = "مجدي"\\nاطبع "جاهز"', 'جلسة.l0', null)`);
  await ev(`window.__app.runProgram()`);
  await waitFor(`!!document.querySelector('.run-end')`);
  const hasRepl = await ev(`!document.getElementById('repl').hidden && !!document.querySelector('#repl .cm-content')`);
  check('«نهج›» line is shown after the run ends', hasRepl);
  const sessionOk = await ev(`window.__app.engine.isIncomplete('إذا صح') === true`);
  check('session engine available (wasm has repl exports)', sessionOk);
  if (sessionOk) {
    await ev(`window.__replView.focus()`);
    await type('5 * 5'); await key('Enter');
    check('«نهج›» then 5 * 5 prints «= 25»', await waitFor(`!!document.querySelector('.repl-val') && document.querySelector('.repl-val').textContent === '= 25'`), await outText());
    await type('اسم'); await key('Enter');
    check('variables of the last run are inherited: «اسم» shows "مجدي" with quotes', await waitFor(`[...document.querySelectorAll('.repl-val')].some((v) => v.textContent === '= "مجدي"')`));
    await type('ليكن ك = 7'); await key('Enter');
    await sleep(200);
    check('«ليكن» prints nothing', (await ev(`document.querySelectorAll('.repl-val').length`)) === 2);
    await type('إذا صح'); await key('Enter');
    check('block header continues with «…»', await ev(`document.querySelector('#repl .repl-prompt').textContent === '…'`));
    await type('    اطبع ك * 2'); await key('Enter'); await key('Enter');
    check('empty line executes the block', await waitFor(`document.getElementById('out').innerText.includes('14')`), await outText());
    await shot('repl-dark');
    // مسح سطر نهج› بـ Ctrl+C بلا برنامج
    await type('نص ناقص');
    await ev(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true, cancelable: true }))`);
    check('Ctrl+C with no program clears the «نهج›» line', (await ev(`window.__replView.state.doc.length`)) === 0);
  }

  // ═════════ لقطات فاتحة ═════════
  await open('&colours=b&theme=light');
  await waitFor(`!!document.querySelector('.ask-in')`, 15000);
  await shot('01-mid-question-light');
  await ev(`window.__app.cons.answerNow('مجدي')`); await sleep(200); await ev(`window.__app.cons.answerNow('12')`);
  await waitFor(`!!document.querySelector('.run-end')`);
  await ev(`window.__replView.focus()`);
  await type('اسم'); await key('Enter'); await sleep(200);
  await type('5 * 5'); await key('Enter'); await sleep(300);
  await shot('repl-light');
  // الألوان: لا لون خارج متغيرات الثيم بالورقة
  const colours = await ev(`(() => { const cs = (e) => getComputedStyle(e).color; const root = getComputedStyle(document.documentElement); const vars = ['--fg','--acc','--muted','--err','--kw','--str','--num','--name','--prt','--com'].map((v) => root.getPropertyValue(v).trim()); const tmp = document.createElement('i'); const rgb = (c) => { tmp.style.color = c; document.body.append(tmp); const r = getComputedStyle(tmp).color; tmp.remove(); return r; }; const ok = new Set(vars.map(rgb)); return [...document.querySelectorAll('#out *')].map(cs).filter((c) => !ok.has(c)).slice(0, 3); })()`);
  check('no colour outside the theme variables in the sheet', colours.length === 0, JSON.stringify(colours));
} catch (e) {
  console.log('ERROR', e.stack || e); bad++;
} finally {
  await chrome.close(); server.kill();
  console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
  process.exit(bad ? 1 : 0);
}
