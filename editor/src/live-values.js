// قطعة «قيم حيّة»: قيمة السطر جنبه بعد ما توقف عن الكتابة. مطفية بالعادي (إعداد «liveValues»).
// التشغيل بعامل لحاله (live-worker.js)، والتحليل بـlive-values-plan.js. نص المحرر ما بيتغيّر: كتابة جنب السطر بس.
// وهي مطفية: ما في عامل ولا مؤقّت، وكل ضغطة بتكلّف فحص متغيّر واحد.
import { StateEffect, StateField } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin } from '@codemirror/view';
import { lineDir } from './lang-mode.js';

const DEBOUNCE_MS = 90;   // من آخر ضغطة لبداية التشغيل: القيم لازم تبان خلال 250
const RUN_CAP_MS = 200;   // مهلة التشغيل نفسه (تحميل المفسّر مش منها)
const LOAD_CAP_MS = 8000;
const MAX_LINES = 2000, MAX_CHARS = 100000;
const SHOW = 60;          // محارف معروضة من القيمة
const TOO_LONG = 'استغرق البرنامج وقتًا طويلًا أو طبع كثيرًا';

// ───── الزينة ─────
// مش عنصر داخل السطر (كودميرور بيقيس المؤشر عليه، فبآخر سطر من اليمين بينرسم المؤشر بالطرف التاني): صنف للسطر
// وكتابة بـ::after من CSS. فما هي من النص ولا من الـDOM تبعه: ما بتنتسخ، وما بتأثر على المؤشر ولا على ترتيب الحروف.
const setLive = StateEffect.define();

const LRI = '⁦', RLI = '⁧', PDI = '⁩'; // عزل الاتجاه: القيمة ما بتعيد ترتيب إشي حواليها
const iso = (text, ltr) => (ltr ? LRI : RLI) + text + PDI;

const cut = (s) => { const a = [...s.replace(/\n/g, ' ⏎ ')]; return a.length > SHOW ? a.slice(0, SHOW).join('') + '…' : a.join(''); };

/** النص اللي جنب السطر: «= قيمة» أو «← مطبوع» أو «س = آخر قيمة ×العدد» */
function label(r) {
  const value = cut(r.text);
  const head = r.kind === 'print' ? '←' : r.kind === 'loop' ? iso(r.name, false) + ' =' : '=';
  // رقم لحاله (حتى السالب) من اليسار، وغيره بنفس قاعدة اتجاه لوحة الناتج
  const shown = iso(value, /^-?[\d.]+$/.test(value) || lineDir(value) === 'ltr');
  return head + ' ' + shown + (r.count > 1 ? ' ' + iso('×' + r.count, true) : '');
}

function build(state, values) {
  const decos = [];
  for (const r of values) {
    if (r.line > state.doc.lines) continue;
    decos.push(Decoration.line({ class: 'cm-live', attributes: { 'data-live': label(r) } }).range(state.doc.line(r.line).from));
  }
  return Decoration.set(decos, true);
}

const field = StateField.define({
  create: () => Decoration.none,
  update(v, tr) {
    if (tr.docChanged) v = Decoration.none; // القيم القديمة بتختفي مع أول حرف
    for (const e of tr.effects) if (e.is(setLive)) v = build(tr.state, e.value);
    return v;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const theme = EditorView.baseTheme({
  '.cm-line.cm-live::after': {
    content: 'attr(data-live)', display: 'inline-block', verticalAlign: 'top', direction: 'rtl', unicodeBidi: 'isolate',
    maxWidth: 'min(26ch, 30vw)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'pre', paddingInline: '1ch',
    marginInlineStart: '1.5ch', borderRadius: '6px', background: 'color-mix(in srgb, var(--muted) 12%, transparent)',
    color: 'var(--muted)', fontStyle: 'normal', fontWeight: 'normal', userSelect: 'none',
  },
});

// ───── العامل والدور ─────
let on = false, worker = null, job = null, nextId = 0, note = null;
const plugins = new Set();
const queue = new Set();

function say(text) {
  if (!note) return;
  note.textContent = note.title = text ? 'القيم الحيّة: ' + text : '';
  note.hidden = !text; note.style.display = text ? 'inline-block' : 'none';
}

function reason(m) {
  if (m.skip === 'errors') return 'تظهر حين يخلو البرنامج من الأخطاء';
  if (m.skip === 'input') return `لا يُشغَّل هنا برنامج يسأل («${m.word}»)`;
  if (m.skip === 'effect') return `لا يُشغَّل هنا برنامج فيه «${m.word}»`;
  if (m.skip === 'import') return `لا يُشغَّل هنا برنامج يستخدم «${m.word}»`;
  if (m.skip === 'unknown') return `لا يمكن التشغيل: «${m.word}» غير معروف`;
  if (m.fail === 'flood') return TOO_LONG;
  if (m.fail) return 'تعذّر تشغيله';
  return m.errorLine ? `توقف البرنامج بخطأ في السطر ${m.errorLine}` : '';
}

function spawn() {
  worker = new Worker('./live-worker.js');
  worker.onmessage = (e) => {
    const m = e.data;
    if (!job || m.id !== job.id) return;
    clearTimeout(job.timer);
    if (m.started) { job.timer = setTimeout(() => { drop(); say(TOO_LONG); pump(); }, RUN_CAP_MS); return; }
    const { view, doc } = job;
    job = null;
    if (m.fail) { worker.terminate(); spawn(); } // المفسّر ممكن يكون بحالة خربانة: نسخة جديدة
    if (view.state.doc === doc) { view.dispatch({ effects: setLive.of(m.values || []) }); say(reason(m)); }
    pump();
  };
  worker.onerror = (e) => { e.preventDefault?.(); worker?.terminate(); worker = null; if (job) clearTimeout(job.timer); job = null; say('تعذّر تشغيله'); };
}
/** يلغي التشغيل الحالي فورًا (إذا في)، ويجهّز عاملًا جديدًا */
function drop() {
  if (!job) return;
  clearTimeout(job.timer); job = null;
  worker?.terminate(); worker = null;
  if (on) spawn();
}
function pump() {
  if (!on || job) return;
  for (const p of queue) {
    queue.delete(p);
    const { view } = p, doc = view.state.doc;
    if (doc.lines > MAX_LINES || doc.length > MAX_CHARS) { say('الملف كبير'); continue; }
    if (!worker) spawn();
    job = { id: ++nextId, p, view, doc, timer: setTimeout(() => { drop(); say('تعذّر تشغيله'); }, LOAD_CAP_MS) };
    worker.postMessage({ id: job.id, src: doc.toString() });
    return;
  }
}

const runner = ViewPlugin.fromClass(class {
  constructor(view) {
    this.view = view; this.timer = 0; plugins.add(this);
    if (on) this.schedule(DEBOUNCE_MS);
    else if (view.state.field(field).size) queueMicrotask(() => this.clear()); // لسان رجع بقيم من قبل ما نطفي
  }
  update(u) {
    if (!on || !u.docChanged) return;
    if (job && job.p !== this) queue.add(job.p); // تشغيل الجهة التانية انقطع بسببنا: بيرجع لدوره
    drop(); say(''); queue.delete(this);
    this.schedule(DEBOUNCE_MS);
  }
  schedule(ms) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      if (this.view.composing) { this.schedule(DEBOUNCE_MS); return; } // وسط تركيب حرف: بنستنى
      queue.add(this); pump();
    }, ms);
  }
  clear() { if (plugins.has(this) && this.view.state.field(field).size) this.view.dispatch({ effects: setLive.of([]) }); }
  destroy() { clearTimeout(this.timer); plugins.delete(this); queue.delete(this); if (job?.view === this.view) drop(); }
});

export const liveValues = [field, runner, theme];

function setOn(v) {
  if (v === on) return;
  on = v;
  if (on) {
    spawn(); // تسخين: تحميل المفسّر قبل أول طلب
    for (const p of plugins) p.schedule(0);
    return;
  }
  for (const p of plugins) { clearTimeout(p.timer); p.clear(); }
  queue.clear();
  if (job) clearTimeout(job.timer);
  job = null; worker?.terminate(); worker = null;
  say('');
}

// «العرض» بيشغّلها مؤقتًا بلا ما يلمس إعداد المستخدم: المطلوب = إعداده أو الحجز
let held = false, wanted = false;
export function holdLiveValues(v) { held = !!v; setOn(wanted || held); }

export function initLiveValues({ settings, commands }) {
  note = document.createElement('span');
  note.id = 'lv-note'; note.setAttribute('role', 'status'); note.hidden = true;
  note.style.cssText = 'color:var(--muted);font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;min-width:0;max-width:min(48ch,45vw);margin-inline-end:12px;display:none;vertical-align:bottom';
  document.getElementById('pos')?.before(note);
  commands.add({ id: 'values.toggle', name: 'القيم الحيّة بجانب الأسطر (تشغيل أو إيقاف)', group: 'عرض', run: () => settings.set({ liveValues: !settings.state.liveValues }) });
  settings.subscribe((st) => setOn((wanted = !!st.liveValues) || held));
  setOn((wanted = !!settings.state.liveValues));
}
