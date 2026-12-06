// لغة «نهج» داخل CodeMirror 6: التلوين (هادئ: الأدوات تهمس والأسماء والبيانات تتكلم)، الاتجاه الثنائي، والبحث العربي.
import { StateField, EditorSelection, EditorState, Prec, Transaction, Facet } from '@codemirror/state';
import { Decoration, ViewPlugin, EditorView, Direction, keymap } from '@codemirror/view';
import { StreamLanguage, StringStream, HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { SearchQuery, setSearchQuery, findNext, findPrevious, closeSearchPanel } from '@codemirror/search';
import { tags as t, highlightTree } from '@lezer/highlight';
import { GROUPS } from './generated-lang.js';
import { W, FORM } from './generated-words.js';
import { liveSemantic } from './semantic-live.js';

// ───────────── اللغة: مُرمِّز StreamLanguage (الكلمات من lang0/كلمات.txt عبر gen-lang.mjs) ─────────────
const MARKS_CC = '\\u0640\\u064B-\\u065F\\u0670'; // تطويل + تشكيل
const MARKS_RE = new RegExp(`[${MARKS_CC}]`, 'g');
export const norm = (w) => w.replace(MARKS_RE, '');
const WORD = '[\\p{L}\\p{M}\\p{N}_]';
const wordPat = (w) => [...norm(w)].map((c) => c.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join(`[${MARKS_CC}]*`) + `[${MARKS_CC}]*`;
const DIGITS = '0-9\\u0660-\\u0669\\u06F0-\\u06F9';

const table = new Map();
const put = (list, tok) => list.forEach((w) => table.set(norm(w), tok));
put(GROUPS.other, 'kw'); put(GROUPS.prep, 'prt'); put(GROUPS.opword, 'prt'); put(GROUPS.control, 'kw');
put(GROUPS.decl, 'kw'); put(GROUPS.bool, 'num');
const defKw = new Set(GROUPS.defkw.map(norm));

const cmpRe = new RegExp(`${wordPat(W('kw.no'))}\\s+(?:${GROUPS.cmpword.map(wordPat).join('|')})(?:\\s+${wordPat(W('kw.about'))})?(?!${WORD})`, 'u');
const cmpMinMaxRe = new RegExp(`(?:${['cmp.greater', 'cmp.smaller'].flatMap((id) => [W(id), W(id).replace(/[أإآ]/g, 'ا')]).map(wordPat).join('|')})\\s+${wordPat(W('kw.from'))}(?!${WORD})`, 'u');
const noneRe = new RegExp(`${wordPat(W('kw.no'))}\\s+${wordPat(W('ctx.nothing'))}(?!${WORD})`, 'u');
const numRe = new RegExp(`[${DIGITS}]+(?:[.\\u066B][${DIGITS}]+)?(?!${WORD})`, 'u');
const identRe = new RegExp(`${WORD}+`, 'u');

const grammar = {
  name: 'nahj',
  startState: () => ({}),
  token(stream, state) {
    if (stream.eatSpace()) return null;
    if (stream.match('--') || stream.match('#')) { stream.skipToEnd(); return 'com'; }
    if (stream.peek() === '"') {
      stream.next();
      while (!stream.eol()) { const c = stream.next(); if (c === '\\') stream.next(); else if (c === '"') break; }
      return 'str';
    }
    if (stream.match(cmpRe) || stream.match(cmpMinMaxRe)) return 'prt';
    if (stream.match(noneRe)) return 'num';
    if (stream.match(numRe)) return 'num';
    if (stream.match(identRe)) {
      const w = norm(stream.current());
      return table.get(w) ?? null;
    }
    stream.next();
    return null;
  },
  languageData: { commentTokens: { line: '--' } },
  tokenTable: {
    kw: t.keyword, prt: t.modifier, str: t.string, num: t.number, com: t.lineComment,
  },
};
const nahj = StreamLanguage.define(grammar);

const highlight = HighlightStyle.define([
  { tag: t.keyword, class: 'tok-kw' }, { tag: t.modifier, class: 'tok-prt' }, { tag: t.string, class: 'tok-str' },
  { tag: t.number, class: 'tok-num' }, { tag: t.lineComment, class: 'tok-com' },
]);

// ───────────── تلوين دلالي: أسماء معرّفة بالملف (دالة/متغير/نوع/حقل) أو من المكتبة أو مجهولة ─────────────
const ALEF_FOLD = (w) => norm(w).replace(/[أإآ]/g, 'ا');
const key = (w) => ALEF_FOLD(w).replace(/^ال(?=.{3,})/, '');
const BUILTINS = new Set(GROUPS.builtin.flatMap((w) => [norm(w), key(w)]));
// كلمات سياقية يفهمها المحلّل بدون تعريف (وأسماء الأنواع)
const CONTEXT = new Set([...['ctx.nothing', 'ctx.failure', 'ctx.loop', 'ctx.empty', 'ctx.is', 'ctx.requires', 'ctx.ensures', 'ctx.decreases', 'ctx.result', 'ctx.every', 'ctx.moment',
  'cmp.greater', 'cmp.smaller', 'type.text', 'type.int', 'type.float', 'type.bool', 'type.option', 'type.any', 'type.unit',
  'hint.public', 'hint.variable', 'hint.matches', 'hint.enum'].map(W), FORM('ctx.empty'), 'لحظات'].flatMap((w) => [norm(w), key(w)]));
const NAME_RE = new RegExp(`${WORD}+`, 'gu');
const MASK_RE = /"(?:[^"\\]|\\.)*"?|(?:--|#).*$/g;
const isDigitStart = (w) => new RegExp(`^[${DIGITS}]`).test(w);
const KW = { let: key(W('kw.let')), const: key(W('kw.const')), define: key(W('kw.define')), modify: key(W('kw.modify')), type: key(W('kw.type')), for: key(W('kw.for')), case: key(W('kw.case')), use: key(W('kw.use')),
  has: [key(W('kw.has')), key(FORM('kw.has'))], either: key(W('kw.either')), or: key(W('kw.or')), and: key(W('kw.and')), gives: key(W('kw.gives')),
  // نزولا: كلمة محجوزة تجعل مدى الحلقة تنازليًا (`لكل س من 10 نزولا إلى 1`)؛ تأتي من جدول الكلمات ضمن حروف الجر فتُلوَّن كحرف
  down: key(W('kw.down')) };
const isParticle = (w) => table.get(norm(w)) === 'prt';
/** صنف الكلمة بجدول اللغة: 'kw' | 'prt' | 'num' أو undefined */
export const wordClass = (w) => table.get(norm(w));
export const nameKey = key;
export const KEYS = KW;

/** سطر لحاله: كلماته (مواضعها من أول السطر) وشو بيعرّف بالترتيب. ولا سطر بيعتمد على سطر تاني، فالتلوين الحي بيعيد السطر المتغيّر بس. */
export function analyzeLine(raw) {
  const masked = raw.replace(MASK_RE, (m) => ' '.repeat(m.length));
  const toks = [...masked.matchAll(NAME_RE)].map((m) => ({ w: m[0], from: m.index, to: m.index + m[0].length }));
  toks.str = raw.includes('"');
  toks.num = toks.some((t) => isDigitStart(t.w) || table.get(norm(t.w)) === 'num') || /[0-9٠-٩]/.test(masked);
  toks.kw = toks.some((t) => table.get(norm(t.w)) === 'kw');
  const found = toks.defs = [];
  const def = (tok, role) => { if (tok && !isDigitStart(tok.w) && !table.has(norm(tok.w))) { tok.def = true; found.push({ tok, key: key(tok.w), role }); } };
  if (!toks.length) return toks;
  const k0 = key(toks[0].w);
  if (k0 === KW.let || k0 === KW.const) def(toks[1], 'var');
  else if (k0 === KW.define || k0 === KW.modify) {
    def(toks[1], 'fn');
    for (const t of toks.slice(2)) if (!isParticle(t.w) && key(t.w) !== KW.and) def(t, 'var');
  } else if (k0 === KW.type) {
    def(toks[1], 'type');
    let mode = '';
    for (const t of toks.slice(2)) {
      const k = key(t.w);
      if (KW.has.includes(k)) mode = 'field';
      else if (k === KW.either || k === KW.or) mode = 'variant';
      else if (k === KW.and) continue;
      else if (mode === 'variant') { def(t, 'type'); mode = ''; } else if (mode === 'field') def(t, 'field');
    }
  } else if (k0 === KW.for) def(toks[1], 'var');
  else if (k0 === KW.case) toks.slice(2).forEach((t) => def(t, 'var'));
  else if (k0 === KW.use) def(toks[1], 'lib');
  toks.forEach((t, i) => { if (toks[i + 1] && key(toks[i + 1].w) === KW.gives) def(t, 'var'); });
  return toks;
}
/** دور اسم بين تعريفاته بالملف: أي تعريف «دالة» بيغلب، وغير هيك أول تعريف. يرجّع true إذا هالتعريف صار هو المعتمد. */
export const addDef = (defs, k, role) => (role === 'fn' || !defs.has(k) ? (defs.set(k, role), true) : false);
/** يحلّل النص: ما الأسماء المعرّفة (وأدوارها) ومواضع التعريف. */
export function analyze(text) {
  const defs = new Map(), defSites = new Set(), lines = [], info = new Map();
  let off = 0;
  for (const raw of text.split('\n')) {
    const toks = analyzeLine(raw);
    for (const t of toks) { t.from += off; t.to += off; }
    lines.push(toks);
    off += raw.length + 1;
    for (const d of toks.defs) {
      defSites.add(d.tok.from);
      if (addDef(defs, d.key, d.role)) info.set(d.key, { role: d.role, from: d.tok.from, toks });
    }
  }
  return { defs, defSites, lines, info };
}
const sem = (cls) => Decoration.mark({ class: cls });
const SEM = { deffn: sem('sem-def-fn'), defvar: sem('sem-def-var'), fn: sem('sem-fn'), var: sem('sem-var'), lib: sem('sem-lib'), unk: sem('sem-unk') };
const QUIET = new Map(Object.values(SEM).map((d) => [d, sem(d.spec.class + ' sem-q')]));
// صنف كل كلمة: ثابت من السطر نفسه (مرة وحدة للسطر) + دور الاسم من تعريفات الملف كله
function prepare(t) {
  const n = norm(t.w);
  t.skip = isDigitStart(t.w) || table.has(n);
  if (!t.skip) { t.key = key(t.w); t.n = n; }
}
function markFor(toks, t, defs) {
  if (t.skip === undefined) prepare(t);
  if (t.skip) return null;
  const k = t.key, role = defs.get(k);
  let d;
  if (t.def) d = role === 'fn' || role === 'type' ? SEM.deffn : role === 'lib' ? SEM.lib : SEM.defvar;
  else if (role === 'fn' || role === 'type') d = SEM.fn;
  else if (role === 'lib') d = SEM.lib;
  else if (role) d = SEM.var;
  else if (BUILTINS.has(t.n) || BUILTINS.has(k)) d = SEM.lib;
  else if (CONTEXT.has(t.n) || CONTEXT.has(k)) return null;
  else d = SEM.unk;
  // الألوان «أ»: بسطر فيه كلمة مفتاحية ونص ورقم لا نلوّن الأسماء أيضًا (حد أقصى ثلاثة ألوان بارزة بالسطر)
  return toks.str && toks.num && toks.kw && d !== SEM.unk ? QUIET.get(d) : d;
}
// قطعة «التلوين الحي» (semantic-live.js): للشيل، بدّل السطر بتلوين كامل من analyze (انظر قرارات/قطع.md)
export const liveColour = liveSemantic({ analyzeLine, addDef, markFor, off: new URLSearchParams(globalThis.location?.search).get('colour') === 'full' });

export const nahwLanguage = [nahj, syntaxHighlighting(highlight), liveColour];
/** لغة + تلوين فقط (بلا التلوين الدلالي): لسطر «نهج›» الذي تأتي أسماؤه من الجلسة لا من النص */
export const nahjBasic = [nahj, syntaxHighlighting(highlight)];
/** قطع الكود المعزولة (نفس عزل المحرر) لنص ممكن يكون أكتر من سطر، بمواضع النص كله */
function isolatesIn(text, dir) {
  const out = [];
  let at = 0;
  for (const line of text.split('\n')) {
    for (const [a, b, d] of isolatesOf(line, dir === 'ltr')) out.push([at + a, at + b, d]);
    at += line.length + 1;
  }
  return out;
}
/** يضيف `text` إلى `parent` كسطر كود: اتجاهه codeDir، والنصوص والتعليقات والكلمات اللاتينية معزولة بـ<bdi> (والقسمة معكوسة
 *  متل المحرر)، وقطع التلوين `marks` ([من، إلى، صنف]) جوّاها. النص نفسه ما بيتغيّر. */
function appendIsolated(parent, text, marks) {
  parent.dir ||= codeDir(text);
  const fill = (host, from, to) => {
    let pos = from;
    for (const [a, b, cls] of marks) {
      const x = Math.max(a, from), y = Math.min(b, to);
      if (x >= y) continue;
      if (x > pos) host.append(text.slice(pos, x));
      const sp = document.createElement('span');
      sp.className = cls; sp.textContent = text.slice(x, y);
      host.append(sp); pos = y;
    }
    if (pos < to) host.append(text.slice(pos, to));
  };
  let at = 0;
  for (const [a, b, d] of isolatesIn(text, parent.dir)) {
    fill(parent, at, a);
    const box = document.createElement('bdi');
    box.dir = d === 'ltr' ? 'ltr' : 'rtl';
    box.className = d === 'ltr' ? 'cm-ltr' : d === 'rtl' ? 'cm-rtl' : d === 'div' ? 'cm-rtl op op-div' : 'cm-rtl op';
    fill(box, a, b);
    parent.append(box); at = b;
  }
  fill(parent, at, text.length);
  return parent;
}
export const appendCode = (parent, text) => appendIsolated(parent, text, []);
/** متل appendCode وملوّن بنفس أصناف المحرر: لإظهار السطر المُرسَل بالجلسة وأمثلة التحويم والدروس */
export function highlightInto(parent, text) {
  const marks = [];
  highlightTree(nahj.parser.parse(text), highlight, (from, to, cls) => marks.push([from, to, cls]));
  return appendIsolated(parent, text, marks);
}

// ───────────── المؤشر والأعداد بسطر عربي ─────────────
// العدد بسطر عربي صندوق صغير من اليسار لليمين (52 بتنقرا «خمسة اتنين» متل ما هي)، فالمؤشر عليه دايمًا «لازق بخانة من خاناته»:
// قبل العدد على يساره (موضع from مع assoc 1)، وبعده على يمينه (موضع to مع assoc -1)، وبين الخانات بينها. فبعد كتابة «52»
// المؤشر على يمين الـ2 اللي Backspace رح يمسحها، وما بيتحرّك وأنت بتكتب أرقام (متل الآلة الحاسبة).
// الاستثناء الوحيد الطرف الأيسر (قبل العدد): هناك بيتصرّف متل النص العربي، عشان ما يصير إشي بعيد عن المؤشر:
// Backspace بيمسح الخانة اللي على يمينه، وDelete اللي على يساره، والرقم المكتوب بينضم لأول العدد، وأي إشي غيره بيروح بعد العدد
// (يعني بيطلع على يسار العدد، محل المؤشر). (قرارات/محاذاة-المحرر.md)
/** مقاطع الاتجاه لنص سطر بمستوياتها، بخوارزمية كودميرور نفسها وبنفس العزل اللي بيرسم فيه (build.mjs بيكشف computeOrder) */
function bidiOrder(text, rtl) {
  const iso = isolatesOf(text, !rtl).map(([from, to, d]) => ({ from, to, direction: d === 'ltr' ? Direction.LTR : Direction.RTL, inner: [] }));
  return EditorView.bidiOrder(text, rtl ? Direction.RTL : Direction.LTR, iso);
}
/** مقاطع الأرقام المرسومة من اليسار لليمين جوّا نص من اليمين، [من، إلى، رقم لازق بكلمة؟] */
function digitRuns(text, each) {
  const out = [];
  if (!/\p{Nd}/u.test(text)) return out;
  const rtl = rtlLine(text, each), base = rtl ? 1 : 0, spans = bidiOrder(text, rtl);
  const level = (i) => (i < 0 || i >= text.length ? base : spans.find((s) => i >= s.from && i < s.to).level);
  for (let col = 1; col <= text.length; col++) {
    const high = level(col - 1);
    if (high % 2 !== 0 || high <= level(col)) continue;
    let k = col - 1;
    while (k >= 0 && level(k) >= high) k--;
    const run = text.slice(k + 1, col);
    if (/\p{L}/u.test(run) || !/\p{Nd}/u.test(run)) continue;
    // عدد بآخر السطر جوّا مقطع معاكس لاتجاه السطر (سطر لاتيني آخره عربي منتهي برقم): متل أي نص
    if (col === text.length && level(k) % 2 !== base) continue;
    out.push([k + 1, col, run.length === 1 && /[\p{L}\p{M}_]/u.test(text[k] ?? '')]);
  }
  return out;
}
/** «صناديق» الأعداد بسطر: [من، إلى]. رقم واحد لازق بكلمة («س1») مش صندوق: هو حرف من الكلمة، والمؤشر بعده على يسارها */
export const numberBoxes = (text, each) => digitRuns(text, each).filter((r) => !r[2]);
/** صندوق العدد اللي طرفه أو جوّاته العمود col من السطر */
const boxAt = (text, col, each) => numberBoxes(text, each).find(([a, b]) => col >= a && col <= b);
const lineAndCol = (doc, head) => { const line = doc.lineAt(head); return [line, head - line.from]; };
/** جهة المؤشر (assoc) بعد الكتابة وEnd: مع الحرف اللي قبله، إلا بأول السطر وبعد رقم لازق بكلمة */
function caretSide(text, col, each) {
  if (col > 0) return digitRuns(text, each).some((r) => r[2] && r[1] === col) ? 1 : -1;
  // سطر أوله قطعة معاكسة لاتجاهه (من اليمين: عدد أو كلمة أو نص لاتيني؛ من اليسار: نص عربي): أول السطر طرف السطر («لبرّا السطر»)
  const rtl = rtlLine(text, each), against = rtl ? 'ltr' : 'rtl';
  const opposite = (rtl && /^\s*\p{Nd}/u.test(text)) || isolatesOf(text, !rtl).some(([a, , d]) => d === against && !text.slice(0, a).trim());
  return opposite ? -1 : 1;
}
/** هل المؤشر r على الطرف الأيسر لعدد (قبله)؟ يرجّع الصندوق بمواضع المستند */
function leftEdge(doc, r, each) {
  if (!r.empty || r.assoc <= 0) return null;
  const [line, col] = lineAndCol(doc, r.head), box = boxAt(line.text, col, each);
  return box && box[0] === col ? [line.from + box[0], line.from + box[1]] : null;
}
// كودميرور بيمشي بالأسهم بمواضعه هو: طرف الصندوق الأيسر عنده = «بعد العدد» والأيمن = «قبله». toCm بتحوّل مؤشرنا لموضعه
// (نفس النقطة على الشاشة) قبل الحركة، وfromCm بترجّع نتيجته لمؤشر لازق بخانة.
function toCm(doc, r, each) {
  const [line, col] = lineAndCol(doc, r.head), box = boxAt(line.text, col, each);
  if (!box) return r;
  if (col === box[0] && r.assoc > 0) return EditorSelection.cursor(line.from + box[1], 1);
  if (col === box[1] && r.assoc < 0) return EditorSelection.cursor(line.from + box[0], -1);
  return r;
}
/** inside: الحركة جاية من جوّا السطر بعد أوله (لما العدد أول السطر، طرفه الأيمن هو أول السطر وHome) */
function fromCm(doc, r, each, inside = false) {
  const [line, col] = lineAndCol(doc, r.head);
  const at = (c, side) => EditorSelection.cursor(line.from + c, side, undefined, r.goalColumn);
  // رقم واحد لازق بكلمة («س1»): النقر ممكن يطلّع «قبله» مرسوم على يساره (أو العكس)؛ منخلّيه متل أي حرف: يساره بعده ويمينه قبله
  const glued = digitRuns(line.text, each).find(([a, b, g]) => g && ((col === a && r.assoc > 0) || (col === b && r.assoc < 0)));
  if (glued) return col === glued[0] ? at(glued[1], 1) : at(glued[0], -1);
  const box = boxAt(line.text, col, each);
  if (!box) return r;
  if (col === box[1] && r.assoc > 0) return at(box[0], 1);
  if (col === box[0] && r.assoc < 0 && (inside || line.text.slice(0, col).trim())) return at(box[1], -1);
  if (!r.assoc && (col === box[0] || col === box[1])) return at(col, col === box[0] ? 1 : -1);
  return r;
}
// النقر وEnd بيطلّعوا مواضعهم بأنفسهم؛ هاد للباقي (↑/↓، PageUp، القفز لمكان): مؤشر على طرف عدد بيلزق بخانته
const caretOnDigit = EditorState.transactionFilter.of((tr) => {
  if (tr.docChanged || !tr.selection || !tr.isUserEvent('select') || tr.isUserEvent('select.digits')) return tr;
  const each = isEach(tr.startState), sel = tr.newSelection, ranges = sel.ranges.map((r) => (r.empty ? fromCm(tr.newDoc, r, each) : r));
  if (ranges.every((r, i) => r === sel.ranges[i])) return tr;
  return [tr, { selection: EditorSelection.create(ranges, sel.mainIndex), sequential: true }];
});
/** ←/→ (وCtrl): نفس حركة كودميرور بس من النقطة المرسومة وإليها */
const digitArrow = (left, by) => (view) => {
  const sel = view.state.selection, doc = view.state.doc, each = isEach(view.state);
  if (sel.ranges.some((r) => !r.empty)) return false;
  let ours = false;
  const next = sel.ranges.map((r) => {
    const forward = (view.textDirectionAt(r.head) === Direction.LTR) !== left;
    const start = toCm(doc, r, each), cm = view[by](start, forward);
    const [l0, c0] = lineAndCol(doc, r.head), [l1, c1] = lineAndCol(doc, cm.head);
    const res = fromCm(doc, cm, each, l0.number === l1.number && c0 > c1);
    ours ||= start !== r || res !== cm || !!boxAt(l1.text, c1, each);
    return res;
  });
  if (!ours) return false;
  view.dispatch({ selection: EditorSelection.create(next, sel.mainIndex), scrollIntoView: true, userEvent: 'select.digits' });
  return true;
};
/** رأس التحديد مع Shift: والمرساة والرأس بنفس العدد المشي منطقي (من اليسار لليمين)، وغير هيك حركة كودميرور من النقطة المرسومة */
export function shiftHead(view, r, forward, by) {
  const doc = view.state.doc, each = isEach(view.state), [line, col] = lineAndCol(doc, r.head), box = boxAt(line.text, col, each), anchor = r.anchor - line.from;
  if (by === 'moveByChar' && box && anchor >= box[0] && anchor <= box[1]) {
    const to = col + ((view.textDirectionAt(r.head) === Direction.RTL) === forward ? -1 : 1);
    if (to >= box[0] && to <= box[1]) return EditorSelection.cursor(line.from + to, to === box[0] ? 1 : -1);
  }
  return view[by](toCm(doc, r, each), forward);
}
// الطرف الأيسر للعدد: Backspace بيمسح الخانة اللي على يمين المؤشر، وDelete اللي على يساره (متل النص العربي)
const atLeftEdge = (backward) => (view) => {
  const { state } = view;
  const each = isEach(state);
  if (state.readOnly || !state.selection.ranges.every((r) => leftEdge(state.doc, r, each))) return false;
  view.dispatch(state.changeByRange((r) => {
    const box = leftEdge(state.doc, r, each), at = backward ? box[0] : box[1];
    if (at >= state.doc.length) return { range: r };
    return { changes: { from: at, to: at + 1 }, range: r };
  }), { scrollIntoView: true, userEvent: backward ? 'delete.backward' : 'delete.forward' });
  return true;
};
const digitKeys = Prec.high(keymap.of([
  { key: 'ArrowLeft', run: digitArrow(true, 'moveByChar') },
  { key: 'ArrowRight', run: digitArrow(false, 'moveByChar') },
  { key: 'Mod-ArrowLeft', run: digitArrow(true, 'moveByGroup') },
  { key: 'Mod-ArrowRight', run: digitArrow(false, 'moveByGroup') },
  { key: 'Backspace', run: atLeftEdge(true) },
  { key: 'Delete', run: atLeftEdge(false) },
]));
// والكتابة (واللصق) على الطرف الأيسر: الرقم بينضم لأول العدد، وغيره بعد العدد، وبالحالتين بيطلع محل المؤشر
const typedAtLeftEdge = EditorState.transactionFilter.of((tr) => {
  // الكتابة واللصق وEnter بس: مش الإزاحة ولا الإكمال ولا السحب ولا التركيب (IME)
  const typed = tr.isUserEvent('input.type') ? !tr.isUserEvent('input.type.compose') : tr.isUserEvent('input.paste') || tr.annotation(Transaction.userEvent) === 'input';
  if (!typed || !tr.docChanged || tr.effects.length) return tr;
  const sel = tr.startState.selection;
  if (sel.ranges.length !== 1) return tr;
  const box = leftEdge(tr.startState.doc, sel.main, isEach(tr.startState));
  if (!box) return tr;
  let n = 0, pure = true, insert = '';
  tr.changes.iterChanges((from, to, _a, _b, text) => { n++; pure &&= from === box[0] && to === box[0]; insert = text.toString(); });
  if (n !== 1 || !pure || /^\p{Nd}/u.test(insert)) return tr;
  const caret = box[1] + (tr.newSelection.main.head - box[0]);
  return { changes: { from: box[1], insert }, selection: EditorSelection.cursor(caret, -1), scrollIntoView: true, userEvent: tr.annotation(Transaction.userEvent) };
});

// ───────────── النقر حول الأرقام ─────────────
// نقرة بجانب الرقم أو عليه تختار الموضع اللي مؤشره المرسوم أقرب للنقرة (حافتاه وما بين خاناته)، فالمؤشر بيطلع محل ما
// نقرت، والكتابة بعده بتروح للموضع اللي المؤشر بيبيّنه: نقرة على يسار «125» (بعده) ثم 0 بتعطي 1250.
const isDigitCh = (c) => c !== undefined && /[0-9٠-٩۰-۹]/.test(c);
const isWordCh = (c) => c !== undefined && /[\p{L}\p{M}_]/u.test(c);
/** حدود الرقم الذي يلمسه الموضع i من نص السطر t (أو null). المعرّفات التي فيها أرقام (س1) ليست أرقامًا. */
export function numberRunAt(t, i) {
  const part = (k) => isDigitCh(t[k]) || ((t[k] === '.' || t[k] === '٫') && isDigitCh(t[k - 1]) && isDigitCh(t[k + 1]));
  let a = i, b = i;
  while (a > 0 && part(a - 1)) a--;
  while (b < t.length && part(b)) b++;
  if (a === b || isWordCh(t[a - 1]) || isWordCh(t[b])) return null;
  return [a, b];
}
function snapToNumber(view, pos, x) {
  const each = isEach(view.state), line = view.state.doc.lineAt(pos), box = boxAt(line.text, pos - line.from, each);
  // صندوق العدد (ممكن أوسع من الرقم: «-5»)؛ وبسطر لاتيني المقطع المرسوم باتجاه واحد (طرفاه هما حافتاه على الشاشة)
  const run = box || numberRunAt(line.text, pos - line.from);
  if (!run) return null;
  const found = !box && view.bidiSpans(line).find((s) => run[0] >= s.from && run[1] <= s.to);
  const [from, to] = box || (found && !/\p{L}/u.test(line.text.slice(found.from, found.to)) ? [found.from, found.to] : run);
  let best = null;
  for (let p = from; p <= to; p++) {
    const side = box && p === from ? 1 : caretSide(line.text, p, each), c = view.coordsAtPos(line.from + p, side);
    if (!c) return null;
    const d = Math.abs(c.left - x);
    if (!best || d < best.d) best = { d, p, pos: line.from + p, side };
  }
  // بنص ثنائي الاتجاه، الموضع الملاصق منطقيًا للرقم ممكن يكون بعيد على الشاشة («Nahj 2.0 جاهزة»): بنلزق بس إذا النقرة جنب الرقم
  if (!best || best.d > view.defaultCharacterWidth) return null;
  // عدد بآخر السطر: طرفه الأيسر هو طرف السطر، والنقرة عليه (بلا سحب) متل النقرة بالفراغ ورا السطر: End، يعني بعد العدد
  return { ...best, end: box && to === line.length && best.p === from ? line.to : null };
}
const numberClicks = EditorView.mouseSelectionStyle.of((view, event) => {
  if (event.button !== 0 || event.detail !== 1 || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return null;
  let anchor = null;
  return {
    get(e) {
      const hit = view.posAndSideAtCoords({ x: e.clientX, y: e.clientY }, false);
      // نقرة بالفراغ ورا آخر السطر = End: بعد آخر حرف منطقيًا
      const line = view.state.doc.lineAt(hit.pos), past = pastLineEnd(view, line, e.clientX);
      if (past) { hit.pos = line.to; hit.assoc = caretSide(line.text, line.length, isEach(view.state)); }
      const snap = past ? null : snapToNumber(view, hit.pos, e.clientX);
      // الجهة (assoc) لازم تضل مع الموضع: على حد اتجاهين الموضع المنطقي إله مكانين على الشاشة، وبلاها المؤشر بينط للطرف التاني من المقطع
      const free = !snap && !past ? fromCm(view.state.doc, EditorSelection.cursor(hit.pos, hit.assoc), isEach(view.state)) : null;
      const pos = snap ? snap.pos : free ? free.head : hit.pos, side = snap ? snap.side : free ? free.assoc : hit.assoc;
      if (anchor === null) anchor = pos;
      if (snap?.end != null && Math.abs(e.clientX - event.clientX) < 3 && Math.abs(e.clientY - event.clientY) < 3) return EditorSelection.create([EditorSelection.cursor(snap.end, -1)]);
      return EditorSelection.create([pos === anchor ? EditorSelection.cursor(pos, side) : EditorSelection.range(anchor, pos, undefined, undefined, side)]);
    },
    update() { return false; },
  };
});

// ───────────── المؤشر بعد الكتابة وبعد End ─────────────
// بعد أي تغيير بالنص وبعد End: المؤشر ورا الحرف اللي قبله (caretSide). إلا محو خلّى المؤشر على الطرف الأيسر لعدد
// (من جوّا العدد، أو من طرفه الأيسر): بيضل لازق بالخانة اللي على يمينه، فما بينط فوق العدد.
const sideAt = (doc, head, each) => { const line = doc.lineAt(head); return caretSide(line.text, head - line.from, each); };
const sided = (doc, sel, each) => sel.ranges.map((r) => {
  if (!r.empty) return r;
  const side = sideAt(doc, r.head, each);
  return r.assoc === side ? r : EditorSelection.cursor(r.head, side);
});
const caretAfterTyped = EditorState.transactionFilter.of((tr) => {
  // «input» بلا تغيير بالنص: كتابة علامة الإغلاق فوق اللي انضافت لحالها (pairs.js)
  if (!tr.docChanged && !tr.isUserEvent('input')) return tr;
  const sel = tr.newSelection, each = isEach(tr.startState);
  let ranges = sided(tr.newDoc, sel, each);
  if (tr.isUserEvent('delete')) ranges = ranges.map((r, i) => {
    const old = tr.startState.selection.ranges[i];
    if (!r.empty || !old?.empty) return r;
    const [line, col] = lineAndCol(tr.newDoc, r.head), box = boxAt(line.text, col, each);
    if (!box || box[0] !== col) return r;
    const [was, c] = lineAndCol(tr.startState.doc, old.head);
    const inside = numberBoxes(was.text, each).some(([a, b]) => c > a && c <= b && tr.changes.mapPos(was.from + a, -1) === r.head);
    return inside || leftEdge(tr.startState.doc, old, each) ? EditorSelection.cursor(r.head, 1) : r;
  });
  if (ranges.every((r, i) => r === sel.ranges[i])) return tr;
  return [tr, { selection: EditorSelection.create(ranges, sel.mainIndex), sequential: true }];
});
// التراجع والإعادة بيمرقوا من غير المرشّح (history بتبعتهم بـfilter: false): بنصلّح الجهة بعدهم
const caretAfterUndo = EditorView.updateListener.of((u) => {
  if (!u.transactions.some((tr) => tr.isUserEvent('undo') || tr.isUserEvent('redo'))) return;
  const sel = u.state.selection, ranges = sided(u.state.doc, sel, isEach(u.state));
  if (ranges.some((r, i) => r !== sel.ranges[i])) u.view.dispatch({ selection: EditorSelection.create(ranges, sel.mainIndex) });
});
// End (وCtrl+End، ومع Shift): لآخر السطر المنطقي، وبسطر منتهي بعدد المؤشر على يمين آخر خانة (اللي Backspace بيمسحها)
const toEnd = (target, extend) => (view) => {
  const sel = view.state.selection, doc = view.state.doc;
  const next = EditorSelection.create(sel.ranges.map((r) => {
    const head = target(view, r), side = sideAt(doc, head, isEach(view.state));
    return extend ? EditorSelection.range(r.anchor, head, undefined, undefined, side) : EditorSelection.cursor(head, side);
  }), sel.mainIndex);
  view.dispatch({ selection: next, scrollIntoView: true, userEvent: 'select' });
  return true;
};
// بسطر ملفوف (سطر «نهج›») End لآخر القطعة المرئية، زي كودميرور
const lineEnd = (view, r) => {
  const head = view.moveToLineBoundary(r, true).head;
  return head === r.head ? view.moveToLineBoundary(r, true, false).head : head; // ضغطة تانية: لآخر السطر كله
};
const docEnd = (view) => view.state.doc.length;
const endKeys = Prec.high(keymap.of([
  { key: 'End', run: toEnd(lineEnd, false), shift: toEnd(lineEnd, true), preventDefault: true },
  { key: 'Mod-End', run: toEnd(docEnd, false), shift: toEnd(docEnd, true), preventDefault: true },
]));
/** هل النقطة x بالفراغ ورا آخر السطر (يسار سطر عربي، يمين سطر لاتيني)؟ */
function pastLineEnd(view, line, x) {
  if (!line.length) return false;
  const at = view.domAtPos(line.from).node, el = (at.nodeType === 1 ? at : at.parentElement).closest('.cm-line');
  if (!el) return false;
  const range = document.createRange();
  range.selectNodeContents(el);
  const box = range.getBoundingClientRect();
  return view.textDirectionAt(line.from) === Direction.LTR ? x > box.right + 1 : x < box.left - 1;
}
const caretStays = [typedAtLeftEdge, caretAfterTyped, caretAfterUndo, caretOnDigit, endKeys, digitKeys];

// ───────────── اتجاه ثنائي ─────────────
// lineDir (أول حرف بعد المسافات والأرقام والرموز؛ لاتيني = LTR، وغير ذلك ومنه السطر الذي بلا حروف = RTL): للناتج والقيم
// والنصوص والتعليقات المعزولة، ولسطر الكود بس إذا المستخدم اختار «اتجاه مستقل لكل سطر».
// سطر الكود بالوضع الافتراضي (codeLineDir): الحكم من الكود بس، مش من النصوص والتعليقات. حرف عربي بالكود = RTL، حتى لو أوله
// كلمة إنجليزية؛ كود بلا ولا حرف عربي (إنجليزي، أو أرقام ورموز) = LTR (مفروش على اليمين، rightLtr تحت)، ولو بنصوصه أو
// تعليقه عربي. سطر ما فيه كود (تعليق بس، أو نص بس) بيتبع أول حرف فيه (lineDir). السطر الفاضي RTL.
const LATIN_CH = /\p{Script=Latin}/u;
const LETTER_CH = /\p{L}/u;
export function lineDir(text) {
  for (const ch of text) { if (LATIN_CH.test(ch)) return 'ltr'; if (LETTER_CH.test(ch)) return 'rtl'; }
  return 'rtl';
}
const ARABIC_LETTER = /[^\P{Script=Arabic}\P{L}]/u;
/** النص والتعليق من مُرمِّز التلوين نفسه (grammar.token)؛ النص بينتهي بآخر سطره ولو ما انسكّر (متل lexer.rs) */
export function codeLineDir(text) {
  if (!text.trim()) return 'rtl';
  let code = false;
  for (const line of text.split('\n')) {
    for (const stream = new StringStream(line, 4, 2); !stream.eol(); stream.start = stream.pos) {
      const kind = grammar.token(stream, {}), word = stream.current();
      if (kind === 'str' || kind === 'com' || !word.trim()) continue;
      if (ARABIC_LETTER.test(word)) return 'rtl';
      code = true;
    }
  }
  return code || !LETTER_CH.test(text) ? 'ltr' : lineDir(text);
}
const dirOfLine = (text, each) => (each ? lineDir(text) : codeLineDir(text));
const perLine = Facet.define({ combine: (v) => v.length > 0 });
const isEach = (state) => state.facet(perLine);
const rtlLine = (text, each) => dirOfLine(text, each) === 'rtl';
/** اتجاه كود معروض برّا المحرر (بطاقة الخطأ، «كيف أصلحها»، التحويم، الدليل، الدرس، صدى «نهج›»): نفس قاعدة المحرر وإعداده */
export const codeDir = (text) => dirOfLine(text, globalThis.document?.documentElement.dataset.lines === 'each');
// ما يُعزل داخل السطر: تعليق (من -- أو # للنهاية)، نص بين علامتي اقتباس، كلمة لاتينية (معرّف ولو منقّط) ورقم فيه نقطة داخل
// سطر عربي، وعلامة العملية نفسها (+ - * / % ^ × ÷ // /=): الأرقام الباقية ما بتنعزل، فعلامة بين رقمين لا تلتصق بهما
// (قواعد UAX#9 W4: «6/3» و«7-2» كانت تُقرأ معكوسة).
// الكلمة بتنقرا كاملة ([حروف أرقام _] ونقاط بينها) وبعدين بنحكم عليها: ما بنقصّها من نصها. «العدد_2» و«my_متغير» عربي بيرتّبه
// يونيكود لحاله (عزل «_2» كان يقلبها)، و«2x» و«0x1F» و«v2.0» كلمة لاتينية وحدة (عزل «x» لحالها كان يطلّعها «x2»).
const TOKEN_RE = /(?:--|#).*$|"(?:[^"\\]|\\.)*"?|([\p{L}\p{M}\p{N}_]+(?:\.[\p{L}\p{M}\p{N}_]+)*\.?)|(\/\/|\/=|[+\-*\/%×÷^])/gu;
const OTHER_LETTER = /[^\p{Script=Latin}\P{L}]/u; // حرف مش لاتيني
/** كلمة فيها حرف لاتيني وكل حروفها لاتينية، أو رقم فيه نقطة («3.» وأنت بتكتب: النقطة بتضل على يمين الرقم) */
const isLtrWord = (w) => (/\p{Script=Latin}/u.test(w) ? !OTHER_LETTER.test(w) : /^\p{Nd}+(?:\.\p{Nd}*)+$/u.test(w));
// «-5» سالب (مش طرح) بينعزل كتلة وحدة فبتضل الإشارة على يسار الرقم (بلاها بيطلع «5-»). سالب = أول السطر، أو بعد علامة
// (= ( [ ، + - < …)، أو مفصول بمسافة بعد كلمة من اللغة (اطبع -5، من -3). بعد اسم أو رقم أو قوس إغلاق هو طرح.
const NEG_RE = /^-\p{Nd}+(?:\.\p{Nd}+)*\.?(?![\p{L}\p{M}\p{N}_])/u;
function negativeAt(text, i) {
  const num = NEG_RE.exec(text.slice(i));
  if (!num) return 0;
  const before = text.slice(0, i).trimEnd();
  if (!before || /[=([{,،:؛<>+\-*/%^×÷!]$/.test(before)) return num[0].length;
  const w = /[\p{L}\p{M}\p{N}_]+$/u.exec(before)?.[0];
  if (!w || before.length === i) return 0;
  const n = norm(w), cls = table.get(n);
  return cls === 'kw' || cls === 'prt' || BUILTINS.has(n) ? num[0].length : 0;
}
// الناتج (مش المحرر): السالب بسطر عربي كمان إشارته على يساره
const OUT_NEG = /(?<![\p{L}\p{M}\p{N}_)\]])-\p{Nd}+(?:[.٫]\p{Nd}+)*/gu;
/** يضيف `text` إلى `parent` مع لفّ كل رقم سالب بـ<bdi dir=ltr>: النص نفسه ما بيتغيّر */
export function appendNumbers(parent, text) {
  let at = 0;
  for (const m of text.matchAll(OUT_NEG)) {
    if (m.index > at) parent.append(text.slice(at, m.index));
    const b = document.createElement('bdi'); b.dir = 'ltr'; b.textContent = m[0];
    parent.append(b); at = m.index + m[0].length;
  }
  if (at < text.length) parent.append(text.slice(at));
  return parent;
}
const isoMark = (d, cls) => Decoration.mark({ bidiIsolate: d, class: cls || (d === Direction.LTR ? 'cm-ltr' : 'cm-rtl') });
const ISO = { ltr: isoMark(Direction.LTR), rtl: isoMark(Direction.RTL), op: isoMark(Direction.RTL, 'cm-rtl op'), div: isoMark(Direction.RTL, 'cm-rtl op op-div') };
/** مدى كل مقطع معزول في سطر: [من، إلى، نوع] بإحداثيات نص السطر (ltr | rtl | op | div)؛ lineIsLtr = السطر كله كتلة LTR فلا عزل داخلها */
export function isolatesOf(text, lineIsLtr) {
  const out = [];
  let skip = 0; // رقم سالب انعزل كله مع إشارته
  for (const m of text.matchAll(TOKEN_RE)) {
    const [all, word, op] = m, a = m.index, b = a + all.length;
    if (a < skip) continue;
    const neg = op === '-' && !lineIsLtr && negativeAt(text, a);
    if (neg) { skip = a + neg; out.push([a, skip, 'ltr']); }
    else if (op !== undefined) { if (!lineIsLtr) out.push([a, b, op[0] === '/' ? 'div' : 'op']); }
    else if (word !== undefined) { if (!lineIsLtr && isLtrWord(word)) out.push([a, b, 'ltr']); }
    else out.push([a, b, lineDir(all)]); // تعليق أو نص
  }
  return out;
}
/** مدى كل «/» أو «//» أو «/=» عملية (خارج النصوص والتعليقات) بسطر عربي: لرسمها معكوسة خارج المحرر (الدليل، اقتباس الخطأ) */
export function divisionRanges(text) {
  return lineDir(text) === 'rtl' ? isolatesOf(text, false).filter((r) => r[2] === 'div') : [];
}
/** يضيف `text` إلى `parent` مع لفّ علامات القسمة العربية بـ<span class="op-div">: للنصوص العادية خارج المحرر */
export function appendMirrored(parent, text) {
  let at = 0;
  for (const [a, b] of divisionRanges(text)) {
    if (a > at) parent.append(text.slice(at, a));
    const sp = document.createElement('span'); sp.className = 'op-div'; sp.textContent = text.slice(a, b);
    parent.append(sp); at = b;
  }
  if (at < text.length) parent.append(text.slice(at));
  return parent;
}
const eachLine = (view, fn) => {
  for (const { from, to } of view.visibleRanges) for (let pos = from; pos <= to;) { const line = view.state.doc.lineAt(pos); fn(line); pos = line.to + 1; }
};
// كل سطر كود إله dir صريح (مش متروك لأول حرف)
const lineRtl = Decoration.line({ attributes: { dir: 'rtl' } });
const eachLtr = Decoration.line({ attributes: { dir: 'ltr' } });
// «من اليمين»: السطر اللي بلا حرف عربي سطر LTR عادي (فالمتصفح وكودميرور بيتفقوا على مكان المؤشر بأوله وآخره) بس مفروش على
// اليمين. مسافاته البادئة بتصير على يساره (ما بتبان)، فبنعيدها على اليمين بـ::after (style.css) بنفس الخط، فالإزاحة بتضل
// متل جاراته.
const rightLtr = (text) => Decoration.line({ attributes: { dir: 'ltr', class: 'cm-ltrline', 'data-ind': /^\s*/.exec(text)[0] } });
const bidiPlugins = (each, py) => {
  const build = (view) => {
    const ranges = [];
    eachLine(view, (line) => {
      const ltr = py || !rtlLine(line.text, each);
      for (const [a, b, d] of isolatesOf(line.text, ltr)) ranges.push(ISO[d].range(line.from + a, line.from + b));
    });
    return Decoration.set(ranges, true);
  };
  const isolates = ViewPlugin.fromClass(class {
    constructor(view) { this.deco = build(view); }
    update(u) { if (u.docChanged || u.viewportChanged) this.deco = build(u.view); }
  }, { decorations: (v) => v.deco, provide: (p) => EditorView.bidiIsolatedRanges.of((v) => v.plugin(p)?.deco ?? Decoration.none) });
  // أدنى أولوية: يلف العزل تلوين الكلمات من الخارج (الأقل أولوية هو الأبعد)، فيبقى عنصر DOM واحدًا لا يتقطع (وإلا انكسر ترتيب الكتل)
  if (py) return [Prec.lowest(isolates)];
  const dirs = ViewPlugin.fromClass(class {
    constructor(view) { this.deco = this.build(view); }
    build(view) { const out = []; eachLine(view, (line) => out.push((rtlLine(line.text, each) ? lineRtl : each ? eachLtr : rightLtr(line.text)).range(line.from))); return Decoration.set(out, true); }
    update(u) { if (u.docChanged || u.viewportChanged) this.deco = this.build(u.view); }
  }, { decorations: (v) => v.deco });
  return [EditorView.perLineTextDirection.of(true), each ? perLine.of(true) : [], dirs, Prec.lowest(isolates)];
};
// المفتاح «\» بسطر عربي خارج النصوص والتعليقات يكتب «/» (على اللوحة العربية «\» مباشر و«/» تحتاج Shift، والقسمة المعكوسة تشبه \). بالنص يبقى «\».
/** هل الموضع pos (بنص السطر) داخل نص بين علامتي اقتباس أو تعليق؟ */
export function insideStringOrComment(text, pos) {
  for (const m of text.matchAll(TOKEN_RE)) {
    const [all, word, op] = m, a = m.index, b = a + all.length;
    if (a >= pos) break;
    if (word !== undefined || op !== undefined) continue;
    if (all.startsWith('--') || all[0] === '#') return true;
    if (pos < b || (pos === b && !(all.length > 1 && all.endsWith('"')))) return true;
  }
  return false;
}
export const slashKey = EditorView.inputHandler.of((view, from, to, text) => {
  if (text !== '\\') return false;
  const line = view.state.doc.lineAt(from);
  // سطر أرقام ورموز بس (LTR بالافتراضي) بيضل «\» فيه «/»: القسمة بتنكتب قبل ما يجي أي حرف عربي
  if ((!rtlLine(line.text, isEach(view.state)) && lineDir(line.text) !== 'rtl') || insideStringOrComment(line.text, from - line.from)) return false;
  view.dispatch({ changes: { from, to, insert: '/' }, selection: { anchor: from + 1 }, userEvent: 'input.type' });
  return true;
});

/** الاتجاه حسب الوضع: 'rtl' (الافتراضي) أو 'each' (اتجاه كل سطر لحاله) أو 'py' (لوحة بايثون: LTR دائمًا، وتُعزل التعليقات والنصوص فقط) */
export const bidiFor = (mode) => (mode === 'py' ? [bidiPlugins(false, true)] : [bidiPlugins(mode === 'each', false), numberClicks, slashKey, caretStays]);

export const bidiExtensions = bidiFor('rtl');

// الفاصلة اللاتينية تتحول إلى «،» (خارج النصوص والتعليقات)
export const arabicComma = EditorView.inputHandler.of((view, from, to, text) => {
  if (text !== ',') return false;
  const line = view.state.doc.lineAt(from);
  const before = line.text.slice(0, from - line.from);
  if (/(--|#)/.test(before.replace(/"(?:[^"\\]|\\.)*"/g, ''))) return false; // داخل تعليق
  if ((before.replace(/\\./g, '').match(/"/g) || []).length % 2) return false; // داخل نص
  view.dispatch({ changes: { from, to, insert: '،' }, selection: { anchor: from + 1 }, userEvent: 'input.type' });
  return true;
});

// ───────────── بحث عربي: يتجاهل التشكيل والتطويل (ويوحّد الألف) ─────────────
const ALEF = 'اأإآ';
function arabicPattern(q) {
  const chars = [...norm(q.trim())];
  return chars.map((c) => (/\s/.test(c) ? '\\s+' : ALEF.includes(c) ? `[${ALEF}]` : c.replace(/[.*+?^${}()|[\]\\\/-]/g, '\\$&')))
    .join(`[${MARKS_CC}]*`);
}
export function createSearchPanel(view) {
  const dom = document.createElement('div');
  dom.className = 'cm-search-panel';
  const input = Object.assign(document.createElement('input'), { placeholder: 'بحث (يتجاهل التشكيل والتطويل)', type: 'search' });
  input.setAttribute('main-field', 'true');
  input.dir = 'auto';
  const mk = (text, fn, title) => Object.assign(document.createElement('button'), { type: 'button', textContent: text, title, onclick: fn });
  const cnt = Object.assign(document.createElement('span'), { className: 'cnt' });
  const apply = () => {
    const pat = arabicPattern(input.value);
    const q = new SearchQuery({ search: pat, regexp: true });
    view.dispatch({ effects: setSearchQuery.of(q) });
    let n = 0;
    if (pat) for (const it = q.getCursor(view.state); !it.next().done && n < 10000;) n++;
    cnt.textContent = pat ? n + ' نتيجة' : '';
    return q;
  };
  input.addEventListener('input', () => { apply(); if (input.value) findNext(view); });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); (e.shiftKey ? findPrevious : findNext)(view); }
    else if (e.key === 'Escape') { e.preventDefault(); closeSearchPanel(view); view.focus(); }
  });
  dom.append(input, mk('التالي', () => findNext(view)), mk('السابق', () => findPrevious(view)), cnt,
    Object.assign(mk('إغلاق', () => { closeSearchPanel(view); view.focus(); }, 'إغلاق'), { className: 'close' }));
  return { dom, top: true, mount: () => { input.focus(); input.select(); } };
}
