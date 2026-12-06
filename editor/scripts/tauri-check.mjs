// فحص تطبيق Tauri المبني: يشغّل الـexe مع منفذ CDP لـWebView2، يجرّب المحرك الأصلي، ثم يغلقه.
//   node scripts/tauri-check.mjs <path-to-midad.exe> [outDir]
import { spawn, spawnSync } from 'node:child_process';
import { leftover } from './leftover.mjs';
import { debugScenario } from './debug-scenario.mjs';
import { mkdirSync, writeFileSync, rmSync, readFileSync, existsSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { connect } from './cdp.mjs';
import { showcaseDesktop } from './showcase-desktop.part.mjs';
import { verifyDesktop, verifyNoSolver } from './verify-desktop.part.mjs';

const exe = process.argv[2];
const outDir = process.argv[3] || '.';
mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const PORT = +(process.env.NAHJ_CHECK_PORT || 9223); // المتغيّرات الثلاثة: حتى فحصين بنفس الوقت ما يتصادموا (dist-test.ps1)
const BS = String.fromCharCode(92);
const UDF = process.env.NAHJ_CHECK_UDF || (process.env.NAHJ_BUILD_ROOT || 'build') + '/wv2-test'; // ملف تعريف مؤقت: لا نلمس بيانات التطبيق الحقيقية
rmSync(UDF, { recursive: true, force: true });
// «انشر» بالفحص: مجلد إلنا بدل سطح المكتب الحقيقي، وبلا فتح أي متصفح
const PUB = (process.env.NAHJ_CHECK_FSDIR || (process.env.NAHJ_BUILD_ROOT || 'build') + '/fs-test') + '-publish';
rmSync(PUB, { recursive: true, force: true }); mkdirSync(PUB, { recursive: true });
const child = spawn(exe, [], { stdio: 'ignore', env: { ...process.env, NAHJ_PUBLISH_DIR: PUB, NAHJ_PUBLISH_NO_OPEN: '1', WEBVIEW2_USER_DATA_FOLDER: UDF, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` } });
try {
  const c = await connect(PORT), ev = c.evaluate;
  for (let i = 0; i < 80 && !(await ev('!!window.__lang').catch(() => false)); i++) await sleep(250);
  await sleep(5000); // الانتظار 5 ثوانٍ قبل اللقطة كما هو مطلوب
  check('engine is native', (await ev(`window.__app.engine.engineKind`)) === 'native');
  const done = await ev(`document.getElementById('done').textContent`);
  check('first launch (example 01) waits at the first question: «في انتظار جوابك»', done.includes('في انتظار جوابك') && (await ev(`!!document.querySelector('.ask-in')`)), done);
  writeFileSync(`${outDir}/out-example01-native.html`, await ev(`document.getElementById('out').innerHTML`)); // يُقارَن بنسخة المتصفح (المعيار 5)
  const info = await ev(`window.__TAURI_INTERNALS__.invoke('engine_info')`);
  console.log('engine_info', JSON.stringify(info));
  check('sidecar lang0.exe found next to exe', info.native === true, info.path);
  // لقطات: المحتوى (CDP) + نافذة التطبيق من الشاشة
  const shot = await c.send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(`${outDir}/tauri-webview.png`, Buffer.from(shot.data, 'base64'));
  const ps = `
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; } }
'@
$p = Get-Process -Id ${child.pid}
[W]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 600
$r = New-Object W+RECT; [W]::GetWindowRect($p.MainWindowHandle, [ref]$r) | Out-Null
"rect $($r.L) $($r.T) $($r.R) $($r.B) title=$($p.MainWindowTitle)"
$w = $r.R - $r.L; $h = $r.B - $r.T
$bmp = New-Object System.Drawing.Bitmap $w, $h
$g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
$bmp.Save('${outDir.replace(/\\/g, '/')}/tauri-window.png'); $g.Dispose(); $bmp.Dispose()`;
  const r = spawnSync('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true, encoding: 'utf8' });
  console.log('window:', (r.stdout || '').trim(), (r.stderr || '').trim().slice(0, 200));
  const sw = await ev(`({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, w: innerWidth })`);
  check('scrollWidth === clientWidth in the Tauri window', sw.sw === sw.cw, JSON.stringify(sw));

  const runCode = async (code, answers = []) => {
    await ev(`window.__app.cons.stop()`); await sleep(150);
    await ev(`window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText(${JSON.stringify(code)}, 'تجربة.l0', null); window.__app.runProgram()`);
    for (const a of answers) { for (let t = 0; t < 80 && !(await ev(`!!document.querySelector('.ask-in')`)); t++) await sleep(50); await ev(`window.__app.cons.answerNow(${JSON.stringify(a)})`); }
    for (let t = 0; t < 130 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
    return ev(`({ ok: __lastRun.ok, stdout: __lastRun.stdout, n: __lastRun.diags.length, timedOut: __lastRun.timedOut, stopped: __lastRun.stopped, ms: __lastRun.ms, err: __lastRun.launchError, codes: __lastRun.diags.map((d) => d.code + '@' + d.line) })`);
  };
  const names = await ev(`window.__app.EXAMPLES.map((e) => e.name)`);
  check('python example is listed (desktop build)', names.some((n) => n.startsWith('10')));
  for (let i = 0; i < names.length; i++) {
    await ev(`(() => { window.__app.cons.stop(); })()`); await sleep(150);
    await ev(`(() => { const e = window.__app.EXAMPLES[${i}]; window.__lastRun = null; window.__app.loadText(e.src, e.name, null); window.__app.runProgram(); })()`);
    for (const a of (await ev(`window.__app.EXAMPLES[${i}].stdin || ''`)).split('\n').filter(Boolean)) { for (let t = 0; t < 80 && !(await ev(`!!document.querySelector('.ask-in')`)); t++) await sleep(50); await ev(`window.__app.cons.answerNow(${JSON.stringify(a)})`); }
    for (let t = 0; t < 130 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
    const r2 = await ev(`({ ok: __lastRun.ok, n: __lastRun.diags.length, out: __lastRun.stdout.slice(0, 60), err: __lastRun.launchError })`);
    check(`example ${names[i]} runs natively without error`, r2.ok && r2.n === 0 && !r2.err, JSON.stringify(r2));
  }
  const py = await runCode('استخدم إحصاء\nليكن ع = قائمة 70، 85، 90 و 55\nاطبع متوسط ع');
  console.log('python name layer try:', JSON.stringify(py));
  const e = await runCode('ليكن س = 5\nاطبع الاسن\nاطبع س');
  check('runtime error comes back structured (X001 @ line 2)', !e.ok && e.codes[0] === 'X001@2', JSON.stringify(e));
  const t0 = Date.now();
  const loop = await runCode('ليكن س = 0\nطالما صح\n    س = س + 1');
  check('infinite loop killed by the 10 s run-time limit', loop.timedOut && Date.now() - t0 < 14000, `${Date.now() - t0} ms`);
  await ev(`window.__lastRun = null; window.__app.loadText('ليكن س = 0\\nطالما صح\\n    س = س + 1', 'ح.l0', null); void window.__app.runProgram(); 0`);
  await sleep(1200); await ev(`document.getElementById('stop').click()`);
  for (let t = 0; t < 40 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  check('stop button kills the native process', await ev(`__lastRun.stopped === true`));
  await ev(`window.__lastRun = null; window.__app.loadText('ليكن ع = 0\\nاطبع "بداية"\\nلكل ي من 1 إلى 400\\n    اطبع "سطر" و ي\\nطالما صح\\n    ع = ع + 1', 'ح2.l0', null); window.__app.runProgram()`);
  // Ctrl+C بعد ما الناتج يبان كله والبرنامج لسا بحلقته. نوم ثابت كان سباقًا: المفسّر ببطّئ إقلاعه والجهاز محمّل، فبيوصل Ctrl+C قبل أول سطر
  const printed = await (async () => { for (let t = 0; t < 160; t++) { if (await ev(`document.getElementById('out').innerText.includes('سطر 400')`)) return true; if (await ev(`!!window.__lastRun`)) return false; await sleep(50); } return false; })();
  check('the long output is on screen and the program is still running before Ctrl+C', printed && (await ev(`window.__app.cons.running && !document.getElementById('stop').hidden`)));
  const tc = await ev(`new Promise((res) => { const t0 = performance.now(); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', ctrlKey: true, bubbles: true, cancelable: true })); const poll = () => { if (!document.getElementById('run').hidden) res(Math.round(performance.now() - t0)); else setTimeout(poll, 2); }; poll(); setTimeout(() => res(9999), 3000); })`);
  check('Ctrl+C brings back «شغّل» within 100 ms (native)', tc < 100, tc + ' ms');
  { const sh = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${outDir}/long-output-stopped-native.png`, Buffer.from(sh.data, 'base64')); }
  const left = await ev(`document.getElementById('out').innerText`);
  check('the printed output stays after Ctrl+C', left.includes('بداية') && left.includes('سطر 400'), `${left.length} chars`);
  await sleep(1500); // الإيقاف يقتل شجرة العملية بـtaskkill (أجزاء من الثانية)
  const stray = leftover(child.pid, exe);
  check('no lang0.exe left running', stray.length === 0, stray.join(' '));
  // الحفظ والفتح بأوامر Tauri الحقيقية: اسم ملف عربي ومحتوى عربي، والبايتات متطابقة (UTF-8 بلا BOM، LF)
  const fsDir = process.env.NAHJ_CHECK_FSDIR || (process.env.NAHJ_BUILD_ROOT || 'build') + '/fs-test';
  rmSync(fsDir, { recursive: true, force: true }); mkdirSync(fsDir, { recursive: true });
  const fpath = `${fsDir}/برنامج مجدي ١.l0`;
  const code = 'ليكن س = 125 + 7\r\nاطبع "مرحبا يا مجدي" و س\r\n', lf = code.replace(/\r\n/g, '\n');
  const saved = await ev(`window.__TAURI_INTERNALS__.invoke('write_text_file', { path: ${JSON.stringify(fpath)}, text: ${JSON.stringify('\uFEFF' + code)} })`);
  const onDisk = readFileSync(fpath);
  check('write_text_file: UTF-8 no BOM, LF, Arabic file name', Buffer.compare(onDisk, Buffer.from(lf, 'utf8')) === 0 && saved.name === 'برنامج مجدي ١.l0', JSON.stringify(saved));
  const back = await ev(`window.__TAURI_INTERNALS__.invoke('read_text_file', { path: ${JSON.stringify(fpath)} })`);
  check('read_text_file returns the same text (round trip)', back.text === lf && back.name === saved.name);
  await ev(`window.__app.loadText(${JSON.stringify(back.text)}, ${JSON.stringify(back.name)}, { path: ${JSON.stringify(fpath)} })`);
  await ev(`window.__app.saveFile(false)`); // يحفظ على نفس المسار بدون حوار
  await sleep(600);
  check('saveFile(false) from the app rewrites the same bytes', Buffer.compare(readFileSync(fpath), onDisk) === 0);
  // «انشر» بالتطبيق من الزر: ملف جنب البرنامج (من القرص) وحزمة من «حزم» جنب المفسّر إذا موجودة؛ وما بينكتب فوق ملف مش إلنا
  {
    const { w } = (await import('../../scripts/words.cjs')).default;
    const mod = `${w('kw.define')} ضعفين س\n    ${w('kw.return')} س * 2\n`;
    writeFileSync(`${fsDir}/مضاعفة.nahj`, mod);
    const packFile = join(dirname(exe), 'حزم', 'مطابقة', 'مطابقة.nahj'); // فيها CR لحاله جوّا نص: لازم يوصل كما هو
    const packed = existsSync(packFile);
    const prog = `${w('kw.use')} مضاعفة\n${packed ? `${w('kw.use')} مطابقة\n` : ''}${w('kw.say')} ضعفين 21\n`;
    const progPath = `${fsDir}/منشور.nahj`.replace(/\//g, BS);
    const html = `${PUB}/منشور.html`;
    writeFileSync(progPath, prog);
    const load = (name, text, path) => ev(`window.__app.cons.stop(); window.__app.loadText(${JSON.stringify(text)}, ${JSON.stringify(name)}, ${path ? JSON.stringify({ path }) : 'null'})`);
    /** من الزر الحقيقي: يستنّى الرسالة (أو حوار الرفض) */
    const publish = async () => {
      await ev(`document.querySelector('.pub-toast')?.remove(); document.getElementById('mi-publish').click()`);
      for (let t = 0; t < 100 && !(await ev(`!!document.querySelector('.pub-toast, .dlg [data-choice="ok"]')`)); t++) await sleep(100);
      return ev(`document.querySelector('.pub-toast, .dlg')?.textContent || ''`);
    };
    await load('منشور.nahj', prog, progPath);
    const t0 = Date.now();
    const said = await publish();
    { const sh = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${outDir}/tauri-publish.png`, Buffer.from(sh.data, 'base64')); }
    const page = existsSync(html) ? readFileSync(html, 'utf8') : '';
    const data = JSON.parse(/<script type="application\/json" id="nahj-data">([\s\S]*?)<\/script>/.exec(page)?.[1] || 'null');
    check('publish (desktop): one click writes <name>.html to the desktop folder in under 10 s, with the toast', !!data && said.includes('أرسل الملف لمن تشاء، فهو يعمل بلا إنترنت') && said.includes('سطح المكتب') && !said.includes('فُتح') && Date.now() - t0 < 10000, `${Date.now() - t0} ms | ${said.slice(0, 160)}`);
    check('publish (desktop): the sibling file is read from disk' + (packed ? ' and the pack from «حزم» beside the engine, byte for byte' : ''),
      data?.src === prog && data.modules.find((m) => m.name === 'مضاعفة')?.text === mod && (!packed || data.modules.find((m) => m.name === 'مطابقة')?.text === readFileSync(packFile, 'utf8')), JSON.stringify(data?.modules.map((m) => m.file)));
    await load('منشور.nahj', prog + `${w('kw.say')} 7\n`, progPath);
    await publish();
    check('publish (desktop): the same project replaces its own page', readdirSync(PUB).join() === 'منشور.html' && readFileSync(html, 'utf8') !== page, readdirSync(PUB).join(' '));
    writeFileSync(`${PUB}/غريب.html`, 'ملف إلي ما إله دخل');
    await load('غريب.nahj', `${w('kw.say')} 1\n`, null);
    await publish();
    const again = await publish();
    check('publish (desktop): an unrelated file of that name is never overwritten («غريب (2).html», reused on republish)',
      readFileSync(`${PUB}/غريب.html`, 'utf8') === 'ملف إلي ما إله دخل' && existsSync(`${PUB}/غريب (2).html`) && !existsSync(`${PUB}/غريب (3).html`) && again.includes('غريب (2)'), readdirSync(PUB).join(' '));
    await ev(`document.querySelector('.pub-toast')?.remove()`);
  }
  // «اسأل» حيّة: السؤال يظهر قبل الجواب، والانتظار لا يوقف البرنامج ولا يُحسب من الوقت (المهلة 10 ث)
  await ev(`window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText('ليكن ا = اسأل "اسمك؟ "${BS}nاطبع ا', 'س.l0', null); window.__askT = { start: performance.now() }; window.__app.runProgram()`);
  check('native: question printed with the caret after it, program waiting', await (async () => { for (let t = 0; t < 60; t++) { if (await ev(`!!document.querySelector('.ask-in')`)) return true; await sleep(50); } return false; })() && (await ev(`document.getElementById('out').innerText`)).includes('اسمك؟'));
  await ev(`window.__askT.shown = performance.now()`);
  await sleep(12000);
  check('native: waiting 12 s at the question (> 10 s limit) does not stop the program', await ev(`!!document.querySelector('.ask-in') && !document.getElementById('stop').hidden`));
  await ev(`window.__askT.answered = performance.now(); window.__app.cons.answerNow('سامي')`);
  for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
  // الوقت المعروض بيشمل إقلاع المفسّر، وهاد بيطول والجهاز محمّل، فما بينقاس برقم ثابت. اللي بنفحصه: وقت الانتظار على الجواب مش محسوب،
  // يعني الوقت المعروض ما بيزيد عن (من «شغّل» لهلأ) ناقص (من ظهور السؤال لإرسال الجواب). الساعتين على نفس الجهاز، فالشرط ثابت مهما كان بطيء
  const lr = await ev(`(() => { const t = window.__askT, now = performance.now(); return { ok: __lastRun.ok, ms: __lastRun.ms, out: __lastRun.stdout, end: [...document.querySelectorAll('.run-end')].pop()?.textContent, waited: Math.round(t.answered - t.shown), bound: Math.ceil(now - t.start - (t.answered - t.shown)) }; })()`);
  const shownTime = lr.ms >= 2000 ? `${(lr.ms / 1000).toFixed(1)} ث` : `${Math.round(lr.ms)} مللي ثانية`; // نفس fmtMs بالكونسول
  check('native: answer streamed, output exact, the displayed time leaves out the 12 s wait', lr.ok && lr.out === ['اسمك؟ سامي', 'سامي', ''].join(String.fromCharCode(10)) && lr.waited > 11000 && lr.ms <= lr.bound && lr.end === `انتهى · ${shownTime}`, JSON.stringify(lr));
  // «نهج›» بالمحرك الأصلي: المتغيرات من آخر تشغيل
  await ev(`window.__replView.focus()`);
  await c.send('Input.insertText', { text: 'ا' }); await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await sleep(1500);
  check('native «نهج›»: inherits the variable of the last run (ا = "سامي")', (await ev(`[...document.querySelectorAll('.repl-val')].map((v) => v.textContent).join('|')`)) === '= "سامي"', await ev(`document.getElementById('out').innerText`));
  await c.send('Input.insertText', { text: '5 * 5' }); await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await sleep(1200);
  check('native «نهج›»: 5 * 5 prints «= 25»', (await ev(`[...document.querySelectorAll('.repl-val')].map((v) => v.textContent).pop()`)) === '= 25');
  const pyc = await ev(`window.__app.engine.toPython('اطبع 2 * 3').python.includes('print(_nahj_mul(2, 3))')`);
  check('Python converter works in the app', pyc);
  // تبديل الملف والبرنامج القديم مستنّي جواب أو بحلقة: القديم بيوقف (وعمليته بتموت)، والجديد بيشتغل فورًا
  for (const [what, code] of [['asks', 'اطبع اسأل "قديم؟ "'], ['loops', `طالما صح${BS}n    ليكن س = 1`]]) {
    await ev(`window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText('${code}', 'ق.nahj', null); window.__app.runProgram()`);
    await sleep(1500);
    check(`native open/${what}: the old program is running`, await ev(`window.__app.cons.running`));
    await ev(`[...(window.__app.openLearn(), document.querySelectorAll('#examples-list .row'))].find((r) => r.querySelector('.ttl').textContent.includes('المضروب')).click()`);
    await sleep(800);
    check(`native open/${what}: stopped`, await ev(`!window.__app.cons.running && !document.querySelector('.ask-in')`));
    const left = spawnSync('powershell', ['-NoProfile', '-Command', `@(Get-CimInstance Win32_Process -Filter "ParentProcessId=${child.pid} and Name='lang0.exe'").Count`], { windowsHide: true, encoding: 'utf8' }).stdout.trim();
    check(`native open/${what}: its process is gone`, left === '0', left);
    await ev(`window.__lastRun = null; window.__app.runProgram()`);
    for (let t = 0; t < 60 && !(await ev(`!!window.__lastRun`)); t++) await sleep(100);
    check(`native open/${what}: the new file runs at once`, await ev(`!!window.__lastRun && window.__lastRun.ok && window.__lastRun.stdout.includes('265252859812191058636308480000000')`));
  }
  // «التتبّع»: بالتطبيق العامل نفسه (debug-worker.js و lang0.wasm من الحزمة). نفس تعابير debug-e2e
  await debugScenario(ev, check, sleep);
  { const sh = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${outDir}/tauri-debugger.png`, Buffer.from(sh.data, 'base64')); }
  // اختبار الدروس لا يعمل في نسخة النشر العامة التي لا تتضمن editor/lessons؛ بقية فحوص Tauri تستمر.
  if (existsSync(fileURLToPath(new URL('../lessons', import.meta.url)))) {
    // الدروس بالتطبيق الحقيقي: أول حل مرفوض ثم كل الحلول المقبولة لكل خطوة (المحتوى نفسه من gen-lessons)
    const ALL = JSON.parse(spawnSync(process.execPath, [fileURLToPath(new URL('./gen-lessons.mjs', import.meta.url)), '--all'], { windowsHide: true, encoding: 'utf8' }).stdout);
    const ANSWER = { 3: 'سامي', 4: '60', 9: 'موز', 10: '7' }; // نفس أجوبة lessons-e2e
    const lesson = async (id, code) => {
      await ev(`window.__app.lessons.go(${id})`); await sleep(250);
      await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${JSON.stringify(code)} } })`);
      await ev(`window.__lastRun = null, window.__lastCheck = null, document.getElementById('run').click()`);
      for (let w = 0; w < 15000; w += 50) {
        const s = await ev(`window.__lastCheck ? 'done' : window.__app.cons.asking ? 'ask' : ''`);
        if (s === 'done') break;
        if (s === 'ask') await ev(`window.__app.cons.answerNow(${JSON.stringify(ANSWER[id] || 'سامي')})`);
        await sleep(50);
      }
      return ev(`window.__lastCheck`);
    };
    await ev(`window.confirm = () => true; document.getElementById('btn-lessons').click()`); await sleep(600);
    check('native lessons: the panel opens', await ev(`!document.getElementById('lesson').hidden`));
    for (const s of ALL) {
      const b = s.bad[0], r = await lesson(s.id, b.code);
      check(`native lessons: step ${s.id} refuses a wrong solution`, !!r && !r.ok && r.msg.includes(b.msg), r?.msg);
      for (const [k, code] of s.good.entries()) { const g = await lesson(s.id, code); check(`native lessons: step ${s.id} accepts solution ${k + 1}`, !!g && g.ok, g?.msg); }
    }
    { const sh = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${outDir}/tauri-lessons.png`, Buffer.from(sh.data, 'base64')); }
  } else console.log('SKIP private lessons: editor/lessons is absent from this checkout');
  // «تحقّق»: الأمر لحاله على البرهان الحقيقي، ونسخة من التطبيق بلا Z3
  await verifyDesktop({ c, check, shots: outDir, exe });
  await verifyNoSolver({ check, shots: outDir, exe, port: PORT + 1, udf: UDF + '-noz3' });
  // «العرض»: البرهان الحقيقي (Z3 لازم يكون جنب lang0.exe أو بمجلد z3 جنبه) والخطوات كلها
  await showcaseDesktop({ c, check, sleep, shots: outDir, exe, publishDir: PUB });
  rmSync(fsDir, { recursive: true, force: true });
  c.close();
} finally {
  child.kill();
  spawnSync('powershell', ['-NoProfile', '-Command', `Stop-Process -Id ${child.pid} -Force -ErrorAction SilentlyContinue; Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like '*${UDF.split(/[\\/]/).pop()}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`], { windowsHide: true });
}
rmSync(UDF, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
