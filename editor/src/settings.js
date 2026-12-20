export const FONTS = ['plex', 'naskh', 'kufi'];
export const THEMES = ['auto', 'light', 'dark', 'sepia', 'contrast', 'contrast-light'];
const opt = (value, label) => ({ value, label });
// جدول الإعدادات: مصدر واحد للمفاتيح والأنواع والحدود والافتراضي (registry.js بيتحقق منه، وsettings-ui.js بيولّد الواجهة منه).
// dataset/css = وين بينطبّق على الصفحة. hidden = ما بيظهر بحوار الإعدادات (حالة بتتغيّر بالسحب).
export const SETTING_DEFS = [
  { key: 'theme', type: 'enum', default: 'auto', label: 'الوضع', group: 'look', dataset: 'theme', unset: 'auto',
    options: [opt('auto', 'يتبع النظام'), opt('light', 'فاتح'), opt('dark', 'داكن'), opt('sepia', 'ورقي دافئ'), opt('contrast', 'تباين عالٍ (داكن)'), opt('contrast-light', 'تباين عالٍ (فاتح)')] },
  { key: 'font', type: 'enum', default: 'plex', label: 'خط الكتابة العربي', group: 'look', dataset: 'font', options: [opt('plex', 'بلكس'), opt('naskh', 'نسخ'), opt('kufi', 'كوفي')] },
  { key: 'latin', type: 'enum', default: 'cascadia', label: 'خط الحروف اللاتينية والأرقام', group: 'look', dataset: 'latin', options: [opt('cascadia', 'كاسكاديا (آلة كاتبة)'), opt('plex', 'بلكس (كالعربي)')] },
  { key: 'fs', type: 'int', default: 18, min: 14, max: 26, label: 'حجم الخط', group: 'look', css: ['--fs', 'px'] },
  { key: 'lh', type: 'float', default: 1.7, min: 1.7, max: 2.3, step: 0.1, label: 'تباعد السطور', group: 'look', css: ['--lh', ''] },
  { key: 'colours', type: 'enum', default: 'b', label: 'ألوان الكود', group: 'look', dataset: 'colours', options: [opt('a', 'هادئة'), opt('b', 'أوضح')] },
  { key: 'lines', type: 'enum', default: 'rtl', label: 'اتجاه الأسطر', group: 'look', dataset: 'lines', options: [opt('rtl', 'كل الأسطر من اليمين'), opt('each', 'اتجاه مستقل لكل سطر')] },
  { key: 'mirror', type: 'bool', default: true, label: 'اعكس شكل القسمة في الأسطر العربية', group: 'look', dataset: 'mirror' },
  { key: 'liveValues', type: 'bool', default: false, label: 'قيم حيّة بجانب الأسطر', group: 'parts' },
  { key: 'debugger', type: 'bool', default: true, label: 'التتبّع خطوة خطوة', group: 'parts', dataset: 'debugger' },
  { key: 'blocks', type: 'bool', default: true, label: 'أقسام ملوّنة وخريطة البرنامج', group: 'parts' },
  { key: 'panel', type: 'enum', default: 'side', label: 'مكان لوحة الناتج', group: 'layout', dataset: 'panel', options: [opt('side', 'بجانب المحرر'), opt('bottom', 'تحت المحرر')] },
  { key: 'split', type: 'int', default: 62, min: 25, max: 80, label: 'عرض المحرر (٪) والناتج بجانبه', group: 'layout', css: ['--split', ''], hidden: true },
  { key: 'splitBottom', type: 'int', default: 72, min: 25, max: 85, label: 'ارتفاع المحرر (٪) والناتج تحته', group: 'layout', css: ['--split-bottom', ''], hidden: true },
  { key: 'repl', type: 'bool', default: false, label: 'الطرفية: سطر «جرّب سطرًا» تحت الناتج', group: 'parts', dataset: 'repl' },
  { key: 'suggest', type: 'bool', default: true, label: 'اقتراح الكلمات أثناء الكتابة', group: 'parts', dataset: 'suggest' },
  { key: 'uiSymbols', type: 'enum', default: 'auto', label: 'شريط الرموز', group: 'parts', dataset: 'uiSymbols', options: [opt('auto', 'تلقائي (للمس والشاشات الضيقة)'), opt('on', 'ظاهر دائمًا'), opt('off', 'مخفي')] },
  { key: 'uiStatus', type: 'bool', default: true, label: 'سطر رقم السطر والعمود', group: 'parts', dataset: 'uiStatus' },
];
export const GROUPS = { look: 'المظهر', layout: 'التخطيط', parts: 'الأجزاء الظاهرة' };
export const DEFAULTS = Object.fromEntries(SETTING_DEFS.map((d) => [d.key, d.default]));
export const LIMITS = { fs: [14, 26], lh: [1.7, 2.3] };

export function initSettings({ store, params, root, onChange, table }) {
  for (const d of SETTING_DEFS) table.add(d);
  const st = {};
  for (const d of SETTING_DEFS) {
    const v = table.normalize(d.key, params.get(d.key) ?? store.get(d.key));
    st[d.key] = v.ok ? v.value : d.default;
  }
  const subs = [];
  const savedLh = store.get('lh');
  if (savedLh !== null && +savedLh !== st.lh) store.set('lh', String(st.lh)); // قيمة قديمة أقل من الحد الأدنى تُرفع إليه
  const $ = (id) => document.getElementById(id);
  function apply(persist) {
    for (const d of SETTING_DEFS) {
      const v = st[d.key];
      if (d.dataset) { if (d.unset !== undefined && v === d.unset) delete root.dataset[d.dataset]; else root.dataset[d.dataset] = d.type === 'bool' ? (v ? 'on' : 'off') : String(v); }
      if (d.css) root.style.setProperty(d.css[0], v + d.css[1]);
      if (persist) store.set(d.key, table.toStore(d.key, v));
    }
    const mb = $('opt-mirror'); mb.classList.toggle('on', st.mirror); mb.setAttribute('aria-checked', String(st.mirror));
    $('fs-val').textContent = String(st.fs);
    $('lh-val').textContent = st.lh.toFixed(1);
    $('fs-dec').disabled = st.fs <= LIMITS.fs[0]; $('fs-inc').disabled = st.fs >= LIMITS.fs[1];
    $('lh-dec').disabled = st.lh <= LIMITS.lh[0]; $('lh-inc').disabled = st.lh >= LIMITS.lh[1];
    document.querySelectorAll('#look-themes [data-theme]').forEach((b) => { const on = b.dataset.theme === st.theme; b.classList.toggle('on', on); b.setAttribute('aria-checked', String(on)); });
    for (const k of ['font', 'colours', 'lines']) {
      document.querySelectorAll('#menu-look [data-' + k + ']').forEach((b) => { const on = b.dataset[k] === st[k]; b.classList.toggle('on', on); b.setAttribute('aria-checked', String(on)); });
    }
    onChange?.(st);
    for (const f of subs) f(st);
  }
  /** patch: {مفتاح: قيمة}. القيمة غير الصالحة بتنرفض لوحدها (القديمة بتضل)، والخارجة عن الحد بتنقصّ لحده. */
  const set = (patch) => {
    let changed = false;
    for (const [k, raw] of Object.entries(patch)) {
      const v = table.normalize(k, raw);
      if (v.ok) { st[k] = v.value; changed = true; }
    }
    if (changed) apply(true);
  };
  document.querySelectorAll('#menu-look [data-font]').forEach((b) => (b.onclick = () => set({ font: b.dataset.font })));
  document.querySelectorAll('#menu-look [data-colours]').forEach((b) => (b.onclick = () => set({ colours: b.dataset.colours })));
  document.querySelectorAll('#menu-look [data-lines]').forEach((b) => (b.onclick = () => set({ lines: b.dataset.lines })));
  $('fs-dec').onclick = () => set({ fs: st.fs - 1 }); $('fs-inc').onclick = () => set({ fs: st.fs + 1 });
  $('lh-dec').onclick = () => set({ lh: st.lh - 0.1 }); $('lh-inc').onclick = () => set({ lh: st.lh + 0.1 });
  $('opt-mirror').onclick = () => set({ mirror: !st.mirror });
  $('look-reset').onclick = () => set({ ...DEFAULTS });
  // أزرار الأوضاع (مولّدة من الجدول): قائمة «المظهر» السريعة
  const themeBox = $('look-themes');
  for (const o of table.get('theme').options) {
    // اسم قصير بسطر واحد للزر («تباين عالٍ (داكن)» ← «تباين داكن»)، والاسم الكامل بالتلميح وللقارئ
    const short = o.label.replace(/^تباين عالٍ \((.+)\)$/, 'تباين $1');
    const b = Object.assign(document.createElement('button'), { type: 'button', textContent: short, title: o.label });
    b.setAttribute('aria-label', o.label);
    b.dataset.theme = o.value; b.setAttribute('role', 'menuitemradio');
    b.onclick = () => set({ theme: o.value });
    themeBox.append(b);
  }
  apply(false);
  return { state: st, set, reset: () => set({ ...DEFAULTS }), resetKey: (k) => set({ [k]: DEFAULTS[k] }), subscribe: (f) => subs.push(f) };
}
