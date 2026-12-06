// Minimal CDP client (no deps) + headless Chrome launcher. Used by e2e.mjs.
import { spawn } from 'node:child_process';
import os from 'node:os';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export const CHROME = 'C:/Program Files/Google/Chrome/Application/chrome.exe';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// منافذ ثابتة = فحصين بنفس الوقت (فرعين أو تشغيلين) بيوصلوا لمتصفح وسيرفر بعض: الفحص التاني بيقود صفحة الأول وبيفشلوا التنين.
// فـport = 0: كروم بيختار منفذ فاضي وبيكتبه بمجلد تعريفنا إحنا، وstartServer نفس الإشي للسيرفر.
export async function startServer(env = process.env) {
  const p = spawn(process.execPath, [fileURLToPath(new URL('./serve.mjs', import.meta.url)), '0'], { windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'], env });
  const port = await new Promise((res, rej) => {
    let out = '';
    p.stdout.on('data', (d) => { const m = /:([0-9]+)[^0-9]/.exec(out += d); if (m) res(Number(m[1])); });
    p.on('exit', (code) => rej(new Error('serve.mjs exited with ' + code)));
  });
  return { port, kill: () => p.kill(), get exitCode() { return p.exitCode; } };
}

/** دالة داخل الصفحة، مرجع مستقل عن lang-mode.js (مقاطع الاتجاه من كودميرور): على حد عدد (مقطع معاكس لاتجاه اللي حواليه) المؤشر
 *  لازق بخانة من العدد: بعده على يمين آخر خانة، وقبله (لما يوصل بالأسهم أو النقر) على يسار أول خانة. null = مش على طرف عدد
 *  أو المؤشر ورا الحرف المكتوب (قبل العدد بعد كتابة، ومقطع فيه حروف). */
export const EDGE_X = `window.__edgeX = (v = window.__editor) => {
  const s = v.state.selection.main, line = v.state.doc.lineAt(s.head), col = s.head - line.from;
  const spans = v.bidiSpans(line), base = v.textDirectionAt(line.from);
  const level = (i) => (i < 0 || i >= line.length ? base : spans.find((p) => i >= p.from && i < p.to).level);
  const a = level(col - 1), b = level(col);
  if (a === b) return null;
  const high = Math.max(a, b), step = a > b ? -1 : 1;
  let k = a > b ? col - 1 : col;
  while (k >= 0 && k < line.length && level(k) >= high) k += step;
  const run = a > b ? line.text.slice(k + 1, col) : line.text.slice(col, k);
  if (high % 2 || /\\p{L}/u.test(run) || !/\\p{Nd}/u.test(run)) return null;
  const end = a > b ? col : k;
  if (end === line.length && level(a > b ? k : col - 1) % 2 !== base) return null; // عدد بآخر السطر جوّا مقطع معاكس لاتجاهه
  // رقم واحد لازق بكلمة («س1»): متل أي حرف، المؤشر على جهة اتجاه السطر
  if (run.length === 1 && /[\\p{L}\\p{M}_]/u.test(line.text[a > b ? k : col - 1] ?? '')) return v.coordsAtPos(s.head, b < a ? 1 : -1).left;
  if (a > b) return v.coordsAtPos(s.head, -1).left;
  if (s.assoc < 0) return null; // انكتب إشي قبل العدد (أو أول السطر): المؤشر ورا الحرف اللي قبله
  return v.coordsAtPos(s.head, 1).left;
}; true`;

export async function launchChrome(url, port = 9333, size = '1280,800') {
  const dir = mkdtempSync(join(tmpdir(), 'nahw-chrome-'));
  const p = spawn(CHROME, ['--headless=new', '--remote-debugging-port=' + port, '--user-data-dir=' + dir, '--no-first-run',
    '--no-default-browser-check', '--window-size=' + size, '--remote-allow-origins=*', url], { windowsHide: true, stdio: 'ignore' });
  try { os.setPriority(p.pid, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch { /* بلا صلاحية: نكمّل */ }
  const close = async () => {
    p.kill();
    await sleep(500);
    // kill only browsers whose command line carries OUR temp profile dir (never the user's Chrome)
    const tag = dir.split(/[\\/]/).pop();
    const ps = "Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*" + tag + "*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }";
    try { spawn('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true, stdio: 'ignore' }); } catch {}
    await sleep(1500);
    try { rmSync(dir, { recursive: true, force: true }); } catch {}
  };
  for (let i = 0; i < 600 && !port; i++) {
    try { port = parseInt(readFileSync(join(dir, 'DevToolsActivePort'), 'utf8'), 10) || 0; } catch { /* لسا ما انكتب */ }
    if (!port) await sleep(100);
  }
  if (!port) { await close(); throw new Error('Chrome did not report its debugging port'); }
  return { close, port, tag: dir.split(/[\\/]/).pop() }; // tag: اسم مجلد تعريفنا بسطر أوامر متصفحنا
}

export async function connect(port) {
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    try { target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page'); } catch {}
    if (!target) await sleep(250);
  }
  if (!target) throw new Error('no CDP page target on port ' + port);
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0; const pending = new Map();
  const handlers = {};
  // نافذة «مغادرة الصفحة؟» (beforeunload): بالألسنة بيضل أكثر من ملف فيه تغييرات، وبدون هالقبول بيعلق أي تنقل بالمتصفح الآلي
  handlers['Page.javascriptDialogOpening'] = (p) => { if (p.type === 'beforeunload') send('Page.handleJavaScriptDialog', { accept: true }).catch(() => {}); };
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.method && handlers[d.method]) handlers[d.method](d.params); if (d.id && pending.has(d.id)) { const { res, rej } = pending.get(d.id); pending.delete(d.id); d.error ? rej(new Error(JSON.stringify(d.error))) : res(d.result); } };
  const send = (method, params = {}) => new Promise((res, rej) => { const i = ++id; pending.set(i, { res, rej }); ws.send(JSON.stringify({ id: i, method, params })); });
  const evaluate = async (expr) => {
    const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || JSON.stringify(r.exceptionDetails));
    return r.result.value;
  };
  /** مستمع لحدث CDP (مثلًا Page.javascriptDialogOpening لإغلاق نافذة «مغادرة الصفحة؟») */
  const on = (method, fn) => { handlers[method] = fn; };
  return { send, evaluate, on, close: () => ws.close(), sleep };
}
