// Shift+←/→ بنص مختلط الاتجاه. على حد اتجاهين (مثلًا آخر سطر عربي منتهي برقم) في ضغطة بتنقل رأس التحديد على الشاشة
// والموضع المنطقي نفسه (بتتغيّر الجهة assoc بس). selectCharLeft/Right بكودميرور 6 بيعتبرها «ما تغيّر إشي» فما بينفّذها،
// والضغطات الجاية بتحسب نفس النتيجة: الرأس بيعلق. السهم بلا Shift ما عنده المشكلة؛ هون نفس حركته مع تثبيت المرساة.
// للشيل: شيل هاد الملف وسطر الاستيراد و«...shiftArrows» بـmain.js (قرارات/قطع.md).
import { EditorSelection } from '@codemirror/state';
import { Direction } from '@codemirror/view';
import { shiftHead } from './lang-mode.js';

const extend = (left, move = 'moveByChar') => (view) => {
  const sel = view.state.selection;
  const forward = (view.textDirectionAt(sel.main.head) === Direction.LTR) !== left;
  const next = EditorSelection.create(sel.ranges.map((r) => {
    const h = shiftHead(view, r, forward, move); // والأعداد: lang-mode.js
    return EditorSelection.range(r.anchor, h.head, h.goalColumn, h.bidiLevel ?? undefined, h.assoc);
  }), sel.mainIndex);
  const same = next.ranges.length === sel.ranges.length
    && next.ranges.every((r, i) => r.anchor === sel.ranges[i].anchor && r.head === sel.ranges[i].head && r.assoc === sel.ranges[i].assoc);
  if (!same) view.dispatch({ selection: next, scrollIntoView: true, userEvent: 'select' });
  return true;
};
export const shiftArrows = [
  { key: 'Shift-ArrowLeft', run: extend(true), preventDefault: true },
  { key: 'Shift-ArrowRight', run: extend(false), preventDefault: true },
  // Ctrl+Shift (كلمة كلمة): نفس العلقة بـselectGroupLeft/Right
  { key: 'Mod-Shift-ArrowLeft', run: extend(true, 'moveByGroup'), preventDefault: true },
  { key: 'Mod-Shift-ArrowRight', run: extend(false, 'moveByGroup'), preventDefault: true },
];
