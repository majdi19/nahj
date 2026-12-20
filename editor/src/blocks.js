// قطعة «الأقسام الملوّنة» (بتنشال: هالملف وblocks-plan.js وقسمها بـstyle.css): لون هادي لكل قسم حسب شغله، وطي القسم،
// وخريطة جانبية بتنقلك. التقسيم نفسه بـblocks-plan.js. على مسار الكتابة: المواقع بتنزاح مع التعديل بس، والتقسيم بينعاد بعد
// RECOMPUTE_MS هدوء (تحليل الأسطر جاهز من التلوين الحي، فما بنحلّل إشي مرتين).
import { StateEffect, StateField } from '@codemirror/state';
import { Decoration, EditorView, ViewPlugin } from '@codemirror/view';
import { codeFolding, foldGutter, foldService, foldedRanges, unfoldEffect } from '@codemirror/language';
import { liveColour, nameKey } from './lang-mode.js';
import { DRAW_NAMES } from './game.js';
import { createPlanner, KINDS } from './blocks-plan.js';

export const RECOMPUTE_MS = 250;
const planner = createPlanner({ key: nameKey, drawNames: DRAW_NAMES });

function compute(state) {
  const model = state.field(liveColour.model), doc = state.doc, texts = [];
  for (const it = doc.iterLines(); !it.next().done;) texts.push(it.value);
  const { blocks, active } = planner(texts, model.lines, model.defs);
  return {
    active,
    list: blocks.map((b) => ({ from: doc.line(b.start).from, head: doc.line(b.head).from, to: doc.line(b.end).to, kind: b.kind, name: b.name })),
  };
}
const same = (a, b) => a.active === b.active && a.list.length === b.list.length
  && a.list.every((x, i) => { const y = b.list[i]; return x.from === y.from && x.head === y.head && x.to === y.to && x.kind === y.kind && x.name === y.name; });

const setBlocks = StateEffect.define();
export const blocksField = StateField.define({
  create: compute,
  update(value, tr) {
    for (const e of tr.effects) if (e.is(setBlocks)) return e.value;
    if (!tr.docChanged) return value;
    // تعديل بيغطّي أغلب الملف (فتح ملف، لصق ضخم): المواقع القديمة ما إلها معنى، فبنحسب فورًا
    let touched = 0;
    tr.changes.iterChangedRanges((a, b, c, d) => { touched += Math.max(b - a, d - c); });
    if (touched * 2 > tr.state.doc.length) return compute(tr.state);
    const m = tr.changes;
    return { active: value.active, list: value.list.map((x) => ({ ...x, from: m.mapPos(x.from, -1), head: m.mapPos(x.head, -1), to: m.mapPos(x.to, 1) })) };
  },
  provide: (f) => EditorView.editorAttributes.from(f, (v) => (v.active ? { class: 'cm-has-blocks' } : {})),
});

/** رقم القسم اللي فيه الموضع (أو -1) */
export function blockAt(list, pos) {
  let lo = 0, hi = list.length - 1, found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (list[mid].from <= pos) { found = mid; lo = mid + 1; } else hi = mid - 1;
  }
  return found >= 0 && pos <= list[found].to ? found : -1;
}

const LINE = Object.fromEntries(Object.keys(KINDS).map((k) => [k, Decoration.line({ class: 'cm-blk cm-blk-' + k })]));
function draw(view) {
  const { list, active } = view.state.field(blocksField), out = [];
  if (!active) return Decoration.none;
  let done = -1;
  for (const { from, to } of view.visibleRanges) {
    for (let pos = from; pos <= to;) {
      const line = view.state.doc.lineAt(pos);
      if (line.from > done) {
        const i = blockAt(list, line.from);
        if (i >= 0) out.push(LINE[list[i].kind].range(line.from));
        done = line.from;
      }
      pos = line.to + 1;
    }
  }
  return Decoration.set(out);
}

const painter = (onChange) => ViewPlugin.fromClass(class {
  constructor(view) { this.view = view; this.timer = 0; this.deco = draw(view); this.tell(); }
  update(u) {
    const moved = u.startState.field(blocksField, false) !== u.state.field(blocksField);
    if (moved || u.viewportChanged || u.docChanged) this.deco = draw(u.view);
    if (u.docChanged) {
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.recompute(), RECOMPUTE_MS);
    }
    if (moved || u.selectionSet || (u.focusChanged && u.view.hasFocus)) this.tell();
  }
  recompute() {
    const state = this.view.state, next = compute(state);
    if (!same(state.field(blocksField), next)) this.view.dispatch({ effects: setBlocks.of(next) });
  }
  tell() { queueMicrotask(() => onChange(this.view)); } // برّا دورة التحديث
  destroy() { clearTimeout(this.timer); onChange(this.view); }
}, { decorations: (v) => v.deco });

// ───── الطي: جسم القسم (من آخر سطر العنوان لآخر القسم) ─────
const folder = foldService.of((state, lineStart, lineEnd) => {
  const v = state.field(blocksField, false);
  if (!v?.active) return null;
  const i = blockAt(v.list, lineStart), b = v.list[i];
  return b && b.head >= lineStart && b.head <= lineEnd && b.to > lineEnd ? { from: lineEnd, to: b.to } : null;
});
const folding = codeFolding({
  preparePlaceholder: (state, range) => state.doc.lineAt(range.to).number - state.doc.lineAt(range.from).number,
  placeholderDOM(view, onclick, hidden) {
    const e = Object.assign(document.createElement('span'), { className: 'cm-foldPlaceholder', textContent: `⋯ ${hidden}`, title: 'افتح القسم المطوي' });
    e.dir = 'ltr';
    e.setAttribute('aria-label', `قسم مطوي (أسطر: ${hidden}). اضغط لتفتحه`);
    e.onclick = onclick;
    return e;
  },
});
const arrows = foldGutter({
  markerDOM(open) {
    const e = Object.assign(document.createElement('span'), { className: open ? 'blk-arrow' : 'blk-arrow shut', title: open ? 'اطوِ القسم' : 'افتح القسم' });
    e.textContent = open ? '▾' : '◂'; // المطوي بيأشّر لليسار: اتجاه القراءة
    return e;
  },
  foldingChanged: (u) => u.startState.field(blocksField, false) !== u.state.field(blocksField, false),
});

/** إضافة المحرر. onChange(view): الأقسام أو مكان المؤشر تغيّر (للخريطة) */
export const blocksExtension = (onChange) => [blocksField, painter(onChange), folder, folding, arrows];

/** تأثيرات بتفتح أي طي بيغطّي المدى (للقفز من الخريطة، وللتتبّع خطوة خطوة) */
export function unfoldIn(state, from, to) {
  const out = [];
  foldedRanges(state).between(from, to, (a, b) => { out.push(unfoldEffect.of({ from: a, to: b })); });
  return out;
}

// ───── الخريطة الجانبية ─────
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export function initBlockMap({ box, view, touch }) {
  const toggle = el('button', 'bm-toggle'), panel = el('div', 'bm-panel'), list = el('div', 'bm-list'), legend = el('div', 'bm-legend');
  toggle.type = 'button';
  toggle.title = 'خريطة البرنامج';
  toggle.setAttribute('aria-label', 'خريطة البرنامج');
  toggle.setAttribute('aria-expanded', 'false');
  toggle.append(el('i'), el('i'), el('i'));
  panel.append(list, legend);
  box.append(toggle, panel);
  const open = (on) => { box.classList.toggle('open', on); toggle.setAttribute('aria-expanded', String(on)); };
  toggle.addEventListener('mousedown', (e) => e.preventDefault()); // المؤشر ولوحة المفاتيح بيضلوا
  toggle.onclick = () => { open(!box.classList.contains('open')); if (box.classList.contains('open')) list.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest' }); };
  document.addEventListener('pointerdown', (e) => { if (!box.contains(e.target)) open(false); });
  box.addEventListener('keydown', (e) => { if (e.key === 'Escape') { open(false); view().focus(); } });

  function jump(i) {
    const v = view(), b = v.state.field(blocksField, false)?.list[i];
    if (!b) return;
    open(false);
    v.dispatch({ selection: { anchor: b.head, assoc: -1 }, effects: [...unfoldIn(v.state, b.from, b.to), EditorView.scrollIntoView(b.from, { y: 'start', yMargin: 12 })], userEvent: 'select' });
    if (!touch) v.focus(); // باللمس لوحة المفاتيح بتغطّي اللي رحت تقراه
  }
  let drawn = '', current = -1;
  function render(from) {
    const v = view();
    if (from && v.dom !== from.dom) return; // الجهة التانية بالشاشة المقسومة
    const value = v.state.field(blocksField, false);
    if (!value?.active) { box.hidden = true; drawn = ''; open(false); return; }
    box.hidden = false;
    const signature = value.list.map((b) => b.kind + '\u0000' + b.name).join('\u0001');
    if (signature !== drawn) {
      drawn = signature; current = -1;
      list.replaceChildren(...value.list.map((b, i) => {
        const item = el('button', 'bm-item bm-' + b.kind);
        item.type = 'button';
        item.title = `${b.name} (${KINDS[b.kind]})`;
        item.setAttribute('aria-label', `${b.name}، قسم ${KINDS[b.kind]}`);
        const name = el('span', 'bm-name', b.name);
        name.dir = 'auto';
        item.append(name);
        item.addEventListener('mousedown', (e) => e.preventDefault());
        item.onclick = () => jump(i);
        return item;
      }));
      const used = new Set(value.list.map((b) => b.kind));
      // وسم الألوان بيفيد لما يكون في أكثر من لون؛ لون واحد وحده بلا معنى
      legend.hidden = used.size < 2;
      legend.replaceChildren(...Object.entries(KINDS).filter(([k]) => used.has(k)).map(([k, label]) => el('span', 'bm-key bm-' + k, label)));
    }
    const at = blockAt(value.list, v.state.doc.lineAt(v.state.selection.main.head).from);
    if (at !== current || !list.querySelector('[aria-current]')) {
      current = at;
      [...list.children].forEach((item, i) => (i === at ? item.setAttribute('aria-current', 'true') : item.removeAttribute('aria-current')));
      if (at >= 0 && box.offsetParent) {
        const item = list.children[at], top = item.offsetTop - list.offsetTop;
        if (top < list.scrollTop || top + item.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = top - list.clientHeight / 2;
      }
    }
  }
  return { render };
}
