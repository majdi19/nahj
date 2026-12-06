// لوحة الأوامر (Ctrl+Shift+P) وفتح سريع للملفات (Ctrl+P) وتعديل الاختصارات. بحث عربي: بلا تشكيل ولا تطويل،
// وأ إ آ = ا، ى = ي، ة = ه، ؤ = و، ئ = ي، والأرقام الهندية = لاتينية. كل كلمة بالاستعلام لازم تظهر (بأي ترتيب).
import { niceCombo } from './keys.js';
import { putName } from './filename.js';

const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export function norm(s) {
  return String(s ?? '').toLowerCase()
    .replace(/[ً-ٰٟۖ-ۭـ]/g, '')
    .replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, 'ه').replace(/ؤ/g, 'و').replace(/ئ/g, 'ي')
    .replace(/[٠-٩]/g, (d) => String('٠١٢٣٤٥٦٧٨٩'.indexOf(d)))
    .replace(/[۰-۹]/g, (d) => String('۰۱۲۳۴۵۶۷۸۹'.indexOf(d)))
    .replace(/\s+/g, ' ').trim();
}
/** درجة تطابق الاستعلام مع نص (أعلى = أحسن). null = ما تطابق. */
export function score(query, text) {
  const q = norm(query), t = norm(text);
  if (!q) return 0;
  let total = 0;
  for (const tok of q.split(' ')) {
    const i = t.indexOf(tok);
    if (i >= 0) { total += 100 - Math.min(i, 60) + (i === 0 || t[i - 1] === ' ' ? 40 : 0); continue; }
    // حروف بالترتيب (تقريبي) لكلمة من 3 حروف فأكثر
    if (tok.length >= 3) { let k = 0; for (const ch of t) if (ch === tok[k]) k++; if (k === tok.length) { total += 20; continue; } }
    return null;
  }
  return total;
}

export function initPalette({ commands, keys, fileItems, afterClose }) {
  let wrap = null, input, list, foot, mode = 'cmd', items = [], shown = [], cur = 0, back = null, recording = null;
  const titles = { cmd: 'اكتب اسم أمر…', file: 'اكتب اسم ملف…', keys: 'اختر أمرًا لتغيّر اختصاره…' };

  function build() {
    wrap = el('div', 'pal-back'); wrap.hidden = true;
    const box = el('div', 'pal'); box.setAttribute('role', 'dialog'); box.setAttribute('aria-modal', 'true'); box.setAttribute('aria-label', 'لوحة الأوامر'); box.dir = 'rtl';
    input = el('input', 'pal-in'); input.type = 'text'; input.dir = 'rtl'; input.autocomplete = 'off'; input.spellcheck = false;
    input.setAttribute('role', 'combobox'); input.setAttribute('aria-expanded', 'true'); input.setAttribute('aria-controls', 'pal-list'); input.setAttribute('aria-autocomplete', 'list');
    list = el('div', 'pal-list'); list.id = 'pal-list'; list.setAttribute('role', 'listbox');
    foot = el('div', 'pal-foot');
    box.append(input, list, foot); wrap.append(box); document.body.append(wrap);
    input.addEventListener('input', () => { input.dir = input.value ? 'auto' : 'rtl'; cur = 0; render(); });
    input.addEventListener('keydown', onKey);
    wrap.addEventListener('mousedown', (e) => { if (e.target === wrap) close(); });
    list.addEventListener('mousedown', (e) => e.preventDefault()); // التركيز يضل بحقل البحث
  }

  const source = () => {
    if (mode === 'file') return fileItems();
    return commands.list().filter((c) => mode === 'keys' || commands.enabled(c.id)).map((c) => ({
      id: c.id, label: c.name, hint: c.group, keys: keys.keysFor(c.id), run: () => commands.run(c.id), custom: keys.isCustom(c.id),
    }));
  };
  function render() {
    const q = input.value;
    const scored = [];
    items.forEach((it, i) => { const s = score(q, `${it.label} ${it.hint || ''} ${mode === 'file' ? '' : it.id}`); if (s !== null) scored.push([s, i, it]); });
    scored.sort((a, b) => b[0] - a[0] || a[1] - b[1]);
    shown = scored.map((x) => x[2]);
    cur = Math.min(cur, Math.max(0, shown.length - 1));
    list.replaceChildren();
    shown.forEach((it, i) => {
      const r = el('div', 'pal-row' + (i === cur ? ' cur' : '')); r.id = 'pal-' + i; r.setAttribute('role', 'option'); r.setAttribute('aria-selected', String(i === cur));
      const nm = el('span', 'pal-name', it.label);
      r.append(mode === 'file' ? putName(nm, it.label) : nm);
      if (it.hint) r.append(el('small', 'pal-hint', it.hint));
      r.append(el('span', 'grow'));
      if (it.mark) r.append(el('i', 'dot'));
      if (it.keys?.length) { const k = el('kbd', 'pal-kbd' + (it.custom ? ' custom' : ''), it.keys.map(niceCombo).join('  ·  ')); k.dir = 'ltr'; r.append(k); }
      r.addEventListener('click', () => { cur = i; choose(); });
      list.append(r);
    });
    if (!shown.length) list.append(el('div', 'pal-none', 'لا شيء بهذا الاسم'));
    input.setAttribute('aria-activedescendant', shown.length ? 'pal-' + cur : '');
    list.querySelector('.cur')?.scrollIntoView({ block: 'nearest' });
    if (!recording) foot.textContent = mode === 'keys' ? 'Enter: غيّر الاختصار · Delete: استعادة الافتراضي · Esc: إغلاق' : mode === 'file' ? 'Enter: افتح · Esc: إغلاق' : 'Enter: نفّذ · Esc: إغلاق';
  }
  function choose() {
    const it = shown[cur];
    if (!it) return;
    if (mode === 'keys') { record(it); return; }
    close();
    it.run();
  }
  /** تسجيل اختصار جديد لأمر */
  function record(it) {
    recording = it;
    foot.textContent = `اضغط الاختصار الجديد لـ«${it.label}» (Esc للإلغاء)`; foot.classList.add('rec');
    keys.captureNext((combo) => {
      recording = null; foot.classList.remove('rec');
      if (combo) {
        const r = keys.set(it.id, [combo]);
        if (!r.ok) { render(); foot.textContent = `${niceCombo(combo)} مستخدم للأمر «${commands.get(r.with)?.name}»`; foot.classList.add('bad'); return; }
      }
      foot.classList.remove('bad');
      items = source(); render(); input.focus();
    });
  }
  function onKey(e) {
    if (recording) return; // keys.js بيلتقط الاختصار
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); cur = Math.min(shown.length - 1, cur + 1); render(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); cur = Math.max(0, cur - 1); render(); }
    else if (e.key === 'Enter') { e.preventDefault(); choose(); }
    else if (e.key === 'Delete' && mode === 'keys' && shown[cur] && input.selectionStart === input.value.length) { e.preventDefault(); keys.reset(shown[cur].id); items = source(); render(); }
    else if (e.key === 'Tab') { e.preventDefault(); }
  }
  function open(m = 'cmd') {
    if (!wrap) build();
    back = document.activeElement;
    mode = m; cur = 0; input.value = ''; input.dir = 'rtl'; input.placeholder = titles[m];
    wrap.querySelector('.pal').setAttribute('aria-label', m === 'file' ? 'فتح سريع' : m === 'keys' ? 'اختصارات لوحة المفاتيح' : 'لوحة الأوامر');
    items = source(); wrap.hidden = false; foot.classList.remove('bad', 'rec');
    render(); input.focus();
  }
  function close() {
    if (!wrap || wrap.hidden) return;
    wrap.hidden = true; recording = null;
    if (back?.isConnected) back.focus();
    afterClose?.();
  }
  return { open, close, isOpen: () => !!wrap && !wrap.hidden, get mode() { return mode; } };
}
