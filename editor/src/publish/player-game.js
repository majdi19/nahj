// اللعبة بالصفحة المنشورة: نفس عقد سطح المحرر (src/game.js): برنامج بيعرّف الحالة و«تقدّم» و«اعرض»، وحوالي 30 إطارًا
// بالثانية بيتنفذ سطرين بنفس الجلسة. التحليل والرسم من game.js نفسه. المفاتيح: الأسهم والمسافة، وأزرار عالشاشة للمس.
import { W, H, FRAME_MS, FRAME_LIMIT_MS, parseFrame, drawCommands, DrawError } from '../game.js';

const KEYS = { ArrowRight: 'يمين', ArrowLeft: 'يسار', ArrowUp: 'فوق', ArrowDown: 'تحت', ' ': 'مسافة' };
// الأزرار: المفتاح، شكله، واسمه
const PAD = [['ArrowUp', '▲'], ['ArrowLeft', '◀'], ['ArrowRight', '▶'], ['ArrowDown', '▼'], [' ', 'مسافة']];

/** ui: { data, $, spawn() → عامل مهيّأ, setState, say, error(title, rows), showErrors(report), state, again, halt } */
export function runGame(ui) {
  const { data, $, state, say } = ui;
  const canvas = Object.assign(document.createElement('canvas'), { id: 'stage' });
  canvas.setAttribute('role', 'img'); canvas.setAttribute('aria-label', 'سطح اللعبة');
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  canvas.width = W * dpr; canvas.height = H * dpr;
  const ctx = canvas.getContext('2d');
  ctx.scale(dpr, dpr);
  const pad = Object.assign(document.createElement('div'), { id: 'pad' });
  $('out').before(canvas, pad);

  // «وقّف» وأزرار اللعبة بيضلّوا مكانهم (الصفحة ما بتنط)، وبيتعطّلوا لما اللعبة تكون واقفة
  const setState = (s) => {
    ui.setState(s);
    ui.halt.hidden = false; ui.halt.disabled = s !== 'playing';
    for (const b of pad.children) b.disabled = s !== 'playing';
  };

  let worker = null, token = 0, nextId = 0, held = null, lastSent = '', presses = [], wake = null;
  const press = (k) => { held = k; if (presses.length < 4) presses.push(k); };
  const release = (k) => { if (held === k) held = null; };
  // كل إطار بياخد مفتاحًا واحدًا، وضغطتين سريعتين لنفس المفتاح بينهم إطار فاضي (متل المحرر)
  function takeKey() {
    if (presses.length) {
      const k = presses[0];
      if (lastSent === k) { lastSent = ''; return ''; }
      presses.shift(); lastSent = k; return k;
    }
    lastSent = held || '';
    return lastSent;
  }
  addEventListener('keydown', (e) => { const k = KEYS[e.key]; if (!k) return; e.preventDefault(); if (!e.repeat) press(k); });
  addEventListener('keyup', (e) => { const k = KEYS[e.key]; if (!k) return; e.preventDefault(); release(k); });
  addEventListener('blur', () => { held = null; });
  for (const [key, label] of PAD) {
    const k = KEYS[key], b = Object.assign(document.createElement('button'), { type: 'button', textContent: label });
    b.dataset.key = key === ' ' ? 'space' : key; b.setAttribute('aria-label', k);
    b.addEventListener('pointerdown', (e) => { e.preventDefault(); b.setPointerCapture?.(e.pointerId); press(k); });
    for (const end of ['pointerup', 'pointercancel', 'lostpointercapture']) b.addEventListener(end, () => release(k));
    b.addEventListener('contextmenu', (e) => e.preventDefault());
    pad.append(b);
  }
  document.addEventListener('visibilitychange', () => { if (!document.hidden) wake?.(); });

  const end = () => { token++; worker?.terminate(); worker = null; wake?.(); setState('done'); };
  const fail = (title, rows) => { end(); state.ok = false; ui.error(title, rows); say(''); };
  /** طلب واحد للعامل بمهلة. null = طوّل (حلقة لا تنتهي غالبًا) */
  function call(msg, ms) {
    const id = ++nextId, w = worker;
    return new Promise((resolve) => {
      const timer = setTimeout(() => resolve(null), ms);
      w.onmessage = (e) => { if (e.data.id !== id || e.data.stream != null) return; clearTimeout(timer); resolve(e.data); };
      w.onerror = (e) => { e.preventDefault?.(); clearTimeout(timer); resolve({ error: e.message }); };
      w.postMessage({ id, ...msg });
    });
  }
  const broken = (m) => {
    if (!m) return fail('طال الإطار كثيرًا، فأُوقفت اللعبة', ['الأرجح أنّ هناك حلقة لا تنتهي.']);
    if (m.error) return fail('توقفت اللعبة بسبب مشكلة في التشغيل', [String(m.error)]);
    end(); state.ok = false; ui.showErrors(m.result); say('');
  };

  async function start() {
    end();
    const my = token;
    held = null; presses = []; lastSent = ''; state.frames = 0; state.last = []; state.ok = null; state.codes = [];
    $('errors').replaceChildren();
    worker = ui.spawn();
    setState('playing'); say('جارٍ تحميل اللعبة…');
    const first = await call({ type: 'start', src: data.src, seed: (Math.random() * 2 ** 32) >>> 0 || 1 }, 10000);
    if (my !== token) return;
    if (!first?.result?.ok) return broken(first);
    say('الأسهم والمسافة، أو الأزرار تحت اللعبة.');
    let next = performance.now();
    while (my === token) {
      if (document.hidden) { await new Promise((r) => { wake = r; }); wake = null; next = performance.now(); continue; }
      const m = await call({ type: 'frame', src: data.game.before + takeKey() + data.game.after }, FRAME_LIMIT_MS);
      if (my !== token) return;
      if (!m?.result?.ok) return broken(m);
      let cmds;
      try { cmds = parseFrame(m.result.stdout || '', m.result.draw); drawCommands(ctx, cmds); }
      catch (e) { if (!(e instanceof DrawError)) throw e; return fail(e.message, [e.help]); }
      state.frames++; state.last = cmds; // أوامر آخر إطار (بيقراها فحص الصفحة)
      next += FRAME_MS;
      const wait = next - performance.now();
      if (wait < -4 * FRAME_MS) next = performance.now();
      if (wait > 0) await new Promise((r) => setTimeout(r, wait));
    }
  }

  ui.again.addEventListener('click', () => { ui.again.blur(); start(); });
  ui.halt.addEventListener('click', () => { if (state.status !== 'playing') return; end(); state.codes = ['stopped']; say('أُوقفت اللعبة.'); });
  start();
}
