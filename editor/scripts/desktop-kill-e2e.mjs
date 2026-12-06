// استرجاع الشغل بعد قتل قاسي لتطبيق سطح المكتب المبني (WebView2). تكملة لـ loss-e2e (اللي بيفحص نفس الإشي بكروم).
//   node scripts/desktop-kill-e2e.mjs <midad.exe>
// متغيّرات: REPS (3) · PORT (9291) · ONLY (idle,typing,mirror,early,fresh)
// ملف تعريف WebView2 مؤقت لكل تكرار، والفحص بيوقف إذا التطبيق ما استعمله. القتل بـPID لعمليات هاد التشغيل بس:
// عملية تخزين WebView2 أول، بعدها المتصفح، بعدها الباقي (حتى ما تلحق وحدة تكتب على القرص بعد موت الثانية).
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { connect } from './cdp.mjs';

const exe = process.argv[2];
if (!exe) { console.error('usage: node scripts/desktop-kill-e2e.mjs <midad.exe>'); process.exit(2); }
const REPS = +(process.env.REPS || 3);
const PORT = +(process.env.PORT || 9291);
const ONLY = (process.env.ONLY || 'idle,typing,mirror,early,fresh').split(',');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const J = JSON.stringify;
const T0 = Date.now();
let bad = 0, passed = 0, inconclusive = 0;
const stampT = () => ((Date.now() - T0) / 1000).toFixed(0) + 's';
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${stampT()} ${name}${!ok && info ? '  ' + info : ''}`); if (ok) passed++; else bad++; };
const note = (s) => console.log('     ' + s);

const PS = '[Console]::OutputEncoding=[Text.Encoding]::UTF8; ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,CommandLine)';
function allProcs() {
  const r = spawnSync('powershell', ['-NoProfile', '-Command', PS], { windowsHide: true, encoding: 'utf8', maxBuffer: 64 << 20, timeout: 60000 });
  return JSON.parse(r.stdout);
}
/** أحفاد rootPid + عمليات WebView2 اللي سطر أمرها فيه ملف تعريفنا المؤقت */
function ours(rootPid, tag) {
  const all = allProcs();
  const set = new Set(rootPid ? [rootPid] : []);
  const tagged = (p) => p.Name === 'msedgewebview2.exe' && (p.CommandLine || '').includes(tag);
  for (const p of all) if (tagged(p)) set.add(p.ProcessId);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of all) if (!set.has(p.ProcessId) && set.has(p.ParentProcessId)) { set.add(p.ProcessId); grew = true; }
  }
  return all.filter((p) => set.has(p.ProcessId));
}
const rank = (p, root) => {
  const c = p.CommandLine || '';
  if (c.includes('storage.mojom.StorageService')) return 0;
  if (p.Name === 'msedgewebview2.exe' && !c.includes('--type=')) return 1;
  if (p.ProcessId === root) return 3;
  return 2;
};
const killPid = (id) => { try { process.kill(id, 'SIGKILL'); } catch { /* مات */ } };
const portUp = () => fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).catch(() => null);

const profiles = [];
const newProfile = () => { const d = mkdtempSync(join(tmpdir(), 'nahj-dkill-')); profiles.push(d); return d; };

function spawnApp(udf) {
  return spawn(exe, [], { cwd: dirname(exe), stdio: 'ignore', env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: udf, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` } });
}
/** بعد القتل: ما بيضل ولا عملية على هالملف، والمنفذ بيفضى */
async function gone(udf) {
  const tag = basename(udf);
  let left = [];
  for (let i = 0; i < 8; i++) {
    left = ours(0, tag);
    if (!left.length && !(await portUp())) return;
    for (const p of left) killPid(p.ProcessId);
    await sleep(500);
  }
  throw new Error('processes of our profile are still alive: ' + left.map((p) => p.ProcessId).join(' '));
}

async function launch(udf) {
  if (await portUp()) throw new Error(`port ${PORT} is busy`);
  const child = spawnApp(udf);
  const S = { udf, child };
  try {
    let page = false;
    for (let i = 0; i < 1500 && !page; i++) { page = (await portUp())?.some((t) => t.type === 'page' && !t.url.startsWith('about:')); if (!page) await sleep(20); }
    if (!page) throw new Error('no page target');
    const c = await connect(PORT);
    S.c = c; S.ev = c.evaluate;
    let ready = false;
    for (let i = 0; i < 600 && !ready; i++) { ready = await c.evaluate('window.__lang === true && !!window.__app && !!window.__editor').catch(() => false); if (!ready) await sleep(25); }
    if (!ready) throw new Error('app not ready');
    await sleep(300);
    await c.evaluate('window.__app.cons.stop(), 0');
    S.procs = ours(child.pid, basename(udf));
    // أمان: لازم عملية WebView2 تكون على ملفنا المؤقت، مش على ملف المستخدم
    if (!S.procs.some((p) => p.Name === 'msedgewebview2.exe' && (p.CommandLine || '').includes(basename(udf)))) throw new Error('the app is not using the temporary profile');
  } catch (e) { for (const p of ours(child.pid, basename(udf))) killPid(p.ProcessId); throw e; }
  return S;
}
/** قتل قاسي: القائمة جاهزة من قبل، فالقتل نفسه خلال مللي ثواني. بيرجّع لحظة القتل */
async function hardKill(S) {
  const list = [...S.procs].sort((a, b) => rank(a, S.child.pid) - rank(b, S.child.pid));
  const at = Date.now();
  for (const p of list) killPid(p.ProcessId);
  try { S.c.close(); } catch { /* انقطع */ }
  await gone(S.udf);
  return at;
}
/** تشغيل وقتل بعد ms من إنشاء العملية (قبل الجاهزية أو حواليها): شجرة العملية بـPID */
async function launchAndKillAt(udf, ms) {
  if (await portUp()) throw new Error(`port ${PORT} is busy`);
  const child = spawnApp(udf);
  await sleep(ms);
  spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore', timeout: 30000 });
  await gone(udf);
}

const texts = (S) => S.ev('window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))');
const doc = (S) => S.ev('window.__editor.state.doc.toString()');
const setDoc = (S, t) => S.ev(`window.__editor.dispatch({ changes: { from: 0, to: window.__editor.state.doc.length, insert: ${J(t)} } }), 0`);
const type = async (S, t) => { await S.ev('window.__editor.focus(), 0'); await S.c.send('Input.insertText', { text: t }); };
const mirrorRec = (S, k) => S.ev(`new Promise((res) => { const q = indexedDB.open('nahj', 1); q.onerror = () => res(null); q.onsuccess = () => { const db = q.result; const r = db.transaction('m').objectStore('m').get(${J(k)}); r.onsuccess = () => { db.close(); res(r.result ?? null); }; r.onerror = () => { db.close(); res(null); }; }; })`);

/** تبويبين بنص ما انحفظ بملف، ومهلة للنسخة */
async function writeWork(S, mark) {
  await setDoc(S, `اطبع "${mark} الأول"\n`);
  await type(S, 'اطبع "مكتوب باللوحة"\n');
  await S.ev(`document.getElementById('tab-new').click(), 0`);
  await sleep(150);
  await setDoc(S, `اطبع "${mark} الثاني"\n`);
}

/** شرط الجولة، مش فشل: إذا كروم ما لحق يكتب localStorage بالـ8 ثواني، اللي على القرص أقدم كمان، والجولة ما أثبتت الحالة المفروضة */
async function staleOnDisk(S, name, canary) {
  const ok = (await S.ev(`localStorage.getItem('nahj.canary')`)) === canary;
  if (ok) check(`${name}: the stale localStorage really was on disk (canary survived the kill)`, true);
  else { inconclusive++; console.log(`SKIP ${stampT()} ${name}: the forced stale copy had not reached disk before the kill (not proven in this round)`); }
}

/** يرجّع localStorage لنسخة أقدم (متل متصفح انقتل قبل ما يكتب آخر دفعة) ويشيل المسودة: الأحدث بس بـIndexedDB */
async function makeStale(S, rep) {
  await setDoc(S, `اطبع "قديم ${rep}"\n`);
  await sleep(1500);
  const old = await S.ev(`({ tabs: localStorage.getItem('nahj.tabs'), at: localStorage.getItem('nahj.at.tabs') })`);
  await sleep(50);
  await setDoc(S, `اطبع "جديد ${rep}"\n`);
  await sleep(2000);
  const want = await texts(S);
  const rec = await mirrorRec(S, 'tabs');
  check(`mirror ${rep}: the IndexedDB copy holds the newest text before the kill`, !!rec && rec.v.includes(`جديد ${rep}`) && rec.at > +old.at);
  const canary = 'c' + Date.now();
  await S.ev(`localStorage.setItem('nahj.tabs', ${J(old.tabs)}), localStorage.setItem('nahj.at.tabs', ${J(old.at)}), localStorage.removeItem('nahj.draft'), sessionStorage.clear(), localStorage.setItem('nahj.canary', ${J(canary)}), 0`);
  await sleep(8000); // كروم بيكتب localStorage على دفعات
  check(`mirror ${rep}: localStorage is still the stale copy at kill time`, await S.ev(`localStorage.getItem('nahj.tabs') === ${J(old.tabs)} && localStorage.getItem('nahj.draft') === null`));
  return { want, canary };
}
async function expectRecovered(S, name, want) {
  const got = await texts(S);
  check(name, J(got) === J(want), `want ${J(want)} got ${J(got)}`);
}

async function rep(n) {
  console.log(`── rep ${n} ──`);
  const udf = newProfile();
  let S = await launch(udf); // أول فتحة بملف جديد: الفتح المبكر هو اللي بينشئ المخزن
  try {
    if (ONLY.includes('idle')) {
      await writeWork(S, `ثبات ${n}`);
      await sleep(8000);
      const want = await texts(S);
      const rec = await mirrorRec(S, 'tabs');
      check(`idle ${n}: first launch of a fresh profile writes the IndexedDB mirror`, !!rec && rec.v.includes(`ثبات ${n} الثاني`));
      await hardKill(S); S = await launch(udf);
      await expectRecovered(S, `idle ${n}: killed 8 s after the last keystroke, every tab comes back`, want);
    }
    if (ONLY.includes('typing')) {
      for (const idle of [0, 1000, 3000]) {
        await setDoc(S, ''); await sleep(1500);
        await S.ev('window.__editor.focus(), 0');
        const s0 = Date.now(), stamps = [];
        while (Date.now() - s0 < 5000) { await S.c.send('Input.insertText', { text: 'ب' }); stamps.push(Date.now()); await sleep(100); }
        await sleep(idle);
        const killedAt = await hardKill(S); S = await launch(udf);
        const got = (await doc(S)).replace(/[^ب]/g, '').length;
        const lost = got >= stamps.length ? 0 : killedAt - stamps[got];
        check(`typing ${n}: killed ${idle} ms after typing, nothing older than the autosave delay is lost`, got > 0 && lost <= (idle ? 0 : 1200), `typed ${stamps.length}, recovered ${got}, lost the last ${lost} ms`);
        note(`typed ${stamps.length}, recovered ${got}, lost the last ${lost} ms`);
      }
    }
    if (ONLY.includes('mirror')) {
      const { want, canary } = await makeStale(S, `${n}أ`);
      await hardKill(S); S = await launch(udf);
      await staleOnDisk(S, `mirror ${n}أ`, canary);
      await expectRecovered(S, `mirror ${n}أ: stale localStorage and no draft, text recovered from IndexedDB`, want);
    }
    if (ONLY.includes('early')) {
      // نسخة قديمة على القرص، وقتل متكرر بنص الإقلاع (الفتح المبكر والاسترجاع شغّالين)، بعدها فتحة عادية
      const { want, canary } = await makeStale(S, `${n}ب`);
      await hardKill(S);
      const delays = [150, 300, 400, 500, 600, 700, 850].map((d) => d + (n - 1) * 30);
      for (const d of delays) await launchAndKillAt(udf, d);
      note(`killed during startup at ${delays.join(', ')} ms after spawn`);
      S = await launch(udf);
      await staleOnDisk(S, `early ${n}`, canary);
      await expectRecovered(S, `early ${n}: after 7 kills during startup the newest text is still recovered`, want);
      // قتل فورًا أول ما تصير الواجهة جاهزة (بدون ولا ضغطة)
      for (let i = 0; i < 2; i++) { await hardKill(S); S = await launch(udf); }
      await expectRecovered(S, `early ${n}: killed twice right at ready, nothing changes`, want);
    }
  } finally { await hardKill(S).catch((e) => note(String(e))); }

  if (ONLY.includes('fresh')) {
    // ملف تعريف جديد، قتل أثناء إنشاء قاعدة البيانات، بعدها لازم النسخة تشتغل متل العادة
    const u2 = newProfile();
    const d = 250 + n * 150;
    await launchAndKillAt(u2, d);
    await launchAndKillAt(u2, d + 200);
    let F = await launch(u2);
    try {
      await writeWork(F, `جديد-الملف ${n}`);
      await sleep(8000);
      const want = await texts(F);
      const rec = await mirrorRec(F, 'tabs');
      check(`fresh ${n}: profile killed during its first start (${d}, ${d + 200} ms) still gets a working mirror`, !!rec && rec.v.includes(`جديد-الملف ${n} الثاني`));
      await hardKill(F); F = await launch(u2);
      await expectRecovered(F, `fresh ${n}: and its work survives a kill`, want);
    } finally { await hardKill(F).catch((e) => note(String(e))); }
  }
}

try {
  for (let n = 1; n <= REPS; n++) {
    try { await rep(n); } catch (e) { check(`rep ${n} crashed`, false, String(e.stack || e).slice(0, 600)); }
  }
} finally {
  await sleep(1000);
  for (const d of profiles) { try { rmSync(d, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch { note('could not delete ' + d); } }
}
console.log(`\n${passed} PASS, ${bad} FAIL, ${inconclusive} SKIP`);
process.exit(bad ? 1 : 0);
