// «منتقي الألوان»: مربع صغير جنب كل لون بالكود، وكبسه بتفتح نافذة اختيار بتعيد كتابة القيمة. قطعة («?swatch=off» بتطفيها).
//
// المربع مش عنصر داخل السطر (كودميرور بيقيس المؤشر على عناصر السطر، فعنصر زيادة بيخرّب مكان المؤشر بالعربي): هو حاشية
// (padding) على الحرف الأول من اللون، والمربع مرسوم فيها بـ::before. فما في أي حرف أو عنصر جديد بترتيب الاتجاهين.
//
// المعاينة الحيّة وتراجع بخطوة وحدة: كل اختيار = «تراجع عن الاختيار السابق ثم تغيير جديد معزول بالسجل»، فبيضل بالسجل خطوة
// وحدة على الأكثر، وCtrl+Z وحدة بترجّع الأصل. الإلغاء = تراجع.
import { Prec } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin } from '@codemirror/view';
import { isolateHistory, undo } from '@codemirror/commands';
import { NAMED } from './colour-names.js';
import { fileFacts, findInLine, rewrite, toHex, toRgb } from './colour-find.js';

// ───────────── المربعات ─────────────
function build(view, facts) {
  const out = [], doc = view.state.doc;
  let done = 0;
  for (const { from, to } of view.visibleRanges) {
    const last = doc.lineAt(to).number;
    for (let n = Math.max(doc.lineAt(from).number, done + 1); n <= last; n++) {
      const line = doc.line(n);
      for (const it of findInLine(line.text, n, facts)) {
        out.push(Decoration.mark({ class: 'cm-swatch', attributes: { style: `--sw:${it.hex}`, 'data-sw': it.hex, 'data-kind': it.kind } })
          .range(line.from + it.at, line.from + it.at + it.atLen));
      }
      done = n;
    }
  }
  return Decoration.set(out, true);
}
const factsOf = (doc) => { const it = doc.iterLines(), lines = []; while (!it.next().done) lines.push(it.value); return fileFacts(lines); };

const swatches = ViewPlugin.fromClass(class {
  constructor(view) { this.view = view; this.facts = factsOf(view.state.doc); this.deco = build(view, this.facts); }
  update(u) {
    if (u.docChanged) this.facts = factsOf(u.state.doc);
    if (u.docChanged || u.viewportChanged) this.deco = build(u.view, this.facts);
    // تعديل من برّا والنافذة مفتوحة (لسان تاني، «القيم»، اختصار): نسكّرها ونترك النص متل ما صار
    if (u.docChanged && open?.view === u.view && u.state.doc !== open.expect && !open.writing) { open.pending = null; close('keep'); }
  }
  destroy() { if (open?.view === this.view) close('gone'); }
}, { decorations: (v) => v.deco });

/** ألوان سطر بإحداثيات المستند */
function itemsAt(view, pos) {
  const p = view.plugin(swatches);
  if (!p) return null;
  const line = view.state.doc.lineAt(pos);
  return { line, facts: p.facts, items: findInLine(line.text, line.number, p.facts) };
}
/** اللون عند المؤشر، وإلا أقرب لون بنفس السطر (للوحة المفاتيح) */
export function colourAtCursor(view) {
  const head = view.state.selection.main.head, found = itemsAt(view, head);
  if (!found?.items.length) return null;
  const col = head - found.line.from, dist = (it) => (col < it.from ? it.from - col : col > it.to ? col - it.to : 0);
  const item = found.items.reduce((a, b) => (dist(b) < dist(a) ? b : a));
  return { ...found, item };
}

// ───────────── حساب الألوان (تدرّج، تشبّع، سطوع) ─────────────
export function rgbToHsv([r, g, b]) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  const h = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, max ? d / max : 0, max];
}
export function hsvToRgb(h, s, v) {
  const f = (n) => { const k = (n + h / 60) % 6; return Math.round(255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1)))); };
  return [f(5), f(3), f(1)];
}

// ───────────── النافذة ─────────────
let open = null;
const el = (tag, props = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) { if (v == null) continue; if (k === 'class') e.className = v; else if (k === 'text') e.textContent = v; else e.setAttribute(k, v); }
  e.append(...kids);
  return e;
};
const narrow = () => matchMedia('(max-width: 560px)').matches;

/** يسكّر النافذة. how: 'keep' (يضل الاختيار) | 'cancel' (يرجع الأصل) | 'gone' (المحرر نفسه تبدّل) */
function close(how, { focus = false } = {}) {
  const s = open;
  if (!s) return;
  open = null;
  cancelAnimationFrame(s.frame);
  if (how === 'keep' && s.pending) { open = s; flush(); open = null; }
  if (how === 'cancel') revert(s);
  document.removeEventListener('pointerdown', s.outside, true);
  document.removeEventListener('keydown', s.keys, true);
  window.removeEventListener('resize', s.place);
  s.box.remove();
  if (focus && !s.touch && how !== 'gone') s.view.focus();
}
/** يرجّع النص الأصلي إذا في اختيار مكتوب (خطوة التراجع تبعتنا هي الأخيرة، وإلا ما منلمس) */
function revert(s) {
  if (!s.applied || s.view.state.doc !== s.expect) return;
  s.writing = true; undo(s.view); s.writing = false;
  s.applied = false; s.expect = s.view.state.doc;
}
function write(s, choice) {
  const change = rewrite(s.lineText, s.lineNumber, s.facts, s.item, choice);
  if (!change) return;
  revert(s);
  const from = s.lineFrom + change.from, to = s.lineFrom + change.to;
  if (s.view.state.sliceDoc(from, to) === change.insert) return;
  s.writing = true;
  s.view.dispatch({ changes: { from, to, insert: change.insert }, userEvent: 'input.colour', annotations: isolateHistory.of('full') });
  s.writing = false;
  s.applied = true; s.expect = s.view.state.doc;
}
function flush() {
  const s = open;
  if (!s?.pending) return;
  const c = s.pending; s.pending = null;
  write(s, c);
}
/** معاينة حيّة: مرة وحدة بالإطار مهما تحرّك المؤشر */
function preview(choice) {
  open.pending = choice;
  cancelAnimationFrame(open.frame);
  open.frame = requestAnimationFrame(flush);
}

/**
 * يفتح النافذة للون item (من findInLine) بالسطر line. anchor: مستطيل المربع على الشاشة.
 * touch: ما منطلب التركيز على المحرر لا قبل ولا بعد (حتى ما تطلع لوحة المفاتيح).
 */
export function openPicker(view, { line, facts, item }, { touch = false } = {}) {
  close('keep');
  if (touch) view.contentDOM.blur();
  // المؤشر على اللون: التراجع بيرجّع المؤشر لهون، فالصفحة ما بتنط وقت المعاينة
  view.dispatch({ selection: { anchor: line.from + item.from }, scrollIntoView: !narrow() });
  if (narrow()) view.dispatch({ effects: EditorView.scrollIntoView(line.from + item.from, { y: 'start', yMargin: 40 }) });

  const custom = !!rewrite(line.text, line.number, facts, item, { rgb: toRgb(item.hex) });
  const start = toRgb(item.hex);
  let hsv = rgbToHsv(start);

  const title = el('h2', { class: 'cp-title', id: 'cp-title', text: 'اختيار اللون' });
  const x = el('button', { type: 'button', class: 'cp-x', 'aria-label': 'إلغاء وإغلاق', text: '×' });
  const dot = el('i', { class: 'cp-dot' });
  const sv = el('div', { class: 'cp-sv', tabindex: '0', role: 'slider', 'aria-label': 'التشبع والسطوع: السهمان الأفقيان للتشبع والرأسيان للسطوع', 'aria-valuemin': '0', 'aria-valuemax': '100' }, dot);
  const hue = el('input', { type: 'range', class: 'cp-hue', min: '0', max: '359', step: '1', 'aria-label': 'درجة اللون' });
  const oldChip = el('i', { class: 'cp-old', title: 'اللون السابق' }), newChip = el('i', { class: 'cp-new', title: 'اللون الجديد' });
  const hex = el('input', { type: 'text', class: 'cp-hex', dir: 'ltr', maxlength: '7', spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off', id: 'cp-hex' });
  const names = el('div', { class: 'cp-names', role: 'group', 'aria-label': 'ألوان مسمّاة' },
    ...NAMED.map(([name, h]) => el('button', { type: 'button', class: 'cp-name', 'data-name': name, style: `--sw:${h}` }, el('i'), el('span', { text: name }))));
  const ok = el('button', { type: 'button', class: 'cp-ok', text: 'تم' });
  const cancel = el('button', { type: 'button', class: 'cp-cancel', text: 'إلغاء' });
  const editor = el('div', { class: 'cp-custom' }, sv, hue,
    el('div', { class: 'cp-row' }, el('span', { class: 'cp-chips' }, oldChip, newChip), el('label', { for: 'cp-hex', text: 'رمز اللون' }), hex));
  const note = el('p', { class: 'cp-note', text: 'لا يمكن كتابة لون مخصّص هنا لأن «لون» و«مزيج» معرّفان في برنامجك. اختر لونًا مسمّى.' });
  editor.hidden = !custom; note.hidden = custom;
  const box = el('div', { class: 'cpick', role: 'dialog', 'aria-labelledby': 'cp-title', tabindex: '-1', dir: 'rtl' },
    el('div', { class: 'cp-head' }, title, x), editor, note,
    el('p', { class: 'cp-sec', text: 'الألوان المسمّاة' }), names,
    el('div', { class: 'cp-actions' }, ok, cancel));

  const paint = (fromHex = false) => {
    const rgb = hsvToRgb(...hsv), h = toHex(rgb);
    sv.style.setProperty('--hue', toHex(hsvToRgb(hsv[0], 1, 1)));
    dot.style.left = `${hsv[1] * 100}%`; dot.style.top = `${(1 - hsv[2]) * 100}%`; dot.style.background = h;
    sv.setAttribute('aria-valuenow', String(Math.round(hsv[1] * 100)));
    sv.setAttribute('aria-valuetext', `التشبع ${Math.round(hsv[1] * 100)}٪، السطوع ${Math.round(hsv[2] * 100)}٪`);
    hue.value = String(Math.round(hsv[0]) % 360);
    newChip.style.background = h;
    if (!fromHex) hex.value = h;
    hex.removeAttribute('aria-invalid');
  };
  const pickHsv = (fromHex) => { paint(fromHex); preview({ rgb: hsvToRgb(...hsv) }); };

  const svAt = (e) => {
    const r = sv.getBoundingClientRect(), clamp = (v) => Math.max(0, Math.min(1, v));
    hsv = [hsv[0], clamp((e.clientX - r.left) / r.width), clamp(1 - (e.clientY - r.top) / r.height)];
    pickHsv();
  };
  sv.addEventListener('pointerdown', (e) => { e.preventDefault(); sv.setPointerCapture(e.pointerId); sv.focus(); svAt(e); });
  sv.addEventListener('pointermove', (e) => { if (sv.hasPointerCapture(e.pointerId)) svAt(e); });
  sv.addEventListener('keydown', (e) => {
    const step = e.shiftKey ? 0.1 : 0.02, d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[e.key];
    if (!d) return;
    e.preventDefault();
    hsv = [hsv[0], Math.max(0, Math.min(1, hsv[1] + d[0])), Math.max(0, Math.min(1, hsv[2] + d[1]))];
    pickHsv();
  });
  hue.addEventListener('input', () => { hsv = [Number(hue.value), hsv[1], hsv[2]]; pickHsv(); });
  hex.addEventListener('input', () => {
    const t = hex.value.trim().replace(/^#?/, '#');
    if (!/^#[0-9a-fA-F]{6}$/.test(t)) { hex.setAttribute('aria-invalid', 'true'); return; }
    hsv = rgbToHsv(toRgb(t));
    pickHsv(true);
  });
  hex.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    const t = hex.value.trim().replace(/^#?/, '#');
    if (/^#(?:[0-9a-fA-F]{3}){1,2}$/.test(t)) { cancelAnimationFrame(open.frame); open.pending = null; write(open, { rgb: toRgb(t) }); close('keep', { focus: true }); }
    else hex.setAttribute('aria-invalid', 'true');
  });
  names.addEventListener('click', (e) => {
    const b = e.target.closest('.cp-name');
    if (!b) return;
    cancelAnimationFrame(open.frame); open.pending = null;
    write(open, { name: b.dataset.name }); // لون مسمّى = كبسة وحدة: بينكتب وبتسكّر النافذة
    close('keep', { focus: true });
  });
  ok.addEventListener('click', () => close('keep', { focus: true }));
  cancel.addEventListener('click', () => close('cancel', { focus: true }));
  x.addEventListener('click', () => close('cancel', { focus: true }));

  const outside = (e) => { if (!box.contains(e.target)) close('keep'); };
  const keys = (e) => {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close('cancel', { focus: true }); return; }
    if (!box.contains(e.target)) return;
    if (e.key === 'Tab') { // التركيز بيضل جوّا النافذة
      const all = [...box.querySelectorAll('button, input, [tabindex="0"]')].filter((n) => n.offsetParent !== null);
      const i = all.indexOf(document.activeElement), next = e.shiftKey ? (i <= 0 ? all.length - 1 : i - 1) : (i + 1) % all.length;
      e.preventDefault(); e.stopPropagation(); all[next]?.focus();
    }
  };
  const place = () => {
    box.classList.toggle('sheet', narrow());
    if (narrow()) { box.style.left = box.style.top = ''; return; }
    const at = line.from + item.at; // المعاينة ما بتغيّر شي قبل موضع المربع
    const sw = [...view.contentDOM.querySelectorAll('.cm-swatch')].find((n) => view.posAtDOM(n) === at);
    const r = (sw || view.contentDOM).getBoundingClientRect(), w = box.offsetWidth, h = box.offsetHeight;
    const fit = (v, max) => Math.max(8, Math.min(v, max - 8));
    let left = fit(r.left + r.width / 2 - w / 2, innerWidth - w), top = r.bottom + 8;
    if (top + h > innerHeight - 8) top = r.top - h - 8;
    if (top < 8) { // ما بتكفي لا تحت ولا فوق: جنب نص السطر، حتى يضل ظاهر وقت المعاينة
      const text = document.createRange();
      text.selectNodeContents(sw?.closest('.cm-line') || view.contentDOM);
      const t = text.getBoundingClientRect();
      left = fit(t.left - w - 12 >= 8 ? t.left - w - 12 : t.right + 12, innerWidth - w);
      top = fit(r.top - h / 2, innerHeight - h);
    }
    box.style.left = `${left}px`; box.style.top = `${top}px`;
  };

  open = { view, box, item, facts, lineText: line.text, lineNumber: line.number, lineFrom: line.from, expect: view.state.doc,
    applied: false, pending: null, writing: false, frame: 0, touch, outside, keys, place };
  document.body.append(box);
  oldChip.style.background = item.hex;
  paint();
  place();
  document.addEventListener('pointerdown', outside, true);
  document.addEventListener('keydown', keys, true);
  window.addEventListener('resize', place);
  // على اللمس: التركيز على النافذة نفسها (حقل النص بيفتح لوحة المفاتيح وبيغطّي)
  (touch || !custom ? box : sv).focus({ preventScroll: true });
}
// ───────────── الكبس على المربع ─────────────
/** هل النقطة على المربع (الحاشية) مش على الحرف؟ بهامش صغير للإصبع */
function onSwatch(node, x, slack) {
  const r = node.getBoundingClientRect(), css = getComputedStyle(node), pad = parseFloat(css.paddingInlineStart) || 0;
  return css.direction === 'ltr' ? x >= r.left - slack && x <= r.left + pad + 1 : x <= r.right + slack && x >= r.right - pad - 1;
}
let lastPointer = 'mouse';
const clicks = EditorView.domEventHandlers({
  pointerdown(e) { lastPointer = e.pointerType; return false; },
  mousedown(e, view) {
    const node = e.target.closest?.('.cm-swatch');
    const finger = lastPointer === 'touch';
    if (!node || e.button !== 0 || e.shiftKey || e.ctrlKey || e.metaKey || e.altKey || !onSwatch(node, e.clientX, finger ? 8 : 3)) return false;
    const pos = view.posAtDOM(node), found = itemsAt(view, pos);
    const item = found?.items.find((i) => found.line.from + i.at === pos);
    if (!item) return false;
    e.preventDefault();
    openPicker(view, { ...found, item }, { touch: finger });
    return true;
  },
});

// الأعلى أولوية: الحرف بيتلف جوّا التلوين والعزل، فما بيقطّعهم
export const colourSwatches = new URLSearchParams(globalThis.location?.search).get('swatch') === 'off' ? [] : [Prec.highest(swatches), Prec.high(clicks)];

/** أمر لوحة المفاتيح (commands.js) */
export function pickColourAtCursor(view) {
  const found = colourAtCursor(view);
  if (!found) return false;
  openPicker(view, found);
  return true;
}
