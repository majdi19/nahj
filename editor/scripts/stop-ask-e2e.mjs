// فحص المتصفح (كروم headless على dist/، محرّك WASM): قائمة القبول ٦.٢ و٦.٣.
//   ٦.٢ إيقاف حلقة لا تنتهي (زر الإيقاف أو المهلة) بيحفظ الناتج الجزئي.
//   ٦.٣ «اسأل» داخل سطر «نهج›» بتسأل وتنتظر وتكمّل، وآثار السطر ما بتتكرر (الجلسة بترجع لما قبله وتعيد).
// تشغيل: node scripts/stop-ask-e2e.mjs [مجلد اللقطات]   (يحتاج dist/ مبني: node scripts/build.mjs)
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const open = async (q = '') => {
    await c.send('Emulation.setDeviceMetricsOverride', { width: 1174, height: 800, deviceScaleFactor: 1, mobile: false });
    await ev(`window.__app && window.__app.loadText(__editor.state.doc.toString(), 'x.nahj', null)`).catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&repl=on${q}&t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    // التشغيل الأول (المثال 01) واقف عند سؤال: نوقّفه حتى يبدأ فحصنا من ورقة نظيفة
    await ev(`window.__app.runProgram()`); // أول فتح ما بيشغّل لحاله: الفحص بيكبس «شغّل»
    await waitFor(`!!document.querySelector('.ask-in')`, 15000);
    await ev(`document.getElementById('stop').click()`);
    await waitFor(`!!document.querySelector('.run-end')`);
    await sleep(300);
  };
  const shot = async (name) => { if (!shots) return; const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const VK = { Enter: 13 };
  const key = async (k) => {
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: VK[k] });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: VK[k] });
    await sleep(60);
  };
  const type = async (t) => { await c.send('Input.insertText', { text: t }); await sleep(40); };
  const waitFor = async (expr, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const outText = () => ev(`document.getElementById('out').innerText`);
  const asking = () => waitFor(`!!document.querySelector('.ask-in')`);
  const run = async (code) => ev(`(() => { window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText(${JSON.stringify(code)}, 'ت.nahj', null); window.__app.runProgram(); })()`);

  for (const theme of ['light', 'dark']) {
    await open(`&colours=b&theme=${theme}`);

    // ═════════ ٦.٢ زر الإيقاف ═════════
    await run('اطبع "السطر الأول"\nاطبع "السطر الثاني"\nطالما صح\n    ليكن س = 1');
    await sleep(1500);
    check(`[${theme}] 6.2 the endless loop is running`, await ev(`!document.getElementById('stop').hidden`));
    await ev(`document.getElementById('stop').click()`);
    await waitFor(`!!document.querySelector('.run-end')`);
    let t = await outText();
    check(`[${theme}] 6.2 stop keeps the two printed lines`, t.includes('السطر الأول') && t.includes('السطر الثاني'), JSON.stringify(t));
    check(`[${theme}] 6.2 the run says it was stopped`, t.includes('أُوقف'), JSON.stringify(t));
    check(`[${theme}] 6.2 the last run record keeps the output`, (await ev(`window.__lastRun && window.__lastRun.stdout`) || '').includes('السطر الثاني'));
    await shot(`6.2-stop-${theme}`);

    // طباعة كثيرة بحلقة لا تنتهي: الناتج الجزئي ما يضيع (الذيل الأخير ممكن ينقص)
    await run('طالما صح\n    اطبع "سطر ثابت"');
    await sleep(1500);
    await ev(`document.getElementById('stop').click()`);
    await waitFor(`!!document.querySelector('.run-end')`);
    t = await outText();
    check(`[${theme}] 6.2 a loop that prints all the time keeps what it printed`, (t.match(/سطر ثابت/g) || []).length > 100, String((t.match(/سطر ثابت/g) || []).length));

    // المهلة (الحد 1 ث) بدل الزر
    await ev(`window.__app.engine.setLimit(1000)`);
    await run('اطبع "قبل المهلة"\nطالما صح\n    ليكن س = 1');
    await waitFor(`!!document.querySelector('.run-end')`, 6000);
    t = await outText();
    check(`[${theme}] 6.2 the time limit keeps the output too`, t.includes('قبل المهلة'), JSON.stringify(t));
    await ev(`window.__app.engine.setLimit(10000)`);

    // ═════════ ٦.٣ «اسأل» بسطر «نهج›» ═════════
    await run('ليكن ع = 0\nاطبع "جاهز"');
    await waitFor(`!!document.querySelector('.run-end')`);
    await ev(`window.__replView.focus()`);
    await type('ليكن ا = اسأل "اسمك؟ "'); await key('Enter');
    check(`[${theme}] 6.3 the line asks and waits for the answer`, await asking());
    t = await outText();
    check(`[${theme}] 6.3 the question is printed`, t.includes('اسمك؟'), JSON.stringify(t));
    await sleep(1500);
    check(`[${theme}] 6.3 it keeps waiting (no timeout, no «غير متاحة»)`, (await asking()) && !(await outText()).includes('غير متاحة'));
    await shot(`6.3-ask-${theme}`);
    await type('مجدي'); await key('Enter');
    await waitFor(`!document.querySelector('.ask-in') && !document.getElementById('repl').classList.contains('busy')`);
    await type('اطبع "أهلا " + ا'); await key('Enter');
    check(`[${theme}] 6.3 the answer was kept in the session`, await waitFor(`document.getElementById('out').innerText.includes('أهلا مجدي')`), JSON.stringify(await outText()));

    // آثار السطر ما بتتكرر: ع تزيد مرة لكل دورة مهما انعادت المحاولة
    await type('كرر 2 مرات'); await key('Enter');
    await type('ع = ع + 1'); await key('Enter'); // المحرر بيحط المسافة البادئة لحاله
    await type('اطبع اسأل "رقم؟ "'); await key('Enter'); await key('Enter');
    check(`[${theme}] 6.3 block: first question`, await asking());
    await type('أ'); await key('Enter');
    check(`[${theme}] 6.3 block: second question`, await asking());
    await type('ب'); await key('Enter');
    await waitFor(`!document.querySelector('.ask-in') && !document.getElementById('repl').classList.contains('busy')`);
    await type('ع'); await key('Enter');
    check(`[${theme}] 6.3 the counter went up exactly twice (no repeated side effects)`, await waitFor(`[...document.querySelectorAll('.repl-val')].some((v) => v.textContent === '= 2')`), JSON.stringify(await ev(`[...document.querySelectorAll('.repl-val')].map((v) => v.textContent)`)));
    t = await outText();
    check(`[${theme}] 6.3 each question printed once, each answer echoed once and printed once`, (t.match(/رقم؟/g) || []).length === 3 && (t.match(/رقم؟ أ\nأ\nرقم؟ ب\nب\n/g) || []).length === 1, JSON.stringify(t));
    await shot(`6.3-block-${theme}`);

    // إيقاف سطر منتظر جواب: Ctrl+C
    await type('اسأل "تنتظر؟ "'); await key('Enter');
    check(`[${theme}] 6.3 a line that waits can be stopped`, await asking());
    await ev(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true, cancelable: true }))`);
    check(`[${theme}] 6.3 the stopped line leaves the session usable`, await waitFor(`!document.querySelector('.ask-in') && !document.getElementById('repl').classList.contains('busy')`));
    await type('ع + 1'); await key('Enter');
    check(`[${theme}] 6.3 variables are still there after the stop`, await waitFor(`[...document.querySelectorAll('.repl-val')].some((v) => v.textContent === '= 3')`), JSON.stringify(await ev(`[...document.querySelectorAll('.repl-val')].map((v) => v.textContent)`)));

    // ═════════ تغييرات ما انحفظت: الفتح والأمثلة بيسألوا، والرفض بيخلّي النص والبرنامج زي ما هم ═════════
    await run('اطبع 1'); await waitFor(`!!document.querySelector('.run-end')`);
    const asked = async (answer, act) => { await ev(`window.__q = 0; window.confirm = () => { window.__q++; return ${answer}; }; __editor.dispatch({ changes: { from: 0, insert: '-- شغلي\\n' } })`); await ev(act); await sleep(300); return ev(`({ q: window.__q, mine: __editor.state.doc.toString().includes('شغلي') })`); };
    const pick = `(async () => { window.showOpenFilePicker = async () => [{ name: 'ج.nahj', getFile: async () => ({ text: async () => 'اطبع 2' }) }]; await window.__app.openFile(); })()`;
    const row = `(window.__app.openLearn(), document.querySelector('#examples-list .row')).click()`;
    for (const [what, act, want] of [['open', pick, `'اطبع 2'`], ['example', row, 'window.__app.EXAMPLES[0].src']]) {
      await ev(`window.__held = null; window.__id = window.__app.tabs.active.id`);
      const r = await asked(true, `(window.__held = __editor.state.doc.toString(), ${act})`); // «نعم» جاهزة، بس ما حدا بيسأل: الألسنة بتفتح بتبويب جديد
      check(`[${theme}] unsaved/${what}: nothing is asked, and the new content opens in another tab`, r.q === 0 && !r.mine && (await ev(`window.__app.tabs.active.id !== window.__id && __editor.state.doc.toString() === ${want}`)), JSON.stringify(r));
      check(`[${theme}] unsaved/${what}: my unsaved text is still alive, whole, in its own tab`, await ev(`(() => { const t = window.__app.tabs.byId(window.__id); return !!t && t.dirty && window.__app.tabs.textOf(t) === window.__held; })()`));
    }
    await ev(`window.__q = 0; ${row}`); await sleep(200);
    check(`[${theme}] unsaved: nothing to lose, no question`, (await ev(`window.__q`)) === 0);
    await ev(`__editor.dispatch({ changes: { from: 0, insert: '-- مسودة\\n' } })`); await sleep(900);
    check(`[${theme}] unsaved: the draft remembers it was not saved`, await ev(`JSON.parse(localStorage.getItem('nahj.draft')).dirty === true`));
    // ═════════ فتح ملف أو مثال والبرنامج القديم شغّال أو مستني جواب: القديم بيوقف، والجديد بيشتغل فورًا ═════════
    const fakeOpen = (text) => ev(`(async () => { window.showOpenFilePicker = async () => [{ name: 'جديد.nahj', getFile: async () => ({ text: async () => ${JSON.stringify(text)} }) }]; await window.__app.openFile(); })()`);
    const olds = [['asks', 'اطبع اسأل "قديم؟ "', asking], ['loops', 'اطبع "قديم؟"\nطالما صح\n    ليكن س = 1', () => sleep(1200)]];
    check(`[${theme}] 6.4 every example is named .nahj`, await ev(`window.__app.EXAMPLES.length > 0 && window.__app.EXAMPLES.every((e) => e.name.endsWith('.nahj'))`));
    for (const [what, code, ready] of olds) {
      await run(code); await ready();
      await ev(`window.showOpenFilePicker = async () => { throw new DOMException('cancel', 'AbortError'); }; window.__app.openFile()`);
      await sleep(300);
      check(`[${theme}] open/${what}: a cancelled dialog leaves the old program running`, await ev(`window.__app.cons.running`));
      await fakeOpen('اطبع "من الجديد"');
      check(`[${theme}] open/${what}: the old program is stopped`, await ev(`!window.__app.cons.running && !document.querySelector('.ask-in') && !document.getElementById('run').hidden`));
      check(`[${theme}] open/${what}: what the old program printed stays, marked as stopped`, /قديم؟[^]*أُوقف/.test(await outText()), JSON.stringify(await outText()));
      check(`[${theme}] open/${what}: the new text is in the editor`, (await ev(`__editor.state.doc.toString()`)) === 'اطبع "من الجديد"');
      check(`[${theme}] open/${what}: the keyboard is in the editor`, await ev(`__editor.hasFocus`));
      await ev(`window.__app.runProgram()`);
      check(`[${theme}] open/${what}: the new file runs at once`, await waitFor(`document.getElementById('out').innerText.includes('من الجديد')`));
      await run(code); await ready();
      await ev(`(window.__app.openLearn(), document.querySelector('#examples-list .row')).click()`);
      await sleep(400);
      check(`[${theme}] example/${what}: stopped, and the sheet is empty`, await ev(`!window.__app.cons.running && !document.getElementById('out').children.length`), JSON.stringify(await outText()));
    }
  }
} catch (e) {
  console.log('ERROR', e.stack || e); bad++;
} finally {
  await chrome.close(); server.kill();
  console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
  process.exit(bad ? 1 : 0);
}
