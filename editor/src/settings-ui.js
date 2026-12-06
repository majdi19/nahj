// حوار «الإعدادات»: بيتولّد كله من جدول الإعدادات (registry.settings). كل صف بيغيّر الإعداد فورًا، وزر «استعادة الافتراضي».
import { GROUPS } from './settings.js';
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export function initSettingsUI({ table, settings, askChoice }) {
  let wrap = null, back = null, body;
  function control(d) {
    const v = settings.state[d.key];
    if (d.type === 'bool') {
      const b = el('button', 'sw' + (v ? ' on' : '')); b.type = 'button'; b.setAttribute('role', 'switch'); b.setAttribute('aria-checked', String(v)); b.setAttribute('aria-label', d.label); b.append(el('i'));
      b.onclick = () => settings.set({ [d.key]: !settings.state[d.key] });
      return b;
    }
    if (d.type === 'enum') {
      const sel = el('select'); sel.setAttribute('aria-label', d.label);
      for (const o of d.options) { const op = el('option', '', o.label || o); op.value = o.value ?? o; sel.append(op); }
      sel.value = v; sel.onchange = () => settings.set({ [d.key]: sel.value });
      return sel;
    }
    const box = el('span', 'stp'); box.dir = 'ltr';
    const step = d.step || 1, out = el('output', '', d.type === 'float' ? v.toFixed(1) : String(v));
    const mk = (t, aria, delta) => { const b = el('button', '', t); b.type = 'button'; b.setAttribute('aria-label', aria); b.onclick = () => settings.set({ [d.key]: settings.state[d.key] + delta }); b.disabled = delta < 0 ? v <= d.min : v >= d.max; return b; };
    box.append(mk('−', 'إنقاص ' + d.label, -step), out, mk('+', 'زيادة ' + d.label, step));
    return box;
  }
  function render() {
    body.replaceChildren();
    for (const [g, title] of Object.entries(GROUPS)) {
      const defs = table.list().filter((d) => d.group === g && !d.hidden);
      if (!defs.length) continue;
      const sec = el('section', 'st-sec'); sec.append(el('h3', '', title));
      for (const d of defs) {
        const r = el('div', 'st-row'); r.dataset.key = d.key;
        r.append(el('span', 'st-lab', d.label), control(d));
        sec.append(r);
      }
      body.append(sec);
    }
  }
  const firstControl = () => wrap.querySelector('select, button.sw, .stp button:not(:disabled)');
  function build() {
    wrap = el('div', 'pal-back st-back'); wrap.hidden = true;
    const box = el('div', 'pal st'); box.setAttribute('role', 'dialog'); box.setAttribute('aria-modal', 'true'); box.setAttribute('aria-label', 'الإعدادات'); box.dir = 'rtl';
    const head = el('div', 'st-head'); head.append(el('h2', '', 'الإعدادات'), el('span', 'grow'));
    const reset = el('button', 'txt', 'استعادة الافتراضي'); reset.type = 'button'; reset.id = 'st-reset';
    reset.onclick = async () => {
      const r = await askChoice({ title: 'استعادة كل الإعدادات؟', body: 'يعود المظهر والتخطيط والأجزاء الظاهرة إلى الافتراضي. لا تتغيّر الاختصارات ولا الملفات المفتوحة.', choices: [{ id: 'yes', label: 'استعادة', primary: true }, { id: 'no', label: 'إلغاء' }] });
      if (r === 'yes') settings.reset();
      firstControl()?.focus();
    };
    const close = el('button', 'txt', 'إغلاق'); close.type = 'button'; close.onclick = () => api.close();
    head.append(reset, close);
    body = el('div', 'st-body');
    box.append(head, body); wrap.append(box); document.body.append(wrap);
    wrap.addEventListener('mousedown', (e) => { if (e.target === wrap) api.close(); });
    wrap.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); api.close(); } });
    settings.subscribe(() => {
      if (!api.isOpen()) return;
      const k = document.activeElement?.closest?.('[data-key]')?.dataset.key;
      render();
      if (k) wrap.querySelector(`[data-key="${k}"] select, [data-key="${k}"] button.sw, [data-key="${k}"] .stp button:not(:disabled)`)?.focus();
    });
  }
  const api = {
    open() { if (!wrap) build(); back = document.activeElement; render(); wrap.hidden = false; firstControl()?.focus(); },
    close() { if (!wrap || wrap.hidden) return; wrap.hidden = true; if (back?.isConnected) back.focus(); },
    isOpen: () => !!wrap && !wrap.hidden,
  };
  return api;
}
