// «قيم حيّة»: تحليل المصدر، دوال نقية (بلا DOM وبلا CodeMirror). نص المستخدم ما بينلمس: بنعمل منه نسخة فيها أسطر طباعة زيادة.
//   plan(src)  → { run: false, why, word }              ما بنشغّله (why: input | effect | import | unknown)
//              → { run: true, src, marks, lineMap }     marks[i] = { line, kind: 'value' | 'print' | 'loop', name }
//   readOutput(stdout, marks) → { values: [{ line, kind, name, text, count }], plain }   (plain = الناتج بلا أسطرنا)
// الأمان قائمة سماح: كل اسم بالبرنامج لازم يكون معرّف بالبرنامج نفسه أو مبني معروف إنه بلا أثر. أي إشي تاني: ما بنشغّل.
// وأي سطر مش واضح إنه آمن نزيد عليه (قوس مفتوح، عنوان كتلة، أكثر من أمر بالسطر…) بنتركه.
import { SPELLINGS } from './generated-words.js';

export const MARK = '';

// ───── الكلمات (كلها من lang0/كلمات.txt) ─────
const IGNORABLE = /[ؐ-ًؚ-ٰٟۖ-ۭـ‌‍]/g;
/** مثل normalize_ident بالمحلّل */
const norm = (w) => w.normalize('NFKC').replace(IGNORABLE, '').replace(/ی/g, 'ي').replace(/ک/g, 'ك')
  .replace(/[٠-٩۰-۹]/g, (d) => String(d.charCodeAt(0) & 15));
/** مثل fold_name: للأسماء (المبنية والمعرّفة)، مش للكلمات المحجوزة */
const fold = (n) => n.replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, '\u0647');
const AL = norm('ال');
export const forms = (n) => (n.startsWith(AL) && n.length > 2 ? [n, n.slice(2)] : [n, AL + n]);
const spell = (...ids) => ids.flatMap((id) => SPELLINGS(id)).map(norm);
export const names = (...ids) => new Set(spell(...ids).map(fold));

const KW_IDS = ['let', 'const', 'define', 'modify', 'return', 'if', 'else', 'while', 'repeat', 'times', 'for', 'in', 'from', 'to', 'down', 'with', 'on', 'at', 'about', 'break', 'continue', 'type', 'has', 'either', 'or', 'and', 'not', 'match', 'case', 'use', 'true', 'false', 'say', 'try', 'success', 'fail', 'list', 'dict', 'gives', 'within', 'who', 'no', 'equals', 'less', 'more', 'then_return', 'then_break', 'then_continue', 'then_say', 'await', 'unsafe'];
const KW = new Map();
for (const k of KW_IDS) for (const s of spell('kw.' + k)) KW.set(s, k);
// «وليكن» وأخواتها كلمة محجوزة بأول الأمر بس
const LET_PREFIXED = new Set(spell('kw.let').filter((s) => !s.startsWith(norm(SPELLINGS('kw.let')[0])) && /^[وف]/.test(s)));
for (const s of LET_PREFIXED) KW.delete(s);

const MATH_IDS = ['sin', 'cos', 'tan', 'ln', 'log10', 'floor', 'ceil', 'factorial', 'pi', 'e'].map((x) => 'lib.math.' + x);
const BITS_IDS = ['wrap', 'narrow', 'and', 'or', 'xor', 'not', 'left', 'right', 'bit', 'length'].map((x) => 'lib.bits.' + x);
// إلها أثر (إدخال، ملفات، عتاد، بايثون، ذاكرة) أو بتعطي قيمة غير تبعت «شغّل» (عشوائي): وجود الاسم بالبرنامج بيكفي لنمنعه
const INPUT = names('fn.ask', 'fn.ask_number');
const EFFECT = names(
  ...['read', 'read_lines', 'write', 'append', 'exists'].map((x) => 'lib.files.' + x),
  ...['set', 'on', 'off', 'wait', 'read', 'analog', 'counter'].map((x) => 'lib.arduino.' + x),
  'lib.danger.read', 'lib.danger.write', 'lib.python.import', 'lib.python.call', 'lib.python.attr',
  'lib.mem.alloc', 'lib.mem.free', 'lib.math.random', 'mod.files', 'mod.memory', 'mod.danger',
);
const PURE = names(
  ...['say', 'print', 'len', 'count', 'int', 'float', 'text', 'sum', 'avg', 'max', 'min', 'abs', 'round', 'first', 'last', 'item', 'sorted', 'reversed', 'contains', 'map', 'join', 'append', 'remove', 'sort', 'reverse', 'put', 'value', 'keys', 'values', 'split', 'lines', 'trim', 'replace', 'chars', 'starts', 'ends', 'succeeded', 'type_of', 'sqrt'].map((x) => 'fn.' + x),
  'cmp.greater', 'cmp.smaller',
  ...['is', 'empty', 'nothing', 'failure', 'loop', 'requires', 'ensures', 'decreases', 'result', 'every', 'moment', 'then', 'add_to', 'sub_from', 'mul_by', 'div_by', 'milli', 'micro'].map((x) => 'ctx.' + x),
  ...['any', 'int', 'float', 'text', 'bool', 'unit', 'func', 'list', 'dict', 'result', 'option', 'error'].map((x) => 'type.' + x),
  'variant.some', 'variant.none',
);
for (const w of [...PURE]) if (w.startsWith(AL)) PURE.add(w.slice(2));
const MODULES = [{ names: names('mod.math'), members: names(...MATH_IDS) }, { names: names('mod.bits'), members: names(...BITS_IDS) }];
const STEP = names('ctx.add_to', 'ctx.sub_from', 'ctx.mul_by', 'ctx.div_by');
const MUTATE = {
  append: names('fn.append'), remove: names('fn.remove'), put: names('fn.put'), sort: names('fn.sort', 'fn.reverse'),
};
const EVERY = names('ctx.every'), MOMENT = names('ctx.moment');
export const LOOPWORD = names('ctx.loop'), DECREASES = names('ctx.decreases'), PIPE = names('ctx.then');
export const SAY = SPELLINGS('kw.say')[0];

// ───── المحلّل المختصر (مثل lang0/src/lexer.rs للي بيهمنا) ─────
const ID_START = /[\p{Alphabetic}_]/u;
const ID_MORE = /[\p{Alphabetic}\p{N}_ؐ-ًؚ-ٰٟۖ-ۭـ‌‍]/u;
const DIGIT = /[0-9٠-٩۰-۹]/;
const OPS2 = ['==', '!=', '<=', '>=', '+=', '-=', '*=', '/=', '//'];

/** توكنات مقطع من سطر. toks: { t: 'id' | 'kw' | 'num' | 'str' | 'p' | 'sep', v, n, k } و inner: توكنات ما بين { } بالنصوص */
function lex(text, state, inner, toks = []) {
  let i = 0, atStart = true;
  const push = (t) => { toks.push(t); atStart = t.t === 'sep'; };
  while (i < text.length) {
    const c = text[i];
    if (/[\s‎‏؜﻿]/.test(c)) { i++; continue; }
    if (c === '#' || (c === '-' && text[i + 1] === '-')) break;
    if (c === '"') {
      i++;
      while (i < text.length && text[i] !== '"') {
        if (text[i] === '\\') { i += 2; continue; }
        if (text[i] === '{' && text[i + 1] === '{') { i += 2; continue; }
        if (text[i] === '{') {
          let depth = 1, j = i + 1;
          for (; j < text.length && text[j] !== '"'; j++) { if (text[j] === '{') depth++; else if (text[j] === '}' && --depth === 0) break; }
          lex(text.slice(i + 1, j), { depth: 1 }, inner, inner);
          inner.push({ t: 'sep' });
          i = text[j] === '}' ? j + 1 : j;
          continue;
        }
        i++;
      }
      i++;
      push({ t: 'str', v: '"' });
      continue;
    }
    if (DIGIT.test(c)) {
      let j = i + 1;
      while (j < text.length && (DIGIT.test(text[j]) || (/[._٫٬]/.test(text[j]) && DIGIT.test(text[j + 1] || '')))) j++;
      push({ t: 'num', v: text.slice(i, j) });
      i = j;
      continue;
    }
    if (ID_START.test(c)) {
      let j = i + 1;
      while (j < text.length && ID_MORE.test(text[j])) j++;
      const v = text.slice(i, j), n = norm(v);
      const k = KW.get(n) ?? (atStart && LET_PREFIXED.has(n) ? 'let' : undefined);
      push(k ? { t: 'kw', v, n, k } : { t: 'id', v, n, f: fold(n) });
      i = j;
      continue;
    }
    if (c === '.' || c === '۔' || c === ';' || c === '؛') {
      const glued = c === '.' && i > 0 && !/\s/.test(text[i - 1]) && ID_START.test(text[i + 1] || '');
      if (glued || state.depth > 0) push({ t: 'p', v: '.' });
      else if (!atStart) push({ t: 'sep' });
      i++;
      continue;
    }
    const two = text.slice(i, i + 2);
    if (OPS2.includes(two)) { push({ t: 'p', v: two }); i += 2; continue; }
    if ('([{'.includes(c)) state.depth++;
    else if (')]}'.includes(c)) state.depth--;
    push({ t: 'p', v: c });
    i++;
  }
  return toks;
}

export function lines(src) {
  const state = { depth: 0 };
  return src.split('\n').map((raw) => {
    const text = raw.replace(/\r$/, ''), inner = [], depth0 = state.depth;
    const indent = /^[ \t]*/.exec(text)[0];
    const toks = lex(text, state, inner);
    while (toks.length && toks[toks.length - 1].t === 'sep') toks.pop();
    return { text, indent, width: indent.replace(/\t/g, '    ').length, toks, inner, cont: depth0 > 0, open: depth0 > 0 || state.depth !== 0 };
  });
}

// ───── الأسماء اللي البرنامج بيعرّفها (مثل bound_names بالمحلّل: أوسع من المجال الحقيقي) ─────
export function defined(flat) {
  const all = new Set(), vars = new Set(), fns = new Set();
  const add = (t, set) => { if (t?.t === 'id') { all.add(t.f); set?.add(t.f); } };
  for (let i = 0; i < flat.length; i++) {
    const t = flat[i];
    if (t.t === 'p' && t.v === '=') add(flat[i - 1], vars);
    if (t.t !== 'kw') continue;
    if (t.k === 'define' || t.k === 'modify') add(flat[i + 1], fns);
    if (t.k === 'define' || t.k === 'modify' || t.k === 'type' || t.k === 'case') {
      for (let j = i + 1; j < flat.length && flat[j].t !== 'sep' && flat[j].t !== 'nl'; j++) add(flat[j]);
    } else if (t.k === 'has' || t.k === 'either') {
      for (let j = i + 1; j < flat.length; j++) {
        const u = flat[j];
        if (u.t === 'id') add(u);
        else if (!(u.t === 'nl' || (u.t === 'p' && (u.v === '،' || u.v === ',')) || (u.t === 'kw' && (u.k === 'and' || u.k === 'or' || u.k === 'has')))) break;
      }
    } else if (t.k === 'let' || t.k === 'const' || t.k === 'for') add(flat[i + 1], vars);
    else if (t.k === 'gives') add(flat[i - 1]);
  }
  return { all, vars, fns };
}

/** هل مسموح نشغّله؟ بيرجّع null أو { why, word } */
export function refusal(flat, defs) {
  const has = (set, f) => forms(f).some((x) => set.has(x));
  const allowed = new Set(PURE);
  for (let i = 0; i < flat.length; i++) {
    const t = flat[i];
    if (t.t !== 'kw' || t.k !== 'use') continue;
    const m = flat[i + 1], end = flat[i + 2];
    const mod = m?.t === 'id' && (!end || end.t === 'nl' || end.t === 'sep') && MODULES.find((x) => x.names.has(m.f));
    if (!mod) return { why: 'import', word: m?.v ?? t.v };
    for (const x of [...mod.names, ...mod.members]) allowed.add(x);
  }
  for (let i = 0; i < flat.length; i++) {
    const t = flat[i];
    if (t.t === 'kw' && (t.k === 'await' || t.k === 'unsafe')) return { why: 'effect', word: t.v };
    if (t.t !== 'id') continue;
    if (has(INPUT, t.f)) return { why: 'input', word: t.v };
    if (has(EFFECT, t.f)) return { why: 'effect', word: t.v };
    if (EVERY.has(t.f) && flat[i + 1]?.t === 'id' && MOMENT.has(flat[i + 1].f)) return { why: 'effect', word: t.v + ' ' + flat[i + 1].v };
    const bare = t.f.startsWith(AL) && t.f.length > 2 ? t.f.slice(2) : t.f;
    if (!has(defs.all, t.f) && !allowed.has(t.f) && !allowed.has(bare)) return { why: 'unknown', word: t.v };
  }
  return null;
}

// ───── أي سطر بنقدر نزيد عليه، وشو بنطبع ─────
export const isId = (t) => t?.t === 'id';
export const isKw = (t, k) => t?.t === 'kw' && t.k === k;
const ASSIGN = new Set(['=', '+=', '-=', '*=', '/=']);

/** الاسم اللي هالسطر بيعطيه قيمة (توكنه)، أو null */
function target(toks, defs) {
  const [a, b] = toks, last = toks[toks.length - 1], before = toks[toks.length - 2];
  if (isKw(a, 'let') || isKw(a, 'const')) {
    if (!isId(b) || toks.length < 3 || LOOPWORD.has(b.f)) return null;
    const rhs = toks.slice(toks[2].v === '=' ? 3 : 2);
    if (!rhs.length || isKw(rhs[1], 'gives') || (rhs.length === 1 && isId(rhs[0]) && defs.fns.has(rhs[0].f))) return null; // قيمة هي دالة: ما إلها عرض
    return b;
  }
  if (!isId(a)) return null;
  if (b?.t === 'p' && ASSIGN.has(b.v)) return toks.length > 2 && !isKw(toks[3], 'gives') ? a : null;
  if (defs.fns.has(a.f)) return null;
  const known = (t) => (isId(t) && forms(t.f).some((x) => defs.vars.has(x)) ? t : null);
  if (STEP.has(a.f)) return toks.length === 3 ? known(b) : null;
  if (MUTATE.sort.has(a.f)) return toks.length === 2 ? known(b) : null;
  if (MUTATE.append.has(a.f)) return isKw(before, 'to') ? known(last) : null;
  if (MUTATE.remove.has(a.f)) return isKw(before, 'from') ? known(last) : null;
  if (MUTATE.put.has(a.f)) {
    const k = toks.findIndex((t) => isKw(t, 'in'));
    return k > 0 && isKw(toks[k + 2], 'at') ? known(toks[k + 1]) : null;
  }
  return null;
}

export function plan(src) {
  if (src.includes(MARK)) return { run: false, why: 'unknown', word: 'U+E010' };
  const all = lines(src);
  const flat = [];
  for (const l of all) if (l.toks.length) flat.push(...l.toks, ...l.inner, { t: 'nl' });
  const defs = defined(flat);
  const no = refusal(flat, defs);
  if (no) return { run: false, ...no };

  const marks = [], before = new Map(), after = new Map();
  const put = (map, i, text) => { if (!map.has(i)) map.set(i, []); map.get(i).push(text); };
  const mark = (i, kind, name = '') => marks.push({ line: i + 1, kind, name }) - 1;
  const value = (id, name) => `${SAY} "${MARK}v${id}" ${SPELLINGS('kw.and')[0]} ${name} ${SPELLINGS('kw.and')[0]} "${MARK}e"`;
  // السطر التالي اللي فيه كود
  const next = new Array(all.length);
  for (let i = all.length - 1, j = -1; i >= 0; i--) { next[i] = j; if (all[i].toks.length) j = i; }

  all.forEach((l, i) => {
    const { toks, indent, width } = l;
    if (!toks.length || l.open || toks.some((t) => t.t === 'sep' || (t.t === 'p' && t.v === ':'))) return;
    if (isId(toks[0]) && PIPE.has(toks[0].f)) return;
    const j = next[i], body = j >= 0 && all[j].width > width ? all[j] : null;
    if (isKw(toks[0], 'for')) {
      if (!body || body.open || !isId(toks[1]) || !toks.some((t) => isKw(t, 'in') || isKw(t, 'from'))) return;
      const [x, y] = body.toks;
      // «ثابت الحلقة» و«ينقص» لازم يضلوا أول الجسم، و«ثم» تكملة للعنوان نفسه
      if ((isKw(x, 'const') && isId(y) && LOOPWORD.has(y.f)) || (isId(x) && (PIPE.has(x.f) || (DECREASES.has(x.f) && y?.v !== '=')))) return;
      put(before, j, body.indent + value(mark(i, 'loop', toks[1].v), toks[1].v));
      return;
    }
    if (body) return; // عنوان كتلة أو سطر إله تكملة
    if (isKw(toks[0], 'say')) {
      const id = mark(i, 'print');
      put(before, i, `${indent}${SAY} "${MARK}o${id}"`);
      put(after, i, `${indent}${SAY} "${MARK}c${id}"`);
      return;
    }
    const t = target(toks, defs);
    if (t) put(after, i, indent + value(mark(i, 'value', t.v), t.v));
  });

  const out = [], lineMap = [];
  all.forEach((l, i) => {
    for (const s of before.get(i) || []) { out.push(s); lineMap.push(i + 1); }
    out.push(l.text); lineMap.push(i + 1);
    for (const s of after.get(i) || []) { out.push(s); lineMap.push(i + 1); }
  });
  return { run: true, src: out.join('\n'), marks, lineMap };
}

// ───── قراءة الناتج ─────
const KEEP = 400; // محارف من كل قيمة: العرض أقصر بكتير

export function readOutput(stdout, marks) {
  const got = new Map(), open = [];
  let plain = '';
  const set = (id, text) => { const r = got.get(id); got.set(id, { text: text.slice(0, KEEP), count: (r?.count || 0) + 1 }); };
  const text = (s) => { if (!s) return; plain += s; const top = open[open.length - 1]; if (top && top.text.length < KEEP) top.text += s; };
  let at = 0;
  while (at < stdout.length) {
    const m = stdout.indexOf(MARK, at);
    if (m < 0) { text(stdout.slice(at)); break; }
    text(stdout.slice(at, m));
    const head = /^([voc])(\d+)/.exec(stdout.slice(m + 1, m + 14));
    if (!head) break;
    const kind = head[1], id = +head[2];
    at = m + 1 + head[0].length + 1; // بعده مسافة (قيمة) أو سطر جديد
    if (kind === 'o') open.push({ id, text: '' });
    else if (kind === 'c') {
      const k = open.findLastIndex((o) => o.id === id);
      if (k >= 0) { set(id, open[k].text.replace(/\n$/, '')); open.length = k; }
    } else {
      const end = stdout.indexOf(' ' + MARK + 'e\n', at - 1);
      if (end < 0) break;
      set(id, stdout.slice(at, end));
      at = end + 4;
    }
  }
  const values = [];
  marks.forEach((mk, id) => { const r = got.get(id); if (r) values.push({ ...mk, ...r }); });
  return { values, plain };
}
