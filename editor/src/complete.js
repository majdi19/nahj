// قائمة الاقتراح («اقترح»): قطعة بتنشال (انظر قرارات/قطع.md). المطابقة والترتيب بـcomplete-match.js (نقي)، وهون الربط بكودميرور.
//  - بتنفتح بعد حرفين، وبـCtrl+Space. الأسهم بتتحرك. Tab بيقبل (أول عنصر إذا ما تحركت). Escape بيسكّر.
//  - Enter سطر جديد دايمًا، إلا إذا تحركت بالأسهم داخل القائمة: ساعتها بيقبل (قرارات/إكمال-المحرر.md).
//  - ما بتظهر بحالة القراءة فقط ولا مع أكثر من مؤشر ولا جوّا نص أو تعليق أو بعد رقم.
import { Prec } from '@codemirror/state';
import { EditorView, ViewPlugin, keymap } from '@codemirror/view';
import { autocompletion, completionStatus, startCompletion, closeCompletion, acceptCompletion, moveCompletionSelection } from '@codemirror/autocomplete';
import { suggest } from './complete-match.js';
import { appendCode } from './lang-mode.js';

const el = (cls, text) => { const e = document.createElement('div'); e.className = cls; if (text) e.textContent = text; return e; };

function source(ctx) {
  globalThis.__completeCalls = (globalThis.__completeCalls | 0) + 1; // للاختبار: كم مرة اشتغل المصدر (صفر لما الإعداد مطفي)
  const { state, pos } = ctx;
  if (state.readOnly || !state.facet(EditorView.editable) || state.selection.ranges.length > 1 || !state.selection.main.empty) return null;
  const line = state.doc.lineAt(pos);
  const r = suggest({ count: state.doc.lines, text: (n) => state.doc.line(n).text }, line.number, pos - line.from, { explicit: ctx.explicit });
  if (!r) return null;
  return {
    from: line.from + r.from, filter: false,
    options: r.items.map((i) => ({ label: i.label, detail: i.kind, info: undefined, desc: i.desc, example: i.example })),
  };
}

// هل تحرّك المستخدم داخل القائمة بالأسهم؟ (بيحدد Enter: سطر جديد أو قبول). بيرجع false مع أي كتابة أو إغلاق.
const moved = ViewPlugin.fromClass(class {
  constructor() { this.moved = false; }
  update(u) { if (u.docChanged || completionStatus(u.state) !== 'active') this.moved = false; }
});
const active = (v) => completionStatus(v.state) === 'active';
const move = (forward, by) => (v) => {
  if (!active(v)) return false;
  const p = v.plugin(moved);
  if (p) p.moved = true;
  return moveCompletionSelection(forward, by)(v);
};
const completeKeys = Prec.highest(keymap.of([
  { key: 'Ctrl-Space', run: (v) => startCompletion(v) },
  { key: 'Tab', run: (v) => active(v) && acceptCompletion(v) },
  { key: 'Escape', run: (v) => closeCompletion(v) },
  { key: 'Enter', run: (v) => { if (!active(v) || !v.plugin(moved)?.moved) return false; return acceptCompletion(v); } },
  { key: 'ArrowDown', run: move(true) }, { key: 'ArrowUp', run: move(false) },
  { key: 'PageDown', run: move(true, 'page') }, { key: 'PageUp', run: move(false, 'page') },
]));

/** إضافات كودميرور للقطعة (لوّحها بـCompartment: فاضية = مطفية) */
export const completeExtension = () => [
  autocompletion({
    override: [source], defaultKeymap: false, icons: false, activateOnTypingDelay: 20, interactionDelay: 0, maxRenderedOptions: 10,
    tooltipClass: () => 'nahj-complete',
    addToOptions: [{
      position: 90,
      render(c) {
        const box = el('nc-more');
        if (c.desc) box.append(el('nc-desc', c.desc));
        if (c.example) box.append(appendCode(el('nc-ex'), c.example));
        return box.childNodes.length ? box : null;
      },
    }],
  }),
  moved, completeKeys,
];
globalThis.__completeStatus = (v) => completionStatus(v.state); // للاختبار
/** يفتح القائمة بالقوة (أمر «اقتراح») */
export const openSuggest = (view) => { view.focus(); return startCompletion(view); };
