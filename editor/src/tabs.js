// ألسنة الملفات: عدة ملفات مفتوحة، لكل واحد حالته (نص، تراجع، مؤشر، تمرير). المحرر (EditorView) واحد أو اثنان (شاشة مقسومة)،
// والتبديل بـsetState. «التبويب الفعّال» = تبويب الجهة اللي فيها المؤشر. هنا النموذج والشريط فقط؛ كل ما يخص الملفات والدروس
// والتخزين بيجي من main.js عبر hooks.
import { putName, plainName } from './filename.js';
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const PLUS = '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4v12M4 10h12"/></svg>';

export function initTabs({ view, strip, makeState, hooks }) {
  const tabs = [];
  const panes = [{ view, tab: null }];
  let focus = 0, seq = 0;
  const rid = () => 't' + (++seq) + Math.random().toString(36).slice(2, 6);
  const paneOfTab = (t) => panes.findIndex((p) => p.tab === t);
  const textOf = (t) => { const i = paneOfTab(t); return i >= 0 ? panes[i].view.state.doc.toString() : t.state ? t.state.doc.toString() : t.text; };
  const act = () => panes[focus].tab;

  /** اسم جديد غير مستعمل: «بدون عنوان.nahj» ثم «بدون عنوان 2.nahj»... */
  function freshName() {
    const used = new Set(tabs.map((t) => t.name));
    for (let i = 1; ; i++) { const n = i === 1 ? 'بدون عنوان.nahj' : `بدون عنوان ${i}.nahj`; if (!used.has(n)) return n; }
  }
  function add(o = {}) {
    const t = { id: rid(), name: o.name || freshName(), handle: null, dirty: false, lesson: 0, kind: 'file', state: null, text: '', sel: null, top: 0, ...o };
    if (!t.dirty) t.base = t.text; // آخر نص انفتح أو انحفظ (main.js: syncDirty)
    const cur = act();
    tabs.splice(cur ? tabs.indexOf(cur) + 1 : tabs.length, 0, t);
    return t;
  }
  /** يحفظ حالة تبويب الجهة i (قبل ما نغيّره) */
  function leave(i) { const p = panes[i]; if (p.tab) { p.tab.state = p.view.state; p.tab.top = p.view.scrollDOM.scrollTop; } }
  function enter(i, t) {
    const p = panes[i];
    p.tab = t;
    const st = t.state ?? makeState(t.text, t.sel);
    t.state = null; t.text = '';
    p.view.setState(st);
    const top = t.top || 0;
    p.view.scrollDOM.scrollTop = top;
    requestAnimationFrame(() => { if (p.tab === t) p.view.scrollDOM.scrollTop = top; });
  }
  /** يعرض التبويب بالجهة الفعّالة (أو يروح للجهة اللي عارضته). keepOld = التبويب القديم انحذف (ما منحفظ حالته). */
  function activate(t, keepOld = true) {
    if (!t) return;
    const at = paneOfTab(t);
    if (at >= 0) { focusPane(at); render(); return; }
    const prev = act();
    hooks.beforeLeave?.(prev, t);
    if (keepOld) leave(focus);
    enter(focus, t);
    hooks.afterEnter?.(t, prev);
    render();
  }
  function focusPane(i) {
    if (i === focus || !panes[i]?.tab) return;
    const prev = act();
    focus = i;
    hooks.beforeLeave?.(prev, act());
    hooks.afterEnter?.(act(), prev);
    render();
  }
  const open = (o, go = true) => { const t = add(o); if (go) activate(t); else render(); return t; };

  // ───────────── الشاشة المقسومة ─────────────
  /** يفتح الجهة الثانية (view2 جاهز من main.js) على التبويب t */
  function openSplit(view2, t) {
    if (panes.length > 1) return;
    panes.push({ view: view2, tab: null });
    enter(1, t);
    hooks.splitChanged?.(true);
    render();
  }
  function closeSplit() {
    if (panes.length < 2) return;
    leave(1);
    const keep = panes[0].tab;
    panes[1].tab = null;
    panes.pop();
    const was = focus;
    focus = 0;
    hooks.splitChanged?.(false);
    if (was !== 0) hooks.afterEnter?.(keep, null);
    render();
  }
  const hasSplit = () => panes.length > 1;

  const closing = new Set(); // تبويب سؤاله لسا مفتوح: ما بنسأل عنه مرتين
  async function close(t, { force = false } = {}) {
    if (!tabs.includes(t)) return true;
    // تبويب الدرس نصه محفوظ بخطوته، إلا إذا التخزين ما قبل: وقتها بنسأل زي أي ملف
    const needs = t.dirty && (!t.lesson || !!hooks.lessonUnsafe?.(t));
    if (needs && !force) {
      if (closing.has(t)) return false;
      closing.add(t);
      try {
        const r = await hooks.confirmClose(t);
        if (r === null || r === 'cancel') return false;
        if (!tabs.includes(t)) return true; // انسكّر وإحنا مستنّيين الجواب
        if (r === 'save') {
          activate(t);
          if (!(await hooks.saveActive()) || t.dirty) return false;
        } else hooks.discard(t, textOf(t));
      } finally { closing.delete(t); }
    }
    // بعد أي انتظار: إذا التبويب راح، indexOf = -1 و splice(-1) كانت بتمسح آخر تبويب بلا سؤال
    if (!tabs.includes(t)) return true;
    hooks.beforeRemove?.(t); // قبل ما نبدّل محتوى المحرر: خطوة الدرس بتنحفظ من نصها هي
    const i = tabs.indexOf(t), at = paneOfTab(t);
    if (at < 0) { tabs.splice(i, 1); render(); hooks.changed?.(); return true; }
    // التبويب معروض بجهة: نختار بديلًا (جاور غير معروض بالجهة الثانية)
    const free = tabs.filter((x) => x !== t && paneOfTab(x) < 0);
    const next = free.find((x) => tabs.indexOf(x) >= i) ?? free[free.length - 1] ?? null;
    tabs.splice(i, 1);
    panes[at].tab = null;
    if (next) {
      enter(at, next);
      if (at === focus) hooks.afterEnter?.(next, null); else hooks.splitChanged?.(true);
    } else if (hasSplit()) {
      // ما في تبويب فاضي للجهة: نسكّر التقسيم ونكمل بالتبويب اللي بالجهة الثانية
      const other = panes[1 - at].tab;
      if (at === 0) { leave(1); panes[0].tab = other; panes[0].view.setState(other.state); other.state = null; panes[0].view.scrollDOM.scrollTop = other.top || 0; }
      panes[1].tab = null; panes.pop(); focus = 0;
      hooks.splitChanged?.(false);
      hooks.afterEnter?.(panes[0].tab, null);
    } else {
      const n = add({ text: '' });
      focus = at;
      enter(at, n);
      hooks.afterEnter?.(n, null);
    }
    render();
    hooks.changed?.();
    return true;
  }
  const step = (d) => { if (tabs.length < 2) return; const cur = tabs.indexOf(act()); let j = cur; do { j = (j + d + tabs.length) % tabs.length; } while (paneOfTab(tabs[j]) >= 0 && j !== cur); activate(tabs[j]); };

  /** استرجاع جلسة: recs بالترتيب، والتبويب الفعّال نصه عند المحرر أصلًا (view جاهز بحالته) */
  function restore(recs, activeIdx) {
    for (const r of recs) tabs.push({ id: r.id || rid(), name: r.name || freshName(), handle: null, dirty: !!r.dirty, base: r.dirty ? undefined : String(r.text ?? ''), lesson: r.lesson || 0, kind: r.kind || (r.lesson ? 'lesson' : 'file'), state: null, text: String(r.text ?? ''), sel: r.sel || null, top: r.top || 0 });
    const a = tabs[Math.min(activeIdx, tabs.length - 1)];
    a.text = '';
    panes[0].tab = a;
    render();
  }

  // ───────────── الشريط ─────────────
  const list = strip.querySelector('.tabs-list'), addBtn = strip.querySelector('.tab-new');
  function render() {
    list.replaceChildren();
    for (const t of tabs) {
      const at = paneOfTab(t), on = at === focus, also = at >= 0 && !on;
      const b = el('div', 'tab' + (on ? ' on' : '') + (also ? ' also' : ''));
      b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', String(on)); b.tabIndex = on ? 0 : -1; b.dataset.id = t.id;
      b.title = t.handle?.path || plainName(t.name);
      const nm = putName(el('span', 'tab-name'), t.name);
      const dot = el('i', 'dot', ''); dot.hidden = !t.dirty; dot.title = 'تغييرات غير محفوظة';
      const x = el('button', 'tab-x', '×'); x.type = 'button'; x.tabIndex = -1; x.setAttribute('aria-label', 'أغلق ' + plainName(t.name)); x.title = 'أغلق (Ctrl+W)';
      b.append(nm, dot, x);
      b.addEventListener('mousedown', (e) => { if (e.button === 1) e.preventDefault(); });
      b.addEventListener('auxclick', (e) => { if (e.button === 1) { e.preventDefault(); close(t); } });
      b.addEventListener('click', (e) => { if (e.target === x) { e.stopPropagation(); close(t); } else { activate(t); panes[focus].view.focus(); } });
      list.append(b);
    }
    list.querySelector('.tab.on')?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  }
  // الواجهة من اليمين: العجلة لتحت = الألسنة اللي بعد (لليسار)
  list.addEventListener('wheel', (e) => { if (!e.deltaX) list.scrollLeft -= e.deltaY; }, { passive: true });
  list.addEventListener('keydown', (e) => {
    const cur = tabs.find((t) => t.id === e.target.closest?.('.tab')?.dataset.id);
    if (!cur) return;
    const i = tabs.indexOf(cur);
    // الاتجاه بصري: بالواجهة العربية السهم الأيمن = السابق
    const move = (j) => { const t = tabs[(j + tabs.length) % tabs.length]; activate(t); list.querySelector('.tab.on')?.focus(); };
    if (e.key === 'ArrowRight') { e.preventDefault(); move(i - 1); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); move(i + 1); }
    else if (e.key === 'Home') { e.preventDefault(); move(0); }
    else if (e.key === 'End') { e.preventDefault(); move(tabs.length - 1); }
    else if (e.key === 'Delete') { e.preventDefault(); close(cur); }
    else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); panes[focus].view.focus(); }
  });
  addBtn.innerHTML = PLUS + '<span>ملف جديد</span>';

  return {
    get active() { return act(); },
    get focus() { return focus; },
    get focusedView() { return panes[focus].view; },
    views: () => panes.map((p) => p.view),
    paneTab: (i) => panes[i]?.tab ?? null,
    tabOfView: (v) => panes.find((p) => p.view === v)?.tab ?? null,
    list: () => tabs,
    add, open, activate, close, restore, render, step, freshName, textOf, focusPane, openSplit, closeSplit, hasSplit,
    paneOfTab,
    byId: (id) => tabs.find((t) => t.id === id),
    scrollOf: (t) => { const i = paneOfTab(t); return i >= 0 ? panes[i].view.scrollDOM.scrollTop : t.top; },
    selOf: (t) => { const i = paneOfTab(t); const st = i >= 0 ? panes[i].view.state : t.state; return st ? { anchor: st.selection.main.anchor, head: st.selection.main.head } : t.sel; },
  };
}
