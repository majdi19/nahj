// قطعة «الهاتف» (بتنشال، انظر قرارات/قطع.md). بتشتغل بس لما المؤشر الأساسي لمس. المقاسات والتخطيط بآخر style.css؛
// هون بس اللي ما بيقدر عليه الـCSS: أزرار الإزاحة والتراجع (ما في Tab ولا Ctrl+Z بلوحة الهاتف)، وأزرار اللعبة، ومتابعة لوحة المفاتيح
// الافتراضية، وإنزالها بعد فتح درس أو مثال. ما في إشي على مسار الكتابة.
import { indentMore, indentLess, undo } from '@codemirror/commands';
import { EditorView } from '@codemirror/view';

export const touch = matchMedia('(pointer: coarse)').matches;
/** بعد فتح درس أو مثال: أول إشي المستخدم بيقرا، فلوحة المفاتيح ما بتطلع لحالها فوق النص */
export const dropKeyboard = () => { if (touch) document.activeElement?.blur(); };

/** اللعبة بلا لوحة مفاتيح: خمس أزرار تحت السطح بتبعتله نفس أحداث المفاتيح (src/game.js ما بيتغيّر) */
function gameKeys() {
  const canvas = document.getElementById('stage-canvas');
  const pad = Object.assign(document.createElement('div'), { id: 'stage-pad' });
  for (const [key, text, label] of [['ArrowLeft', '◀', 'يسار'], ['ArrowUp', '▲', 'فوق'], ['ArrowDown', '▼', 'تحت'], ['ArrowRight', '▶', 'يمين'], [' ', 'مسافة', 'مسافة']]) {
    const b = Object.assign(document.createElement('button'), { type: 'button', textContent: text });
    b.setAttribute('aria-label', label);
    let down = false;
    const send = (type) => canvas.dispatchEvent(new KeyboardEvent(type, { key }));
    b.addEventListener('pointerdown', (e) => { e.preventDefault(); b.setPointerCapture?.(e.pointerId); down = true; send('keydown'); });
    for (const end of ['pointerup', 'pointercancel', 'lostpointercapture']) b.addEventListener(end, () => { if (down) { down = false; send('keyup'); } });
    b.addEventListener('contextmenu', (e) => e.preventDefault());
    pad.append(b);
  }
  canvas.after(pad);
}

export function initPhone({ view, symbols }) {
  if (!touch) return;
  const first = symbols.firstChild;
  for (const [text, label, command] of [['إزاحة +', 'زد الإزاحة', indentMore], ['إزاحة −', 'أنقص الإزاحة', indentLess], ['تراجع', 'تراجع عن آخر تعديل', undo]]) {
    const b = Object.assign(document.createElement('button'), { type: 'button', className: 'sym-act', textContent: text });
    b.setAttribute('aria-label', label);
    b.addEventListener('mousedown', (e) => e.preventDefault()); // المؤشر ولوحة المفاتيح بيضلوا
    b.addEventListener('click', () => command(view()));
    symbols.insertBefore(b, first);
  }
  gameKeys();
  const vv = window.visualViewport;
  if (!vv) return;
  const fit = () => {
    if (vv.scale > 1.05) return; // تكبير بالإصبعين، مش لوحة مفاتيح
    // أندرويد بيصغّر الصفحة نفسها (interactive-widget بـindex.html)؛ آيفون بيغطّيها، فبنقصّر الجسم لقد الظاهر
    const covered = vv.height < innerHeight - 80;
    document.body.style.height = covered ? vv.height + 'px' : '';
    if (covered) scrollTo(0, 0);
    document.documentElement.toggleAttribute('data-kb', vv.height < 500);
    requestAnimationFrame(() => { // بعد ما يستقر التخطيط: المكان اللي بتكتب فيه يضل ظاهر
      const a = document.activeElement, v = view();
      if (a?.classList.contains('ask-in')) a.scrollIntoView({ block: 'nearest' });
      else if (v.hasFocus) v.dispatch({ effects: EditorView.scrollIntoView(v.state.selection.main.head, { y: 'nearest' }) });
    });
  };
  vv.addEventListener('resize', fit);
  fit();
}
