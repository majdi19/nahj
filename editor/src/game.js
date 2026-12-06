// سطح الرسم واللعب (تجربة معزولة، العقد v0). برنامج نهج بيعرّف:
//   ليكن لعبة = ...                  الحالة الأولى
//   عرّف تقدّم ل مع مفتاح            بيرجّع الحالة الجديدة
//   عرّف اعرض ل                      بيرسم بدوال «استخدم لوحة» (المحرك بيجمّعها: result.draw)
// المحرر بيشغّل البرنامج مرة وحدة بجلسة (عامل ويب لحاله)، وبعدين حوالي 30 مرة بالثانية بينفّذ سطرين بنفس الجلسة:
//   لعبة = تقدّم لعبة مع "<مفتاح>"   ثم   اعرض لعبة
// صيغة قديمة داخلية، بتضل شغّالة لحد ما تنشال (قرارات/مقترح-الرسم.md): الأسطر المطبوعة اللي بتبدأ بـ@ أوامر رسم (الأصل أعلى اليسار، س إلى اليمين، ص إلى الأسفل، الألوان #rrggbb):
//   @مسح لون · @مستطيل س ص عرض ارتفاع لون · @دائرة س ص نق لون · @خط س1 ص1 س2 ص2 عرض لون · @نص س ص حجم لون باقي_السطر
// (@نص: س مركز النص أفقيًا، ص منتصفه عموديًا، والنص عربي من اليمين). الإطار بينرسم كامل أو ما بينرسم: نحلّل كل الأسطر أول.
import * as engine from './engine.js';
import { W as word, FORM } from './generated-words.js';

export const W = 640, H = 480, FPS = 30, FRAME_MS = 1000 / FPS;
export const FRAME_LIMIT_MS = 1500; // إطار واحد أطول من هيك = حلقة لا تنتهي غالبًا: بنقتل العامل
export const MAX_COMMANDS = 20000;
const KEYS = { ArrowRight: 'يمين', ArrowLeft: 'يسار', ArrowUp: 'فوق', ArrowDown: 'تحت', ' ': 'مسافة' };

// ───────────── كشف برنامج لعبة ─────────────
// نشيل التشكيل والتطويل ونوحّد الألف: عرّف/عرف، تقدّم/تقدم، اعرض/أعرض
const plain = (s) => s.replace(/[ً-ْٰـ]/g, '').replace(/[أإآ]/g, 'ا');
const LET = `(?:${plain(word('kw.let'))}|${plain(FORM('kw.let'))})`, DEFINE = plain(word('kw.define')), WITH = plain(word('kw.with'));
const GAME = [`^${LET}\\s+لعبة\\s*=`, `^${DEFINE}\\s+تقدم\\s+\\S+\\s+${WITH}\\s+\\S+`, `^${DEFINE}\\s+اعرض\\s+\\S+`].map((s) => new RegExp(s, 'm'));
/** هل النص يعرّف `لعبة` (على مستوى البرنامج) و`تقدّم` و`اعرض`؟ */
export function isGameSource(src) {
  const t = plain(String(src));
  return GAME.every((re) => re.test(t));
}

// ───────────── تحليل الإطار ─────────────
const COLOR = /^#[0-9a-fA-F]{6}$/;
const NAMES = {
  'مسح': { nums: 0, tail: 'لون', usage: 'لون' },
  'مستطيل': { nums: 4, tail: 'لون', usage: 'س ص عرض ارتفاع لون' },
  'دائرة': { nums: 3, tail: 'لون', usage: 'س ص نصف_القطر لون' },
  'خط': { nums: 5, tail: 'لون', usage: 'س1 ص1 س2 ص2 عرض لون' },
  'نص': { nums: 3, tail: 'نص', usage: 'س ص حجم لون النص' },
};
export const DRAW_NAMES = Object.keys(NAMES);
// الصيغة الداخلية لحزمة «لوحة» (حزم/لوحة) بالمحركات اللي ما بتجمّع الأوامر: القلم والسماكة هون، وبيرجعوا للأصل كل إطار.
const PEN_START = '#ffffff', WIDTH_START = 2;
const PEN_FORMS = {
  'دائرة_ق': { op: 'دائرة', nums: 3, who: 'دائرة' },
  'خط_ق': { op: 'خط', nums: 4, who: 'خط' },
  'مستطيل_ق': { op: 'مستطيل', nums: 4, who: 'مستطيل' },
  'كلام_ق': { op: 'نص', nums: 3, who: 'كلام', text: true },
};
// أرقام الأوامر بسجلات المحرك (lang0/src/stdlib/lawha.rs)
const OPS = ['مسح', 'مستطيل', 'دائرة', 'خط', 'نص'], RECORD = 9;
const OP_NUMS = [0, 4, 3, 5, 3];
const USAGE = Object.fromEntries(Object.entries(NAMES).map(([k, v]) => [k, v.usage]));
export class DrawError extends Error {
  constructor(msg, help) { super(msg); this.help = help; }
}
/** ناتج الإطار → قائمة أوامر. لو في أمر غلط بيرمي DrawError برسالة عربية واضحة (والإطار كله ما بينرسم). */
export function parseFrame(stdout, draw) {
  const cmds = [];
  // draw: أوامر «لوحة» اللي جمّعها المحرك (بلا نص): كل سجل فيه كم سطر كان مطبوع قبله، فالترتيب مع أسطر «@» بيضل صح
  let at = 0, pen = PEN_START, width = WIDTH_START;
  const nums = draw?.nums, strings = draw?.strings;
  const collected = (before) => {
    for (; nums && at < nums.length && nums[at + 1] <= before; at += RECORD) {
      if (cmds.length >= MAX_COMMANDS) throw tooMany();
      const op = nums[at], n = [];
      for (let i = 0; i < OP_NUMS[op]; i++) n.push(nums[at + 2 + i]);
      const t = nums[at + 8];
      cmds.push(op === 0 ? { op: OPS[0], c: strings[nums[at + 7]] } : { op: OPS[op], n, c: strings[nums[at + 7]], t: t < 0 ? '' : strings[t] });
    }
  };
  if (nums && !stdout.includes('@')) { collected(Infinity); return cmds; }
  const lines = stdout.split('\n');
  for (let n = 0; n < lines.length; n++) {
    const line = lines[n].replace(/\r$/, '');
    collected(n);
    if (line[0] !== '@') continue;
    const where = (why) => new DrawError(`في أمر الرسم «${line.length > 70 ? line.slice(0, 70) + '…' : line}» خطأ: ${why}`, 'الشكل الصحيح: ' + Object.keys(USAGE).map((k) => `@${k} ${USAGE[k]}`).join(' · '));
    const m = /^@(\S+)(?:\s+(.*))?$/.exec(line);
    const name = m && m[1];
    // الصيغة الداخلية للمحركات اللي ما بتجمّع: محرك الصفحة المنشورة بيجمّع دايمًا، فبناؤها بيشيلها (__PUBLISHED__)
    if (typeof __PUBLISHED__ === 'undefined' && (name === 'قلم' || name === 'سماكة')) {
      const v = (m[2] || '').trim();
      if (name === 'قلم') {
        if (!COLOR.test(v)) throw new DrawError(`«قلم»: اللون «${v}» يجب أن يكون مثل #ff8800`);
        pen = v;
      } else {
        if (!v || !(Number(v) >= 0) || !Number.isFinite(Number(v))) throw new DrawError(`«سماكة» يجب أن تكون عددًا، صفرًا أو أكثر، لا «${v}».`);
        width = Number(v);
      }
      continue;
    }
    if (cmds.length >= MAX_COMMANDS) throw tooMany();
    if (typeof __PUBLISHED__ === 'undefined' && Object.hasOwn(PEN_FORMS, name || '')) { cmds.push(penCommand(PEN_FORMS[name], m[2] || '', pen, width)); continue; }
    if (!name || !(name in USAGE)) throw where(`الأمر «@${name || ''}» غير معروف`);
    const rest = m[2] || '';
    const spec = NAMES[name];
    if (name === 'مسح') {
      const c = rest.trim();
      if (!c) throw where('اللون ناقص');
      if (!COLOR.test(c)) throw where(`يجب أن يكون اللون «${c}» مثل #ff8800`);
      cmds.push({ op: name, c });
      continue;
    }
    const need = spec.nums + 1; // الأرقام ثم اللون
    const toks = rest.trim().split(/\s+/).filter(Boolean);
    let tail = '';
    if (spec.tail === 'نص') { // النص = باقي السطر بعد اللون (بمسافاته)
      const mm = new RegExp('^\\s*' + '(\\S+)\\s+'.repeat(need - 1) + '(\\S+)(?:\\s(.*))?$').exec(rest);
      if (mm) { toks.length = 0; toks.push(...mm.slice(1, need + 1)); tail = mm[need + 1] || ''; }
    }
    if (toks.length < need || (spec.tail !== 'نص' && toks.length > need)) throw where(toks.length < need ? 'القيم ناقصة' : 'القيم أكثر من اللازم');
    const nums = toks.slice(0, spec.nums).map(Number);
    const bad = toks.slice(0, spec.nums).findIndex((t, i) => !t || !Number.isFinite(nums[i]));
    if (bad >= 0) throw where(`«${toks[bad]}» ليس رقمًا`);
    const c = toks[spec.nums];
    if (!COLOR.test(c)) throw where(`يجب أن يكون اللون «${c}» مثل #ff8800`);
    if (name === 'دائرة' && nums[2] < 0) throw where('يجب أن يكون نصف القطر صفرًا أو أكثر');
    if (name === 'خط' && nums[4] < 0) throw where('يجب أن يكون عرض الخط صفرًا أو أكثر');
    if (name === 'نص' && nums[2] <= 0) throw where('يجب أن يكون حجم الخط أكبر من صفر');
    cmds.push({ op: name, n: nums, c, t: tail });
  }
  collected(Infinity);
  return cmds;
}
const tooMany = () => new DrawError(`في الإطار أوامر رسم كثيرة (أكثر من ${MAX_COMMANDS}).`, 'قلّل الأشكال في الإطار الواحد.');
/** سطر من أسطر حزمة «لوحة»: أرقام (والكلام بآخره)، واللون من القلم. الرسالة بتسمّي الدالة اللي انكتبت بالبرنامج. */
function penCommand(form, rest, pen, width) {
  const parts = rest.split(' ');
  const toks = parts.slice(0, form.nums);
  const nums = toks.map(Number);
  const bad = toks.findIndex((t, i) => !t || !Number.isFinite(nums[i]));
  if (bad >= 0 || toks.length < form.nums || (!form.text && parts.length > form.nums)) throw new DrawError(`«${form.who}»: يجب أن تكون القيم أعدادًا، والذي وصل «${rest}».`);
  if (form.op === 'دائرة' && nums[2] < 0) throw new DrawError('«دائرة»: نصف القطر يجب أن يكون صفرًا أو أكثر.');
  if (form.op === 'نص' && nums[2] <= 0) throw new DrawError('«كلام»: حجم الخط يجب أن يكون أكبر من صفر.');
  if (form.op === 'خط') nums.push(width);
  return { op: form.op, n: nums, c: pen, t: form.text ? parts.slice(form.nums).join(' ') : '' };
}

const FONT = '"IBM Plex Sans Arabic", "Noto Kufi Arabic", "Noto Naskh Arabic", system-ui, sans-serif';
/** يرسم قائمة أوامر محلَّلة (ما بترمي: كلها مفحوصة قبل). */
export function drawCommands(ctx, cmds) {
  ctx.save();
  ctx.direction = 'rtl'; ctx.textAlign = 'center'; ctx.textBaseline = 'middle'; ctx.lineCap = 'round';
  for (const k of cmds) {
    const n = k.n;
    switch (k.op) {
      case 'مسح': ctx.fillStyle = k.c; ctx.fillRect(0, 0, W, H); break;
      case 'مستطيل': ctx.fillStyle = k.c; ctx.fillRect(n[0], n[1], n[2], n[3]); break;
      case 'دائرة': ctx.fillStyle = k.c; ctx.beginPath(); ctx.arc(n[0], n[1], n[2], 0, Math.PI * 2); ctx.fill(); break;
      case 'خط': ctx.strokeStyle = k.c; ctx.lineWidth = n[4]; ctx.beginPath(); ctx.moveTo(n[0], n[1]); ctx.lineTo(n[2], n[3]); ctx.stroke(); break;
      case 'نص': ctx.fillStyle = k.c; ctx.font = `500 ${n[2]}px ${FONT}`; ctx.fillText(k.t, n[0], n[1]); break;
    }
  }
  ctx.restore();
}

// ───────────── التشغيل ─────────────
/**
 * initGame({ stage, canvas, errBox, hint, ui: { setStatus, setRunning, renderError(diag) → عنصر, onShow(), onHide() } })
 * game.detect(src) · game.start(src) · game.stop() · game.hide() · game.active · game.stats()
 */
export function initGame({ stage, canvas, errBox, hint, ui }) {
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  canvas.width = W * dpr; canvas.height = H * dpr;
  const ctx = canvas.getContext('2d');
  ctx.scale(dpr, dpr);
  const blank = () => { ctx.fillStyle = '#000'; ctx.fillRect(0, 0, W, H); };
  blank();

  let lane = null, token = 0, wake = null;
  let held = null, lastSent = '', presses = []; // presses: كل ضغطة جديدة (ولو أقصر من إطار) بتنتظر دورها
  const frames = []; // قياسات كل إطار: { total, eval, parse, draw, cmds }
  let shown = 0, fpsAt = 0, fpsN = 0;

  const showError = (title, help, diag) => {
    errBox.replaceChildren(ui.renderError(diag || { severity: 'error', message: title, help }));
    errBox.hidden = false;
  };
  const clearError = () => { errBox.hidden = true; errBox.replaceChildren(); };
  const setHint = (t) => { hint.textContent = t; };

  // كل إطار بياخد مفتاحًا واحدًا. الضغطة الجديدة بتوصل كإطار «مفتاح» وقبلها إطار غيره، حتى تحسّها اللعبة حافة (ضغطتين سريعتين
  // ورا بعض ما بتصيروا ضغطة وحدة)؛ والمفتاح المحتجز بيستمر بلا فاصل.
  function takeKey() {
    if (presses.length) {
      const k = presses[0];
      if (lastSent === k) { lastSent = ''; return ''; } // إطار فاصل
      presses.shift(); lastSent = k; return k;
    }
    lastSent = held || '';
    return lastSent;
  }
  const down = (e) => {
    const k = KEYS[e.key];
    if (!k) return;
    e.preventDefault();
    if (e.repeat) return;
    held = k;
    if (presses.length < 4) presses.push(k);
  };
  const up = (e) => { const k = KEYS[e.key]; if (k && held === k) held = null; };
  const blur = () => { held = null; };
  canvas.addEventListener('keydown', down);
  canvas.addEventListener('keyup', up);
  canvas.addEventListener('blur', blur);
  canvas.addEventListener('pointerdown', () => canvas.focus());

  // التبويب المخفي: الحلقة بتنام، وبترجع لما يظهر
  document.addEventListener('visibilitychange', () => {
    if (!game.active) return;
    if (document.hidden) ui.setStatus('اللعبة متوقفة مؤقتًا (التبويب مخفي)');
    else { ui.setStatus('اللعبة تعمل', 'busy'); wake?.(); }
  });

  function finish(msgStatus, cls) {
    token++; // أي حلقة شغّالة بتنتهي
    if (lane) { lane.dispose(); lane = null; } // تحرير العامل
    game.active = false;
    wake?.();
    ui.setRunning(false);
    ui.setStatus(msgStatus || '', cls);
    setHint('');
  }

  async function loop(my) {
    let next = performance.now();
    for (;;) {
      if (my !== token) return;
      if (document.hidden) { await new Promise((r) => { wake = r; }); wake = null; next = performance.now(); continue; }
      const t0 = performance.now();
      const key = takeKey();
      const r = await lane.call({ type: 'frame', src: `لعبة = تقدّم لعبة ${word('kw.with')} "${key}"\nاعرض لعبة` }, FRAME_LIMIT_MS);
      if (my !== token) return;
      const tEval = performance.now();
      if (r.timedOut) { finish('توقفت اللعبة: طال الإطار', 'err'); showError('استغرق إطار واحد أكثر من ثانية ونصف، فأُوقفت اللعبة', 'الأرجح أنّ هناك حلقة لا تنتهي داخل «تقدّم» أو «اعرض».'); return; }
      if (r.launchError || !r.ok) { // خطأ وقت التشغيل: ما بنكمّل بإطارات غلط
        finish('توقفت اللعبة: خطأ', 'err');
        const d = (r.diags || []).find((x) => x.severity !== 'warning');
        if (d) showError('', '', d); else showError(r.launchError || 'خطأ غير معروف أثناء الإطار', '');
        return;
      }
      let cmds;
      try { cmds = parseFrame(r.stdout || '', r.draw); }
      catch (err) {
        if (!(err instanceof DrawError)) throw err;
        finish('توقفت اللعبة: أمر رسم خاطئ', 'err');
        showError(err.message, err.help); // آخر إطار سليم بيضل ظاهر
        return;
      }
      const tParse = performance.now();
      drawCommands(ctx, cmds);
      const tDraw = performance.now();
      shown++; fpsN++;
      if (frames.length < 5000) frames.push({ total: tDraw - t0, eval: tEval - t0, parse: tParse - tEval, draw: tDraw - tParse, cmds: cmds.length, worker: r.ms });
      if (tDraw - fpsAt >= 1000) { setHint(`${fpsN} إطارًا في الثانية`); fpsAt = tDraw; fpsN = 0; }
      next += FRAME_MS;
      const wait = next - performance.now();
      if (wait < -4 * FRAME_MS) next = performance.now(); // متأخرين كثير: ما بنلحق، بنكمّل من الآن
      if (wait > 0) await new Promise((res) => setTimeout(res, wait));
    }
  }

  const game = {
    active: false,
    detect: isGameSource,
    get shown() { return shown; },
    stats() {
      const t = frames.map((f) => f.total).sort((a, b) => a - b);
      const q = (p) => (t.length ? t[Math.min(t.length - 1, Math.floor(p * t.length))] : 0);
      return { n: t.length, median: q(0.5), p95: q(0.95), frames };
    },
    async start(src) {
      this.stop(); // لعبة سابقة
      const my = ++token;
      frames.length = 0; shown = 0; fpsAt = performance.now(); fpsN = 0; held = null; presses = []; lastSent = '';
      clearError(); blank();
      stage.hidden = false; ui.onShow();
      game.active = true;
      ui.setRunning(true);
      ui.setStatus('جارٍ تحميل اللعبة…', 'busy');
      lane = engine.newLane();
      const myLane = lane;
      await document.fonts.load(`500 20px "IBM Plex Sans Arabic"`).catch(() => {});
      const r = await myLane.call({ type: 'run', src, stdin: '', seed: (Math.random() * 2 ** 32) >>> 0 || 1, quiet: true });
      if (my !== token) return;
      if (r.timedOut) { finish('توقفت اللعبة: طال التحميل', 'err'); showError('استغرق التشغيل الأول أكثر من اللازم', 'الأرجح أنّ هناك حلقة لا تنتهي خارج الدوال.'); return; }
      if (r.launchError || !r.ok) {
        finish('توقفت اللعبة: خطأ', 'err');
        const d = (r.diags || []).find((x) => x.severity !== 'warning');
        if (d) showError('', '', d); else showError(r.launchError || 'تعذّر تشغيل البرنامج', '');
        return;
      }
      ui.setStatus('اللعبة تعمل', 'busy');
      canvas.focus();
      loop(my);
    },
    stop() {
      if (!game.active) return false;
      finish('توقفت اللعبة');
      return true;
    },
    /** يخفي السطح (وقت تشغيل برنامج عادي). */
    hide() { this.stop(); if (!stage.hidden) { stage.hidden = true; clearError(); ui.onHide(); } },
  };
  return game;
}
