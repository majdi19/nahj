// «هل ممكن يضيع شغل المستخدم؟»: محاولات متعمّدة لتضييعه (قتل المتصفح، تحديث، تخزين مليان أو مسكّر، نافذتين،
// إغلاق الألسنة، سجل محفوظ خربان، الدروس). كل فحص هون لازم يضل ناجح: أي فشل = شغل ممكن يضيع.
// تشغيل: node scripts/loss-e2e.mjs [--only=kill,reload,quota,windows,close,open,split,lessons,blocked,corrupt]
// المنافذ حرّة. متصفح واحد بكل لحظة، بملف تعريف مؤقت، أولوية منخفضة.
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import os from 'node:os';
import { join } from 'node:path';
import { CHROME, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const only = (process.argv.find((a) => a.startsWith('--only='))?.slice(7) || 'kill,reload,quota,windows,close,open,split,lessons,blocked,corrupt').split(',');

let bad = 0;
const T0 = Date.now();
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${((Date.now() - T0) / 1000).toFixed(0)}s ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const note = (s) => console.log('     ' + s);

// ───── سيرفرنا (منفذ حرّ، ونتأكد إنه بيقدّم dist تبعنا) ─────
const busy = async (p) => { try { await fetch(`http://127.0.0.1:${p}/`); return true; } catch { return false; } };
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const ORIGIN = `http://127.0.0.1:${PORT}`;
const served = await (await fetch(ORIGIN + '/main.js')).text();
if (served !== readFileSync(new URL('../dist/main.js', import.meta.url), 'utf8') || server.exitCode !== null) { console.log('FAIL the server on the port is not ours'); server.kill(); process.exit(1); }

// ───── المتصفح: ملف تعريف بيضل بين التشغيلات (لفحص القتل) ─────
function killProfile(dir) {
  const tag = dir.split(/[\\/]/).pop();
  spawnSync('powershell', ['-NoProfile', '-Command', `Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object { $_.CommandLine -like '*${tag}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`], { windowsHide: true, stdio: 'ignore', timeout: 30000 });
}
let CDP = 0; // منفذ متصفحنا الحالي: كروم بيختاره وبيكتبه بمجلد التعريف
async function launch(dir) {
  rmSync(join(dir, 'DevToolsActivePort'), { force: true }); // المجلد بيضل بعد القتل: ما بنقرأ منفذ المتصفح اللي قبل
  const p = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + dir, '--no-first-run', '--no-default-browser-check', '--window-size=1280,800', '--remote-allow-origins=*', 'about:blank'], { windowsHide: true, stdio: 'ignore' });
  try { os.setPriority(p.pid, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch { /* نكمّل */ }
  let ready = false;
  for (let i = 0; i < 80 && !ready; i++) { await sleep(250); try { CDP = parseInt(readFileSync(join(dir, 'DevToolsActivePort'), 'utf8'), 10); ready = (await (await fetch(`http://127.0.0.1:${CDP}/json`)).json()).some((t) => t.type === 'page'); } catch { /* لسا */ } }
  if (!ready) throw new Error('chrome did not start');
  return p;
}
async function attach(target) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0; const pending = new Map();
  const pg = { id: target.id, dialogs: [], closed: false };
  ws.onclose = () => { pg.closed = true; for (const { rej } of pending.values()) rej(new Error('closed')); pending.clear(); };
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.method === 'Page.javascriptDialogOpening') { pg.dialogs.push(d.params.type); if (d.params.type === 'beforeunload') pg.send('Page.handleJavaScriptDialog', { accept: true }).catch(() => {}); }
    if (d.id && pending.has(d.id)) { const { res, rej } = pending.get(d.id); pending.delete(d.id); d.error ? rej(new Error(JSON.stringify(d.error))) : res(d.result); }
  };
  pg.send = (method, params = {}) => new Promise((res, rej) => { if (pg.closed) return rej(new Error('closed')); const i = ++id; pending.set(i, { res, rej }); ws.send(JSON.stringify({ id: i, method, params })); });
  pg.ev = async (expr) => {
    const r = await pg.send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || JSON.stringify(r.exceptionDetails));
    return r.result.value;
  };
  pg.ready = async () => { for (let i = 0; i < 100; i++) { await sleep(100); if (await pg.ev(`!!window.__lang`).catch(() => false)) break; } await sleep(250); await pg.ev(`window.__app.cons.stop()`).catch(() => {}); };
  pg.go = async (q = '') => { await pg.send('Page.navigate', { url: `${ORIGIN}/${q}${q.includes('?') ? '&' : '?'}t=${Date.now()}` }); await sleep(100); await pg.ready(); };
  /** تفعيل مستخدم حقيقي (بدونه كروم ما بيعرض «مغادرة الصفحة؟») */
  pg.gesture = async () => { for (const type of ['mousePressed', 'mouseReleased']) await pg.send('Input.dispatchMouseEvent', { type, x: 2, y: 2, button: 'left', clickCount: 1 }); };
  pg.key = async (combo) => {
    const parts = combo.split('+'), k = parts.pop(), mods = parts.reduce((m, p) => m | { Ctrl: 2, Shift: 8, Alt: 1 }[p], 0);
    const vk = { Enter: 13, Escape: 27, Delete: 46 }[k] ?? k.toUpperCase().charCodeAt(0), code = k.length === 1 ? 'Key' + k.toUpperCase() : k;
    await pg.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k.length === 1 ? k.toLowerCase() : k, code, windowsVirtualKeyCode: vk, modifiers: mods });
    await pg.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk, modifiers: mods });
    await sleep(120);
  };
  await pg.send('Page.enable'); await pg.send('Runtime.enable');
  await pg.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  return pg;
}
const targets = async () => (await (await fetch(`http://127.0.0.1:${CDP}/json`)).json()).filter((t) => t.type === 'page');
const firstPage = async () => attach((await targets())[0]);
async function newPage() { const t = await (await fetch(`http://127.0.0.1:${CDP}/json/new?about:blank`, { method: 'PUT' })).json(); return attach(t); }
async function closePage(pg) { pg.send('Page.close').catch(() => {}); for (let i = 0; i < 60; i++) { await sleep(100); if (!(await targets()).some((t) => t.id === pg.id)) return; } throw new Error('page did not close'); }

const dirs = [];
const newProfile = () => { const d = mkdtempSync(join(tmpdir(), 'nahj-loss-')); dirs.push(d); return d; };
async function stop(dir, proc) { try { proc.kill(); } catch { /* مات */ } await sleep(300); killProfile(dir); await sleep(500); }

/** متصفح جديد نظيف لكل قسم */
async function section(name, fn) {
  if (!only.includes(name)) return;
  console.log('── ' + name + ' ──');
  // السيرفر مات (حدا ثاني قتله)؟ النتيجة بعدها بلا معنى: نوقف التشغيل كله
  if (server.exitCode !== null || !(await busy(PORT))) { console.log('FAIL server died: discard this run'); process.exit(2); }
  const dir = newProfile();
  let proc = await launch(dir);
  const S = { dir, get proc() { return proc; }, relaunch: async () => { await stop(dir, proc); proc = await launch(dir); return firstPage(); } };
  try { await fn(await firstPage(), S); }
  catch (e) { check(`section ${name} crashed`, false, String(e.stack || e).slice(0, 500)); }
  finally { await stop(dir, proc); }
}

// ───── أدوات داخل الصفحة ─────
const J = JSON.stringify;
const setDoc = (p, t) => p.ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${J(t)} } })`);
const append = (p, t) => p.ev(`__editor.dispatch({ changes: { from: __editor.state.doc.length, insert: ${J(t)} } })`);
const doc = (p) => p.ev(`__editor.state.doc.toString()`);
const texts = (p) => p.ev(`window.__app.tabs.list().map((t) => window.__app.tabs.textOf(t))`);
const count = (p) => p.ev(`window.__app.tabs.list().length`);
const backups = (p) => p.ev(`JSON.parse(localStorage.getItem('nahj.backups') || '[]').map((b) => b.text)`);
/** كل مكان ممكن المستخدم يرجّع منه نص بعد تسكير المتصفح: ألسنة localStorage، النسخ السابقة، المسودة */
const kept = (p) => p.ev(`(() => { const g = (k) => { try { return JSON.parse(localStorage.getItem('nahj.' + k)); } catch { return null; } }; return [...(g('tabs')?.tabs || []).map((t) => t.text), ...(g('backups') || []).map((b) => b.text), g('draft')?.text]; })()`);
const newTab = async (p, text) => { await p.ev(`document.getElementById('tab-new').click()`); await sleep(80); if (text != null) await setDoc(p, text); };
const clickChoice = async (p, c) => { await p.ev(`[...document.querySelectorAll('.dlg [data-choice=${c}]')].at(-1)?.click()`); await sleep(200); };
const dialogs = (p) => p.ev(`document.querySelectorAll('.dlg').length`);
/** تحذير ظاهر فعلًا على الشاشة (مش مخفي) فيه كلام عن الحفظ التلقائي */
const warned = (p) => p.ev(`[...document.querySelectorAll('body *')].some((e) => { if (e.children.length > 2 || !/الحفظ التلقائي/.test(e.textContent)) return false; const r = e.getBoundingClientRect(); return r.width > 40 && r.height > 8 && r.bottom > 0 && r.top < innerHeight && getComputedStyle(e).visibility !== 'hidden' && !e.closest('[hidden]'); })`);
/** يعبّي localStorage (أو sessionStorage) لحد ما ما يضل ولا حرف */
const fill = (p, which = 'localStorage') => p.ev(`(() => { const s = ${which}; let n = 0; for (let size = 1 << 22; size >= 1; size >>= 1) { for (let i = 0; i < 40; i++) { try { s.setItem('zz.fill' + (n++), 'x'.repeat(size)); } catch { break; } } } return n; })()`);

// ═════ (أ) قتل المتصفح ═════
await section('kill', async (p, S) => {
  await p.go('?first'); await setDoc(p, '');
  // كتابة متواصلة بلا توقف: حرف كل 100 م.ث لمدة 6 ثواني
  await p.ev(`__editor.focus()`);
  const t0 = Date.now(); let typed = 0;
  while (Date.now() - t0 < 6000) { await p.send('Input.insertText', { text: 'ا' }); typed++; await sleep(100); }
  const per = (Date.now() - t0) / typed;
  const inStore = await p.ev(`(JSON.parse(localStorage.getItem('nahj.tabs') || 'null')?.tabs[0].text || '').length`);
  const behind = Math.round((typed - inStore) * per);
  note(`continuous typing: typed ${typed}, in storage ${inStore}, editor lag ${behind} ms`);
  check('continuous typing without a pause is still autosaved (never more than ~1.2 s behind)', behind <= 1200, `${behind} ms behind`);
  // قتل فجائي بعد توقف 8 ثواني: كل شي لازم يرجع
  await newTab(p, 'اطبع "تبويب ثاني ما انحفظ"');
  await sleep(8000);
  const before = await texts(p);
  p = await S.relaunch(); await p.go('');
  const after = await texts(p);
  check('killed 8 s after the last keystroke, same profile: every tab and its text come back', J(after) === J(before), `${J(before.map((x) => x.length))} → ${J(after.map((x) => x.length))}`);
  // قتل أثناء الكتابة: قديش بيضيع؟
  for (const idle of [0, 1000, 3000]) {
    await p.go('?first'); await setDoc(p, ''); await sleep(7000);
    await p.ev(`__editor.focus()`);
    const s0 = Date.now(); const stamps = [];
    while (Date.now() - s0 < 7000) { await p.send('Input.insertText', { text: 'ب' }); stamps.push(Date.now()); await sleep(100); }
    await sleep(idle);
    const killedAt = Date.now();
    S.proc.kill();
    p = await S.relaunch(); await p.go('');
    const got = (await doc(p)).replace(/[^ب]/g, '').length;
    const lost = got >= stamps.length ? 0 : killedAt - stamps[got];
    check(`killed ${idle} ms after typing: nothing older than the autosave delay is lost`, lost <= (idle ? 0 : 1200), `typed ${stamps.length}, recovered ${got}, lost the last ${lost} ms`);
    note(`kill ${idle} ms after typing: typed ${stamps.length}, recovered ${got}, lost the last ${lost} ms`);
  }
});

// ═════ (ب) تحديث ومغادرة أثناء الكتابة ═════
await section('reload', async (p) => {
  await p.go('?first');
  await setDoc(p, 'اطبع "الأول"'); await newTab(p, 'اطبع "بلا عنوان ١"'); await newTab(p, 'اطبع "بلا عنوان ٢"');
  await p.gesture();
  await p.ev(`__editor.focus()`); await p.send('Input.insertText', { text: ' آخر حرف' });
  const before = await texts(p);
  p.dialogs.length = 0;
  await p.go('');
  check('leaving with unsaved tabs raises the browser’s «leave page?» prompt', p.dialogs.includes('beforeunload'), J(p.dialogs));
  check('reload mid-typing: every tab, including unsaved untitled ones, comes back whole', J(await texts(p)) === J(before), J(await texts(p)));
  await append(p, ' وزيادة'); const b2 = await texts(p);
  await p.send('Page.navigate', { url: 'about:blank' }); await sleep(500);
  await p.go('');
  check('navigate away mid-typing and come back: nothing is lost', J(await texts(p)) === J(b2), J(await texts(p)));
  await p.ev(`sessionStorage.clear()`); await append(p, ' ثالثة'); const b3 = await texts(p);
  const q = await newPage();
  await append(p, '!'); b3[2] += '!';
  await closePage(p);
  await q.go('');
  check('closing the window mid-typing and opening a new one: nothing is lost', J(await texts(q)) === J(b3), J(await texts(q)));
});

// ═════ (ج) التخزين مليان ═════
await section('quota', async (p, S) => {
  await p.go('?first');
  await setDoc(p, 'اطبع "محفوظ من قبل"'); await newTab(p, 'اطبع "ثاني محفوظ"');
  await p.ev(`localStorage.setItem('nahj.backups', JSON.stringify([{ text: 'نسخة قديمة', name: 'ق.nahj', at: 1 }]))`);
  await sleep(500);
  await fill(p);
  await append(p, ' ' + 'ز'.repeat(3000)); await sleep(600);
  const mine = await texts(p);
  check('storage full: a visible warning appears', await warned(p));
  check('storage full: what was already saved is still there', (await kept(p)).includes('اطبع "محفوظ من قبل"') && (await backups(p)).includes('نسخة قديمة'), J(await backups(p)));
  await p.ev(`window.__app.runProgram()`); await sleep(600);
  check('storage full: the warning survives running the program', await warned(p));
  await p.ev(`window.__app.layout.zen.set(true)`); await sleep(150);
  check('storage full: the warning is visible in focus mode too', await warned(p));
  await p.ev(`window.__app.layout.zen.set(false)`);
  await p.gesture(); p.dialogs.length = 0;
  await p.go('');
  check('storage full + reload: the browser asks before leaving', p.dialogs.includes('beforeunload'), J(p.dialogs));
  check('storage full + reload (same window): everything typed is still there', J(await texts(p)) === J(mine), J((await texts(p)).map((x) => x.length)) + ' vs ' + J(mine.map((x) => x.length)));
  // sessionStorage مليان كمان: ما بنرجّع نسخة أقدم من اللي بـlocalStorage
  await p.ev(`localStorage.clear(); sessionStorage.clear()`); await p.go('?first');
  await setDoc(p, 'اطبع 1'); await sleep(500);
  await fill(p, 'sessionStorage');
  await append(p, '\n' + 'س'.repeat(2000)); await sleep(600);
  const m2 = await texts(p);
  await p.go('');
  check('only session storage full + reload: the newer text from local storage wins over the stale copy', J(await texts(p)) === J(m2), J((await texts(p)).map((x) => x.length)));
  // المساحة بتكفي للمسودة وما بتكفي لسجل الألسنة: الأحدث لازم يرجع
  await p.ev(`localStorage.clear(); sessionStorage.clear()`); await p.go('?first');
  await setDoc(p, 'اطبع 2'); await newTab(p, 'ص'.repeat(100)); await sleep(500);
  await p.ev(`localStorage.setItem('zz.margin', 'x'.repeat(1500))`);
  await fill(p);
  await p.ev(`localStorage.removeItem('zz.margin')`);
  await append(p, 'ض'.repeat(1000)); await sleep(600);
  const m3 = await texts(p);
  await p.ev(`sessionStorage.clear()`);
  await p.ev(`sessionStorage.setItem = () => { throw new Error('gone'); }; Storage.prototype.setItem = () => { throw new Error('closed'); }`);
  await p.go('');
  check('almost full (room for one record only) + close: the latest saved text is the one restored', (await doc(p)) === m3[1], `${(await doc(p)).length} vs ${m3[1].length}`);
  // ألسنة النسخ السابقة ما بتنمسح لتفسح مكانًا لنسخة منقذة
  await p.ev(`localStorage.clear(); sessionStorage.clear()`); await p.go('?first');
  await p.ev(`localStorage.setItem('nahj.backups', JSON.stringify([{ text: 'منقذ ' + 'م'.repeat(500), name: 'م.nahj', at: 1, keep: true }]))`);
  await setDoc(p, 'ط'.repeat(300)); await sleep(500);
  await fill(p);
  await p.ev(`(window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(200); await clickChoice(p, 'discard');
  check('storage full: discarding a tab never pushes a rescued copy out of the list', (await backups(p)).some((t) => t.startsWith('منقذ')), J((await backups(p)).map((t) => t.slice(0, 8))));
});

await section('quota', async (p) => {
  // سجل نافذة تانية (مسكّرة) أكبر من سجلنا، والتخزين مليان: ما فيه مكان للنسخة، فما بنكتب فوقه
  await p.go('?first'); await sleep(500);
  const big = 'ك'.repeat(3000);
  await p.ev(`localStorage.setItem('nahj.tabs', ${J(J({ v: 1, owner: 'other', active: 'a', at: 1, tabs: [{ id: 'a', name: 'غيري.nahj', text: big, dirty: true }] }))})`);
  await fill(p);
  await setDoc(p, 'اطبع 1'); await sleep(600);
  check('storage full: another window’s record is not overwritten when its work cannot be copied first', (await kept(p)).includes(big), J((await kept(p)).map((t) => t?.length)));
  check('…and the user is warned', await warned(p));
});
await section('reload', async (p) => {
  // متصفح انهار ورجّع التبويب بـsessionStorage أقدم من localStorage (نفس الصفحة اللي كتبتهم)
  await p.go('?first'); await sleep(500);
  await p.ev(`const rec = (text, at) => JSON.stringify({ v: 1, owner: 'me', active: 'a', at, tabs: [{ id: 'a', name: 'أ.nahj', text, dirty: true }] }); window.__seed = () => { sessionStorage.setItem('nahj.tabs', rec('اطبع "قديم"', 1000)); localStorage.setItem('nahj.tabs', rec('اطبع "الأحدث"', 2000)); localStorage.removeItem('nahj.at.tabs'); }; 1`);
  await p.send('Page.navigate', { url: ORIGIN + '/icon.png' }); await sleep(500);
  await p.ev(`const rec = (text, at) => JSON.stringify({ v: 1, owner: 'me', active: 'a', at, tabs: [{ id: 'a', name: 'أ.nahj', text, dirty: true }] }); sessionStorage.setItem('nahj.tabs', rec('اطبع "قديم"', 1000)); localStorage.setItem('nahj.tabs', rec('اطبع "الأحدث"', 2000)); localStorage.removeItem('nahj.at.tabs'); sessionStorage.removeItem('nahj.draft'); localStorage.removeItem('nahj.draft'); 1`);
  await p.go('');
  check('stale session storage of the same page never wins over its newer local record', (await doc(p)) === 'اطبع "الأحدث"', await doc(p));
});

// ═════ (د) نافذتان على نفس الأصل ═════
await section('windows', async (a, S) => {
  const has = async (p, text) => (await kept(p)).includes(text);
  const fresh = async () => { const q = await newPage(); await q.go(''); return q; };
  const wipe = async (p) => { await p.go('?first'); await p.ev(`localStorage.clear(); sessionStorage.clear()`); await p.go('?first'); };
  for (const order of ['A then B', 'B then A']) {
    await wipe(a);
    await setDoc(a, 'اطبع "شغل أ"'); await newTab(a, 'اطبع "ملف أ الثاني"'); await sleep(500);
    const b = await fresh();
    await b.ev(`window.__app.tabs.activate(window.__app.tabs.list()[0])`);
    await setDoc(b, 'اطبع "شغل ب"'); await sleep(500);
    await append(a, ' زائد'); await sleep(500);
    await append(b, ' كمان'); await sleep(500);
    // نسكّر النافذتين بالترتيب
    if (order === 'A then B') { await closePage(a); await closePage(b).catch(() => {}); }
    else { await closePage(b); await closePage(a).catch(() => {}); }
    a = (await targets()).length ? await firstPage() : await newPage();
    await a.go('');
    for (const t of ['اطبع "شغل أ"', 'اطبع "ملف أ الثاني" زائد', 'اطبع "شغل ب" كمان']) check(`two windows, close ${order}: «${t}» is recoverable`, await has(a, t), J(await kept(a)));
  }
  // النافذة الثانية فتحت نسخة من شغل الأولى ومسحتها: شغل الأولى ما بيروح
  await wipe(a);
  await setDoc(a, 'اطبع "أصل لا يضيع"'); await sleep(500);
  let b = await fresh();
  await setDoc(b, 'اطبع "بدّلته بالنافذة الثانية"'); await sleep(500);
  await closePage(a); await closePage(b).catch(() => {});
  a = (await targets()).length ? await firstPage() : await newPage(); await a.go('');
  check('window B overwrote its copy of A’s file, both closed: A’s original is recoverable', await has(a, 'اطبع "أصل لا يضيع"'), J(await kept(a)));
  // A ساكتة وكتبت مرة، وB كتبت فوق
  await wipe(a);
  await setDoc(a, 'اطبع "ثابت"'); await newTab(a, 'اطبع "متحرك"'); await sleep(500);
  b = await fresh();
  await append(a, ' ١'); await sleep(500);
  await b.ev(`window.__app.tabs.activate(window.__app.tabs.list()[0])`);
  await setDoc(b, 'اطبع "غيره"'); await sleep(500);
  await closePage(a); await closePage(b).catch(() => {});
  a = (await targets()).length ? await firstPage() : await newPage(); await a.go('');
  check('A saved last before B: A’s unchanged second file is still recoverable', (await has(a, 'اطبع "ثابت"')) && (await has(a, 'اطبع "متحرك" ١')), J(await kept(a)));
  // النسخ المحفوظة من قبل ما بتنمسح لما النافذة الثانية تكتب
  await wipe(a);
  await setDoc(a, 'اطبع "رميته"'); await newTab(a, 'اطبع "مفتوح بأ"'); await sleep(500);
  await a.ev(`(window.__app.tabs.close(window.__app.tabs.list()[0]), 0)`); await sleep(200); await clickChoice(a, 'discard');
  b = await fresh(); await b.go('?first'); await setDoc(b, 'اطبع "من ب"'); await sleep(500);
  check('window B writing does not remove the copy A made when it closed a tab', (await backups(b)).includes('اطبع "رميته"'), J(await backups(b)));
  // كتابة بالتناوب: ما بتغرّق النسخ السابقة بنسخ وسيطة
  await append(a, ' ٠'); await sleep(400);
  for (let i = 1; i <= 10; i++) { await append(b, ' ' + i); await sleep(450); await append(a, ' ' + i); await sleep(450); }
  const list = await backups(a);
  check('typing in turns in two windows keeps one rescued copy per file, and older copies survive', list.includes('اطبع "رميته"') && list.filter((t) => t.startsWith('اطبع "من ب"')).length <= 1 && list.filter((t) => t.startsWith('اطبع "مفتوح بأ"')).length <= 1, J(list));
  await closePage(b);
  // ثماني عمليات رمي ما بتطرد شغلًا ما رماه المستخدم
  await wipe(a);
  await setDoc(a, 'اطبع "أ"'); await sleep(500);
  b = await fresh(); await b.go('?first'); await setDoc(b, 'اطبع "ما رميته أبدًا"'); await sleep(500);
  await closePage(b);
  await append(a, ' ١'); await sleep(500); // أ بتكتب فوق سجل ب
  for (let i = 0; i < 12; i++) { await newTab(a, 'اطبع ' + (500 + i)); await a.ev(`(window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(100); await clickChoice(a, 'discard'); }
  check('twelve discards later, never-discarded work from a closed window is still listed', await has(a, 'اطبع "ما رميته أبدًا"'), J(await backups(a)));
});

// ═════ (هـ) إغلاق الألسنة ═════
await section('close', async (p) => {
  const three = async () => { await p.go('?first'); await setDoc(p, 'اطبع "أول"'); await newTab(p, 'اطبع "ثاني"'); await newTab(p, 'اطبع "ثالث"'); };
  const ask = async () => { await p.ev(`(window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(150); };
  await three();
  await ask(); await p.key('Escape');
  check('Escape keeps the tab', (await count(p)) === 3 && (await doc(p)) === 'اطبع "ثالث"' && (await dialogs(p)) === 0);
  await ask();
  await p.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 5, y: 5, button: 'left', clickCount: 1 });
  await p.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 5, y: 5, button: 'left', clickCount: 1 }); await sleep(150);
  check('click outside the dialog keeps the tab', (await count(p)) === 3 && (await dialogs(p)) === 0);
  await ask(); await clickChoice(p, 'cancel');
  check('«إلغاء» keeps the tab', (await count(p)) === 3);
  await p.ev(`window.showSaveFilePicker = async () => { const e = new Error('x'); e.name = 'AbortError'; throw e; }`);
  await ask(); await clickChoice(p, 'save');
  check('«احفظ» then cancelling the file picker keeps the tab, still unsaved', (await count(p)) === 3 && (await p.ev(`window.__app.tabs.active.dirty`)));
  await p.ev(`window.showSaveFilePicker = async () => ({ name: 'x.nahj', async createWritable() { return { async write() { throw new Error('disk full'); }, async close() {} }; } })`);
  await ask(); await clickChoice(p, 'save');
  check('«احفظ» with a failing disk keeps the tab, still unsaved', (await count(p)) === 3 && (await p.ev(`window.__app.tabs.active.dirty`)));
  // Ctrl+W مرارًا
  for (const combo of ['Ctrl+W', 'Alt+W']) {
    await three(); await p.ev(`__editor.focus()`);
    await p.key(combo); await p.key(combo); await p.key(combo);
    check(`${combo} pressed three times opens one dialog, not a stack`, (await dialogs(p)) === 1, String(await dialogs(p)));
    await clickChoice(p, 'discard'); await clickChoice(p, 'discard'); await clickChoice(p, 'discard');
    const left = await texts(p);
    check(`${combo} x3 then «لا تحفظ»: only the asked tab goes, the others stay`, left.includes('اطبع "أول"') && left.includes('اطبع "ثاني"') && left.length === 2, J(left));
  }
  // استدعاءان متزامنان لنفس التبويب
  await three();
  await p.ev(`(window.__app.tabs.close(window.__app.tabs.active), window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(200);
  await clickChoice(p, 'discard'); await clickChoice(p, 'discard');
  check('closing the same tab twice at once never removes a second tab', (await texts(p)).includes('اطبع "أول"') && (await texts(p)).includes('اطبع "ثاني"'), J(await texts(p)));
  await three(); await p.ev(`__editor.focus()`); await p.key('Ctrl+W'); await p.key('Ctrl+N');
  check('commands do not run underneath an open dialog', (await count(p)) === 3, String(await count(p)));
  await p.key('Escape');
  // رمي ألسنة كثيرة ورا بعض
  await p.go('?first'); await p.ev(`localStorage.clear()`);
  for (let i = 0; i < 6; i++) await newTab(p, 'اطبع ' + (900 + i));
  for (let i = 0; i < 6; i++) { await ask(); await clickChoice(p, 'discard'); }
  check('six unsaved tabs closed in a row: all six are in the earlier copies', (await backups(p)).length === 6, J(await backups(p)));
  // الكتابة أثناء الحفظ: التبويب بيضل «ما انحفظ»
  await p.go('?first'); await setDoc(p, 'اطبع "قبل الحفظ"');
  await p.ev(`window.showSaveFilePicker = async () => ({ name: 'بطيء.nahj', async createWritable() { return { async write() {}, async close() { await new Promise((r) => setTimeout(r, 600)); } }; } })`);
  await p.ev(`(window.__s = window.__app.saveFile(false), 0)`); await sleep(100);
  await append(p, ' بعد'); await p.ev(`window.__s`);
  check('typing while a save is running leaves the tab marked unsaved', await p.ev(`window.__app.tabs.active.dirty`));
  await p.go('?first'); await setDoc(p, 'اطبع "ملف أ"');
  await p.ev(`window.showSaveFilePicker = async () => ({ name: 'أ.nahj', async createWritable() { return { async write() {}, async close() { await new Promise((r) => setTimeout(r, 600)); } }; } })`);
  await p.ev(`(window.__s = window.__app.saveFile(false), 0)`); await sleep(100);
  await newTab(p, 'اطبع "ملف ب"'); await p.ev(`window.__s`); await sleep(100);
  const st = await p.ev(`window.__app.tabs.list().map((t) => [t.name, t.dirty])`);
  check('switching tabs while a save is running: the saved tab gets the name, the other keeps its own and stays unsaved', st[0][0] === 'أ.nahj' && st[1][0] !== 'أ.nahj' && st[1][1] === true, J(st));
});

// ═════ (ز) الفتح فوق تبويب ═════
await section('open', async (p) => {
  const openF = (text) => p.ev(`(async () => { window.showOpenFilePicker = async () => [{ name: 'مفتوح.nahj', getFile: async () => ({ text: async () => ${J(text)} }) }]; await window.__app.openFile(); })()`);
  const example = () => p.ev(`(window.__app.openLearn(), document.querySelectorAll('#examples-list .row'))[2].click()`);
  await p.go('?first');
  const hasLessons = await p.ev('!!window.__app.lessons');
  for (const [what, act] of [['file', () => openF('اطبع 1')], ['example', example], ['lesson', () => p.ev(`window.__app.lessons.start()`)]].filter(([kind]) => kind !== 'lesson' || hasLessons)) {
    await p.go('?first'); await p.ev(`localStorage.clear()`); await p.go('?first');
    await setDoc(p, 'اطبع "لا تلمسني"'); await act(); await sleep(400);
    check(`opening a ${what} over a dirty tab leaves it alone`, (await texts(p)).includes('اطبع "لا تلمسني"') && (await count(p)) === 2, J(await texts(p)));
    await p.go('?first'); await p.ev(`localStorage.clear()`); await p.go('?first');
    await setDoc(p, ''); await act(); await sleep(400);
    check(`opening a ${what} over an emptied (untouched-looking) tab destroys no text`, (await count(p)) <= 2);
  }
});

// ═════ (ح) شاشة مقسومة ═════
await section('split', async (p) => {
  await p.go('?first'); await setDoc(p, 'اطبع "يمين"');
  await p.ev(`window.__app.toggleSplit()`); await sleep(200);
  await p.ev(`window.__editor2.dispatch({ changes: { from: 0, insert: 'اطبع "يسار"' } })`);
  await p.ev(`window.__views()[0].dispatch({ changes: { from: window.__views()[0].state.doc.length, insert: ' ١' } })`);
  await p.ev(`window.__editor2.dispatch({ changes: { from: window.__editor2.state.doc.length, insert: ' ٢' } })`);
  await p.go('');
  check('both sides edited then reloaded at once: both texts come back', J((await texts(p)).sort()) === J(['اطبع "يسار" ٢', 'اطبع "يمين" ١'].sort()), J(await texts(p)));
  await p.ev(`window.__views()[0].focus(); window.__app.tabs.activate(window.__app.tabs.paneTab(1))`); await sleep(150);
  check('asking for the file already on the other side moves there (one file is never in two editors)', await p.ev(`window.__app.tabs.focus === 1 && window.__app.tabs.paneTab(0) !== window.__app.tabs.paneTab(1)`));
  await append(p, ' نفسه'); await p.go('');
  check('…editing it there and reloading keeps it', (await texts(p)).includes('اطبع "يسار" ٢ نفسه'), J(await texts(p)));
  await p.ev(`window.__app.toggleSplit()`); await sleep(200); await p.go('');
  check('closing the split loses neither file', (await texts(p)).length === 2 && (await texts(p)).includes('اطبع "يمين" ١'), J(await texts(p)));
});

// ═════ الدروس ═════
await section('lessons', async (p) => {
  const fresh = async () => { await p.go('?first'); await p.ev(`localStorage.clear(); sessionStorage.clear()`); await p.go('?first'); };
  const lesson1 = async () => { await p.ev(`window.__app.lessons.go(1)`); for (let i = 0; i < 40; i++) { await sleep(100); if (await p.ev(`window.__app.lessons.current === 1`)) break; } await sleep(200); };
  const step1 = () => p.ev(`window.__app.lessons.progress.texts[1]`);
  const closeActive = async () => { await p.ev(`(window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(100); };
  await fresh(); await lesson1();
  await setDoc(p, 'اطبع "حلّي"'); await closeActive();
  check('closing the lesson tab right after typing keeps the step text', (await step1()) === 'اطبع "حلّي"', J(await step1()));
  // شاشة مقسومة: إغلاق تبويب الدرس ما بيكتب نص ملف ثاني فوق الخطوة
  await fresh(); await setDoc(p, 'اطبع "ملف عادي"'); await lesson1();
  await setDoc(p, 'اطبع "حلّي"'); await sleep(450);
  await p.ev(`window.__app.toggleSplit()`); await sleep(200);
  await p.ev(`window.__views()[0].focus()`); await sleep(150);
  await closeActive(); await sleep(500);
  check('split: closing the lesson tab never writes the other file into the step', (await step1()) === 'اطبع "حلّي"', J(await step1()));
  // استرجاع تقسيم والمؤشر بالجهة الثانية: نص الجهة الثانية ما بينكتب بالخطوة
  await fresh(); await lesson1(); await setDoc(p, 'اطبع "حلّي"'); await sleep(450);
  await p.ev(`window.__app.toggleSplit()`); await sleep(200);
  await setDoc(p, 'اطبع "الجهة الثانية"'); await sleep(450);
  await p.go(''); await sleep(300);
  await append(p, ' ز'); await sleep(450);
  check('split restored with the cursor on the other side: the step keeps its own text', (await step1()) === 'اطبع "حلّي"', J([await step1(), await p.ev(`window.__app.tabs.focus`)]));
  // التخزين مليان: نص الخطوة ما بيرجع قديم، وإغلاق تبويب الدرس بيسأل
  await fresh(); await lesson1(); await setDoc(p, 'اطبع "قديم"'); await sleep(450);
  await fill(p); await fill(p, 'sessionStorage');
  await setDoc(p, 'اطبع "حل جديد طويل ' + 'ي'.repeat(400) + '"'); await sleep(450);
  const mine = await doc(p);
  await p.ev(`window.__app.lessons.progress`);
  check('storage full: reading lesson progress does not throw away the newer step text', (await step1()) === mine, J((await step1())?.slice(0, 20)));
  await closeActive(); await sleep(100);
  check('storage full: closing an unsaved lesson tab asks first', (await dialogs(p)) === 1);
  await p.key('Escape');
  await p.gesture(); p.dialogs.length = 0; await p.go('');
  check('storage full: leaving with a dirty lesson tab asks first', p.dialogs.includes('beforeunload'), J(p.dialogs));
  // نافذتان على نفس الدرس
  await fresh(); await lesson1(); await setDoc(p, 'اطبع "حل النافذة أ"'); await sleep(450);
  const b = await newPage(); await b.go('');
  await setDoc(b, 'اطبع "حل النافذة ب"'); await sleep(450);
  await closePage(b);
  const k = [...(await kept(p)), ...Object.values(await p.ev(`JSON.parse(localStorage.getItem('nahj.lessons')).texts`))];
  check('two windows on the same step: both solutions stay recoverable', k.includes('اطبع "حل النافذة أ"') && k.includes('اطبع "حل النافذة ب"'), J(k));
});

// ═════ (و) التخزين مسكّر ═════
await section('blocked', async (p) => {
  await p.send('Page.addScriptToEvaluateOnNewDocument', { source: `for (const k of ['localStorage', 'sessionStorage']) Object.defineProperty(window, k, { configurable: true, get() { throw new DOMException('blocked', 'SecurityError'); } });` });
  await p.go('');
  check('storage blocked: the editor still opens and runs', await p.ev(`!!window.__lang && __editor.state.doc.length > 0`));
  await sleep(700);
  for (const w of [1280, 400]) {
    await p.send('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 1, mobile: false }); await sleep(250);
    const g = await p.ev(`[document.getElementById('app').getBoundingClientRect().bottom, document.getElementById('store-warn').getBoundingClientRect().top, document.getElementById('store-warn').getBoundingClientRect().bottom, innerHeight]`);
    check(`storage warning at ${w} px has its own strip: it hides no part of the editor or the output`, g[1] >= g[0] - 1 && g[2] <= g[3], JSON.stringify(g));
  }
  await p.send('Emulation.clearDeviceMetricsOverride');
  check('storage blocked: the user is told right away that work will not be kept', await warned(p));
  await setDoc(p, 'اطبع "بلا تخزين"'); await sleep(500);
  await p.ev(`window.__app.runProgram()`); await sleep(500);
  check('storage blocked: the warning is still there after typing and running', await warned(p));
  await newTab(p, 'اطبع 2');
  check('storage blocked: tabs still work', (await count(p)) === 2 && (await texts(p)).includes('اطبع "بلا تخزين"'));
  await p.gesture(); p.dialogs.length = 0; await p.go('');
  check('storage blocked: leaving with unsaved text asks first', p.dialogs.includes('beforeunload'), J(p.dialogs));
});

// ═════ (ط) سجل خربان أو قديم ═════
await section('corrupt', async (p) => {
  const seed = async (entries) => {
    await p.send('Page.navigate', { url: ORIGIN + '/icon.png' }); await sleep(500);
    await p.ev(`localStorage.clear(); sessionStorage.clear(); for (const [k, v] of Object.entries(${J(entries)})) localStorage.setItem(k, v)`);
    await p.go('');
  };
  const raw = () => p.ev(`Object.keys(localStorage).map((k) => localStorage.getItem(k)).join('\\n')`);
  const old = J({ text: 'اطبع "مسودة قديمة"', name: 'ق.nahj', dirty: true, tab: 'x' });
  const bk = J([{ text: 'نسخة', name: 'ن.nahj', at: 5 }]);
  await seed({ 'nahj.draft': old, 'nahj.backups': bk });
  check('only the old nahj.draft: it is restored, still unsaved', (await doc(p)) === 'اطبع "مسودة قديمة"' && (await p.ev(`window.__app.tabs.active.dirty`)));
  await seed({ 'nahj.tabs': '{"tabs":[{"text":"اطبع \\"مقطوع', 'nahj.draft': old, 'nahj.backups': bk });
  await setDoc(p, 'اطبع "بعده"'); await sleep(500);
  check('garbage nahj.tabs: the draft opens and copies stay', (await backups(p)).includes('نسخة') && (await kept(p)).includes('اطبع "بعده"'));
  check('garbage nahj.tabs: the unreadable record is set aside, not destroyed', (await raw()).includes('مقطوع'));
  await seed({ 'nahj.tabs': J({ v: 1, owner: 'z', active: 'a', tabs: [{ id: 'a', name: 'سليم.nahj', text: 'اطبع "سليم"', dirty: true }, { id: 'b', name: 'خربان.nahj', text: 5 }, { id: 'c', name: 'سليم٢.nahj', text: 'اطبع "سليم ثاني"', dirty: true }] }) });
  check('one damaged tab record does not take the healthy ones with it', (await texts(p)).includes('اطبع "سليم"') && (await texts(p)).includes('اطبع "سليم ثاني"'), J(await texts(p)));
  await seed({ 'nahj.tabs': 'null', 'nahj.draft': 'not json' });
  check('garbage everywhere: the editor still opens', await p.ev(`!!window.__lang`));
  await seed({ 'nahj.draft': 'not json {{{ شغل', 'nahj.backups': 'also { broken نسخ' });
  await setDoc(p, 'اطبع 1'); await p.ev(`(window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(150); await clickChoice(p, 'discard'); await sleep(450);
  check('unreadable draft and copies are set aside before being overwritten', (await raw()).includes('شغل') && (await raw()).includes('نسخ'));
});

server.kill();
await sleep(1000);
for (const d of dirs) { try { rmSync(d, { recursive: true, force: true }); } catch { /* مقفول */ } }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
