// قطعة «التلوين الحي»: التلوين الدلالي بدون إعادة تحليل الملف كله مع كل ضغطة.
// - النموذج (StateField): تحليل كل سطر لحاله + أدوار الأسماء من كل الملف. التعديل بيعيد تحليل أسطره بس، والأدوار بتنحسب
//   من جديد بس إذا تعريفات هالأسطر تغيّرت.
// - الرسم (ViewPlugin): الأسطر الظاهرة بس. تغيّر دور اسم = إعادة رسم الظاهر، فما بضل لون قديم بأي سطر.
// «off» (بالرابط «?colour=full»): تحليل الملف كله مع كل تعديل، للمقارنة وللتأكد وقت الشك.
// قواعد اللغة كلها بتيجي من lang-mode.js (analyzeLine وaddDef وmarkFor)، فما في نسخة ثانية منها هون.
import { StateField } from '@codemirror/state';
import { Decoration, ViewPlugin } from '@codemirror/view';

export function liveSemantic({ analyzeLine, addDef, markFor, off = false }) {
  const rolesOf = (lines) => {
    const defs = new Map();
    for (const toks of lines) for (const d of toks.defs) addDef(defs, d.key, d.role);
    return defs;
  };
  const sameMap = (a, b) => {
    if (a.size !== b.size) return false;
    for (const [k, v] of a) if (b.get(k) !== v) return false;
    return true;
  };
  const signature = (lines) => { let s = ''; for (const toks of lines) for (const d of toks.defs) s += d.key + '\u0000' + d.role + '\u0001'; return s; };
  const read = (doc, first, last) => {
    const out = [];
    for (let it = doc.iterLines(first, last + 1); !it.next().done;) out.push(analyzeLine(it.value));
    return out;
  };
  const full = (doc) => { const lines = read(doc, 1, doc.lines); return { lines, defs: rolesOf(lines) }; };

  function apply(model, tr) {
    const a = tr.startState.doc, b = tr.state.doc;
    // مدى الأسطر المتغيّرة (قديم وجديد)، والمتلاصقة بتنضم
    const spans = [];
    tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
      const s = { a1: a.lineAt(fromA).number, a2: a.lineAt(toA).number, b1: b.lineAt(fromB).number, b2: b.lineAt(toB).number };
      const prev = spans[spans.length - 1];
      if (prev && s.a1 <= prev.a2 + 1) { prev.a2 = Math.max(prev.a2, s.a2); prev.b2 = Math.max(prev.b2, s.b2); } else spans.push(s);
    });
    // تعديل بيغطّي أغلب الملف (فتح، لصق ضخم، تبديل صياغة): تحليل كامل أبسط
    if (spans.reduce((n, s) => n + (s.b2 - s.b1 + 1), 0) > b.lines / 2) {
      const next = full(b);
      return sameMap(model.defs, next.defs) ? { lines: next.lines, defs: model.defs } : next;
    }
    // من الآخر للأول: أرقام الأسطر القديمة للمديات اللي قبل بتضل صحيحة
    let lines = model.lines.slice(), defsMoved = false;
    for (let i = spans.length - 1; i >= 0; i--) {
      const s = spans[i], fresh = read(b, s.b1, s.b2);
      const old = lines.slice(s.a1 - 1, s.a2);
      if (!defsMoved && signature(old) !== signature(fresh)) defsMoved = true;
      if (old.length === fresh.length) for (let j = 0; j < fresh.length; j++) lines[s.a1 - 1 + j] = fresh[j];
      else lines = lines.slice(0, s.a1 - 1).concat(fresh, lines.slice(s.a2));
    }
    if (!defsMoved) return { lines, defs: model.defs };
    const defs = rolesOf(lines);
    return { lines, defs: sameMap(model.defs, defs) ? model.defs : defs };
  }

  const model = StateField.define({
    create: (state) => full(state.doc),
    update: (value, tr) => (!tr.docChanged ? value : off ? full(tr.state.doc) : apply(value, tr)),
  });

  function draw(view) {
    const { lines, defs } = view.state.field(model), doc = view.state.doc, out = [];
    let done = 0;
    for (const { from, to } of view.visibleRanges) {
      const last = doc.lineAt(to).number;
      for (let n = Math.max(doc.lineAt(from).number, done + 1); n <= last; n++) {
        const toks = lines[n - 1], start = doc.line(n).from;
        for (const t of toks) { const mark = markFor(toks, t, defs); if (mark) out.push(mark.range(start + t.from, start + t.to)); }
        done = n;
      }
    }
    return Decoration.set(out);
  }
  const paint = ViewPlugin.fromClass(class {
    constructor(view) { this.deco = draw(view); }
    update(u) { if (u.docChanged || u.viewportChanged || u.startState.field(model, false) !== u.state.field(model)) this.deco = draw(u.view); }
  }, { decorations: (v) => v.deco });

  const extension = [model, paint];
  extension.model = model; // للفحص
  return extension;
}
