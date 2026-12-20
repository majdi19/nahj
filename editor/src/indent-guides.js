// خطوط الإزاحة: خط رفيع بأول كل وحدة إزاحة (4 مسافات) من المسافات البادئة عدا الأولى (شريط القسم الملوّن عندها)، عشان تتبّع الكتل المتداخلة.
// الخط حد «بداية» لعنصر (border-inline-start) على المسافات نفسها، فبيمشي مع اتجاه السطر (يمين بالعربي) من غير أي قياس،
// وبيصطف مع الإزاحة الفعلية مهما كان خط المسافة. ما في تغيير بالنص ولا بالمؤشر: مجرد تعليم (mark) على مسافات.
import { Decoration, ViewPlugin, WidgetType } from '@codemirror/view';
import { indentUnit } from '@codemirror/language';

const guide = Decoration.mark({ class: 'cm-indent-g' });
const SCAN = 60; // أبعد مسافة (بالأسطر) نفتّش فيها عن أقرب سطر فيه كلام فوق السطر الفاضي وتحته

/** مسافات تُرسم على سطر فاضي (ما فيه ما نعلّمه): الوحدة الأولى بلا خط (شريط القسم عندها)، وكل وحدة بعدها بخطها، فبتكمّل خطوط الكتلة. */
class GapWidget extends WidgetType {
  constructor(from, to, unit) { super(); this.from = from; this.to = to; this.unit = unit; }
  eq(o) { return o.from === this.from && o.to === this.to && o.unit === this.unit; }
  toDOM() {
    const w = document.createElement('span');
    w.className = 'cm-indent-gap'; w.setAttribute('aria-hidden', 'true');
    for (let i = this.from; i < this.to; i += this.unit) {
      const s = document.createElement('span');
      if (i >= this.unit) s.className = 'cm-indent-g';
      s.textContent = ' '.repeat(this.unit);
      w.append(s);
    }
    return w;
  }
  ignoreEvent() { return true; }
}
const leadOf = (t) => /^ */.exec(t)[0].length;
/** عمق السطر الفاضي n: الأقل بين إزاحة أقرب سطر فيه كلام فوقه وتحته (فخطوط الكتلة بتكمّل لحد آخرها، ما بتطلع منها ولا بتدخل لكتلة بعدها) */
function gapDepth(doc, n) {
  let up = 0, down = 0;
  for (let k = n - 1, i = 0; k >= 1 && i < SCAN; k--, i++) { const t = doc.line(k).text; if (t.trim()) { up = leadOf(t); break; } }
  for (let k = n + 1, i = 0; k <= doc.lines && i < SCAN; k++, i++) { const t = doc.line(k).text; if (t.trim()) { down = leadOf(t); break; } }
  return Math.min(up, down);
}
function build(view) {
  const unit = Math.max(2, view.state.facet(indentUnit).length || 4);
  const out = [];
  for (const { from, to } of view.visibleRanges) {
    for (let pos = from; pos <= to;) {
      const line = view.state.doc.lineAt(pos);
      const lead = leadOf(line.text);
      if (lead < line.text.length) for (let i = unit; i + unit <= lead; i += unit) out.push(guide.range(line.from + i, line.from + i + unit));
      else { // سطر فاضي (أو مسافات بس): الخطوط بتكمّل جوّاه
        const depth = Math.floor(gapDepth(view.state.doc, line.number) / unit) * unit;
        if (depth >= 2 * unit && lead % unit === 0) {
          const covered = Math.min(lead, depth);
          for (let i = unit; i + unit <= covered; i += unit) out.push(guide.range(line.from + i, line.from + i + unit));
          if (depth > covered) out.push(Decoration.widget({ widget: new GapWidget(covered, depth, unit), side: 1 }).range(line.to));
        }
      }
      pos = line.to + 1;
    }
  }
  return Decoration.set(out, true);
}
export const indentGuides = ViewPlugin.fromClass(class {
  constructor(view) { this.deco = build(view); }
  update(u) { if (u.docChanged || u.viewportChanged) this.deco = build(u.view); }
}, { decorations: (v) => v.deco });
