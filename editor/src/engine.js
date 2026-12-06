// محرّك التشغيل، واجهة واحدة للمحرّكين (الكونسول بتعتمد عليها):
//   const run = engine.startRun({ src, name, onOut(text), onAsk() });
//   run.answer(text)  جواب «اسأل» الحالية   ·   run.stop()   إيقاف   ·   await run.done  { ok, diags, ms, timedOut, stopped, truncated, launchError }
//   engine.evalLine(src, { onOut, onAsk }) → { ok, value, def, incomplete, diags, ... }   (سطر «نهج›»؛ المتغيرات من آخر تشغيل)
//   engine.isIncomplete(src)  هل النص كتلة ناقصة (يحتاج سطرًا آخر)؟
//
// بتطبيق سطح المكتب (Tauri): مفسّر «نهج» الأصلي كعملية بأنابيب (live.rs). الناتج بيوصل قطعةً قطعة، و«اسأل» بتنتظر فعلًا
// جوابك (البروتوكول: علامة U+E002 بعد السؤال). المهلة 10 ث على زمن الحساب فقط: الوقف على سؤال ما بيعدّ.
// بالمتصفح: مفسّر WASM بعامل ويب. الجواب بيتم بإعادة التشغيل: التشغيل بيقف عند «اسأل» الناقصة (needsInput)، والواجهة بتحط
// المؤشر، وعند الجواب بنعيد التشغيل بكل الأجوبة ونرسم الجزء الجديد فقط (البذرة العشوائية ثابتة لكل تشغيل).
import { loadLang0 } from '../../web/lang0.js';

export const DEFAULT_LIMIT_MS = 10000;
let limitMs = DEFAULT_LIMIT_MS;
export const setLimit = (ms) => { limitMs = Math.max(1000, +ms || DEFAULT_LIMIT_MS); };
export const getLimit = () => limitMs;
const tauri = typeof window !== 'undefined' && window.__TAURI_INTERNALS__;
export const isDesktop = !!tauri;
export const engineKind = isDesktop ? 'native' : 'wasm';

const base = { ok: false, stdout: '', diags: [], ms: 0, timedOut: false, stopped: false, truncated: false, launchError: null, needsInput: false };

// فحص الصياغة (بدون تشغيل) على الخيط الرئيسي: سريع ولا يحتاج بايثون
let checker = null;
export async function loadChecker() {
  const bytes = await (await fetch('./lang0.wasm')).arrayBuffer();
  checker = await loadLang0(bytes, { tools: './lang0-tools.wasm' }); // وحدة الأدوات (تحويل بايثون، تنسيق) تُحمَّل كسولًا عند أول طلب
  if (isDesktop) checker.loadTools().catch(() => {}); // بسطح المكتب الملف محلي: حمّله مسبقًا (لا كلفة تنزيل)
  return checker;
}
export const check = (src) => (checker ? checker.check(src).diags : []);
// تحميل وحدة الأدوات (lang0-tools.wasm) عند أول استعمال فقط
/** `(src, style) => { ok, text, diags }` of the tools module (the formatter in a style). */
export const formatStyleFn = () => (src, style) => (checker ? checker.formatStyle(src, style) : { ok: false, text: src, diags: [] });
export const ensureTools = () => (checker ? checker.loadTools() : Promise.resolve(false));
// تحويل نهج إلى بايثون (WASM، نفس المحوّل بالمتصفح وبسطح المكتب). flags: 1 = وضع المسابقة، 2 = صارم
export const toPython = (src, flags = 0) => (checker ? checker.toPython(src, flags) : { ok: false, python: '', diags: [] });
/** هل `src` كتلة ناقصة (عنوان بلا جسم، أو قوس مفتوح)؟ فحص بلا تنفيذ على الخيط الرئيسي. */
export const isIncomplete = (src) => { try { return !!(checker && checker.replEval(src, true).incomplete); } catch { return false; } };

// ───────────── WASM داخل عامل ─────────────
const MAX_PARTIAL = 4 * 1024 * 1024; // نفس سقف الناتج بسطح المكتب
/** عامل ويب وطلبه الحالي. مسرب للبرنامج الظاهر (وجلسته)، ومسرب لفحص الدروس المخفي: نفس الكود، وما بيلمس جلسة المستخدم. */
function makeLane(limit) {
  let worker = null, pending = null, nextId = 1, up = null;
  function spawn() {
    worker = new Worker('./worker.js');
    let isUp; up = new Promise((res) => { isUp = res; });
    worker.onmessage = (e) => {
      if ('ready' in e.data) isUp();
      if (!pending || e.data.id !== pending.id) return;
      if (e.data.stream != null) { // ناتج جزئي والبرنامج لسا شغّال: نحفظه لو انقتل العامل (إيقاف/مهلة)
        if (pending.partial.length < MAX_PARTIAL) pending.partial += e.data.stream;
        return;
      }
      const p = pending; pending = null; clearTimeout(p.timer);
      if (e.data.error) p.resolve({ ...base, launchError: 'تعذّر التشغيل: ' + e.data.error });
      else p.resolve({ ...base, ...e.data.result, ms: Math.round(performance.now() - p.t0) });
    };
    worker.onerror = (e) => {
      isUp();
      if (pending) { const p = pending; pending = null; clearTimeout(p.timer); p.resolve({ ...base, launchError: 'تعذّر تحميل المفسّر: ' + (e.message || '') }); }
    };
  }
  return {
    warm() { if (!worker) spawn(); return up; },
    /** يقتل العامل (إيقاف أو مهلة) وينهي الطلب المعلّق بالعلامة المعطاة. */
    kill(flag) {
      if (!pending) return;
      const p = pending; pending = null; clearTimeout(p.timer);
      worker.terminate(); spawn();
      p.resolve({ ...base, ...flag, stdout: p.partial, ms: Math.round(performance.now() - p.t0) }); // الناتج الجزئي بدل ما يضيع
    },
    /** يقتل العامل نهائيًا بلا إعادة تشغيل (مسرب اللعبة): ينهي الطلب المعلّق كإيقاف ويحرّر العامل. */
    dispose() {
      if (pending) { const p = pending; pending = null; clearTimeout(p.timer); p.resolve({ ...base, stopped: true, stdout: p.partial, ms: Math.round(performance.now() - p.t0) }); }
      if (worker) { worker.terminate(); worker = null; up = null; }
    },
    call(msg, ms) { // ms: مهلة هذا الطلب (وإلا مهلة المسرب)
      if (!worker) spawn();
      return new Promise((resolve) => {
        const id = nextId++;
        pending = { id, resolve, t0: performance.now(), partial: '', timer: setTimeout(() => this.kill({ timedOut: true }), ms ?? limit()) };
        worker.postMessage({ id, ...msg });
      });
    },
  };
}
const mainLane = makeLane(() => limitMs);
/** مسرب جديد بعامل لحاله (سطح الرسم/اللعبة، انظر game.js): ما بيلمس جلسة «نهج›» ولا الكونسول. */
export const newLane = () => makeLane(() => limitMs);

const MARKS = /[\uE000\uE001]/g; // علامتا لون جواب «اسأل» (الواجهة بترسم الجواب بنفسها)
function runWasm({ src, onOut, onAsk }, lane = mainLane) {
  const seed = (Math.random() * 2 ** 32) >>> 0 || 1;
  const answers = [];
  let emitted = '', waiting = null, finished = false, stoppedFlag = false;
  const done = (async () => {
    for (;;) {
      const r = await lane.call({ type: 'run', src, stdin: answers.length ? answers.join('\n') + '\n' : '', seed });
      const out = (r.stdout || '').replace(MARKS, '');
      // الجزء الجديد فقط (ما رسمناه قبل = ناتج الجولة السابقة + صدى الأجوبة اللي رسمها المستخدم بنفسه)
      const delta = out.startsWith(emitted) ? out.slice(emitted.length) : out.slice(Math.min(emitted.length, out.length));
      if (delta) onOut(delta);
      emitted = out;
      if (stoppedFlag) return { ...base, stdout: out, stopped: true, ms: r.ms }; // الناتج الجزئي انرسم: ما يضيع بالإيقاف
      if ((r.needsInput || (r.diags || []).some((d) => d.code === 'X016')) && !r.launchError && !r.timedOut) {
        const a = await new Promise((res) => { waiting = res; onAsk(); });
        waiting = null;
        if (a === null) return { ...base, stopped: true, ms: r.ms };
        answers.push(a);
        emitted += a + '\n'; //صدى الجواب بالناتج (رسمه المستخدم بنفسه)
        continue;
      }
      finished = true;
      return { ...base, ...r, needsInput: false };
    }
  })();
  return {
    done,
    answer(text) { if (waiting) waiting(String(text)); },
    stop() { stoppedFlag = true; if (waiting) waiting(null); else if (!finished) lane.kill({ stopped: true }); },
  };
}

// سطر «نهج›» بالمتصفح. «اسأل» داخل السطر: السطر بيقف بـX016 (needsInput)، الواجهة بتسأل، وبنعيد السطر بجواب زيادة بعد ما
// يرجّع العامل الجلسة لما قبل السطر (replay)، فما تتكرر آثار السطر. الناتج بيتبث جديده بس، زي runWasm.
let evalWaiting = null;
function evalWasm(src, { onOut, onAsk }) {
  const answers = [];
  let emitted = '';
  return (async () => {
    for (;;) {
      const r = await mainLane.call({ type: 'eval', src, stdin: answers.length ? answers.join('\n') + '\n' : '', replay: answers.length > 0 });
      const out = (r.stdout || '').replace(MARKS, '');
      const delta = out.startsWith(emitted) ? out.slice(emitted.length) : out.slice(Math.min(emitted.length, out.length));
      if (delta) onOut(delta);
      emitted = out;
      if (r.needsInput && onAsk && !r.stopped && !r.timedOut && !r.launchError) {
        const a = await new Promise((res) => { evalWaiting = res; onAsk(); });
        evalWaiting = null;
        if (a === null) return { ...r, needsInput: false, stopped: true };
        answers.push(a);
        emitted += a + '\n'; // صدى الجواب (رسمه المستخدم بنفسه)
        continue;
      }
      return r;
    }
  })();
}

// ───────────── المفسّر الأصلي عبر Tauri (تشغيل حيّ بأحداث) ─────────────
const invoke = (cmd, args) => tauri.invoke(cmd, args);
const liveRuns = new Map();
let listening = null, nextLive = Math.floor(Date.now() % 1e9) * 1000;
function ensureListening() {
  if (listening) return listening;
  const handler = tauri.transformCallback((e) => { const ev = e.payload, r = liveRuns.get(ev.id); if (r) r.onEvent(ev); });
  listening = invoke('plugin:event|listen', { event: 'nahj-run', target: { kind: 'Any' }, handler });
  return listening;
}

/** عملية حيّة واحدة: مرحلة التشغيل (phase 'run') ثم مرحلة الجلسة ('idle' ثم 'eval' لكل سطر). */
function nativeProc(src, name, hooks) {
  const id = ++nextLive;
  const p = { id, phase: 'run', exited: false, hooks, ms: 0, resolveRun: null, resolveEval: null, stderr: '' };
  p.runDone = new Promise((res) => { p.resolveRun = res; });
  p.onEvent = (ev) => {
    p.ms = ev.ms ?? p.ms; p.at = performance.now(); p.waiting = ev.kind === 'ask';
    if (ev.kind === 'out') p.hooks.onOut?.(ev.text);
    else if (ev.kind === 'ask') p.hooks.onAsk?.();
    else if (ev.kind === 'ctl') {
      let j = null; try { j = JSON.parse(ev.text); } catch { /* تقرير تالف */ }
      if (p.phase === 'run') { p.phase = 'idle'; p.resolveRun?.({ ...base, ...(j || {}), ms: ev.ms, needsInput: false }); p.resolveRun = null; }
      else if (p.phase === 'eval') { p.phase = 'idle'; p.resolveEval?.({ ...(j || { ok: false, diags: [] }), ms: ev.ms }); p.resolveEval = null; }
    } else if (ev.kind === 'exit') {
      p.exited = true; liveRuns.delete(id);
      const flags = { ms: ev.ms, timedOut: ev.timedOut, stopped: ev.stopped, truncated: ev.truncated };
      const lines = (ev.text || '').split(/\r?\n/).filter(Boolean);
      if (p.resolveRun) { // مات قبل تقرير النهاية
        const hex = ev.code != null ? ' (رمز ' + (ev.code >>> 0).toString(16) + ')' : '';
        const bare = flags.timedOut || flags.stopped || flags.truncated;
        p.resolveRun({ ...base, ...flags, launchError: bare ? null : 'توقّف المفسّر بلا نتيجة' + hex + '. إذا كان السبب بايثون، تأكّد من تثبيت Python 3.14.' + (lines.length ? '\n' + lines.join('\n') : '') });
        p.resolveRun = null;
      }
      if (p.resolveEval) { p.resolveEval({ ok: false, diags: [], ...flags, dead: true }); p.resolveEval = null; }
    }
  };
  liveRuns.set(id, p);
  p.started = ensureListening().then(() => invoke('run_start', { id, src, name, limitMs })).catch((e) => {
    p.exited = true; liveRuns.delete(id);
    p.resolveRun?.({ ...base, launchError: String(e) }); p.resolveRun = null;
  });
  return p;
}
let session = null; // آخر عملية حيّة (للجلسة)

function runNative({ src, name, onOut, onAsk }) {
  session = nativeProc(src, name, { onOut, onAsk });
  const p = session;
  let stopped = false, resolveStop;
  const stopP = new Promise((res) => { resolveStop = res; });
  return {
    done: Promise.race([p.runDone, stopP]),
    answer(text) { if (p.phase !== 'run' && p.phase !== 'eval') return; p.waiting = false; p.at = performance.now(); invoke('run_answer', { id: p.id, text: String(text) }).catch(() => {}); },
    stop() {
      if (stopped) return; stopped = true;
      invoke('run_stop').catch(() => {});
      resolveStop({ ...base, stopped: true, ms: p.waiting || p.phase === 'idle' ? p.ms : p.ms + (performance.now() - (p.at || performance.now())) }); // ما ننتظر موت العملية: «شغّل» يرجع فورًا
      p.hooks = {};
    },
  };
}

async function evalNative(src, hooks) {
  let p = session;
  if (!p || p.exited) { // ما في عملية حيّة (أوقفتها أو ماتت): جلسة فاضية
    p = nativeProc('', 'جلسة.nahj', hooks); session = p;
    const r = await p.runDone;
    if (p.exited) return { ok: false, diags: [], launchError: r.launchError || 'تعذّر بدء الجلسة' };
  }
  p.hooks = hooks; p.phase = 'eval';
  const res = new Promise((resolve) => { p.resolveEval = resolve; });
  invoke('run_eval', { id: p.id, src }).catch(() => { p.phase = 'idle'; p.resolveEval?.({ ok: false, diags: [], dead: true }); });
  return res;
}
function stopEvalNative() { invoke('run_stop').catch(() => {}); }

// ───────────── مترجم x64 (src-tauri/src/x64.rs): برنامج يستعمل مكتبة ليست في المفسّر. متى يُستعمل: x64-run.js ─────────────
export const x64Info = () => invoke('x64_info');
/** يترجم ويشغّل. رفض ميزة قبل التنفيذ يرجع مع buildLog وunsupported. */
export function startX64({ src, name, path, limitMs: limit, onOut, onBuilt, onKept }) {
  const id = ++nextLive;
  session = null; // لا تبقى متغيرات برنامج سابق لسطر «نهج›»
  let settle, stopped = false;
  const done = new Promise((res) => { settle = (r) => { liveRuns.delete(id); res({ ...base, code: null, ...r }); }; });
  liveRuns.set(id, {
    onEvent(ev) {
      if (ev.kind === 'out') { if (!stopped) onOut(ev.text); }
      else if (ev.kind === 'built') onBuilt?.();
      else if (ev.kind === 'kept') onKept?.(ev.text);
      else if (ev.kind === 'buildfail' || ev.kind === 'unsupported') {
        settle(stopped ? { stopped: true } : { buildLog: ev.text, unsupported: ev.kind === 'unsupported' });
      }
      else if (ev.kind === 'exit') settle({ code: ev.code, ms: ev.ms, stopped: ev.stopped, timedOut: ev.timedOut, truncated: ev.truncated, errorLog: (ev.text || '').trim() });
    },
  });
  ensureListening()
    .then(async () => {
      if (stopped) return settle({ stopped: true });
      await invoke('x64_start', { id, src, name, program: path || null, limitMs: limit });
      if (stopped) invoke('run_stop').catch(() => {}); // «أوقف» وصل قبل أن تبدأ العملية
    })
    .catch((e) => settle({ launchError: String(e) }));
  // ننتظر حدث الخروج: «أوقف» ينتهي بعد أن تموت العملية فعلًا
  return { done, stop() { if (stopped) return; stopped = true; invoke('run_stop').catch(() => {}); } };
}

// ───────────── الواجهة العامة ─────────────
export const startRun = (o) => (isDesktop ? runNative(o) : runWasm(o));
export const evalLine = (src, hooks = {}) => (isDesktop ? evalNative(src, { onOut() {}, onAsk() {}, ...hooks }) : evalWasm(src, { onOut() {}, onAsk: null, ...hooks }));
/** إيقاف سطر جلسة يشتغل (Ctrl+C أثناء «نهج›»). */
export function stopEval() { if (isDesktop) stopEvalNative(); else if (evalWaiting) evalWaiting(null); else mainLane.kill({ stopped: true }); }
/** جواب «اسأل» داخل سطر جلسة. */
export function answerEval(text) {
  if (isDesktop) { if (session) invoke('run_answer', { id: session.id, text: String(text) }).catch(() => {}); }
  else if (evalWaiting) evalWaiting(String(text));
}
// تسخين العامل حتى يكون أول تشغيل سريعًا
export const warm = () => { if (!isDesktop) mainLane.warm(); };

// ───────────── تشغيل مخفي (فحص الدروس) ─────────────
// نفس مسار «شغّل» و«اسأل» (runWasm) بعامل لحاله: ما بيطبع بالناتج وما بيلمس جلسة «نهج›». مهلة لكل جولة.
// بسطح المكتب كمان هون (نفس الآلة بويب أسمبلي)، لأن العملية الحيّة هناك وحدة وفيها جلسة المستخدم.
const HIDDEN_MS = 2000, MAX_ASKS = 20;
const hiddenLane = makeLane(() => HIDDEN_MS);
let hiddenNow = null;
export const warmHidden = () => { hiddenLane.warm(); };
export const stopHidden = () => { hiddenNow?.stop(); hiddenNow = null; };
/** answers: الأجوبة بالترتيب، وآخرها بيتكرر. بيرجّع { ok, diags, out, after (الناتج بعد آخر جواب), asks, ... } بلا صدى الأجوبة. */
export async function runHidden(src, answers = []) {
  stopHidden();
  await hiddenLane.warm(); // تحميل المفسّر مش من المهلة
  let out = '', after = '', asks = 0, endless = false;
  const run = runWasm({
    src,
    onOut: (t) => { out += t; after += t; },
    onAsk: () => {
      asks++; after = '';
      if (asks > MAX_ASKS) { endless = true; run.stop(); return; }
      run.answer(answers[Math.min(asks, answers.length) - 1] ?? '');
    },
  }, hiddenLane);
  hiddenNow = run;
  const r = await run.done;
  if (hiddenNow === run) hiddenNow = null;
  return { ...r, out, after, asks, timedOut: r.timedOut || endless };
}
