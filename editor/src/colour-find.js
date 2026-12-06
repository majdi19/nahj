// وين الألوان بالنص، وكيف بنعيد كتابتها. دوال خالصة بلا DOM ولا CodeMirror (scripts/colour-find-test.mjs).
//
// الأشكال:
//   hex   "#ffd166" أو "#fff" أو hex جوّا نص أطول ("@دائرة 100 100 20 #ff8800"). بأي ملف. التعليق لا.
//   call  لون "#ffd166"            ┐
//   mix   مزيج 255 مع 209 على 102   ├ بس بملف فيه «استخدم لوحة»، وبس إذا الاسم مش تعريف تبع المستخدم
//   name  أحمر                     ┘ (ومش بتعليق ولا بنص)
import { NAMED, PACK, CALL, MIX } from './colour-names.js';
import { SPELLINGS } from './generated-words.js';

// نفس تطبيع المفسّر للأسماء (lexer.rs normalize_ident): الحركات والتطويل والواصلات الخفية بتنشال، وی→ي وک→ك.
// الهمزة ما بتتوحّد («احمر» مش «أحمر»).
const MARKS = /[\u0610-\u061A\u064B-\u065F\u0670\u06D6-\u06ED\u0640\u200C\u200D]/g;
// «لوحة» ولو بحركات: فحص رخيص قبل تقطيع السطر
const PACK_HINT = new RegExp([...PACK].join(`${MARKS.source}*`), 'u');
export const norm = (w) => w.replace(MARKS, '').replace(/ی/g, 'ي').replace(/ک/g, 'ك');
// لمقارنة تعريفات المستخدم: أوسع من المفسّر عمدًا (بلا همزة ولا «ال»)، فعند الشك ما بنعتبر الكلمة لونًا
const loose = (w) => norm(w).replace(/[أإآ]/g, 'ا').replace(/^ال(?=.{2,})/, '');

const words = (...ids) => new Set(ids.flatMap((id) => SPELLINGS(id)).map(norm));
const USE = words('kw.use'), LET = words('kw.let', 'kw.const'), DEFINE = words('kw.define', 'kw.modify'), TYPE = words('kw.type'),
  FOR = words('kw.for'), IN = words('kw.in', 'kw.from'), CASE = words('kw.case'), HAS = words('kw.has'), GIVES = words('kw.gives'),
  AND = words('kw.and'), WITH = words('kw.with'), ON = words('kw.on'), TO = words('kw.to'), SAYRET = words('kw.say', 'kw.return', 'fn.say');
const NOT_A_VALUE_AFTER = new Set([...USE, ...LET, ...DEFINE, ...TYPE, ...FOR, ...CASE, ...HAS, ...GIVES]);
const AFTER_MIX = new Set([...WITH, ...AND, ...ON, ...TO]);

const byName = new Map(NAMED.map(([name, hex]) => [norm(name), { name, hex }]));
export const hexOfName = (name) => byName.get(name)?.hex;
/** اسم لون من كلمة بالكود («أحمر»، «الأَحْمَر») أو null */
export function colourWord(word) {
  const n = norm(word);
  if (byName.has(n)) return { name: byName.get(n).name, al: false };
  if (n.startsWith('ال') && byName.has(n.slice(2))) return { name: byName.get(n.slice(2)).name, al: true };
  return null;
}

// ───── تقطيع السطر ─────
const WORD_RE = /[\p{L}\p{M}\p{N}_\u200C\u200D]+/uy;
const NUM_RE = /^[0-9٠-٩۰-۹]+$/;
const HEX_IN = /(?<![\p{L}\p{M}\p{N}_#&])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6})(?![\p{L}\p{M}\p{N}_#])/gu;
const HEX_WHOLE = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;

/** يقرأ نصًا يبدأ بـ" عند i: { end, closed, parts } وparts مقاطع المحتوى خارج {…} (الإقحام كود، ما منقرأه) */
function readString(line, i) {
  const parts = [];
  let start = i + 1, k = i + 1, closed = false;
  while (k < line.length) {
    const c = line[k];
    if (c === '\\') { k += 2; continue; }
    if (c === '"') { closed = true; break; }
    if (c === '{') {
      if (k > start) parts.push([start, k]);
      let depth = 1;
      for (k++; k < line.length && depth; k++) {
        if (line[k] === '{') depth++;
        else if (line[k] === '}') depth--;
        else if (line[k] === '"') { const s = readString(line, k); k = s.end - 1; }
      }
      start = k;
      continue;
    }
    k++;
  }
  const stop = Math.min(k, line.length);
  if (stop > start) parts.push([start, stop]);
  return { end: closed ? stop + 1 : line.length, closed, parts };
}

/** كلمات السطر ونصوصه ورموزه، بلا التعليق */
export function lex(line) {
  const out = [];
  for (let i = 0; i < line.length;) {
    const c = line[i];
    if (c === '#' || (c === '-' && line[i + 1] === '-')) break;
    if (/[\s\u200E\u200F\u061C\uFEFF]/.test(c)) { i++; continue; }
    if (c === '"') {
      const s = readString(line, i);
      out.push({ t: 'str', from: i, to: s.end, closed: s.closed, parts: s.parts });
      i = s.end; continue;
    }
    WORD_RE.lastIndex = i;
    const m = WORD_RE.exec(line);
    if (m) {
      const s = m[0];
      out.push({ t: NUM_RE.test(s) ? 'num' : 'word', s, n: norm(s), from: i, to: i + s.length });
      i += s.length; continue;
    }
    out.push({ t: 'punct', s: c, from: i, to: i + 1 });
    i++;
  }
  return out;
}

// ───── حقائق الملف: هل بيستخدم «لوحة»، وأي أسماء عرّفها المستخدم ووين ─────
/** { pack, shadowed(word, lineNumber) }. lines: أسطر الملف (مصفوفة أو أي iterable) */
export function fileFacts(lines) {
  const all = Array.isArray(lines) ? lines : [...lines];
  const pack = all.some((l) => {
    if (!PACK_HINT.test(l)) return false;
    const t = lex(l);
    return t.length === 2 && t[0].t === 'word' && USE.has(t[0].n) && t[1].t === 'word' && t[1].n === PACK;
  });
  if (!pack) return { pack: false, shadowed: () => true };
  const interesting = new Set([...NAMED.map(([n]) => loose(n)), loose(CALL), loose(MIX)]);
  const global = new Set(), ranges = new Map(); // اسم → [[من سطر، إلى سطر]]
  // كتل المستوى الأعلى: السطر → [أول، آخر] (الأسطر الفاضية والتعليقات ما بتقطع)
  const blockStart = new Array(all.length), blockEnd = new Map();
  let top = 0;
  all.forEach((l, i) => {
    if (/^[^\s#-]/.test(l) || (l.startsWith('-') && !l.startsWith('--'))) top = i;
    blockStart[i] = top; blockEnd.set(top, i);
  });
  let typeIndent = -1, typeBody = -1;
  all.forEach((line, i) => {
    const toks = lex(line);
    if (!toks.length) return;
    const indent = line.length - line.trimStart().length;
    const w = toks.filter((t) => t.t === 'word');
    const def = (tok, everywhere) => {
      if (!tok || tok.t !== 'word') return;
      const k = loose(tok.s);
      if (!interesting.has(k)) return;
      if (everywhere) { global.add(k); return; }
      const s = blockStart[i];
      if (!ranges.has(k)) ranges.set(k, []);
      ranges.get(k).push([s + 1, blockEnd.get(s) + 1]);
    };
    const k0 = toks[0].t === 'word' ? toks[0].n : '';
    if (typeIndent >= 0 && indent <= typeIndent) typeIndent = typeBody = -1;
    if (typeIndent >= 0) { // جوّا «نوع»: المتغيّرات والحقول (مستوى الإزاحة الأول)
      if (typeBody < 0) typeBody = indent;
      if (indent === typeBody && !DEFINE.has(k0)) { for (const t of w) def(t, true); return; }
    }
    const afterEq = (t) => { const j = toks.indexOf(t); return j > 0 && toks[j - 1].s === '='; };
    if (TYPE.has(k0)) {
      for (const t of toks.slice(1)) def(t, true);
      typeIndent = indent; typeBody = -1;
    } else if (LET.has(k0)) {
      for (const t of toks.slice(1)) { if (t.s === '=') break; if (!AND.has(t.n)) def(t, indent === 0); }
    } else if (DEFINE.has(k0)) {
      def(toks[1], true);
      for (const t of toks.slice(2)) if (!afterEq(t)) def(t, false); // المعاملات (القيمة الافتراضية مش تعريف)
    } else if (FOR.has(k0)) {
      for (const t of toks.slice(1)) { if (IN.has(t.n)) break; def(t, false); }
    } else if (CASE.has(k0)) {
      for (const t of toks.slice(1)) def(t, false);
    } else if (toks[1] && (toks[1].s === '=' || ('+-*/'.includes(toks[1].s || '؟') && toks[2]?.s === '='))) {
      def(toks[0], indent === 0);
    }
    toks.forEach((t, j) => { if (t.t === 'word' && GIVES.has(t.n)) def(toks[j + 1], false); });
  });
  const shadowed = (word, lineNumber) => {
    const k = loose(word);
    return global.has(k) || !!ranges.get(k)?.some(([a, b]) => lineNumber >= a && lineNumber <= b);
  };
  return { pack: true, shadowed };
}

// ───── إيجاد الألوان بسطر ─────
export const toRgb = (hex) => {
  let h = hex.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join('');
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
};
export const toHex = (rgb) => '#' + rgb.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
const toInt = (s) => Number([...s].map((c) => { const d = c.charCodeAt(0); return d >= 0x6f0 ? d - 0x6f0 : d >= 0x660 && d <= 0x669 ? d - 0x660 : c; }).join(''));

/** القوسين الملاصقين للمقطع [from, to)، أو null */
const parensAround = (line, from, to) => (line[from - 1] === '(' && line[to] === ')' ? [from - 1, to + 1] : null);

/**
 * ألوان سطر. كل عنصر: { kind, from, to, at, atLen, hex, ... } (إحداثيات السطر):
 * [from, to) المقطع اللي بيمثّل اللون، وat موضع المربع الصغير (بيتعلّق على حرف واحد).
 */
export function findInLine(line, lineNumber, facts) {
  const toks = lex(line), out = [];
  const usable = (w) => facts.pack && !facts.shadowed(w, lineNumber);
  const mark = (item) => {
    const first = /^.[\p{M}]*/u.exec(line.slice(item.at));
    out.push({ ...item, atLen: first ? first[0].length : 1 });
  };
  /** «له لون "..."» أو «و لون» بعد «له»: اسم حقل، مش نداء */
  const fieldPlace = (j) => {
    const p = toks[j - 1];
    return !!p && p.t === 'word' && (HAS.has(p.n) || (AND.has(p.n) && toks.slice(0, j - 1).some((t) => t.t === 'word' && HAS.has(t.n))));
  };
  const used = new Set();
  toks.forEach((t, j) => {
    if (t.t === 'str') {
      if (used.has(j)) return;
      const whole = t.closed && t.parts.length === 1 && HEX_WHOLE.test(line.slice(...t.parts[0]));
      if (whole) {
        const [a, b] = t.parts[0], text = line.slice(a, b);
        mark({ kind: 'hex', from: a, to: b, at: a, hex: text.slice(0, 7).length === 4 ? toHex(toRgb(text)) : text.slice(0, 7).toLowerCase(), text });
        return;
      }
      for (const [a, b] of t.parts) {
        HEX_IN.lastIndex = 0;
        for (const m of line.slice(a, b).matchAll(HEX_IN)) {
          const from = a + m.index;
          mark({ kind: 'hex', from, to: from + m[0].length, at: from, hex: m[0].slice(0, 7).toLowerCase(), text: m[0] });
        }
      }
      return;
    }
    if (t.t !== 'word' || !facts.pack) return;
    const prev = toks[j - 1];
    if (line[t.from - 1] === '.' || line[t.to] === '.') return;
    const prevIsDef = !!prev && prev.t === 'word' && (DEFINE.has(prev.n) || LET.has(prev.n) || TYPE.has(prev.n) || FOR.has(prev.n));
    if (t.n === CALL) {
      const s = toks[j + 1];
      if (!s || s.t !== 'str' || !s.closed || s.parts.length !== 1 || prevIsDef || fieldPlace(j) || !usable(CALL)) return;
      const [a, b] = s.parts[0], text = line.slice(a, b);
      if (!HEX_WHOLE.test(text) || a !== s.from + 1 || b !== s.to - 1) return;
      used.add(j + 1);
      mark({ kind: 'call', from: t.from, to: s.to, at: a, hex: toHex(toRgb(text)), text, hexFrom: a, hexTo: b, parens: parensAround(line, t.from, s.to) });
      return;
    }
    if (t.n === MIX) {
      const [r, w, g, o, bl, next] = toks.slice(j + 1, j + 7);
      if (prevIsDef || fieldPlace(j) || !usable(MIX)) return;
      if (r?.t !== 'num' || !(w && WITH.has(w.n)) || g?.t !== 'num' || !(o && ON.has(o.n)) || bl?.t !== 'num') return;
      // «… على 3 + 4» أو «3.5»: القيمة مش الرقم اللي شايفينه
      if (next && !(next.t === 'word' && AFTER_MIX.has(next.n)) && !(next.t === 'punct' && ')]،,؛;:'.includes(next.s))) return;
      const nums = [r, g, bl].map((x) => toInt(x.s));
      if (nums.some((v) => v > 255)) return;
      mark({ kind: 'mix', from: t.from, to: bl.to, at: t.from, hex: toHex(nums), nums: [r, g, bl].map((x) => [x.from, x.to]), parens: parensAround(line, t.from, bl.to) });
      return;
    }
    const c = colourWord(t.s);
    if (!c || !usable(c.name)) return;
    if (prev && prev.t === 'word' && NOT_A_VALUE_AFTER.has(prev.n)) return;
    if (toks[j + 1]?.s === '=') return;
    mark({ kind: 'name', from: t.from, to: t.to, at: t.from, hex: hexOfName(norm(c.name)), name: c.name, al: c.al });
  });
  return out.sort((a, b) => a.from - b.from);
}

// ───── إعادة الكتابة ─────
const sameCase = (hex, like) => (/[A-F]/.test(like) && !/[a-f]/.test(like) ? hex.toUpperCase() : hex);
const digitsLike = (n, like) => {
  const c = like.charCodeAt(0), base = c >= 0x6f0 ? 0x6f0 : c >= 0x660 && c <= 0x669 ? 0x660 : 0;
  return base ? [...String(n)].map((d) => String.fromCharCode(base + +d)).join('') : String(n);
};
/** المقطع اللي بينشال لما صيغة نداء بتصير اسم: ومعه قوسيه إذا قبلهم فراغ أو أول السطر */
const wholeSpan = (line, item) => {
  const p = item.parens;
  return p && (p[0] === 0 || /[\s=،]/.test(line[p[0] - 1])) ? p : [item.from, item.to];
};
/** هل المقطع هو كل التعبير (بعد «=» أو «اطبع»/«أرجع» ولآخر السطر)؟ وقتها النداء ما بده قوسين */
function standsAlone(line, from, to) {
  const before = line.slice(0, from).trim(), after = line.slice(to).trim();
  if (after && !/^(--|#)/.test(after)) return false;
  return /(^|[^=<>!])=$/.test(before) || SAYRET.has(norm(before));
}

/**
 * التغيير اللي بيكتب اللون المختار مكان `item`: { from, to, insert } بإحداثيات السطر، أو null إذا ما في صيغة صحيحة.
 * choice: { name: 'ذهبي' } من الألوان المسمّاة، أو { rgb: [r, g, b] } لون مخصّص.
 */
export function rewrite(line, lineNumber, facts, item, choice) {
  const rgb = choice.name ? toRgb(hexOfName(norm(choice.name))) : choice.rgb;
  const hex = toHex(rgb);
  const nameOk = choice.name && facts.pack && !facts.shadowed(choice.name, lineNumber);
  const mixText = () => `${MIX} ${rgb[0]} مع ${rgb[1]} على ${rgb[2]}`;
  const writeHex = (from, to, old) => ({ from, to, insert: sameCase(hex, old) + (old.length === 9 ? old.slice(7) : '') });
  if (item.kind === 'hex') return writeHex(item.from, item.to, item.text); // نص عادي: بيضل hex حتى لو اختار اسمًا
  if (item.kind === 'call') {
    if (nameOk) { const [from, to] = wholeSpan(line, item); return { from, to, insert: choice.name }; }
    return writeHex(item.hexFrom, item.hexTo, item.text);
  }
  if (item.kind === 'mix') {
    if (nameOk) { const [from, to] = wholeSpan(line, item); return { from, to, insert: choice.name }; }
    let insert = '', at = item.from;
    item.nums.forEach(([a, b], i) => { insert += line.slice(at, a) + digitsLike(rgb[i], line.slice(a, b)); at = b; });
    return { from: item.from, to: item.to, insert };
  }
  // اسم
  if (nameOk) {
    const old = line.slice(item.from, item.to);
    if (choice.name === item.name) return { from: item.from, to: item.to, insert: old };
    return { from: item.from, to: item.to, insert: (item.al ? 'ال' : '') + choice.name };
  }
  const form = !facts.shadowed(CALL, lineNumber) ? `${CALL} "${hex}"` : !facts.shadowed(MIX, lineNumber) ? mixText() : null;
  if (!form) return null;
  const bare = parensAround(line, item.from, item.to) || standsAlone(line, item.from, item.to);
  return { from: item.from, to: item.to, insert: bare ? form : `(${form})` };
}
