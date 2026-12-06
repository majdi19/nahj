// قياس إقلاع محرر سطح المكتب: من إنشاء العملية لحد ما يصير جاهز، مع توزيع الوقت على المراحل.
//   node scripts/startup-bench.mjs <label=path\midad.exe> [label=exe ...]
// متغيّرات: RUNS (5) · SERIES (cold,warm) · OUT (مجلد مؤقت للملفات والملف startup.json) · PORT (9271) · TRACE=1 (يطبع الموارد).
// cold: ملف تعريف WebView2 جديد لكل مرة. warm (الاستعمال اليومي): ملف تعريف مؤقت واحد لكل نسخة، بمرة تحمية بتحفظ مسودة،
// فالفتحات بعدها بترجّع النص بدل ما تشغّل المثال الأول. أكثر من نسخة: بالتناوب.
// «جاهز»: المفسّر محمّل وزر «شغّل» شغّال، وبأول فتحة كمان المثال الأول واقف عند سؤاله.
// ملف تعريف المستخدم الحقيقي ما بينلمس (WEBVIEW2_USER_DATA_FOLDER)، وبنسكّر العمليات اللي إحنا شغّلناها بس.
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { connect } from './cdp.mjs';

const apps = process.argv.slice(2).map((a) => { const i = a.indexOf('='); return { label: a.slice(0, i), exe: a.slice(i + 1) }; });
const RUNS = +(process.env.RUNS || 5);
const SERIES = (process.env.SERIES || 'cold,warm').split(',');
const PORT = +(process.env.PORT || 9271);
const OUT = process.env.OUT || join(tmpdir(), 'nahj-startup');
mkdirSync(OUT, { recursive: true });
const stamp = Date.now().toString(36);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ps = (cmd) => spawnSync('powershell', ['-NoProfile', '-Command', cmd], { windowsHide: true, encoding: 'utf8', timeout: 60000 }).stdout.trim();
const portUp = () => fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).catch(() => null);

async function close(child, udf) {
  let exited = child.exitCode !== null;
  child.once('exit', () => { exited = true; });
  ps(`$p = Get-Process -Id ${child.pid} -ErrorAction SilentlyContinue; if ($p) { $null = $p.CloseMainWindow() }`); // إغلاق عادي: ملف التعريف بينكتب
  for (let i = 0; i < 40 && !exited; i++) await sleep(100);
  if (!exited) spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
  const mine = () => ps(`@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${basename(udf)}*' }).ProcessId -join ' '`);
  let left = mine();
  for (let i = 0; i < 10 && left; i++) { await sleep(500); left = mine(); }
  if (left) for (const id of left.split(' ')) spawnSync('taskkill', ['/PID', id, '/F'], { windowsHide: true, stdio: 'ignore' });
  for (let i = 0; i < 50 && (await portUp()); i++) await sleep(100);
}

const PROBE = `(() => {
  const a = window.__app, lang = window.__lang === true;
  return { app: !!a, lang, ready: lang && !!a && (!a.firstLaunch || !!document.querySelector('.ask-in')), first: !!a && a.firstLaunch, now: performance.now() };
})()`;
const TIMELINE = `(() => {
  const n = performance.getEntriesByType('navigation')[0];
  return {
    origin: performance.timeOrigin,
    nav: { response: n.responseEnd, interactive: n.domInteractive, dcl: n.domContentLoadedEventStart, dclEnd: n.domContentLoadedEventEnd, load: n.loadEventEnd },
    paint: Object.fromEntries(performance.getEntriesByType('paint').map((p) => [p.name, p.startTime])),
    res: performance.getEntriesByType('resource').map((r) => ({ name: r.name.split('/').slice(3).join('/') || r.name, start: r.startTime, end: r.responseEnd })),
    marks: Object.fromEntries(performance.getEntriesByType('mark').map((m) => [m.name, m.startTime])),
  };
})()`;

async function once(app, udf, warmup = false) {
  if (await portUp()) throw new Error('المنفذ ' + PORT + ' مشغول');
  const wall = Date.now(), t0 = performance.now();
  const child = spawn(app.exe, [], { cwd: dirname(app.exe), stdio: 'ignore', env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: udf, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` } });
  const el = () => performance.now() - t0;
  const r = {};
  try {
    while (r.page === undefined && el() < 60000) {
      if ((await portUp())?.some((t) => t.type === 'page' && !t.url.startsWith('about:'))) r.page = el(); else await sleep(10);
    }
    const c = await connect(PORT);
    while (r.ready === undefined && el() < 60000) {
      const s = await c.evaluate(PROBE).catch(() => null);
      if (s?.app && r.app === undefined) r.app = el();
      if (s?.lang && r.lang === undefined) r.lang = el();
      if (s?.ready) { r.ready = el(); r.first = s.first; r.readyPage = s.now; } else await sleep(5);
    }
    await sleep(700); // الخطوط والموارد المتأخرة
    const t = await c.evaluate(TIMELINE);
    r.nav = t.origin - wall;
    r.timeline = t;
    if (warmup) { // مسودة محفوظة، ومهلة حتى تنكتب على القرص
      await c.evaluate(`window.__app.cons.stop(), window.__app.loadText(window.__app.EXAMPLES[0].src + '\\n', 'تجربة.nahj', null), 0`);
      await sleep(8000);
    }
    c.close();
  } finally { await close(child, udf); }
  return r;
}

const median = (a) => { const s = [...a].sort((x, y) => x - y); return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2; };
const all = [];
const udfs = [];
try {
  for (const series of SERIES) {
    const res = new Map(apps.map((a) => [a.label, []]));
    const warmUdf = (a) => join(OUT, `wv2-${stamp}-warm-${a.label}`);
    if (series === 'warm') for (const a of apps) { udfs.push(warmUdf(a)); await once(a, warmUdf(a), true); }
    for (let i = 0; i < RUNS; i++) {
      for (const a of i % 2 ? [...apps].reverse() : apps) {
        const udf = series === 'warm' ? warmUdf(a) : join(OUT, `wv2-${stamp}-cold-${a.label}-${i}`);
        if (series !== 'warm') udfs.push(udf);
        const r = await once(a, udf);
        res.get(a.label).push(r);
        all.push({ series, label: a.label, ...r });
      }
    }
    for (const a of apps) {
      const list = res.get(a.label);
      const col = (f) => list.map(f).filter((x) => x !== undefined);
      const line = (what, f) => { const v = col(f); if (v.length) console.log(`  ${what.padEnd(14)} median ${String(Math.round(median(v))).padStart(5)}   runs ${v.map((x) => Math.round(x)).join(' ')}`); };
      console.log(`\n[${series}] ${a.label}  firstLaunch=${list.map((r) => +r.first).join('')}  (ms from process spawn)`);
      line('navigation', (r) => r.nav);
      line('first-paint', (r) => r.timeline?.paint['first-contentful-paint'] !== undefined ? r.nav + r.timeline.paint['first-contentful-paint'] : undefined);
      line('main.js ran', (r) => r.app);
      line('checker ready', (r) => r.lang);
      line('READY', (r) => r.ready);
      if (process.env.TRACE) {
        const names = [...new Set(list.flatMap((r) => r.timeline.res.map((x) => x.name)))];
        console.log('  (page time, ms after navigation)');
        for (const [what, f] of [['responseEnd', (t) => t.nav.response], ['domInteractive', (t) => t.nav.interactive], ['DCL', (t) => t.nav.dcl], ['DCL end', (t) => t.nav.dclEnd], ['load', (t) => t.nav.load], ['FCP', (t) => t.paint['first-contentful-paint']]]) line(what, (r) => f(r.timeline));
        for (const m of [...new Set(list.flatMap((r) => Object.keys(r.timeline.marks)))]) line('mark ' + m, (r) => r.timeline.marks[m]);
        for (const n of names) { line(n + ' >', (r) => r.timeline.res.find((x) => x.name === n)?.start); line(n + ' <', (r) => r.timeline.res.find((x) => x.name === n)?.end); }
      }
    }
  }
} finally {
  writeFileSync(join(OUT, `startup-${stamp}.json`), JSON.stringify(all));
  await sleep(1000);
  for (const u of udfs) { try { rmSync(u, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch { /* مقفول: بيضل بالمجلد المؤقت */ } }
  console.log('\njson: ' + join(OUT, `startup-${stamp}.json`));
}
