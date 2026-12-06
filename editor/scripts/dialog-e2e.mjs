// قائمة القبول ٦.١: فتح وحفظ ملف بنقر حقيقي على التطبيق المبني. نقر الفأرة بأحداث إدخال حقيقية عبر CDP على قائمة «ملف»، ثم الحوار
// الحقيقي لويندوز يُشغَّل بـUI Automation (اسم الملف) ونقرة فأرة حقيقية على زر «Open/Save» (dialog-drive.ps1).
//   node scripts/dialog-e2e.mjs <midad.exe> [مجلد اللقطات]
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { connect } from './cdp.mjs';

const exe = process.argv[2];
const outDir = process.argv[3] || '.';
mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const drive = fileURLToPath(new URL('./dialog-drive.ps1', import.meta.url));
const UDF = (process.env.NAHJ_BUILD_ROOT || 'build') + '/wv2-dialog';
const work = mkdtempSync(join(tmpdir(), 'nahj-dlg-'));
const inFile = join(work, 'برنامج جاهز.nahj'), oldFile = join(work, 'قديم.l0');
writeFileSync(inFile, 'اطبع "مرحبا من الملف"\nاطبع 2 + 3\n');
writeFileSync(oldFile, 'اطبع "ملف بالامتداد القديم"\n');

function launch(port, args = []) {
  rmSync(UDF + port, { recursive: true, force: true });
  return spawn(exe, args, { stdio: 'ignore', env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: UDF + port, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-allow-origins=*` } });
}
function killTree(tag) { // فقط عملياتنا: سطر أوامرها فيه مجلد التعريف المؤقت
  spawnSync('powershell', ['-NoProfile', '-Command', `Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*${tag}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`], { windowsHide: true });
}
async function boot(port, args) {
  const child = launch(port, args);
  const c = await connect(port);
  for (let i = 0; i < 80 && !(await c.evaluate('!!window.__lang').catch(() => false)); i++) await sleep(250);
  await sleep(1500);
  return { child, c, ev: c.evaluate };
}
async function realClick(c, sel) { // نقرة فأرة حقيقية (أحداث إدخال) بمنتصف العنصر
  const r = await c.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
  await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: r[0], y: r[1] });
  await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r[0], y: r[1], button: 'left', clickCount: 1 });
  await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r[0], y: r[1], button: 'left', clickCount: 1 });
  await sleep(150);
}
function dialog(pid, file, shot) {
  const r = spawnSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', drive, '-ProcId', String(pid), '-File', file, '-Shot', shot], { windowsHide: true, encoding: 'utf8', timeout: 60000 });
  try { return JSON.parse((r.stdout || '').trim().split('\n').pop()); } catch { return { ok: false, error: (r.stdout || '') + (r.stderr || '') }; }
}
const waitFor = async (ev, expr, ms = 8000) => { for (let t = 0; t < ms; t += 100) { if (await ev(expr).catch(() => false)) return true; await sleep(100); } return false; };

try {
  const { child, c, ev } = await boot(9231);
  await ev(`window.__app.loadText('', 'بدون عنوان.nahj', null)`);
  check('the title shows the new default name (.nahj)', (await ev(`document.getElementById('fname').textContent`)) === 'بدون عنوان.nahj');

  // ── فتح ──
  await realClick(c, '#btn-file'); await realClick(c, '#open');
  let d = dialog(child.pid, inFile, `${outDir}/6.1-open-dialog.png`);
  console.log('open dialog:', JSON.stringify(d));
  check('a real open dialog appeared and was driven', d.ok === true, JSON.stringify(d));
  check('the open dialog filter mentions nahj and l0', /nahj/i.test(d.filter || '') && /l0/i.test(d.filter || ''), d.filter);
  check('open: the file name and text arrived in the editor', await waitFor(ev, `document.getElementById('fname').textContent === 'برنامج جاهز.nahj' && __editor.state.doc.toString().includes('مرحبا من الملف')`), await ev(`document.getElementById('fname').textContent`));

  // ── فتح ملف .l0 (القديم) ──
  await realClick(c, '#btn-file'); await realClick(c, '#open');
  d = dialog(child.pid, oldFile, '');
  check('an old .l0 file still opens through the same dialog', await waitFor(ev, `document.getElementById('fname').textContent === 'قديم.l0' && __editor.state.doc.toString().includes('الامتداد القديم')`), JSON.stringify(d));

  // ── حفظ بنقر على «حفظ» (الملف معروف المسار: بدون حوار) ──
  await realClick(c, '#btn-file'); await realClick(c, '#open');
  dialog(child.pid, inFile, '');
  await waitFor(ev, `document.getElementById('fname').textContent === 'برنامج جاهز.nahj'`);
  await ev(`__editor.dispatch({ changes: { from: __editor.state.doc.length, insert: 'اطبع "سطر جديد"\\r\\n' } })`);
  await realClick(c, '#btn-file'); await realClick(c, '#save');
  await sleep(600);
  const saved = readFileSync(inFile);
  check('save writes the file in place: UTF-8, no BOM, LF only, new line present', saved.toString('utf8').includes('سطر جديد') && saved[0] !== 0xEF && !saved.includes(13), JSON.stringify(saved.toString('utf8')));

  // ── حفظ باسم: اسم بلا امتداد → .nahj ──
  const target = join(work, 'نتيجة الحفظ');
  await realClick(c, '#btn-file'); await realClick(c, '#saveas');
  d = dialog(child.pid, target, `${outDir}/6.1-save-dialog.png`);
  console.log('save dialog:', JSON.stringify(d));
  check('a real save dialog appeared and was driven', d.ok === true, JSON.stringify(d));
  // اسم نوع الملف بحوار الحفظ ما بيتقرأ بـUI Automation: دليله اللقطة 6.1-save-dialog.png («ملفات نهج (*.nahj)»)
  check('save-as: a name without extension gets .nahj', await waitFor(ev, `document.getElementById('fname').textContent === 'نتيجة الحفظ.nahj'`) && existsSync(target + '.nahj') && !existsSync(target + '.l0'), await ev(`document.getElementById('fname').textContent`));
  check('save-as: the saved file has the text, UTF-8, LF', existsSync(target + '.nahj') && readFileSync(target + '.nahj', 'utf8').includes('سطر جديد') && !readFileSync(target + '.nahj').includes(13));
  const shot = await c.send('Page.captureScreenshot', { format: 'png' });
  writeFileSync(`${outDir}/6.1-after-saveas.png`, Buffer.from(shot.data, 'base64'));
  child.kill(); killTree('wv2-dialog9231');

  // ── ملف من سطر الأوامر (نقر مزدوج بالمستكشف): .nahj و .l0 و .noon و .نون ──
  for (const [port, f, name] of [[9232, inFile, 'برنامج جاهز.nahj'], [9233, oldFile, 'قديم.l0']]) {
    const b = await boot(port, [f]);
    check(`launch with a file argument opens it (${name})`, await waitFor(b.ev, `document.getElementById('fname').textContent === ${JSON.stringify(name)}`), await b.ev(`document.getElementById('fname').textContent`));
    b.child.kill(); killTree('wv2-dialog' + port);
  }
} catch (e) { console.log('ERROR', e.stack || e); bad++; }
finally { killTree('wv2-dialog'); rmSync(work, { recursive: true, force: true }); console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED'); process.exit(bad ? 1 : 0); }
