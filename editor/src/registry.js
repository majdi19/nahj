// السجلات الثلاثة (قرارات/07): أوامر، إعدادات، لوحات. كل زر وقائمة واختصار ولوحة أوامر بتنادي «رقم أمر»،
// وكل إعداد صف بجدول واحد، وكل لوحة وصف {رقم، عنوان، مكان، افتح، أغلق}. بلا DOM هون: الربط بالواجهة بـmain.js.

const hasArabic = (s) => /[\u0600-\u06FF]/.test(s || '');

// ───────────── الأوامر ─────────────
// { id, name (عربي), keys: ['Ctrl+S'], when(): bool, run(...args), group }
export function createCommands() {
  const map = new Map();
  const api = {
    /** للاختبار والسجل: يُنادى قبل كل تنفيذ */
    onRun: null,
    add(def) {
      if (!def?.id || typeof def.run !== 'function') throw new Error('أمر ناقص: ' + def?.id);
      if (!hasArabic(def.name)) throw new Error('اسم الأمر لازم يكون عربيًا: ' + def.id);
      if (map.has(def.id)) throw new Error('أمر مكرر: ' + def.id);
      map.set(def.id, { group: '', keys: [], when: null, ...def });
      return api;
    },
    get: (id) => map.get(id),
    list: () => [...map.values()],
    enabled: (id) => { const c = map.get(id); return !!c && (!c.when || !!c.when()); },
    run(id, ...args) {
      const c = map.get(id);
      if (!c || (c.when && !c.when())) return false;
      api.onRun?.(id, args);
      c.run(...args);
      return true;
    },
  };
  return api;
}

// ───────────── الإعدادات ─────────────
// { key, type: enum|int|float|bool|text, default, options?, min?, max?, step?, label (عربي), desc?, group? }
export function normalizeSetting(def, raw) {
  if (raw === null || raw === undefined || raw === '') return { ok: false };
  switch (def.type) {
    case 'enum': {
      const opts = def.options.map((o) => (typeof o === 'object' ? o.value : o));
      return opts.includes(raw) ? { ok: true, value: raw } : { ok: false };
    }
    case 'int': case 'float': {
      const n = typeof raw === 'number' ? raw : Number(raw);
      if (!Number.isFinite(n)) return { ok: false };
      let v = Math.min(def.max ?? Infinity, Math.max(def.min ?? -Infinity, n));
      v = def.type === 'int' ? Math.round(v) : Math.round(v * 10) / 10;
      return { ok: true, value: v };
    }
    case 'bool':
      if (typeof raw === 'boolean') return { ok: true, value: raw };
      if (raw === 'on' || raw === 'true') return { ok: true, value: true };
      if (raw === 'off' || raw === 'false') return { ok: true, value: false };
      return { ok: false };
    case 'text':
      return typeof raw === 'string' ? { ok: true, value: raw } : { ok: false };
    default: return { ok: false };
  }
}
export function createSettingsTable() {
  const map = new Map();
  return {
    add(def) {
      if (!def?.key || !def.type || !('default' in def)) throw new Error('إعداد ناقص: ' + def?.key);
      if (!hasArabic(def.label)) throw new Error('وصف الإعداد لازم يكون عربيًا: ' + def.key);
      map.set(def.key, def);
    },
    get: (k) => map.get(k),
    list: () => [...map.values()],
    normalize: (k, raw) => (map.has(k) ? normalizeSetting(map.get(k), raw) : { ok: false }),
    /** قيمة التخزين النصية (متوافقة مع المفاتيح القديمة: mirror = on|off) */
    toStore: (k, v) => (map.get(k).type === 'bool' ? (v ? 'on' : 'off') : String(v)),
  };
}

// ───────────── اللوحات ─────────────
// { id, title, place: 'out'|'top'|'left'|'bottom', group?, open(arg), close(refocus), isOpen() }
// «out» = بتغطي جسم الناتج: السجل هو اللي بيخفيه ويرجّعه، مش اللوحة. اللوحة ما بتلمس عنصر برّا صندوقها.
export function createPanels({ hostFor }) {
  const map = new Map();
    const api = {
    add(def) { map.set(def.id, { group: '', ...def }); return api; },
    get: (id) => map.get(id),
    list: () => [...map.values()],
    isOpen: (id) => !!map.get(id)?.isOpen(),
    open(id, arg) {
      const p = map.get(id);
      if (!p) return false;
      p.open(arg);
      api.opened(id);
      return true;
    },
    close(id, refocus) {
      const p = map.get(id);
      if (!p || !p.isOpen()) return false;
      p.close(!!refocus);
      api.closed(id);
      return true;
    },
    /** اللوحة فتحت (من زرها أو من هون): تقفل أخواتها بنفس المجموعة وتغطّي المضيف */
    opened(id) {
      const p = map.get(id);
      if (p?.group) for (const q of map.values()) if (q !== p && q.group === p.group && q.isOpen()) q.close(false);
      api.sync();
    },
    closed() { api.sync(); },
    toggle(id, arg) { return api.isOpen(id) ? api.close(id, true) : api.open(id, arg); },
    /** يغطّي أو يكشف جسم المضيف حسب اللوحات المفتوحة (place === 'out') */
    sync() {
      const cover = [...map.values()].some((p) => p.place === 'out' && p.cover && p.isOpen());
      hostFor(cover);
    },
  };
  return api;
}

export function createRegistry({ hostFor = () => {} } = {}) {
  return { commands: createCommands(), settings: createSettingsTable(), panels: createPanels({ hostFor }) };
}
