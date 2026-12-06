// قطعة «التتبّع خطوة خطوة» (إعداد «debugger»، المواصفة: قرارات/المنقّح.md). السجل بيتسجّل مرة بعامل (debug-worker.js)،
// والأزرار بس بتقلّب فيه. نص المحرر ما بيتغيّر، وأي تعديل بينهي الجلسة.
// بلا جلسة: ولا امتداد بالمحرر ولا عامل ولا مؤقّت ولا مستمع. كله بينضاف بـCompartment عند «تتبّع».
// (استثناء واحد: ملف عليه نقاط توقف بيضل هامشه ظاهر.) النقاط بتنحفظ بـ«nahj.bp» لكل ملف وبترجع بعد إعادة التحميل.
import { unfoldIn } from './blocks.js';
import { Compartment, Facet, RangeSet, StateEffect, StateField } from '@codemirror/state';
import { Decoration, EditorView, GutterMarker, ViewPlugin, gutter } from '@codemirror/view';
import { lineDir } from './lang-mode.js';

const LOAD_CAP_MS = 8000, RUN_CAP_MS = 4000; // العامل بيوقف حاله بعد ثانيتين؛ هاي لبرنامج علق بلا ولا سطر
const SHOW_OUT = 20000;

// ───── نقاط التوقف: هامش لحاله جنب أرقام الأسطر ─────
const flip = StateEffect.define();
class Dot extends GutterMarker { toDOM() { const d = document.createElement('i'); d.className = 'cm-bp'; return d; } }
const DOT = new Dot();
const points = StateField.define({
  create: () => RangeSet.empty,
  update(set, tr) {
    if (tr.docChanged) { // النقطة بتضل على أول سطرها
      const at = new Set();
      for (const it = set.map(tr.changes).iter(); it.value; it.next()) at.add(tr.state.doc.lineAt(it.from).from);
      set = RangeSet.of([...at].map((p) => DOT.range(p)), true);
    }
    for (const e of tr.effects) if (e.is(flip)) {
      let had = false;
      set.between(e.value, e.value, () => { had = true; });
      set = set.update(had ? { filter: (from) => from !== e.value } : { add: [DOT.range(e.value)] });
    }
    return set;
  },
});
const pointGutter = [points, gutter({
  class: 'cm-bp-gutter',
  markers: (v) => v.state.field(points),
  initialSpacer: () => DOT,
  domEventHandlers: { mousedown: (v, block, e) => { if (e.button === 0) togglePoint(v, block.from); return true; } },
})];

// ───── السطر الجاي ─────
const setLine = StateEffect.define();
const current = StateField.define({
  create: () => Decoration.none,
  update(v, tr) {
    if (tr.docChanged) v = Decoration.none;
    for (const e of tr.effects) if (e.is(setLine)) {
      const at = [];
      if (e.value) {
        const mark = Decoration.line({ class: e.value.error ? 'cm-debug-line cm-debug-error' : 'cm-debug-line' });
        for (let n = e.value.line; n <= e.value.end; n++) at.push(mark.range(tr.state.doc.line(n).from)); // الأمر ممكن يكون على أكثر من سطر
      }
      v = Decoration.set(at);
    }
    return v;
  },
  provide: (f) => EditorView.decorations.from(f),
});

// ───── حفظ النقاط: لكل ملف [رقم السطر، نصه]، وبترجع على نفس النص ─────
const fileKey = Facet.define({ combine: (v) => v[0] || '' });
const UNNAMED = 'بدون عنوان';
/** الملف: مساره، وإلا اسمه. وبلا اسم: رقم لسانه (بيضل بعد التحديث، ولسان جديد ما بياخد نقاط القديم) */
function keyOf(view) {
  const t = env.tabs.tabOfView(view);
  return !t ? '' : t.handle?.path || (t.name.startsWith(UNNAMED) ? 'tab:' + t.id : t.name);
}
const stored = () => { try { return JSON.parse(env.store.get('bp')) || {}; } catch { return {}; } };
function save(state) {
  const key = state.facet(fileKey), set = state.field(points, false);
  if (!key || !set) return;
  const all = stored(), list = [];
  for (const it = set.iter(); it.value; it.next()) { const l = state.doc.lineAt(it.from); list.push([l.number, l.text.trim()]); }
  delete all[key];
  if (list.length) all[key] = list;
  for (const k of Object.keys(all).slice(0, -50)) delete all[k]; // آخر 50 ملف
  env.store.set('bp', JSON.stringify(all));
}
/** وين بترجع النقاط: نفس السطر إذا نصه هو، وإلا أقرب سطر بنفس النص (الملف تغيّر برّانا) */
function places(doc, list) {
  const at = new Set();
  for (const [n, text] of list) {
    for (let d = 0; d <= (text ? 50 : 0); d++) {
      const k = [n - d, n + d].find((x) => x >= 1 && x <= doc.lines && doc.line(x).text.trim() === text);
      if (k) { at.add(doc.line(k).from); break; }
    }
  }
  return [...at];
}
// موجود بس مع الهامش: بعد التعديل بشوي بنحفظ الأسطر الجديدة، وإذا انمسحت كل النقاط بنشيل القطعة
const saver = ViewPlugin.define((view) => {
  let timer = 0, last = view.state;
  const flush = () => { if (timer) { clearTimeout(timer); timer = 0; save(last); } };
  return {
    update(u) {
      last = u.state;
      if (!u.docChanged) return;
      clearTimeout(timer);
      timer = setTimeout(() => {
        flush();
        if (view.state.field(points, false) !== undefined && !pointCount(view) && session?.view !== view) put(view, pointsPart, []);
      }, 300);
    },
    destroy: flush,
  };
});

const pointsPart = new Compartment(), sessionPart = new Compartment();
const withPoints = (view) => put(view, pointsPart, [pointGutter, fileKey.of(keyOf(view)), saver]);
/** يضيف القطعة للمحرر أول مرة، وبعدين بيبدّلها (فاضية = مشيولة) */
const put = (view, part, ext) => view.dispatch({ effects: part.get(view.state) === undefined ? StateEffect.appendConfig.of(part.of(ext)) : part.reconfigure(ext) });
const pointCount = (view) => view.state.field(points, false)?.size ?? 0;

let session = null, env = null;

function togglePoint(view, pos) {
  if (view.state.field(points, false) === undefined) withPoints(view);
  view.dispatch({ effects: flip.of(view.state.doc.lineAt(pos).from) });
  save(view.state);
  if (!pointCount(view) && session?.view !== view) put(view, pointsPart, []);
}

/** ملف دخل على محرر أو تغيّر اسمه: نقاطه بترجع. («احفظ باسم»: النقاط الظاهرة بتمشي مع الملف) */
function sync() {
  queueMicrotask(() => {
    if (!env.settings.state.debugger) return;
    for (const view of env.tabs.views()) {
      const key = keyOf(view);
      if (!key) continue;
      if (view.state.field(points, false) !== undefined) {
        if (view.state.facet(fileKey) !== key) { withPoints(view); save(view.state); }
        continue;
      }
      const at = places(view.state.doc, stored()[key] || []);
      if (!at.length) continue;
      withPoints(view);
      view.dispatch({ effects: at.map((p) => flip.of(p)) });
    }
  });
}
/** قبل ما ينفتح ملف تاني مكان هاد بنفس اللسان: نقاط القديم ما بتنتقل */
function drop(view) { if (view.state.field(points, false) !== undefined) put(view, pointsPart, []); }

// حارس الجلسة: أي تعديل، أو تبديل اللسان (المحرر بياخد حالة تانية)، بينهيها
const guard = (me) => ViewPlugin.define((view) => {
  // رجع لسان تركناه وجلسته خلصت: بنشيل بقاياها
  if (session !== me) queueMicrotask(() => { put(view, sessionPart, []); if (!pointCount(view)) put(view, pointsPart, []); });
  const later = () => queueMicrotask(() => { if (session === me) stop(); });
  return { update(u) { if (u.docChanged && session === me) later(); }, destroy() { if (session === me) later(); } };
});

// ───── الواجهة ─────
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

function buildUI() {
  const bar = el('div', 'dbg-bar');
  bar.setAttribute('role', 'toolbar'); bar.setAttribute('aria-label', 'التتبّع');
  const buttons = {};
  for (const [id, text, key] of [['step', 'خطوة', 'F10'], ['back', 'رجوع', 'Shift+F10'], ['continue', 'متابعة', 'F8'], ['stop', 'إيقاف', 'Esc']]) {
    const b = el('button', 'dbg-' + id);
    b.type = 'button'; b.dataset.cmd = 'debug.' + id; b.title = `${text} (${key})`;
    b.append(el('span', '', text), el('kbd', '', key));
    buttons[id] = b;
    bar.append(b);
  }
  const count = el('span', 'dbg-count', 'جارٍ التحضير…');
  count.setAttribute('role', 'status');
  bar.append(count);
  const panel = el('section', 'debug');
  panel.id = 'debug'; panel.setAttribute('aria-label', 'المتغيرات');
  const note = el('p', 'dbg-note'), vars = el('div', 'dbg-vars'), out = el('div', 'dbg-out');
  note.setAttribute('role', 'status'); note.hidden = true;
  panel.append(note, vars, out);
  document.getElementById('work').before(bar);
  document.getElementById('py').after(panel);
  return { bar, panel, buttons, count, note, vars, out };
}

/** قيمة أو سطر ناتج بنفس قاعدة اتجاه لوحة الناتج */
const directed = (tag, cls, text) => { const e = el(tag, cls, text); e.dir = /^-?[\d.]+$/.test(text) || lineDir(text) === 'ltr' ? 'ltr' : 'rtl'; return e; };

function say(text, error) {
  const n = session.ui.note;
  n.textContent = text; n.hidden = !text; n.classList.toggle('err', !!error);
}

/** المتغيّر تغيّر؟ منقارن بآخر خطوة لنفس الدالة، وإذا مش فيها، بالخطوة اللي قبل */
function changed(steps, i, name, text) {
  if (!i) return false;
  const read = (s) => s?.vars.find((v) => v[0] === name)?.[1];
  let k = i - 1;
  while (k >= 0 && steps[k].fn !== steps[i].fn) k--;
  return (read(steps[k]) ?? read(steps[i - 1])) !== text;
}

function render() {
  const { ui, view, trace: t, i } = session, step = t.steps[i], last = i === t.steps.length - 1;
  ui.count.textContent = `خطوة ${i + 1} من ${t.steps.length}`;
  ui.buttons.back.disabled = i === 0;
  ui.buttons.step.disabled = ui.buttons.continue.disabled = last;
  const error = last && t.error;
  say([
    error ? `توقّف بخطأ في السطر ${t.error.line}: ${t.error.message}` : '',
    !step.line ? 'انتهى البرنامج.' : '',
    step.stale ? 'القيم من آخر خطوة قبل الخطأ.' : '',
    t.cut ? `السجل غير كامل (${t.cut})${last ? ': هذا آخره' : ''}.` : '',
  ].filter(Boolean).join(' '), error);

  const head = el('h3', 'dbg-title', 'المتغيرات');
  if (step.fn) head.append(el('small', 'dbg-fn', `داخل «${step.fn}»`));
  const table = el('table', ''), body = el('tbody', '');
  for (const [name, text, kind, read] of step.vars) {
    const row = el('tr', changed(t.steps, i, name, text) ? 'changed' : '');
    const th = el('th', ''), td = el('td', '');
    th.append(el('bdi', '', name));
    if (kind) th.append(el('small', '', kind === 1 ? 'معطى' : kind === 2 ? 'من الخارج' : 'تُعدَّل'));
    td.append(directed('bdi', '', text));
    // دالة «عدّل»: المتغيّر بيتغيّر للمنادي لما تخلص، ومن جوّا لسا بينقرا القديم
    if (kind === 3 && read !== text) td.append(el('small', 'dbg-read', 'قيمته داخل الدالة ما زالت: '), directed('bdi', 'dbg-read', read));
    row.append(th, td);
    body.append(row);
  }
  table.append(body);
  ui.vars.replaceChildren(head, step.vars.length ? table : el('p', 'dbg-none', 'لا متغيّرات بعد.'));

  let printed = t.out.slice(0, step.out).replace(/\n$/, '');
  if (printed.length > SHOW_OUT) printed = '…' + printed.slice(-SHOW_OUT);
  const lines = el('div', 'dbg-lines');
  if (step.out) lines.append(...printed.split('\n').map((l) => directed('div', 'ol', l)));
  else lines.append(el('p', 'dbg-none', 'لم يُطبع شيء بعد.'));
  ui.out.replaceChildren(el('h3', 'dbg-title', 'الناتج حتى هذه الخطوة'), lines);
  lines.scrollTop = lines.scrollHeight;

  const total = view.state.doc.lines, line = step.line && step.line <= total ? step.line : 0;
  view.dispatch({ effects: [setLine.of(line ? { line, end: Math.min(step.end, total), error: !!error } : null), ...(line ? [...unfoldIn(view.state, view.state.doc.line(line).from, view.state.doc.line(line).to), EditorView.scrollIntoView(view.state.doc.line(line).from, { y: 'nearest', yMargin: 40 })] : [])] });
}

const go = (i) => { session.i = Math.max(0, Math.min(i, session.trace.steps.length - 1)); render(); };
/** أول خطوة جاية على سطر عليه نقطة توقف، وإلا آخر السجل */
function resume() {
  const { view, trace: t, i } = session, at = new Set();
  for (const it = view.state.field(points).iter(); it.value; it.next()) at.add(view.state.doc.lineAt(it.from).number);
  const k = t.steps.findIndex((s, j) => { if (j > i) for (let n = s.line; n <= s.end; n++) if (at.has(n)) return true; return false; });
  go(k < 0 ? t.steps.length - 1 : k);
}

function finish(t) {
  const s = session;
  clearTimeout(s.timer); s.worker.terminate(); s.worker = null;
  if (!t.steps?.length) { s.ui.count.textContent = ''; say(t.why || 'تعذّر تتبّع هذا البرنامج.', true); return; } // why: من العامل
  s.trace = t;
  go(0);
}

const idle = () => document.querySelector('.dlg-back, .pal-back:not([hidden]), .menu:not([hidden]), #examples:not([hidden]), .cm-tooltip-autocomplete') === null;
function onKey(e) {
  if (e.isComposing || e.ctrlKey || e.altKey || e.metaKey || !idle()) return;
  if (e.key === 'F10') env.commands.run(e.shiftKey ? 'debug.back' : 'debug.step');
  else if (e.key === 'F8' && !e.shiftKey) env.commands.run('debug.continue');
  else if (e.key === 'Escape' && !e.target.closest?.('.cm-search-panel')) stop();
  else return;
  e.preventDefault(); e.stopPropagation();
}

function start() {
  stop();
  env.before();
  const view = env.view();
  const me = session = { view, trace: null, i: 0, ui: buildUI(), worker: null, timer: 0 };
  document.documentElement.dataset.debugging = 'on';
  withPoints(view);
  put(view, sessionPart, [current, guard(me)]);
  document.addEventListener('keydown', onKey, true);
  env.panels.opened('debug');
  me.worker = new Worker('./debug-worker.js');
  const cap = (ms) => setTimeout(() => finish({}), ms);
  me.timer = cap(LOAD_CAP_MS);
  me.worker.onmessage = (e) => {
    if (session !== me) return;
    if (e.data.started) { clearTimeout(me.timer); me.timer = cap(RUN_CAP_MS); } else finish(e.data.trace);
  };
  me.worker.onerror = (e) => { e.preventDefault?.(); if (session === me) finish({}); };
  me.worker.postMessage({ src: view.state.doc.toString() });
}

export function stop() {
  const s = session;
  if (!s) return;
  session = null;
  clearTimeout(s.timer); s.worker?.terminate();
  document.removeEventListener('keydown', onKey, true);
  const focused = s.ui.bar.contains(document.activeElement) || s.ui.panel.contains(document.activeElement);
  s.ui.bar.remove(); s.ui.panel.remove();
  delete document.documentElement.dataset.debugging;
  // المحرر بدّل لسانه؟ حالته الجديدة ما فيها إشي منا (والقديمة بينظّفها الحارس لما ترجع)
  if (sessionPart.get(s.view.state) !== undefined) {
    put(s.view, sessionPart, []);
    if (pointsPart.get(s.view.state) !== undefined && !pointCount(s.view)) put(s.view, pointsPart, []);
  }
  env.panels.closed('debug');
  if (focused) s.view.focus();
}

export function initDebugger(options) {
  env = options; // { settings, commands, panels, tabs, store, view(), ready(), before() }
  const { commands, settings, panels } = env;
  const on = () => settings.state.debugger;
  const running = () => !!session?.trace;
  const add = (id, name, run, when) => commands.add({ id, name, run, when, group: 'تشغيل' });
  add('debug.start', 'تتبّع خطوة خطوة', start, () => on() && env.ready());
  add('debug.step', 'تتبّع: خطوة (F10)', () => go(session.i + 1), running);
  add('debug.back', 'تتبّع: رجوع (Shift+F10)', () => go(session.i - 1), running);
  add('debug.continue', 'تتبّع: متابعة (F8)', resume, running);
  add('debug.stop', 'تتبّع: إيقاف (Esc)', stop, () => !!session);
  add('debug.point', 'تتبّع: نقطة توقف على هذا السطر', () => { const v = env.view(); togglePoint(v, v.state.selection.main.head); }, on);
  // لوحة فوق الناتج، متل الدليل: فتح غيرها بينهي الجلسة
  panels.add({ id: 'debug', title: 'المتغيرات', place: 'out', cover: true, group: 'out', open: start, close: stop, isOpen: () => !!session });
  let was = on();
  settings.subscribe(() => {
    if (on() === was) return;
    was = on();
    if (was) { sync(); return; }
    stop();
    env.tabs.views().forEach(drop);
  });
  sync();
  return { stop, sync, drop };
}
