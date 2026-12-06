// تحرير بأسلوب VS Code: سحب على أرقام السطور يحدد أسطرًا كاملة، مؤشرات متعددة (Alt+نقر، Ctrl+Alt+↑/↓، Ctrl+D)،
// وتحديد عمودي (Alt+Shift+سحب). الاختصارات الباقية (Delete، Alt+↑/↓ نقل الأسطر) من defaultKeymap وsearchKeymap.
import { EditorState, EditorSelection } from '@codemirror/state';
import { EditorView, rectangularSelection, crosshairCursor } from '@codemirror/view';

/** نقر/سحب على رقم سطر: يحدد الأسطر من سطر البداية إلى السطر تحت المؤشر (مع فاصل السطر الأخير). Shift+نقر يمدّد من المرساة. */
export function gutterSelect(view, line, event) {
  if (event.button !== 0) return false;
  const doc = view.state.doc;
  const first = doc.lineAt(line.from);
  const anchorLine = event.shiftKey ? doc.lineAt(view.state.selection.main.anchor) : first;
  const apply = (cur) => {
    const fwd = cur.number >= anchorLine.number;
    const lo = fwd ? anchorLine : cur, hi = fwd ? cur : anchorLine;
    const a = lo.from, b = Math.min(hi.to + 1, doc.length);
    view.dispatch({ selection: EditorSelection.single(fwd ? a : b, fwd ? b : a), userEvent: 'select.pointer' });
  };
  event.preventDefault();
  view.focus();
  apply(first);
  const move = (e) => {
    const block = view.lineBlockAtHeight(e.clientY - view.documentTop);
    apply(doc.lineAt(block.from));
  };
  const up = () => { document.removeEventListener('mousemove', move, true); document.removeEventListener('mouseup', up, true); };
  document.addEventListener('mousemove', move, true);
  document.addEventListener('mouseup', up, true);
  return true;
}

export const multiEditing = [
  EditorState.allowMultipleSelections.of(true),
  EditorView.clickAddsSelectionRange.of((e) => e.altKey || e.ctrlKey || e.metaKey), // Alt+نقر (وCtrl+نقر) يضيف مؤشرًا
  rectangularSelection({ eventFilter: (e) => e.altKey && e.shiftKey && e.button === 0 }), // Alt+Shift+سحب = تحديد عمودي
  crosshairCursor({ key: 'Alt' }),
];
