// الاختصارات: كل أمر بالسجل له مفاتيح، والمستخدم يغيّرها (تنحفظ). مستمع واحد على الوثيقة بمرحلة الالتقاط.
// الحرف حسب مكان المفتاح كمان: واللوحة عربي، Ctrl+S بيوصل «س» مش s.

/** حدث لوحة مفاتيح → 'Ctrl+Alt+Shift+مفتاح' (الحرف كبير، Cmd = Ctrl) */
export function eventCombo(e) {
  let k = e.key;
  if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Dead', 'Process'].includes(k)) return '';
  if (/^Key[A-Z]$/.test(e.code) && !/^[a-z]$/i.test(k)) k = e.code.slice(3);
  else if (/^Digit\d$/.test(e.code) && !/^\d$/.test(k)) k = e.code.slice(5);
  if (k === ' ') k = 'Space';
  if (k.length === 1) k = k.toUpperCase();
  const m = [];
  if (e.ctrlKey || e.metaKey) m.push('Ctrl');
  if (e.altKey) m.push('Alt');
  if (e.shiftKey && !(k.length === 1 && !/[A-Z0-9]/.test(k))) m.push('Shift'); // Shift مع رمز (+ ? ...) جزء من الرمز نفسه
  return [...m, k].join('+');
}
const NICE = { Ctrl: 'Ctrl', Alt: 'Alt', Shift: 'Shift' };
export const niceCombo = (c) => c.split('+').map((p) => NICE[p] || p).join('+');

export function createKeymap({ commands, store }) {
  const KEY = 'keys';
  let over = {};
  try { const o = JSON.parse(store.get(KEY) || '{}'); if (o && typeof o === 'object' && !Array.isArray(o)) over = o; } catch { /* بلا تخصيص */ }
  const keysOf = (c) => (Array.isArray(over[c.id]) ? over[c.id] : c.keys);
  let table = new Map(), capture = null;
  function rebuild() {
    table = new Map();
    for (const c of commands.list()) for (const k of keysOf(c)) if (!table.has(k)) table.set(k, c.id);
  }
  const api = {
    rebuild,
    keysFor: (id) => { const c = commands.get(id); return c ? keysOf(c) : []; },
    owner: (combo) => { rebuild(); return table.get(combo) || null; },
    isCustom: (id) => Array.isArray(over[id]),
    /** يغيّر مفاتيح أمر. يرجّع {ok:false, with:id} إذا الاختصار لأمر ثاني. */
    set(id, keys) {
      for (const k of keys) { const o = api.owner(k); if (o && o !== id) return { ok: false, with: o }; }
      over[id] = keys; store.set(KEY, JSON.stringify(over)); rebuild();
      return { ok: true };
    },
    reset(id) { delete over[id]; store.set(KEY, JSON.stringify(over)); rebuild(); },
    resetAll() { over = {}; store.set(KEY, '{}'); rebuild(); },
    /** التقاط الاختصار الجاي (لتسجيل اختصار جديد): cb(combo) أو cb(null) عند Escape */
    captureNext(cb) { capture = cb; },
    install(target = document) {
      rebuild();
      target.addEventListener('keydown', (e) => {
        if (e.isComposing) return;
        const combo = eventCombo(e);
        if (!combo) return;
        if (capture) {
          e.preventDefault(); e.stopPropagation();
          const cb = capture; capture = null;
          cb(combo === 'Escape' ? null : combo);
          return;
        }
        if (e.defaultPrevented) return;
        const id = table.get(combo);
        if (!id) return;
        const cmd = commands.get(id);
        if (cmd?.keyIn && !cmd.keyIn(e.target)) return;
        e.preventDefault(); e.stopPropagation();
        if (target.querySelector('.dlg-back')) return; // سؤال مفتوح: ولا أمر بيشتغل من تحته
        commands.run(id);
      }, true);
    },
  };
  return api;
}
