// عرض التشخيص داخل المحرر: تحت السطر + خلفية + نقطة بالهامش + خط متموّج. وبلا صراخ قبل ما تخلص الجملة:
// - السطر اللي المستخدم بيكتب عليه ما بيطلع عليه إشي لحد ما يسكت 1.5 ث، أو يترك السطر، أو يشغّل أو يحفظ (holdField).
// - السطر اللي خلص قبل ما يكتمل (isIncomplete) تلميح هادئ، مش خطأ أحمر.
// - كل تشخيص معه «كيف أصلحها» بمثال (fix-hints.js).
import { StateEffect, StateField, RangeSet } from '@codemirror/state';
import { EditorView, Decoration, WidgetType, GutterMarker, lineNumberMarkers } from '@codemirror/view';
import { highlightInto } from './lang-mode.js';
import { fixFor, isIncomplete } from './fix-hints.js';

export const IDLE_MS = 1500;
export const SOFT_TITLE = 'السطر لم يكتمل بعد';
export const setErrors = StateEffect.define();
/** خلص السكوت (أو شغّل/احفظ): بيّن تشخيص السطر المحجوز */
export const releaseHold = StateEffect.define();

const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

// تعديل من المستخدم (مفاتيح، لصق، تراجع…). تحميل ملف أو مثال بالبرنامج ما بيحجز إشي: تشخيصه بيبان فورًا
const isTyping = (tr) => ['input', 'delete', 'undo', 'redo', 'move'].some((e) => tr.isUserEvent(e));
/** موضع المؤشر على السطر المحجوز، أو null */
const holdField = StateField.define({
  create: () => null,
  update(pos, tr) {
    if (tr.effects.some((e) => e.is(releaseHold))) return null;
    if (tr.docChanged) return isTyping(tr) ? tr.state.selection.main.head : null;
    if (pos == null || !tr.selection) return pos;
    const doc = tr.state.doc, head = tr.state.selection.main.head;
    return doc.lineAt(head).number === doc.lineAt(Math.min(pos, doc.length)).number ? head : null;
  },
});
/** { line: السطر المحجوز (0 ولا سطر)، header: سطر العنوان فوقه إذا المحجوز لسا فاضي (بعد Enter) } */
export function heldLines(state) {
  const pos = state.field(holdField, false);
  if (pos == null) return { line: 0, header: 0 };
  const doc = state.doc, at = doc.lineAt(Math.min(pos, doc.length));
  let header = 0;
  if (!at.text.trim()) for (let n = at.number - 1; n >= 1; n--) if (doc.line(n).text.trim()) { header = n; break; }
  return { line: at.number, header };
}
/** تشخيص d على السطر n محجوز هلق؟ */
export const isHeld = (held, n, d) => n === held.line || (n === held.header && isIncomplete(d));
export const holding = (state) => state.field(holdField, false) != null;

/** بيحط على كل تشخيص «كيف أصلحها» (d.hint). check = فحص المحرّك، لمثال بأسماء المستخدم. */
export function annotate(diags, doc, check) {
  for (const d of diags) if (!d.hint) d.hint = fixFor(d, doc.lineAt(Math.min(d.from, doc.length)).text, check);
  return diags;
}

/** كتلة «كيف أصلحها»: الجملة وتحتها المثال (بتلوين المحرر) */
export function fixNode(hint) {
  const box = el('div', 'fix');
  const p = el('div', 'fix-t');
  p.append(el('b', '', 'كيف أصلحها: '), hint.text);
  box.append(p);
  if (hint.example) {
    const ex = el('div', 'fix-ex');
    for (const line of hint.example.split('\n')) { const c = el('code', 'fix-line'); highlightInto(c, line); ex.append(c); }
    box.append(ex);
  }
  return box;
}

class DotMarker extends GutterMarker { constructor(kind) { super(); this.elementClass = kind === 'err' ? 'cm-line-err' : `cm-line-err cm-line-${kind}`; } }
class TitleWidget extends WidgetType {
  constructor(text, kind, hint) { super(); this.text = text; this.kind = kind; this.hint = hint; }
  eq(o) { return o.text === this.text && o.kind === this.kind && o.hint?.text === this.hint?.text && o.hint?.example === this.hint?.example; }
  toDOM() {
    const d = el('div', this.kind === 'err' ? 'cm-errtitle' : `cm-errtitle cm-${this.kind}title`);
    d.dir = 'rtl';
    d.append(el('div', 'cm-errmsg', this.text));
    if (this.hint && this.kind === 'soft') d.append(fixNode(this.hint)); // «ناقص مش غلط»: الإرشاد تحت السطر. بالأخطاء الحقيقية الشرح الكامل ببطاقة الناتج (ما نكرره هون)
    return d;
  }
  ignoreEvent() { return true; }
}
export const titleOf = (d) => d.message.replace(/[.،\s]+$/, '');
export const kindOf = (d) => (d.severity === 'warning' ? 'warn' : isIncomplete(d) ? 'soft' : 'err');
const WAVE = { err: 'cm-wave', warn: 'cm-wave-warn', soft: 'cm-wave-soft' };

function build(state, diags) {
  const doc = state.doc, decos = [], marks = [], seen = new Set();
  for (const d of diags) {
    const kind = kindOf(d);
    let from = Math.min(d.from, doc.length), to = Math.min(Math.max(d.to, from), doc.length);
    const line = doc.lineAt(from);
    if (from >= line.to || to === from) { // خطأ عند نهاية السطر: نلوّن آخر حرف بدل نقطة بلا عرض
      let end = line.to;
      while (end > line.from && /\s/.test(line.text[end - line.from - 1])) end--;
      if (end > line.from) { from = end - 1; to = end; } else { from = line.from; to = Math.max(line.to, Math.min(line.to + 1, doc.length)); }
    }
    to = Math.min(Math.max(Math.min(to, line.to), from + 1), doc.length);
    if (to > from) decos.push(Decoration.mark({ class: WAVE[kind] }).range(from, to));
    if (seen.has(line.number)) continue;
    seen.add(line.number);
    decos.push(Decoration.line({ class: kind === 'err' ? 'cm-err-line' : `cm-err-line cm-${kind}-line` }).range(line.from));
    decos.push(Decoration.widget({ widget: new TitleWidget(kind === 'soft' ? SOFT_TITLE : titleOf(d), kind, d.hint), block: true, side: 1 }).range(line.to));
    marks.push(new DotMarker(kind).range(line.from));
  }
  return { deco: Decoration.set(decos, true), marks: RangeSet.of(marks, true) };
}

// diags: كل تشخيص آخر فحص (مواضعه بتمشي مع التعديل) · shown: اللي ظاهر هلق · key: السطر المحجوز وقت الرسم
const errField = StateField.define({
  create: () => ({ diags: [], shown: [], key: '0,0', deco: Decoration.none, marks: RangeSet.empty }),
  update(v, tr) {
    let diags = v.diags, fresh = false;
    for (const e of tr.effects) if (e.is(setErrors)) { diags = e.value; fresh = true; }
    if (!fresh && tr.docChanged) {
      const old = tr.startState.doc.length, at = (n) => tr.changes.mapPos(Math.min(n, old));
      diags = diags.map((d) => { const from = at(d.from); return { ...d, from, to: Math.max(from, at(d.to)) }; });
    }
    const held = heldLines(tr.state), key = `${held.line},${held.header}`;
    if (!fresh && key === v.key && !tr.docChanged) return v;
    const doc = tr.state.doc;
    const shown = diags.filter((d) => !isHeld(held, doc.lineAt(Math.min(d.from, doc.length)).number, d));
    if (!fresh && key === v.key) return { diags, shown, key, deco: v.deco.map(tr.changes), marks: v.marks.map(tr.changes) };
    return { diags, shown, key, ...build(tr.state, shown) };
  },
  provide: (f) => [EditorView.decorations.from(f, (v) => v.deco), lineNumberMarkers.from(f, (v) => v.marks)],
});
export const diagnostics = [holdField, errField];
/** التشخيص الظاهر هلق (للتلميح بالمؤشر) */
export const shownDiags = (state) => state.field(errField, false)?.shown || [];
