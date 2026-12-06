// «الدليل»: فهرس المدخلات (من lang0/docs/ref/*.md عبر gen-guide.mjs) + بحث عربي + إدراج المثال بالمحرر.
// يحل محل ناتج العمود الأيسر (بدون ظل ولا حركة). F1 يفتح الدليل على الكلمة تحت المؤشر.
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { GUIDE } from './generated-guide.js';
import { W } from './generated-words.js';
import { nahwLanguage, bidiExtensions, appendMirrored, appendCode } from './lang-mode.js';

// ───────────── التطبيع: أ/إ/آ، ة/ه، ى/ي، التشكيل والتطويل، «ال» ─────────────
const MARKS = /[ـً-ٰٟ]/g;
export function fold(s) {
  return String(s ?? '').toLowerCase().replace(MARKS, '').replace(/[أإآٱ]/g, 'ا').replace(/ة/g, 'ه').replace(/ى/g, 'ي')
    .split(/\s+/).filter(Boolean).map((w) => w.replace(/^ال(?=.{2,})/, '')).join(' ');
}

const INDEX = GUIDE.map((e, i) => ({
  e, i,
  name: fold(e.name), nameWords: fold(e.name).split(' '), words: e.words.map(fold),
  desc: fold(e.desc), when: fold(e.when), syn: fold(e.syntax), kind: fold(e.kind),
}));

// الدليل بيفتح على أول خمس كلمات بيحتاجها المبتدئ
const BASICS = [W('kw.say'), W('kw.let'), W('fn.ask'), W('kw.if'), `${W('kw.for')} ${W('kw.from')} ${W('kw.to')}`].map((n) => GUIDE.find((e) => e.name === n)).filter(Boolean);

function scoreToken(x, q) {
  let s = 0;
  if (x.name === q) s += 1000;
  else if (x.nameWords.includes(q)) s += 800;
  else if (x.nameWords.some((w) => w.startsWith(q))) s += 600;
  else if (x.name.includes(q)) s += 400;
  if (x.words.includes(q)) s += 300;
  else if (x.words.some((w) => w.split(' ').includes(q))) s += 250;
  else if (x.words.some((w) => w.startsWith(q))) s += 200;
  else if (x.words.some((w) => w.includes(q))) s += 120;
  if (x.desc.includes(q)) s += 40;
  if (x.when.includes(q)) s += 30;
  if (x.syn.includes(q)) s += 25;
  if (x.kind === q) s += 20;
  return s;
}
/** يرجّع مدخلات الدليل مرتبة: الاسم أولًا، ثم كلمات البحث، ثم الشرح. كل كلمة بالاستعلام لازم تطابق. */
export function searchGuide(query) {
  const toks = fold(query).split(' ').filter(Boolean);
  if (!toks.length) return [...BASICS, ...GUIDE.filter((e) => !BASICS.includes(e))];
  const out = [];
  for (const x of INDEX) {
    let total = 0;
    for (const q of toks) { const s = scoreToken(x, q); if (!s) { total = 0; break; } total += s; }
    if (total) out.push({ x, total });
  }
  out.sort((a, b) => b.total - a.total || a.x.i - b.x.i);
  return out.map((o) => o.x.e);
}
export const GUIDE_SIZE = GUIDE.length;

/** يدرج نص مثال بالمحرر بسطر جديد وبنفس مسافة السطر الحالي، بعملية واحدة (Ctrl+Z تتراجع عنها كلها). */
export function insertExample(view, text) {
  const { state } = view, sel = state.selection.main, line = state.doc.lineAt(sel.head);
  const indent = /^[ \t]*/.exec(line.text)[0];
  const body = text.split('\n').map((l) => indent + l).join('\n');
  const before = line.text.slice(0, sel.head - line.from).trim();
  let change;
  if (!line.text.trim()) change = { from: line.from, to: line.to, insert: body };
  else if (!before) change = { from: line.from, insert: body + '\n' };
  else change = { from: line.to, insert: '\n' + body };
  const end = change.from + change.insert.length - (change.insert.endsWith('\n') ? 1 : 0);
  view.dispatch({ changes: change, selection: { anchor: end }, scrollIntoView: true, userEvent: 'input.paste' });
}

const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export function initGuide({ view, btn, panel, input, countEl, list, onOpen, onClose }) {
  let results = [], cur = 0, openIdx = -1, exView = null, visible = false;
  const count = (n, q) => (q.trim() ? (n ? `${n} ${n === 1 ? 'نتيجة' : 'نتائج'}` : `لا نتائج لـ«${q.trim()}». جرّب: حلقة، شرط، نص.`) : `${GUIDE_SIZE} مدخل`);

  function destroyEx() { if (exView) { exView.destroy(); exView = null; } }
  function flash(b, text) { const old = b.textContent; b.textContent = text; setTimeout(() => { b.textContent = old; }, 1200); }
  function body(e) {
    const b = el('div', 'g-body');
    b.append(el('div', 'g-lab', 'الصيغة'));
    const syn = appendCode(el('pre', 'g-syn'), e.syntax); syn.append(...(e.note ? [' ', el('span', 'g-note', e.note)] : [])); b.append(syn);
    if (e.when) { b.append(el('div', 'g-lab', 'متى تستعملها'), el('p', 'g-when', e.when)); }
    b.append(el('div', 'g-lab', 'مثال'));
    const ex = el('div', 'g-ex'); b.append(ex);
    exView = new EditorView({ parent: ex, state: EditorState.create({ doc: e.example, extensions: [nahwLanguage, bidiExtensions, EditorView.editable.of(false), EditorState.readOnly.of(true)] }) });
    if (e.output) b.append(el('div', 'g-lab', 'الناتج'), el('pre', 'g-res', e.output));
    const act = el('div', 'g-act');
    const ins = Object.assign(el('button', 'txt', 'أدرج بالمحرر'), { type: 'button' });
    ins.onclick = () => { insertExample(view, e.example); flash(ins, 'أُضيف'); view.focus(); };
    const cp = Object.assign(el('button', 'txt', 'نسخ'), { type: 'button' });
    cp.onclick = async () => { try { await navigator.clipboard.writeText(e.example); flash(cp, 'نُسخ'); } catch { flash(cp, 'تعذّر النسخ'); } };
    act.append(ins, cp); b.append(act);
    return b;
  }
  function render(keepScroll) {
    const top = list.scrollTop;
    destroyEx();
    list.replaceChildren();
    results.forEach((e, i) => {
      if (!input.value.trim() && (i === 0 || i === BASICS.length)) list.append(el('div', 'g-sec', i ? 'باقي الدليل' : 'للبداية'));
      const row = el('div', 'g-row' + (i === cur ? ' cur' : '')); row.dataset.i = i;
      const head = el('div', 'g-head'); head.setAttribute('role', 'button'); head.setAttribute('aria-expanded', String(i === openIdx));
      const nm = appendMirrored(el('span', 'g-name k-' + e.kind), e.name); nm.dir = 'auto';
      head.append(nm, el('span', 'g-kind', e.kind), el('span', 'g-desc', e.desc));
      head.onclick = () => { cur = i; toggle(i); };
      row.append(head);
      if (i === openIdx) row.append(body(e));
      list.append(row);
    });
    if (keepScroll) list.scrollTop = top;
  }
  function toggle(i) {
    openIdx = openIdx === i ? -1 : i;
    render(true);
    list.querySelector(`[data-i="${i}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  function search(q, autoOpen) {
    results = searchGuide(q);
    cur = 0; openIdx = autoOpen && results.length ? 0 : -1;
    countEl.textContent = count(results.length, q);
    render(false); list.scrollTop = 0;
  }
  function move(d) {
    if (!results.length) return;
    cur = Math.min(results.length - 1, Math.max(0, cur + d));
    list.querySelectorAll('.g-row').forEach((r) => r.classList.toggle('cur', +r.dataset.i === cur));
    list.querySelector(`[data-i="${cur}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  input.addEventListener('input', () => search(input.value, false));
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') { e.preventDefault(); move(1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1); }
    else if (e.key === 'Enter') { e.preventDefault(); if (results.length) toggle(cur); }
  });
  panel.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(true); } });

  function open(word) {
    visible = true; panel.hidden = false; btn.setAttribute('aria-expanded', 'true');
    onOpen?.();
    if (word) { input.value = word; search(word, true); } else render(true);
    input.focus(); input.select();
  }
  function close(refocus) {
    if (!visible) return;
    visible = false; panel.hidden = true; btn.setAttribute('aria-expanded', 'false');
    destroyEx(); // البحث والتمرير يبقيان؛ المثال المفتوح يُعاد رسمه عند الفتح
    onClose?.();
    if (refocus) view.focus();
  }
  function wordAtCursor() {
    const { state } = view, h = state.selection.main.head, line = state.doc.lineAt(h);
    const isW = (c) => /[\p{L}\p{M}\p{N}_]/u.test(c ?? '');
    let a = h - line.from, b = a;
    while (a > 0 && isW(line.text[a - 1])) a--;
    while (b < line.text.length && isW(line.text[b])) b++;
    return line.text.slice(a, b);
  }
  /** F1: على كلمة بالمحرر يفتح مدخلها أولًا؛ بدون كلمة يفتح الدليل كما تركته. */
  function f1() {
    const inEditor = view.hasFocus;
    const w = inEditor ? wordAtCursor() : '';
    if (w && searchGuide(w).length) open(w); else open(null);
  }
  const togglePanel = () => { if (visible) close(true); else open(null); }; // الزر بيناديه عبر أمر «guide» بالسجل
  // لما تنقلب الصفحة بين «الدليل» والناتج نحفظ نتائج الاستعلام الحالي
  search('', false);
  return { open, close, toggle: togglePanel, f1, isOpen: () => visible, search };
}
