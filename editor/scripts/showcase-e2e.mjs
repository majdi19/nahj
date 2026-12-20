// «العرض» بكروم headless على dist/ (نسخة المتصفح): تحليل ناتج المتحقق، الخطوات الأربع/الخمس بتشتغل فعلًا (قيم حيّة، محوّل
// بايثون، أمر النشر إذا موجود، اللعبة)، خطوة البرهان بالمتصفح بتحكي الحقيقة بلا زر ولا نتيجة، ما في إنجليزي، والخروج
// بيرجّع ألسنة المستخدم وإعداداته. نسخة سطح المكتب (البرهان الحقيقي): showcase-desktop.part.mjs من tauri-check.mjs.
// تشغيل: node scripts/showcase-e2e.mjs المنافذ حرّة.
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';
import { verifyReport } from '../src/verify/report.js';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const norm = (t) => t.replace(/\r\n/g, '\n');
const read = (p) => norm(readFileSync(here('../../أمثلة/' + p), 'utf8'));
const TOUR = read('عرض/جولة/جولة.nahj'), GAME = norm(readFileSync(here('../../lang0/tests/fixtures/publish/لعبتي.nahj'), 'utf8'));
const BROKEN = TOUR.replace(/\n*$/, '') + '\nسامي = سحب 500 من سامي\n';
check('the tour program is at most 12 lines (with the breaking line) and starts at line 1 with text', BROKEN.trimEnd().split('\n').length <= 12 && TOUR.split('\n')[0].trim() !== '');

// ───── ناتج المتحقق (أشكاله الحقيقية) ─────
{
  const fail = verifyReport({ code: 1, stdout: '✗ الدالة س: ينكسر الوعد «النتيجة لا تقل عن 0» عند: رصيد = 1، مبلغ = 1\n  ← برنامج.nahj، السطر 10، العمود 10\n\nالخلاصة: دوال متحقق منها: 0، دوال بها مشكلات: 1. يفحص «تحقق» الدوال فقط، دون الأسطر خارجها (مثل استدعاء الدوال).\n' });
  check('report: a counterexample is «failed», keeps the values, and the temp file name becomes «السطر 10»', fail.kind === 'failed' && fail.rows[0].text.includes('رصيد = 1، مبلغ = 1') && fail.rows[1].line === 10 && fail.rows[2].cls === 'sv-total' && !JSON.stringify(fail).includes('nahj'), JSON.stringify(fail));
  const ok = verifyReport({ code: 0, stdout: '✓ تحقق: الدالة س مُثبتة لكل الأعداد الصحيحة: «ص»\n\nافتراضات البرهان (بشرط):\n  • حد X004 و i64 وArduino\n\nالخلاصة: دوال متحقق منها: 1، دوال بها مشكلات: 0.\n' });
  check('report: proved only with a ✓ and exit 0; the Latin assumption list is summarised in Arabic', ok.kind === 'proved' && !/[A-Za-z]/.test(JSON.stringify(ok.rows.map((r) => r.text))), JSON.stringify(ok));
  check('report: «no functions to verify» is never «proved»', verifyReport({ code: 0, stdout: 'لا توجد دوال لها شروط تحقق.\n' }).kind !== 'proved');
  check('report: unsure, missing solver, timeout, cancel, launch error, program errors are never «proved»', [
    { code: 1, stdout: '؟ الدالة س: تعذّر حسم الضمان (Z3: timeout)\n' }, { code: 2, stderr: 'لم يُعثر على Z3\n NAHJ_Z3' }, { timedOut: true, stdout: '✓ ' }, { stopped: true }, { launchError: 'x' }, { code: 1, stderr: 'خطأ [P001]: كان المتوقع اسم المتغير، والموجود علامة «=».\n' },
  ].every((r) => verifyReport(r).kind !== 'proved'));
}

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 180000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = (width, height) => c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await size(1280, 720);
  const load = async (query) => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${query}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); document.fonts.ready.then(() => true)');
  };
  await load('?first');
  await ev('localStorage.clear(); sessionStorage.clear()');
  await load('?first&theme=light');
  const until = async (expr, ms = 6000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const click = async (sel) => {
    const p = await ev(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null; const r = e.getBoundingClientRect(); return r.width ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : null; })()`);
    if (!p) throw new Error('no visible element ' + sel);
    for (const type of ['mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, ...p, button: 'left', clickCount: 1 });
    await sleep(120);
  };
  const act = (id) => click(`#show-bar [data-show="${id}"]`);
  const SHOTS = (process.env.SHOW_DIR || (process.env.NAHJ_BUILD_ROOT || 'build') + '/wp-d') + '/';
  const shot = async (name) => {
    if (!process.env.SHOW_SHOTS) return;
    mkdirSync(SHOTS, { recursive: true });
    writeFileSync(SHOTS + name + '.png', Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  };
  const barInfo = () => ev(`(() => { const b = document.getElementById('show-bar'); return b && { step: b.dataset.step, num: b.querySelector('.sb-num').textContent, cap: b.querySelector('.sb-cap').textContent, buttons: [...b.querySelectorAll('button')].map((x) => x.dataset.show) }; })()`);
  const doc = () => ev('window.__editor.state.doc.toString()');
  const tabNames = () => ev('window.__app.tabs.list().map((t) => t.name + (t.dirty ? "*" : ""))');
  /** نص ظاهر على الشاشة خارج محرر الكود وكود بايثون (هدول كود) */
  const latin = () => ev(`(() => { const out = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) { const e = n.parentElement; if (!/[A-Za-z]{2,}/.test(n.textContent) || e.closest('script, style, .cm-editor, #py-code')) continue;
      if (!e.getClientRects().length || getComputedStyle(e).visibility === 'hidden') continue; out.push(n.textContent.trim().slice(0, 60)); }
    return out; })()`);

  // ───── قبل العرض: شغل المستخدم ─────
  const MINE = 'ليكن شغلي = 42\nاطبع شغلي\n';
  await ev(`window.__app.loadText(${JSON.stringify(MINE)}, 'شغلي.nahj', null)`);
  await ev(`window.__editor.dispatch({ changes: { from: window.__editor.state.doc.length, insert: '-- ما انحفظ\\n' } })`);
  await ev(`window.__app.tabs.open({ name: 'ثاني.nahj', text: 'اطبع 2' }); window.__app.toggleSplit()`);
  const userDoc = await ev('window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))');
  const userTabs = await tabNames();
  const userSplit = await ev(`[window.__app.tabs.paneTab(0).name, window.__app.tabs.paneTab(1)?.name || null]`);
  const stored = await ev(`localStorage.getItem('nahj.liveValues')`);
  check('lazy: show.js is not loaded before the first click', !(await ev(`performance.getEntriesByType('resource').some((e) => e.name.includes('show'))`)));
  check('the tour command is registered (its card lives in «تعلّم», WP-C)', await ev(`!!window.__app.registry.commands.get('show.start')`));

  // ───── 1: القيم الحيّة ─────
  const REAL = await ev(`!!window.__app.registry.commands.get('publish')`);
  const N = REAL ? 5 : 4;
  await ev(`window.__app.registry.commands.run('show.start'), true`);
  const num = (i) => 'جولة ' + i + '/' + N;
  check(`opens on «${num(1)}»`, !!(await until(`!!document.getElementById('show-bar')`)) && (await barInfo()).step === 'live' && (await barInfo()).num === num(1), JSON.stringify(await barInfo()));
  const runOff = () => ev(`document.getElementById('run').disabled`);
  const noScroll = () => ev(`(() => { const e = document.querySelector('#editor .cm-scroller'); return [e.scrollWidth - e.clientWidth, document.documentElement.scrollWidth - innerWidth, e.scrollTop]; })()`);
  const errCount = () => ev(`[document.querySelectorAll('#out .err-item').length, [...document.querySelectorAll('.cm-errtitle')].filter((e) => e.offsetParent).length]`);
  check('step 1: the tour program in its own tab, from line 1', (await doc()) === TOUR && (await ev('window.__app.tabs.list().length')) === userTabs.length + 1);
  check('step 1: live values beside the code (held on, the user setting stays off)', !!(await until(`document.querySelectorAll('#editor .cm-line.cm-live').length >= 4`)) && (await ev('window.__app.settings.state.liveValues')) === false && (await ev(`localStorage.getItem('nahj.liveValues')`)) === stored);
  check('step 1: the program ran to the end, no error', !!(await until(`document.getElementById('out').innerText.includes('سامي 70، ليلى 50')`)) && JSON.stringify(await errCount()) === '[0,0]', await ev(`document.getElementById('out').innerText`));
  check('step 1: the top run button is disabled', await runOff());
  await sleep(300);
  check('step 1: no horizontal scroll at 1280, scrolled to the top', JSON.stringify(await noScroll()) === '[0,0,0]', JSON.stringify(await noScroll()));
  await shot('1-values-1280x720');
  check('step 1: no English on screen', (await latin()).length === 0, JSON.stringify(await latin()));

  // ───── 2: بايثون ─────
  await act('next');
  await act('py');
  const py = await until(`window.__lastPython?.ok && !document.getElementById('py').hidden && document.querySelector('#py-code .cm-content')?.textContent`);
  check('step 2: the real converter shows the Python of this program', !!py && py.includes('def '), String(py).slice(0, 80));
  check('step 2: top run still disabled, no horizontal scroll', (await runOff()) && JSON.stringify((await noScroll()).slice(0, 2)) === '[0,0]', JSON.stringify(await noScroll()));
  await sleep(250); await shot('2-python-1280x720');
  check('step 2: no English outside the code', (await latin()).length === 0, JSON.stringify(await latin()));
  if (REAL) { await act('next'); check('step 3 is «انشر»', (await barInfo()).step === 'publish' && (await barInfo()).num === num(3)); await shot('3-publish-1280x720'); }

  // ───── 4: الوعد ─────
  await act('next');
  let b = await barInfo();
  check('the contract step comes 4th and breaks with one added line', b.step === 'verify' && b.num === num(REAL ? 4 : 3) && (await doc()) === BROKEN, JSON.stringify(b));
  await until(`!!document.querySelector('#out .err-item')`);
  await sleep(500);
  check('the error is shown once: one item in the output, no inline text, no live-values note', JSON.stringify(await errCount()) === '[1,0]' && (await ev(`document.querySelectorAll('.cm-line.cm-live').length === 0 && (document.getElementById('lv-note')?.hidden ?? true)`)), JSON.stringify(await errCount()));
  check('contract step (browser): no verify button and no verdict', !b.buttons.includes('verify') && !(await ev(`!!document.querySelector('.sv-badge')`)) && b.cap.includes('سطح المكتب'));
  check('contract step: top run disabled, no horizontal scroll', (await runOff()) && JSON.stringify((await noScroll()).slice(0, 2)) === '[0,0]', JSON.stringify(await noScroll()));
  await shot('4-contract-1280x720');
  check('contract step: no English on screen', (await latin()).length === 0, JSON.stringify(await latin()));
  await act('next');
  // ───── 5 (هون الرابعة): اللعبة ─────
  const lit = `(() => { const cv = document.getElementById('stage-canvas'); if (document.getElementById('stage').hidden) return 0; const d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data; const s = new Set(); for (let i = 0; i < d.length; i += 4 * 97) s.add(d[i] + ',' + d[i + 1] + ',' + d[i + 2]); return s.size >= 5; })()`;
  check('last step: the game (byte for byte) runs on the game surface', (await barInfo()).step === 'build' && (await doc()) === GAME && !!(await until(lit)) && (await ev(`window.__app.game.active && document.getElementById('stage-err').hidden`)));
  // مفاتيح حقيقية بتوصل للعبة بلا ما يكبس عالسطح: المسافة بتطلق صاروخ (العدّاد على السطح بينقص من 10 لـ9)
  await ev(`(() => { const o = CanvasRenderingContext2D.prototype.fillText; window.__texts = new Set(); CanvasRenderingContext2D.prototype.fillText = function (t, ...a) { window.__texts.add(String(t)); return o.call(this, t, ...a); }; })()`);
  const rockets = (n) => `[...window.__texts].some((t) => /الصواريخ: ${n}$/.test(t.trim()))`;
  const before = !!(await until(rockets(10)));
  await sleep(300); await shot('5-game-1280x720');
  for (const type of ['keyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: ' ', code: 'Space', windowsVirtualKeyCode: 32, ...(type === 'keyDown' ? { text: ' ' } : {}) });
  check('last step: the game has the keyboard: Space launches a rocket (10 → 9)', before && !!(await until(rockets(9))), JSON.stringify(await ev(`[...window.__texts].slice(0, 12)`)));
  check('last step: live values are off for the game', (await ev(`document.querySelectorAll('.cm-line.cm-live').length`)) === 0);
  check('last step: no English on screen', (await latin()).length === 0, JSON.stringify(await latin()));

  // ───── الخروج بيرجّع كل إشي ─────
  await act('exit');
  await until(`!document.getElementById('show-bar') && !document.documentElement.dataset.show`);
  await sleep(300);
  check('exit: the user tabs are back, same names, texts and unsaved marks', JSON.stringify(await tabNames()) === JSON.stringify(userTabs) && JSON.stringify(await ev('window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))')) === JSON.stringify(userDoc), JSON.stringify(await tabNames()));
  check('exit: the top run button works again', await until(`!document.getElementById('run').disabled`));
  check('exit: the split view is back as it was', JSON.stringify(await ev(`[window.__app.tabs.paneTab(0).name, window.__app.tabs.paneTab(1)?.name || null]`)) === JSON.stringify(userSplit));
  check('exit: live values off again, game stopped, panels closed', (await ev(`!window.__app.settings.state.liveValues && !window.__app.game.active && document.getElementById('show-verify').hidden && document.getElementById('py').hidden && !document.getElementById('out-body').hidden`)) && (await ev(`document.querySelectorAll('.cm-line.cm-live').length`)) === 0);

  // ───── أمر «انشر» الحقيقي: الملف بينزل بمجلد إلنا، وبعدين بينفتح من file:// بلا نت ─────
  const DL = mkdtempSync(join(tmpdir(), 'nahj-show-'));
  await c.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: DL });
  /** الملف اللي نزل (بعد ما تطلع الرسالة): اسمه ونصه وبياناته، وبينشال من المجلد */
  const published = async () => {
    for (let t = 0; t < 200; t++) {
      const name = readdirSync(DL).find((x) => x.endsWith('.html'));
      if (name && (await ev(`!!document.querySelector('.pub-toast')`))) {
        await sleep(150);
        const html = readFileSync(join(DL, name), 'utf8');
        rmSync(join(DL, name));
        await ev(`document.querySelector('.pub-toast button').click()`);
        return { name, html, data: JSON.parse(/<script type="application\/json" id="nahj-data">([\s\S]*?)<\/script>/.exec(html)[1]) };
      }
      await sleep(50);
    }
    return { name: '', html: '', data: {} };
  };
  await ev(`window.__app.registry.commands.run('show.start')`);
  await until(`!!document.getElementById('show-bar')`);
  check('with the publish command: five steps', (await barInfo()).num === 'جولة 1/5', JSON.stringify(await barInfo()));
  await act('next'); await act('next');
  check('step 3 is «انشر»', (await barInfo()).step === 'publish');
  await act('publish');
  const bankPage = await published();
  check('the publish step publishes the working program, never the broken one', bankPage.name === 'حوالة.html' && bankPage.data.src === TOUR, bankPage.name);
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: '-- لي\\n' } })`);
  await act('publish');
  check('an edited tour tab is left alone, and the program is published from a fresh tab', (await published()).data.src === TOUR && (await ev(`window.__app.tabs.list().some((t) => window.__app.tabs.textOf(t).startsWith('-- لي'))`)));
  await act('prev');
  check('«السابق» goes back', (await barInfo()).step === 'py');
  await act('next'); await act('next'); await act('next');
  await act('publish-game');
  const gamePage = await published();
  check('the game step really publishes the game, as a game page', gamePage.data.src === GAME && !!gamePage.data.game, gamePage.name);

  // ───── المستخدم عدّل على ملف العرض: بيضل ─────
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: '-- تعديلي\\n' } })`);
  await act('next'); // «إنهاء»
  await until(`!document.getElementById('show-bar')`);
  await sleep(300);
  const after = await ev('window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))');
  check('demo tabs the user edited are kept; untouched ones are closed', after.length === userDoc.length + 2 && !after.includes(TOUR) && after.filter((t) => t === '-- تعديلي\n' + GAME).length === 1 && !after.includes(BROKEN) && userDoc.every((t) => after.includes(t)), JSON.stringify(await tabNames()));

  // ───── عرض ضيّق: بالقائمة ─────
  await size(900, 700); await sleep(200);
  check('900 px: «تعلّم», the gear and «شغّل» stay in the bar', await ev(`['btn-learn', 'btn-gear', 'run'].every((id) => document.getElementById(id).getClientRects().length > 0)`));
  // ───── الصفحتان اللي انتشروا: file:// بلا نت ─────
  await c.send('Network.enable');
  const openOffline = async (name, html) => {
    const path = join(DL, name);
    writeFileSync(path, html);
    await c.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    await c.send('Page.navigate', { url: 'about:blank' }); await until(`location.href === 'about:blank'`);
    await c.send('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    await c.send('Page.navigate', { url: pathToFileURL(path).href });
  };
  await openOffline('حوالة.html', bankPage.html);
  check('the published tour page works offline: runs to the end', !!(await until(`window.__nahj?.status === 'done'`, 15000)) && (await ev(`window.__nahj.ok === true && window.__nahj.stdout.includes('سامي 70، ليلى 50') && !document.getElementById('errors').textContent`)), await ev(`document.body.innerText`));
  await openOffline('مقلاع.html', gamePage.html);
  const flying = await until(`window.__nahj?.status === 'playing' && window.__nahj.frames > 10`, 15000);
  const had10 = !!(await until(`window.__nahj.last.some((c) => c.t === 'الصواريخ: 10')`));
  for (const type of ['keyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: ' ', code: 'Space', windowsVirtualKeyCode: 32, ...(type === 'keyDown' ? { text: ' ' } : {}) });
  check('the published «مقلاع النجوم» page works offline: frames drawn, Space launches a rocket (10 → 9)', !!flying && had10 && !!(await until(`window.__nahj.last.some((c) => c.t === 'الصواريخ: 9')`)), await ev(`document.body.innerText`));
  await c.send('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  rmSync(DL, { recursive: true, force: true });

  check('no script errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the run finished', false, String(e?.stack || e));
}
clearTimeout(killer);
await chrome.close();
server.kill();
console.log(bad ? `${bad} failed` : 'all passed');
process.exit(bad ? 1 : 0);
