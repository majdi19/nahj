// نسخة واحدة من مِداد: نقر مزدوج على ملف .nahj والمحرر مفتوح لازم يفتحه بالنافذة الموجودة، لا نافذة ثانية.
//   node scripts/single-instance-e2e.mjs <midad.exe>
// الـexe لازم يكون مبنيًا بمعرّف تجريبي (tauri build --config {"identifier":"app.noon.editor.test"}) حتى ما يتحدّث مع مِداد المثبّت عند المستخدم.
// بنشغّل التطبيق فعلًا خمس مرات: الأولى بملف، والباقي «نسخ ثانية» (ملف جديد، مسار نسبي، نفس الملف، ملف مش نهج).
// ملف تعريف WebView2 مؤقت لنا؛ القتل بـPID العمليات اللي شغّلناها بس.
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';
import { connect } from './cdp.mjs';

const exe = process.argv[2] && resolve(process.argv[2]);
if (!exe) { console.error('usage: node scripts/single-instance-e2e.mjs <midad.exe>'); process.exit(2); }
const PORT = +(process.env.NAHJ_SI_PORT || 9293);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0, passed = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${!ok && info ? '  ' + info : ''}`); if (ok) passed++; else bad++; };

const root = mkdtempSync(join(tmpdir(), 'nahj-si-'));
const udf = join(root, 'wv2');
const work = join(root, 'work'); mkdirSync(join(work, 'sub'), { recursive: true });
const fileA = join(work, 'ألف.nahj'), fileB = join(work, 'باء.nahj'), fileC = join(work, 'sub', 'جيم.nahj'), notes = join(work, 'ملاحظات.txt');
writeFileSync(fileA, 'اطبع "ألف"\n'); writeFileSync(fileB, 'اطبع "باء"\n'); writeFileSync(fileC, 'اطبع "جيم"\n'); writeFileSync(notes, 'ليس ملف نهج\n');
const env = { ...process.env, WEBVIEW2_USER_DATA_FOLDER: udf, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` };

const PS = '[Console]::OutputEncoding=[Text.Encoding]::UTF8; ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath,CommandLine)';
const allProcs = () => JSON.parse(spawnSync('powershell', ['-NoProfile', '-Command', PS], { windowsHide: true, encoding: 'utf8', maxBuffer: 64 << 20, timeout: 60000 }).stdout);
/** كم عملية midad (بمسار الـexe هاد بالذات) شغّالة الآن */
const appCount = () => allProcs().filter((p) => p.ExecutablePath && resolve(p.ExecutablePath).toLowerCase() === exe.toLowerCase()).length;
/** نسخة ثانية: تشغيل فعلي، ننتظر خروجها (لازم تخرج وحدها) ونرجّع رمز الخروج */
const secondInstance = (args, cwd) => new Promise((res) => {
  const t0 = Date.now(), p = spawn(exe, args, { cwd, stdio: 'ignore', env });
  const timer = setTimeout(() => { try { process.kill(p.pid, 'SIGKILL'); } catch { /* مات */ } res({ code: 'timeout', ms: Date.now() - t0 }); }, 20000);
  p.on('exit', (code) => { clearTimeout(timer); res({ code, ms: Date.now() - t0 }); });
});
const cleanup = (rootPid) => {
  const tag = basename(udf), all = allProcs(), set = new Set([rootPid]);
  for (const p of all) if (p.Name === 'msedgewebview2.exe' && (p.CommandLine || '').includes(tag)) set.add(p.ProcessId);
  for (let grew = true; grew;) { grew = false; for (const p of all) if (!set.has(p.ProcessId) && set.has(p.ParentProcessId)) { set.add(p.ProcessId); grew = true; } }
  for (const id of set) { try { process.kill(id, 'SIGKILL'); } catch { /* مات */ } }
};

const first = spawn(exe, [fileA], { cwd: work, stdio: 'ignore', env });
let c;
try {
  c = await connect(PORT);
  const ev = c.evaluate;
  for (let i = 0; i < 120 && !(await ev('!!window.__lang').catch(() => false)); i++) await sleep(250);
  const tabsInfo = () => ev(`({ n: __app.tabs.list().length, paths: __app.tabs.list().map((t) => t.handle?.path || null), active: __app.tabs.active?.handle?.path || null })`);
  const waitFor = async (pred, ms = 15000) => { for (let t = 0; t < ms / 200; t++) { const i = await tabsInfo(); if (pred(i)) return i; await sleep(200); } return tabsInfo(); };
  const same = (a, b) => a && b && a.replace(/\//g, '\\').toLowerCase() === b.replace(/\//g, '\\').toLowerCase();

  const i0 = await waitFor((i) => i.paths.some((p) => same(p, fileA)));
  check('first launch opens the file given on the command line', i0.paths.some((p) => same(p, fileA)), JSON.stringify(i0));
  check('exactly one Midad process before the second launch', appCount() === 1, 'count ' + appCount());

  // 1) ملف جديد من نسخة ثانية
  const r1 = await secondInstance([fileB], work);
  check('second instance exits by itself (no second window)', r1.code === 0, JSON.stringify(r1));
  const i1 = await waitFor((i) => i.paths.some((p) => same(p, fileB)));
  check('the second file opens in the existing window as a tab', i1.paths.some((p) => same(p, fileB)) && i1.n === i0.n + 1, JSON.stringify(i1));
  check('the new file is the active tab', same(i1.active, fileB), JSON.stringify(i1));
  check('still exactly one Midad process', appCount() === 1, 'count ' + appCount());

  // 2) مسار نسبي: يُحلّ على مجلد عمل النسخة الثانية
  const r2 = await secondInstance([join('sub', 'جيم.nahj')], work);
  check('relative path from the second instance exits cleanly', r2.code === 0, JSON.stringify(r2));
  const i2 = await waitFor((i) => i.paths.some((p) => same(p, fileC)));
  check('relative path is resolved against the second instance working directory', i2.paths.some((p) => same(p, fileC)) && i2.n === i1.n + 1, JSON.stringify(i2));

  // 3) نفس الملف مرة ثانية: يُفعَّل تبويبه ولا يتكرر
  await ev(`__app.tabs.activate(__app.tabs.list().find((t) => t.handle?.path === ${JSON.stringify(fileB)}))`); // نبعد التفعيل عن ألف
  const r3 = await secondInstance([fileA], work);
  check('same file again: second instance exits cleanly', r3.code === 0, JSON.stringify(r3));
  const i3 = await waitFor((i) => same(i.active, fileA));
  check('same file again: its existing tab is activated, no duplicate', same(i3.active, fileA) && i3.n === i2.n, JSON.stringify(i3));

  // 4) ملف مش نهج: لا تبويب جديد ولا انهيار
  const r4 = await secondInstance([notes], work);
  await sleep(1500);
  const i4 = await tabsInfo();
  check('non-Nahj file: second instance exits, nothing opens', r4.code === 0 && i4.n === i3.n && !i4.paths.some((p) => same(p, notes)), JSON.stringify({ r4, i4 }));

  // 5) بدون وسطاء: ما بيفتح نافذة ثانية
  const r5 = await secondInstance([], work);
  check('launch with no arguments also forwards to the existing window', r5.code === 0 && appCount() === 1, JSON.stringify(r5) + ' count ' + appCount());
  check('the original window is still alive and responsive', (await ev('1 + 1')) === 2);
} catch (e) {
  check('single-instance run did not throw', false, String(e && e.stack || e));
} finally {
  try { c?.close?.(); } catch { /* مسكّر */ }
  cleanup(first.pid);
  await sleep(500);
  try { rmSync(root, { recursive: true, force: true }); } catch { /* ملف تعريف لسا مقفول */ }
}
console.log(`\n${passed} passed, ${bad} failed`);
process.exit(bad ? 1 : 0);
