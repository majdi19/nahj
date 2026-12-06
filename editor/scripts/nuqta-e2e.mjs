// فحص لعبة «نقطة» (test/game/nuqta.nahj) بكروم headless حقيقي على dist/: مفاتيح حقيقية (Input.dispatchKeyEvent)، بداية، حركة، حبر،
// خسارة، إعادة، المراحل الأربع بالبوت (يقرأ أسطر #D/#E/#L التشخيصية اللي بتطبعها نسخة الفحص من اللعبة، لا شيء من داخل المحرر)،
// زمن الإطار بالمتصفح، وثلاث دقائق لعب متواصل مع مراقبة الذاكرة. لقطات بـ قرارات/تجربة-الرسم/نقطة/.
// تشغيل: node scripts/nuqta-e2e.mjs [--fast]   (--fast: ثلاثين ثانية بدل ثلاث دقائق للّعب المتواصل)
import { spawn, spawnSync } from 'node:child_process';
import os from 'node:os';
try { os.setPriority(0, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch {}
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const FAST = process.argv.includes('--fast');
const SHOTS_ONLY = process.argv.includes('--shots-only'); // يتخطى البوت والخسارة والثبات: للقطات المرحلة 4 والفوز والانتقال فقط
const GAME = readFileSync(fileURLToPath(new URL('../test/game/nuqta.nahj', import.meta.url)), 'utf8');
const DEBUG_SRC = GAME + '\nتشخيص = صح\n'; // نسخة الفحص: اعرض بتطبع أسطر #D/#E/#L زيادة (ما بتبدأ بـ@ فما بترسم)
const shotDir = fileURLToPath(new URL('../../قرارات/تجربة-الرسم/نقطة/', import.meta.url));
mkdirSync(shotDir, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const note = (...a) => console.log('     ', ...a);

// ───── خرائط اللعبة (من الملف نفسه) للبوت ─────
const MAPS = [1, 2, 3, 4].map((n) => {
  const i = GAME.indexOf(`ليكن خريطة${n} = قائمة`);
  return GAME.slice(i).split('\n').slice(1, 18).map((l) => l.trim().replace(/^"|"$/g, ''));
});
const OFF = [0, 1, -1, -25, 25]; // اتجاه 1 يمين 2 يسار 3 فوق 4 تحت
const KEYNAME = { 1: ['ArrowRight', 39], 2: ['ArrowLeft', 37], 3: ['ArrowUp', 38], 4: ['ArrowDown', 40] };
const OPP = [0, 2, 1, 4, 3];
function mapInfo(level) {
  const rows = MAPS[level - 1]; const floor = new Array(426).fill(false); let gate = 0;
  rows.forEach((r, ri) => [...r].forEach((ch, ci) => { const k = ri * 25 + ci + 1; if (ch === 'G') gate = k; else if (ch !== '#') floor[k] = true; }));
  return { floor, gate };
}
const MI = [null, mapInfo(1), mapInfo(2), mapInfo(3), mapInfo(4)];
function bfs(pass, start) {
  const d = new Array(426).fill(999); d[start] = 0; const q = [start];
  for (let h = 0; h < q.length; h++) { const k = q[h]; for (let a = 1; a <= 4; a++) { const n = k + OFF[a]; if (n >= 1 && n <= 425 && pass(n) && d[n] === 999) { d[n] = d[k] + 1; q.push(n); } } }
  return d;
}
const cellOf = (x, y) => Math.floor(y / 120) * 25 + Math.floor(x / 120) + 1;
function parseState(out) {
  const st = { enemies: [], letters: [] };
  for (const line of out.split('\n')) {
    const p = line.trim().split(/\s+/);
    if (p[0] === '#D') Object.assign(st, { mode: +p[1], level: +p[2], x: +p[3], y: +p[4], got: +p[5], ink: +p[6], lives: +p[7], score: +p[8], open: p[9] === 'صح', inv: +p[10], dir: +p[11], want: +p[12] });
    else if (p[0] === '#E') st.enemies.push({ x: +p[1], y: +p[2], wait: +p[3], slow: +p[4] });
    else if (p[0] === '#L') st.letters.push({ no: +p[1], cell: +p[2], timer: +p[3] });
  }
  return st.mode === undefined ? null : st;
}
// قرار البوت: من الخلية المركزية القادمة، الاتجاه الأقصر نحو الحرف التالي أو البوابة مع ابتعاد عن الممحيات؛ بقعة حبر عند اقتراب مطارد.
function decide(st) {
  if (st.mode !== 2) return null;
  const mi = MI[st.level];
  const atC = st.x % 120 === 60 && st.y % 120 === 60;
  const fx = (st.x - 60) / 120, fy = (st.y - 60) / 120;
  let col = Math.round(fx), row = Math.round(fy);
  if (!atC) { if (st.dir === 1) col = Math.ceil(fx); else if (st.dir === 2) col = Math.floor(fx); else if (st.dir === 3) row = Math.floor(fy); else if (st.dir === 4) row = Math.ceil(fy); }
  const nc = row * 25 + col + 1;
  const passP = (n) => mi.floor[n] || (n === mi.gate && st.open);
  const fields = st.enemies.filter((e) => e.wait === 0).map((e) => bfs((n) => mi.floor[n], cellOf(e.x, e.y)));
  let near = 999; for (const f of fields) near = Math.min(near, f[nc]);
  let target = 0;
  if (st.open) target = mi.gate; else { const l = st.letters.find((l) => l.no === st.got + 1 && l.timer === 0); if (l) target = l.cell; }
  if (atC && st.ink > 0 && near < 5 && near > 1) return { space: true };
  // مخطِّط: BFS من الخلية القادمة عبر خلايا «آمنة» فقط (اللاعب يصلها قبل أقرب ممحاة بهامش)، يتتبع أول خطوة لكل خلية
  const dE = new Array(426).fill(999); for (const f of fields) for (let k = 1; k <= 425; k++) if (f[k] < dE[k]) dE[k] = f[k];
  const dP = new Array(426).fill(-1), first = new Array(426).fill(0); dP[nc] = 0; const q = [nc];
  for (let h = 0; h < q.length; h++) {
    const k = q[h];
    for (let a = 1; a <= 4; a++) {
      const n = k + OFF[a]; if (n < 1 || n > 425 || !passP(n) || dP[n] >= 0) continue;
      if ((dP[k] + 1) * 0.9 + 0.5 >= dE[n]) continue;
      dP[n] = dP[k] + 1; first[n] = dP[k] === 0 ? a : first[k]; q.push(n);
    }
  }
  let best = 0;
  if (target && dP[target] > 0) best = first[target];
  else {
    let bestScore = -1;
    for (const k of q) if (k !== nc) { const sc = dE[k] * 100 - dP[k]; if (sc > bestScore) { bestScore = sc; best = first[k]; } }
    if (!best) { let bs = -1; for (let a = 1; a <= 4; a++) { const n = nc + OFF[a]; if (n >= 1 && n <= 425 && passP(n) && dE[n] > bs) { bs = dE[n]; best = a; } } }
  }
  return best ? { dir: best } : null;
}

try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
  // نلتقط ناتج كل إطار من العامل (للبوت والقياس فقط)
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `(() => { const OW = window.Worker; window.__nOut = 0; window.__lastOut = '';
    window.Worker = function (...a) { const w = new OW(...a); w.addEventListener('message', (e) => { const r = e.data && e.data.result; if (r && typeof r.stdout === 'string' && r.stdout.includes('@')) { window.__lastOut = r.stdout; window.__nOut++; } }); return w; };
    window.Worker.prototype = OW.prototype; })();` });
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  { // إشارة الجاهزية الحقيقية: التطبيق بنى سطح اللعبة (__app.game). بلا مهلة تخمينية صامتة: بعد 90 ث نرمي بتشخيص الصفحة.
    let ok = false;
    for (let i = 0; i < 450 && !ok; i++) { ok = await ev(`!!(window.__lang && window.__app && window.__app.game)`).catch(() => false); if (!ok) await sleep(200); }
    if (!ok) throw new Error('app not ready after 90 s: ' + await ev(`JSON.stringify({ rs: document.readyState, href: location.href, lang: !!window.__lang, app: typeof window.__app })`).catch((e) => String(e)));
  }
  await ev(`window.__app.cons.stop()`); await sleep(300);
  const load = (code) => ev(`window.__app.loadText(${JSON.stringify(code)}, 'نقطة.nahj', null)`);
  const run = () => ev(`window.__app.runProgram()`);
  const waitFrames = async (n, ms = 10000) => { for (let t = 0; t < ms; t += 50) { if ((await ev(`__app.game.shown`)) >= n) return true; await sleep(50); } return false; };
  const keyEv = (type, key, vk) => c.send('Input.dispatchKeyEvent', { type, key, code: key === ' ' ? 'Space' : key, windowsVirtualKeyCode: vk });
  const tap = async (key, vk, hold = 40) => { await keyEv('rawKeyDown', key, vk); await sleep(hold); await keyEv('keyUp', key, vk); };
  const tapDir = (d) => tap(KEYNAME[d][0], KEYNAME[d][1]);
  const tapSpace = () => tap(' ', 32);
  const state = async () => { const o = await ev(`window.__lastOut`); return parseState(o); };
  const waitState = async (pred, ms = 20000, label = '') => { for (let t = 0; t < ms; t += 40) { const s = await state(); if (s && pred(s)) return s; await sleep(40); } return null; };
  const shot = async (name) => {
    const clip = await ev(`(() => { const r = document.getElementById('stage-canvas').getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height, scale: 1 }; })()`);
    const r = await c.send('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 2 } });
    writeFileSync(shotDir + name, Buffer.from(r.data, 'base64'));
  };
  const status = () => ev(`document.getElementById('done').textContent`);

  // ───── 1) الملف الأصلي (بلا تشخيص) يُكشف كلعبة ويشتغل ─────
  check('detects نقطة.nahj as a game', await ev(`__app.game.detect(${JSON.stringify(GAME)})`));
  await load(GAME); await run();
  check('shipped file runs: panel opens and frames are drawn', await waitFrames(20));
  check('no error on the stage', await ev(`document.getElementById('stage-err').hidden`));
  await sleep(600);
  await shot('01-بداية.png');
  const st0 = await ev(`__app.game.stats()`);
  check('commands per frame on the start screen are few', st0.frames[5].cmds < 30, `cmds ${st0.frames[5].cmds}`);

  // ───── 2) نسخة الفحص: مفاتيح حقيقية ─────
  await load(DEBUG_SRC); await run();
  check('debug copy runs', await waitFrames(20));
  let s = await waitState((x) => x.mode === 0, 5000);
  check('starts on the start screen (mode 0)', !!s);
  await tapSpace();
  s = await waitState((x) => x.mode === 1, 3000);
  check('Space starts the game: level banner (mode 1), 3 lives, 3 ink', !!s && s.lives === 3 && s.ink === 3 && s.level === 1, JSON.stringify(s && { m: s.mode, l: s.lives }));
  await sleep(500); await shot('02-لافتة-المرحلة-1.png');
  s = await waitState((x) => x.mode === 2, 5000);
  check('banner ends: play (mode 2)', !!s);
  const x0 = s.x, y0 = s.y;
  await keyEv('rawKeyDown', 'ArrowLeft', 37); await sleep(500); await keyEv('keyUp', 'ArrowLeft', 37); await sleep(150);
  s = await state();
  check('ArrowLeft (real key) moves the dot left', s.x < x0 - 100, `x ${x0} -> ${s.x}`);
  const xs = s.x; await sleep(300); const s2 = await state();
  check('direction is sticky: it keeps moving after the key is released (until a wall)', s2.x < xs || s2.x === 60 + 120 * Math.floor((s2.x - 60) / 120), `x ${xs} -> ${s2.x}`);
  await tapSpace(); await sleep(150);
  s = await state();
  check('Space drops an ink spot (ink 3 -> 2)', s.ink === 2, `ink ${s.ink}`);
  await sleep(300); await tap(' ', 32); await sleep(150); s = await state();
  check('ink is limited by the counter', s.ink <= 2 && s.ink >= 1, `ink ${s.ink}`);

  if (!SHOTS_ONLY) {
  // ───── 3) البوت يلعب بمفاتيح حقيقية: المراحل الأربع (لعبة جديدة نظيفة) ─────
  // تحت ضغط على الجهاز البوت بيتأخر عن اللعبة وبيخسر قبل ما يخلص المرحلة 1: لعبة جديدة لحد 3 محاولات، والفحص وقياسات الإطارات على آخر وحدة
  const BOT_LIMIT = FAST ? 240000 : 420000, BOT_TRIES = 3;
  let t0, marks, deaths, tapped, result; const shots = {};
  for (let attempt = 1; attempt <= BOT_TRIES; attempt++) {
    await load(DEBUG_SRC); await run(); await waitFrames(10, 30000); await sleep(300);
    await tapSpace(); await waitState((x) => x.mode === 1, 15000);
    t0 = Date.now(); marks = []; deaths = 0; tapped = 0; result = 'timeout';
    let lastLevel = 0, lastLives = 3, lastN = -1;
    while (Date.now() - t0 < BOT_LIMIT) {
      const n = await ev(`window.__nOut`);
      if (n === lastN) { await sleep(6); continue; }
      lastN = n;
      const st = parseState(await ev(`window.__lastOut`)); if (!st) continue;
      if (st.level !== lastLevel && st.mode !== 0) { lastLevel = st.level; marks.push(`L${st.level}@${((Date.now() - t0) / 1000).toFixed(0)}s`); }
      if (st.lives < lastLives) { deaths++; }
      lastLives = st.lives;
      if (st.mode === 4) { result = 'win'; await sleep(700); await shot('08-فوز.png'); break; }
      if (st.mode === 5) { result = 'lose'; break; }
      // لقطات
      if (st.mode === 2 && st.level === 1 && st.got === 1 && !shots.p1) { shots.p1 = 1; await shot('03-لعب-المرحلة-1.png'); }
      if (st.mode === 2 && st.level === 1 && st.open && !shots.g1) { shots.g1 = 1; await shot('05-بوابة-مفتوحة.png'); }
      if (st.mode === 2 && st.level === 4 && st.got === 1 && st.enemies.some((e) => e.wait === 0) && !shots.p4) { shots.p4 = 1; await shot('04-لعب-المرحلة-4.png'); }
      if (st.mode === 1 && st.level === 2 && st.lives > 0 && !shots.b2) { shots.b2 = 1; await sleep(200); await shot('06-لافتة-المرحلة-2.png'); }
      const d = decide(st);
      if (d) {
        if (d.space) { await tapSpace(); tapped++; }
        else if (d.dir !== st.want) { await tapDir(d.dir); tapped++; }
      }
    }
    if (marks.some((m) => m.startsWith('L2'))) break;
    if (attempt < BOT_TRIES) note(`bot attempt ${attempt} did not reach level 2 (${result}, ${marks.join(' ')}): starting a new game`);
  }
  note('bot milestones:', marks.join(' '), '| deaths', deaths, '| taps', tapped, '| result', result, '|', ((Date.now() - t0) / 1000).toFixed(0), 's');
  // البوت بمفاتيح حقيقية يتأخر إطارًا أو اثنين عن الحالة، فاللعب الكامل للمراحل الأربع مثبت بالبوت داخل نهج (اختبارات/02-bot.nahj)؛ هون المطلوب أن تكتمل مرحلة كاملة بمفاتيح حقيقية على الأقل.
  check('the bot clears level 1 and enters level 2 with real key events', marks.some((m) => m.startsWith('L2')), marks.join(' '));
  note(result === 'win' ? 'real-key bot also WON all four levels' : `real-key bot did not win all four levels (${result}); full 4-level win is proven by the in-language bot (اختبارات/02-bot.nahj)`);
  const stA = await ev(`__app.game.stats()`);
  const shownA = await ev(`__app.game.shown`);
  const elapsedA = (Date.now() - t0) / 1000;
  note(`frame time in the browser (eval+parse+draw): median ${stA.median.toFixed(2)} ms  p95 ${stA.p95.toFixed(2)} ms  n=${stA.n}  max cmds ${Math.max(...stA.frames.map((f) => f.cmds))}`);
  note(`fps over the bot run: ${(shownA / elapsedA).toFixed(1)} (frames ${shownA} in ${elapsedA.toFixed(0)} s)  hint: ${await ev(`document.getElementById('stage-fps').textContent`)}`);
  check('frame median under 15 ms', stA.median < 15, stA.median.toFixed(2));
  check('p95 under 33 ms (30 fps holds)', stA.p95 < 33, stA.p95.toFixed(2));
  check('under 350 commands per frame', Math.max(...stA.frames.map((f) => f.cmds)) < 350);
  check('fps close to 30', shownA / elapsedA > 27, (shownA / elapsedA).toFixed(1));

  // ───── 4) خسارة وإعادة ─────
  await load(DEBUG_SRC); await run(); await waitFrames(10);
  await tapSpace(); await waitState((x) => x.mode === 2, 6000);
  const tl = Date.now(); let shotLose = false, sl = null;
  while (Date.now() - tl < 120000) {
    sl = await state();
    if (sl && sl.mode === 3 && !shots.catch) { shots.catch = 1; await shot('07-اصطدام.png'); }
    if (sl && sl.mode === 5) break;
    await sleep(100);
  }
  check('standing still loses all 3 lives (mode 5)', !!sl && sl.mode === 5 && sl.lives === 0, `after ${((Date.now() - tl) / 1000).toFixed(0)} s`);
  await sleep(800); await shot('09-خسارة.png');
  await tapSpace(); await sleep(150);
  s = await waitState((x) => x.mode === 1, 3000);
  check('Space restarts: banner of level 1, score 0, 3 lives, 3 ink', !!s && s.level === 1 && s.score === 0 && s.lives === 3 && s.ink === 3, JSON.stringify(s && { m: s.mode, l: s.level, sc: s.score }));

  // ───── 5) لعب متواصل بلا نمو ذاكرة ─────
  const procMem = () => {
    const ps = `$r = Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'chrome.exe' }; $root = $r | Where-Object { $_.CommandLine -like '*${chrome.tag}*' -and $_.CommandLine -notlike '*--type=*' } | Select-Object -First 1; if (-not $root) { 0; exit }; $ids = @($root.ProcessId); $grow = $true; while ($grow) { $grow = $false; foreach ($p in $r) { if (($ids -contains $p.ParentProcessId) -and -not ($ids -contains $p.ProcessId)) { $ids += $p.ProcessId; $grow = $true } } }; ($r | Where-Object { $ids -contains $_.ProcessId } | Measure-Object -Property WorkingSetSize -Sum).Sum`;
    const o = spawnSync('powershell', ['-NoProfile', '-Command', ps], { windowsHide: true, encoding: 'utf8', timeout: 20000 });
    return Math.round(Number((o.stdout || '0').trim()) / 1048576);
  };
  const heap = async () => { await c.send('HeapProfiler.collectGarbage').catch(() => {}); const h = await c.send('Runtime.getHeapUsage'); return Math.round(h.usedSize / 1024); };
  await c.send('Runtime.enable'); await c.send('HeapProfiler.enable').catch(() => {});
  const SOAK = FAST ? 30000 : 180000;
  await sleep(1500);
  const heap0 = await heap(), mem0 = procMem(), shown0 = await ev(`__app.game.shown`);
  const t1 = Date.now(); let nextN = -1, ticks = 0; const samples = [];
  let nextSample = t1 + SOAK / 6;
  while (Date.now() - t1 < SOAK) {
    const n = await ev(`window.__nOut`);
    if (n === nextN) { await sleep(6); continue; }
    nextN = n; ticks++;
    const st = parseState(await ev(`window.__lastOut`)); if (!st) continue;
    if (st.mode === 0 || st.mode === 4 || st.mode === 5) { await sleep(700); await tapSpace(); await sleep(200); continue; }
    const d = decide(st);
    if (d) { if (d.space) await tapSpace(); else if (d.dir !== st.want) await tapDir(d.dir); }
    if (Date.now() >= nextSample) { nextSample += SOAK / 6; samples.push(procMem()); }
  }
  const heap1 = await heap(), mem1 = procMem(), shown1 = await ev(`__app.game.shown`);
  const stB = await ev(`__app.game.stats()`);
  note(`soak ${(SOAK / 1000)} s: frames ${shown1 - shown0} (${((shown1 - shown0) / (SOAK / 1000)).toFixed(1)} fps), page JS heap ${heap0} KB -> ${heap1} KB, whole Chrome tree working set ${mem0} MB -> ${mem1} MB (samples ${samples.join(', ')} MB)`);
  check('no JS heap growth in the page during continuous play (< +2 MB)', heap1 - heap0 < 2048, `${heap1 - heap0} KB`);
  check('no process memory growth during continuous play (< +40 MB)', mem1 - mem0 < 40, `${mem1 - mem0} MB`);
  check('still ~30 fps after the soak', (shown1 - shown0) / (SOAK / 1000) > 27);
  note(`stats at the end: median ${stB.median.toFixed(2)} ms p95 ${stB.p95.toFixed(2)} ms (last ${stB.n} frames; the page keeps at most 5000)`);
  check('the game never stopped with an error', await ev(`document.getElementById('stage-err').hidden`), await status());
  }
  // ───── 6) لقطات المرحلة 4 والفوز: نسخ فحص تبدأ من الحالة المطلوبة (سطور زيادة بآخر الملف، ما بتغيّر اللعبة نفسها) ─────
  const variant = async (extra, name, wait, pred) => {
    await load(DEBUG_SRC + extra); await run(); await waitFrames(10);
    if (pred) await waitState(pred, 20000);
    await sleep(wait); await shot(name);
  };
  await variant('مرحلة لعبة = 4\nحمّل_مرحلة لعبة\n', '04-لعب-المرحلة-4.png', 9000, (x) => x.mode === 2);
  { const sx = await state(); check('level 4 has 3 erasers out of their homes after 9 s', sx.level === 4 && sx.enemies.length === 3 && sx.enemies.filter((e) => e.wait === 0).length >= 2, JSON.stringify(sx.enemies.map((e) => e.wait))); }
  await variant('مرحلة لعبة = 4\nحمّل_مرحلة لعبة\nطور لعبة = 4\nنقاط لعبة = 4500\n', '08-فوز.png', 600, (x) => x.mode === 4);
  await variant('مرحلة لعبة = 2\nحمّل_مرحلة لعبة\nطور لعبة = 6\nمؤقت لعبة = 25\nأرواح لعبة = 3\n', '10-انتقال-بين-المراحل.png', 100, (x) => x.mode === 6);
  await ev(`document.getElementById('stop').click()`);
} catch (e) { console.log('ERROR', e.stack || e.message); bad++; }
finally {
  await chrome.close();
  server.kill();
}
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
