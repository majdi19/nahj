// مطابِق قائمة الاقتراح («اقترح»): دوال نقية بلا DOM ولا كودميرور، فتنفحص بـnode (scripts/complete-match-test.mjs).
// المصادر هي نفس بيانات التلميح والدليل: جدول الكلمات (generated-words)، ودليل المراجع (generated-guide: الشرح والمثال)،
// وتحليل الملف نفسه (analyzeLine بـlang-mode: الأسماء المعرَّفة وأدوارها). ما في قائمة كلمات ثانية هون.
import { analyzeLine, nameKey, KEYS, norm, insideStringOrComment, wordClass } from './lang-mode.js';
import { cardFor, firstSentence } from './hover.js';
import { GUIDE } from './generated-guide.js';
import { W, IDS } from './generated-words.js';

// ───────────── التوحيد ─────────────
/** توحيد الهمزات والتاء المربوطة والياء والتشكيل والتطويل (والحروف اللاتينية صغيرة) */
const foldMemo = new Map();
export const fold = (s) => { let f = foldMemo.get(s); if (f === undefined) { if (foldMemo.size > 50000) foldMemo.clear(); f = foldRaw(s); foldMemo.set(s, f); } return f; };
const foldRaw = (s) => norm(s).replace(/[أإآٱ]/g, 'ا').replace(/ة/g, String.fromCharCode(0x647)).replace(/ى/g, 'ي').replace(/ئ/g, 'ي').replace(/ؤ/g, String.fromCharCode(0x648)).toLowerCase();
const stripAl = (f) => (f.startsWith('ال') && f.length >= 4 ? f.slice(2) : f);
// بادئات الكلمات: ال، و، ب، ل (وللـ=ل+ال، والفاء). نرجّع الصيغ المجردة (≥ حرفين) من كلمة موحَّدة
const PREFIX_RE = /^(?:لل|[وبلف]?ال|[وبلف])/;
function variants(q) {
  const out = [q];
  const m = PREFIX_RE.exec(q);
  if (m && q.length - m[0].length >= 2) out.push(q.slice(m[0].length));
  return out;
}

// ───────────── المصادر الثابتة: كلمات الجدول + الدليل ─────────────
// أسماء الأصناف («كلمة»، «دالة»، «وحدة»، «نوع»، «عبارة») من مداخل الدليل نفسها، مش مكتوبة هون
const kindOf = (name) => GUIDE.find((e) => e.name === name)?.kind || '';
const K = { word: kindOf(W('kw.let')), fn: kindOf(W('fn.sum')), mod: kindOf(W('mod.bits')), type: kindOf(`${W('kw.type')} ${W('kw.has')}`), phrase: kindOf(`${W('kw.at')} ${W('ctx.failure')}`) };
const KIND = { kw: K.word, fn: W('hint.function'), type: W('kw.type'), mod: K.mod };
const MODS = { files: 'files', math: 'math', bits: 'bits', mem: 'memory', danger: 'danger' }; // lib.<x> ← mod.<y>
const SKIP = new Set(['kw.and', 'kw.then_return', 'kw.then_break', 'kw.then_continue', 'kw.then_say', 'kw.in', 'ctx.is', 'ctx.then', 'ctx.after_op', 'ctx.milli', 'ctx.micro', 'ctx.moment', 'ctx.every', 'lib.math.e']);
const RANK_KIND = new Map([[K.word, 0], [K.fn, 0], [K.type, 1], [K.phrase, 2]]);
const headOf = (name) => name.split(/\s+/)[0];

let STATIC = null;
function buildStatic() {
  const guide = new Map(); // مفتاح الكلمة الأولى ← مدخل الدليل
  for (const e of GUIDE) {
    const h = headOf(e.name);
    if (!/^[؀-ۿ]/.test(h)) continue;
    const k = nameKey(h), prev = guide.get(k);
    if (!prev || (RANK_KIND.get(e.kind) ?? 9) < (RANK_KIND.get(prev.kind) ?? 9)) guide.set(k, e);
  }
  const info = (w) => {
    const g = guide.get(nameKey(w));
    if (!g) return { desc: '', example: '' };
    return { desc: firstSentence(g.desc), example: (g.example.split('\n').find((l) => l.includes(headOf(g.name))) || '').trim() };
  };
  const items = [], seen = new Set();
  const add = (label, kind, src, extra = {}) => {
    const f = fold(label);
    if (seen.has(f)) return;
    seen.add(f);
    items.push({ label, kind, src, f, fa: stripAl(f), ...info(label), ...extra });
  };
  const order = (p) => IDS.filter((id) => id.startsWith(p) && !SKIP.has(id));
  for (const id of order('kw.')) add(W(id), KIND.kw, 'kw');
  for (const id of [...order('cmp.'), ...order('ctx.'), ...order('variant.')]) add(W(id), KIND.kw, 'kw');
  for (const id of order('fn.')) add(W(id), KIND.fn, 'fn');
  for (const id of order('type.')) add(W(id), KIND.type, 'type');
  // عبارات جاهزة من الدليل: اسمها مكتوب حرفيًا بصيغتها (عند الفشل)، فتنكتب كما هي
  for (const e of GUIDE) if (/\s/.test(e.name) && /^[؀-ۿ\s]+$/.test(e.name) && e.syntax.includes(e.name)) add(e.name, KIND.kw, 'phrase', { desc: firstSentence(e.desc), example: e.syntax });
  const mods = order('mod.').map((id) => ({ id, label: W(id) }));
  for (const m of mods) add(m.label, KIND.mod, 'mod');
  for (const [lib, mod] of Object.entries(MODS)) {
    for (const id of order(`lib.${lib}.`)) add(W(id), W('mod.' + mod), 'lib', { mod: nameKey(W('mod.' + mod)), modLabel: W('mod.' + mod) });
  }
  return { items, mods: items.filter((i) => i.src === 'mod') };
}
export const staticItems = () => (STATIC ??= buildStatic());

// ───────────── الأسماء المعرَّفة بالملف ─────────────
const lineCache = new Map();
function lineInfo(raw) {
  let t = lineCache.get(raw);
  if (!t) { if (lineCache.size > 30000) lineCache.clear(); t = analyzeLine(raw); lineCache.set(raw, t); }
  return t;
}
const indentOf = (s) => { let n = 0; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); if (c === 32) n++; else if (c === 9) n += 4; else return n; } return -1; }; // -1: سطر فاضي
const HEADERS = new Set([KEYS.define, KEYS.modify, KEYS.for, KEYS.case]);
const ROLE_KIND = { var: 'var', fn: 'fn', type: 'type', lib: 'lib', field: 'field' };

/**
 * الأسماء بنطاق المؤشر. doc = {count, text(n)} (أسطر من 1). caretLine رقم سطر المؤشر.
 * القاعدة: الكتلة بالمسافة البادئة. سطر أعمق من أقرب سطر ظاهر فوقه = كتلة تانية (ما بنشوفها). معاملات «عرّف» و«لكل» و«حالة»
 * بتبان بس جوّا جسمها. الدوال والأنواع والوحدات المعرّفة بأول السطر (تحت المؤشر كمان) بتبان كلها. حقول الأنواع من الملف كله.
 */
export function namesInScope(doc, caretLine) {
  const out = new Map(); // مفتاح الاسم ← {label, role, lineNo, text, toks, scope}
  const put = (tok, role, lineNo, text, toks, scope, k) => {
    if (!out.has(k)) out.set(k, { label: tok.w, role, lineNo, text, toks, scope, key: k });
  };
  let limit = indentOf(doc.text(caretLine));
  if (limit < 0) limit = 0;
  const imported = new Set();
  for (let n = caretLine - 1; n >= 1; n--) {
    const text = doc.text(n), d = indentOf(text);
    if (d < 0) continue;
    const toks = lineInfo(text);
    if (!toks.defs || !toks.defs.length) { if (d < limit) limit = d; continue; }
    const k0 = nameKey(toks[0].w), header = HEADERS.has(k0);
    for (const { tok, role, key: k } of toks.defs) {
      if (role === 'field') { put(tok, role, n, text, toks, false, k); continue; }
      if (role === 'var' && header) { if (limit > d) put(tok, role, n, text, toks, true, k); continue; }
      if (d <= limit) {
        put(tok, role, n, text, toks, true, k);
        if (role === 'lib') imported.add(k);
      }
    }
    if (d < limit) limit = d;
  }
  for (let n = caretLine + 1; n <= doc.count; n++) { // أسماء بأول السطر تحت المؤشر
    const text = doc.text(n);
    if (!text || text.charCodeAt(0) <= 32) continue;
    const toks = lineInfo(text);
    for (const { tok, role, key: k } of toks.defs || []) if (role === 'fn' || role === 'type' || role === 'lib' || role === 'field') put(tok, role, n, text, toks, role !== 'field', k);
  }
  return { names: [...out.values()], imported };
}
/** صف الاسم كعنصر قائمة، بنفس نص بطاقة التلميح (cardFor). بيتبنى للنتائج العشرة بس */
function nameItem(nm) {
  const an = { info: new Map([[nm.key, { role: nm.role, from: 0, toks: nm.toks }]]) };
  const card = cardFor({ lineAt: () => ({ number: nm.lineNo, text: nm.text }) }, { w: nm.label }, an);
  const parts = card ? card.kind.split(' · ') : [''];
  const at = parts.length > 1 ? parts.pop() : '';
  return { label: nm.label, kind: parts.join(' · '), desc: card?.desc || at, example: '', src: 'name', scope: nm.scope };
}
const lightName = (nm) => { const f = fold(nm.label); return { label: nm.label, src: 'name', f, fa: stripAl(f), scope: nm.scope, nm }; };

// ───────────── التطابق والترتيب ─────────────
/** صنف التطابق: 0 بداية الكلمة بعد التوحيد، 1 بعد تجريد ال/و/ب/ل (من المكتوب أو من الاسم)، 2 احتواء، -1 لا يطابق */
export function matchClass(item, qf, Q = variants(qf)) {
  if (item.f.startsWith(qf)) return 0;
  const F = item.fa !== item.f ? [item.f, item.fa] : [item.f];
  for (const q of Q) for (const f of F) if ((q !== qf || f !== item.f) && f.startsWith(q)) return 1;
  if (qf.length >= 3 && (item.f.includes(qf) || item.fa.includes(qf))) return 2;
  return -1;
}
const SRC_ORDER = { name: 0, kw: 1, fn: 2, type: 3, mod: 4, phrase: 5, lib: 6 };
/** ترتيب: أسماء النطاق (بداية الكلمة) أولًا، ثم بداية الكلمة بالضبط، ثم الباقي (تجريد الأداة، ثم الاحتواء). الأقصر أولًا، ومكتبات ما استوردناها آخرًا */
export function rankItems(items, typed, limit = 10, imported = new Set()) {
  const qf = fold(typed), Q = variants(qf), scored = [];
  for (const it of items) {
    const c = qf ? matchClass(it, qf, Q) : 0;
    if (c < 0) continue;
    const group = c === 2 ? 3 : it.scope ? 0 : c === 0 ? 1 : 2;
    const off = it.src === 'lib' && !imported.has(it.mod) ? 1 : 0;
    scored.push({ it, key: [group, off, c, it.f.length, SRC_ORDER[it.src] ?? 9] });
  }
  scored.sort((a, b) => { for (let i = 0; i < 5; i++) if (a.key[i] !== b.key[i]) return a.key[i] - b.key[i]; return 0; });
  return scored.slice(0, limit).map((s) => (s.it.nm ? nameItem(s.it.nm) : s.it));
}

// ───────────── الموضع: هل نقترح هون؟ ─────────────
const WORD_CH = /[\p{L}\p{M}\p{N}_]/u, DIGIT = /[0-9٠-٩۰-۹]/;
/** الكلمة اللي قبل المؤشر: {from, typed} (إزاحات بالسطر)، أو null (نص، تعليق، رقم، بنص كلمة) */
export function typedWord(line, at) {
  if (insideStringOrComment(line, at)) return null;
  if (at < line.length && WORD_CH.test(line[at])) return null;
  let s = at;
  while (s > 0 && WORD_CH.test(line[s - 1])) s--;
  const typed = line.slice(s, at);
  if (DIGIT.test(typed[0] || '')) return null;
  return { from: s, typed };
}
const DECL_FIRST = new Set([KEYS.let, KEYS.const, KEYS.type, KEYS.for]);
/** موضع اسم جديد بتخترعه: ثاني كلمة بعد ليكن/ثابت/نوع/لكل، وكل معاملات عرّف وعدّل (ما في إلها اقتراح) */
function declarationSpot(line, from) {
  const toks = lineInfo(line);
  const before = toks.filter((t) => t.to <= from);
  if (!before.length) return false;
  const k0 = nameKey(before[0].w);
  if (k0 === KEYS.define || k0 === KEYS.modify) return true;
  return DECL_FIRST.has(k0) && before.length === 1;
}

/**
 * الاقتراحات عند المؤشر. doc = {count, text(n)}؛ line رقم السطر (من 1)؛ at الإزاحة بالسطر؛ explicit = Ctrl+Space.
 * يرجّع {from, typed, items[]} (from إزاحة بالسطر) أو null.
 */
export function suggest(doc, line, at, { explicit = false, limit = 10 } = {}) {
  const text = doc.text(line);
  const w = typedWord(text, at);
  if (!w) return null;
  if (!explicit && fold(w.typed).length < 2) return null;
  if (!explicit && declarationSpot(text, w.from)) return null;
  const st = staticItems();
  const toks = lineInfo(text).filter((t) => t.to <= w.from);
  const afterUse = toks.length === 1 && nameKey(toks[0].w) === KEYS.use;
  if (afterUse) return { from: w.from, typed: w.typed, items: rankItems(st.mods, w.typed, limit) };
  const { names, imported } = namesInScope(doc, line);
  const nameItems = names.map(lightName);
  const items = rankItems([...nameItems, ...st.items], w.typed, limit, imported);
  return items.length ? { from: w.from, typed: w.typed, items } : null;
}
export { wordClass };
