// «حوّل لبايثون»: يولّد بايثون من الكود الحالي (محوّل WASM) ويعرضه للقراءة فقط مكان الناتج، مع «نسخ» و«احفظ كـ .py» و«وضع المسابقة».
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { python } from '@codemirror/lang-python';
import { tags as t } from '@lezer/highlight';
import { bidiFor } from './lang-mode.js';

const pyStyle = HighlightStyle.define([
  { tag: [t.keyword, t.controlKeyword, t.definitionKeyword, t.moduleKeyword, t.operatorKeyword], class: 'tok-kw' },
  { tag: [t.string, t.special(t.string)], class: 'tok-str' },
  { tag: [t.number, t.bool, t.null, t.self], class: 'tok-num' },
  { tag: t.comment, class: 'tok-com' },
  { tag: [t.function(t.variableName), t.definition(t.variableName), t.className, t.function(t.propertyName)], class: 'sem-def-fn' },
]);

export function initPy({ view, engine, panel, codeHost, errsEl, contestBtn, copyBtn, saveBtn, closeBtn, renderDiag, held = () => false, saveText, onOpen, onClose }) {
  let open = false, contest = false, cm = null, text = '', timer = 0;
  function show(code) {
    if (cm) cm.destroy();
    cm = new EditorView({ parent: codeHost, state: EditorState.create({ doc: code, extensions: [python(), bidiFor('py'), syntaxHighlighting(pyStyle), EditorView.editable.of(false), EditorState.readOnly.of(true)] }) });
  }
  async function refresh() {
    await engine.ensureTools(); // أول مرة: ينزّل lang0-tools.wasm
    if (!open) return;
    const r = engine.toPython(view.state.doc.toString(), contest ? 1 : 0);
    const diags = r.ok ? [] : r.diags || [], seen = diags.filter((d) => !held(d));
    if (diags.length && !seen.length) return; // الغلط بالسطر اللي عم ينكتب: بيضل آخر عرض لحد ما يخلص
    text = r.ok ? r.python : '';
    errsEl.replaceChildren(...seen.slice(0, 3).map(renderDiag));
    show(text);
    copyBtn.disabled = saveBtn.disabled = !r.ok;
    window.__lastPython = r;
  }
  function openIt() {
    open = true; panel.hidden = false; onOpen?.();
    refresh();
  }
  function close(refocus) {
    if (!open) return;
    open = false; panel.hidden = true; clearTimeout(timer);
    if (cm) { cm.destroy(); cm = null; }
    onClose?.();
    if (refocus) view.focus();
  }
  contestBtn.onclick = () => { contest = !contest; contestBtn.setAttribute('aria-checked', String(contest)); refresh(); };
  copyBtn.onclick = async () => {
    try { await navigator.clipboard.writeText(text); } catch { const ta = Object.assign(document.createElement('textarea'), { value: text }); document.body.append(ta); ta.select(); document.execCommand('copy'); ta.remove(); }
    copyBtn.textContent = 'نُسخ'; setTimeout(() => { copyBtn.textContent = 'نسخ'; }, 1200);
  };
  saveBtn.onclick = () => saveText(text);
  closeBtn.onclick = () => close(true);
  panel.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(true); } });
  // يتحدّث مع تغيّر الكود وهو مفتوح (main.js يستدعيها عند كل تعديل)
  const schedule = () => { if (open) { clearTimeout(timer); timer = setTimeout(refresh, 350); } };
  return { open: openIt, close, isOpen: () => open, refresh, schedule, getText: () => text };
}
