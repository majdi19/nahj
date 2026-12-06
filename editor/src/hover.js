// بطاقة التلميح (همسة لا نافذة): بطاقة صغيرة بلا أزرار، بسكون المؤشر (الفأرة) على كلمة، أو بسكون مؤشر الكتابة
// على اسم بعد تحريكه بلوحة المفاتيح.
//   السطر 1: الاسم بلون صنفه + نوعه («دالة · السطر 3»، «متغيّر · قائمة نصوص · السطر 1»، «كلمة محجوزة»)
//   السطر 2: التوقيع (سطر التعريف بمعاملاته)
//   السطر 3: جملة واحدة: من تعليق «--- » فوق التعريف، أو من الدليل المدمج
//   (للكلمات المحجوزة: الوصف ثم مثال بسطر واحد بتلوين المحرر)
// المعلومة الدلالية من تحليل الملف نفسه (analyze): لا نخمّن النوع، وما لا نعرفه نحذفه.
// الخطأ: لا بطاقة بالمرور فوق كلمة عليها خطأ (الرسالة تحت السطر أصلًا)؛ بطاقة الخطأ بالنقر على الكلمة فقط.
import { Direction } from '@codemirror/view';
import { analyze, analyzeLine, wordClass, nameKey, KEYS, highlightInto } from './lang-mode.js';
import { GUIDE } from './generated-guide.js';
import { W } from './generated-words.js';
import { SOFT_TITLE, fixNode, kindOf, titleOf } from './diag-view.js';

const SHOW_MS = 400, CARET_MS = 600, TYPING_QUIET_MS = 1000, MEANING_MAX = 140, SIG_MAX = 90;
const NAV_KEYS = new Set(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown']);
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

// كلمات الدليل المحجوزة بمفتاح الاسم الموحَّد
const guideByKey = new Map();
for (const e of GUIDE) if (e.kind === 'كلمة') guideByKey.set(nameKey(e.name), e);
// دوال وأنواع ووحدات مدمجة (بطاقة «جولة المبتدئ»: قطعة بتنشال، انظر قرارات/قطع.md): مفتاح الكلمة الأولى من اسم المدخل
const BUILTIN_KIND = { [W('type.func')]: 'دالة مدمجة', [W('kw.type')]: 'نوع مدمج', 'وحدة': 'وحدة مدمجة' };
const guideBuiltin = new Map();
for (const e of GUIDE) {
  const head = e.name.split(/\s+/)[0];
  if (BUILTIN_KIND[e.kind] && /^[؀-ۿ]/.test(head) && !guideBuiltin.has(nameKey(head))) guideBuiltin.set(nameKey(head), { e, head });
}

export const firstSentence = (t) => { const m = (t || '').match(/^(.+?[.؟!])(\s|$)/); return (m ? m[1] : t || '').trim(); };
const clip = (t, n) => (t.length > n ? t.slice(0, n - 1).trimEnd() + '…' : t);
const strLit = /^"(?:[^"\\]|\\.)*"$/, numLit = /^[0-9٠-٩]+$/, decLit = /^[0-9٠-٩]+[.٫][0-9٠-٩]+$/;
/** نوع قيمة حرفية (نص/عدد/منطقي) أو null */
function litType(t) {
  t = t.trim();
  if (strLit.test(t)) return 'نص';
  if (numLit.test(t)) return 'عدد';
  if (decLit.test(t)) return 'عدد عشري';
  if (t === W('kw.true') || t === W('kw.false')) return 'منطقي';
  return null;
}
/** نوع الطرف الأيمن لـ«ليكن س = ...» إن كان واضحًا من النص، وإلا null (لا نخمّن). */
export function inferType(rhs) {
  rhs = rhs.replace(/\s+(--|#).*$/, '').trim();
  const lit = litType(rhs);
  if (lit) return lit;
  const m = rhs.match(new RegExp(`^${W('kw.list')}(?:\\s+(.*))?$`, 'u'));
  if (m) {
    if (!m[1]) return 'قائمة';
    const items = m[1].split(new RegExp(`\\s+${W('kw.and')}\\s+|\\s*،\\s*`, 'u')).map(litType);
    if (items.length && items.every((x) => x && x === items[0])) {
      return { 'نص': 'قائمة نصوص', 'عدد': 'قائمة أعداد', 'عدد عشري': 'قائمة أعداد عشرية', 'منطقي': 'قائمة قيم منطقية' }[items[0]];
    }
    return 'قائمة';
  }
  if (new RegExp(`^${W('kw.dict')}(\\s|$)`, 'u').test(rhs)) return 'قاموس';
  return null;
}

/** السطر بلا تعليقه (علامة التعليق داخل النص لا تُحسب)، مقصوصًا من الطرفين */
function codeOf(text) {
  const masked = text.replace(/"(?:[^"\\]|\\.)*"?/g, (m) => ' '.repeat(m.length));
  const at = masked.search(/--|#/);
  return (at < 0 ? text : text.slice(0, at)).trim();
}
/** تعليق التوثيق: أسطر «---» المتصلة فوق سطر التعريف مباشرة، وأول جملة منها */
export function docComment(doc, number) {
  if (typeof doc.line !== 'function') return '';
  const out = [];
  for (let n = number - 1; n >= 1; n--) {
    const m = /^\s*---(.*)$/.exec(doc.line(n).text);
    if (!m) break;
    out.unshift(m[1].replace(/^-+/, '').trim());
  }
  return clip(firstSentence(out.filter(Boolean).join(' ')), MEANING_MAX);
}
const DEFAULT_VALUE = new RegExp(`=\\s*(?:${W('kw.no')}\\s+\\S+|${W('kw.list')}\\s+\\S+|${W('kw.dict')}\\s+\\S+|"(?:[^"\\\\]|\\\\.)*"|\\S+)`, 'gu');
/** معاملات سطر «عرّف»/«عدّل» (بلا القيم الافتراضية)، أو null إن لم يكن السطر تعريف دالة */
function paramsOf(text) {
  const toks = analyzeLine(codeOf(text).replace(DEFAULT_VALUE, ' '));
  const head = toks[0] ? nameKey(toks[0].w) : '';
  if (head !== KEYS.define && head !== KEYS.modify) return null;
  return toks.defs.filter((d) => d.role === 'var').map((d) => d.tok.w);
}
/** الدالة المحيطة بالسطر number التي أحد معاملاتها k: { line, name } أو null */
function enclosingParam(doc, number, k) {
  let limit = Infinity;
  for (let n = number; n >= 1; n--) {
    const line = doc.line(n);
    if (!line.text.trim() || /^\s*(--|#)/.test(line.text)) continue;
    const indent = line.text.length - line.text.trimStart().length;
    if (n !== number && indent >= limit) continue;
    limit = indent;
    const params = paramsOf(line.text);
    if (params && params.some((p) => nameKey(p) === k)) return { line, name: analyzeLine(line.text)[1]?.w || '' };
    if (indent === 0) break;
  }
  return null;
}
/** تعريف بلا «ليكن» («العمر = 15»): أول سطر يبدأ بالاسم تتبعه «=» */
function plainBinding(doc, k) {
  if (typeof doc.lines !== 'number') return null;
  for (let n = 1; n <= doc.lines; n++) {
    const m = /^\s*([\p{L}\p{M}_][\p{L}\p{M}\p{N}_]*)\s*=(?!=)/u.exec(doc.line(n).text);
    if (m && nameKey(m[1]) === k) return doc.line(n);
  }
  return null;
}

/** معلومات البطاقة للكلمة tok (من analyze) أو null: { name, tone, kind, sig, desc, example, reserved } */
export function cardFor(doc, tok, an) {
  const w = tok.w, cls = wordClass(w), k = nameKey(w);
  if (cls === 'kw' || cls === 'prt') {
    const g = guideByKey.get(k);
    const ex = g ? (g.example.split('\n').find((l) => l.includes(w)) || '').trim() : '';
    return { name: w, tone: cls === 'kw' ? 'tok-kw' : 'tok-prt', kind: 'كلمة محجوزة', sig: '', desc: g ? firstSentence(g.desc) : '', example: ex, reserved: true };
  }
  if (cls === 'num' || tok.w[0] >= '0' && tok.w[0] <= '9') return null;
  const card = (tone, kind, line, desc) => ({ name: w, tone, kind: `${kind} · السطر ${line.number}`, sig: clip(codeOf(line.text), SIG_MAX), desc, example: '' });
  // معامل الدالة المحيطة يغلب أي اسم آخر مثله في الملف
  if (typeof doc.line === 'function' && tok.from != null) {
    const p = enclosingParam(doc, doc.lineAt(tok.from).number, k);
    if (p) return card('sem-var', 'معامل', p.line, `معامل للدالة «${p.name}».`);
  }
  let inf = an.info.get(k);
  if (!inf) {
    const b = guideBuiltin.get(k);
    if (b) return { name: w, tone: 'sem-lib', kind: BUILTIN_KIND[b.e.kind], sig: clip((b.e.syntax || '').split('\n')[0], SIG_MAX), desc: firstSentence(b.e.desc), example: '' };
    const line = plainBinding(doc, k);
    if (!line) return null;
    const type = inferType(line.text.slice(line.text.indexOf('=') + 1));
    return card('sem-var', type ? `متغيّر · ${type}` : 'متغيّر', line, docComment(doc, line.number));
  }
  const line = doc.lineAt(inf.from);
  const toks = inf.toks || [];
  const k0 = toks[0] ? nameKey(toks[0].w) : '';
  if (inf.role === 'fn') {
    const params = paramsOf(line.text) || [];
    const takes = params.length ? `تأخذ ${params.length === 1 ? params[0] : params.slice(0, -1).join('، ') + ' و' + params[params.length - 1]}.` : 'لا تأخذ معاملات.';
    return card('sem-fn', 'دالة', line, docComment(doc, line.number) || takes);
  }
  if (inf.role === 'type') return card('sem-fn', 'نوع', line, docComment(doc, line.number));
  if (inf.role === 'lib') return card('sem-lib', 'وحدة', line, '');
  if (inf.role === 'field') return card('sem-var', 'حقل', line, '');
  // متغيّر: معامل دالة، أو «ليكن/ثابت» (ونوع قيمته إن كان واضحًا)
  if (k0 === KEYS.define || k0 === KEYS.modify) return card('sem-var', 'معامل', line, `معامل للدالة «${toks[1]?.w || ''}».`);
  let kind = k0 === KEYS.const ? 'ثابت' : 'متغيّر';
  if (k0 === KEYS.let || k0 === KEYS.const) {
    const text = line.text, eq = text.indexOf('=');
    const t = eq >= 0 ? inferType(text.slice(eq + 1)) : null;
    if (t) kind += ` · ${t}`;
    return card('sem-var', kind, line, docComment(doc, line.number));
  }
  return card('sem-var', kind, line, '');
}

export function initHover({ view, getDiags }) {
  let card = null, timer = 0, caretTimer = 0, lastKey = 0, dragging = false, mx = 0, my = 0, shownFor = null;
  const drop = () => { if (card) { card.remove(); card = null; } shownFor = null; };
  const hide = () => { clearTimeout(timer); timer = 0; drop(); };
  const hideAll = () => { clearTimeout(caretTimer); caretTimer = 0; hide(); };

  /** الكلمة عند الموضع pos مع مستطيلها على الشاشة، أو null */
  function infoAt(pos) {
    const doc = view.state.doc, line = doc.lineAt(pos), an = analyze(doc.toString());
    const toks = an.lines[line.number - 1] || [];
    const tok = toks.find((t) => pos >= t.from && pos <= t.to);
    if (!tok) return null;
    const a = view.coordsAtPos(tok.from, 1), b = view.coordsAtPos(tok.to, -1);
    if (!a || !b) return null;
    const left = Math.min(a.left, b.left, a.right, b.right) - 3, right = Math.max(a.left, b.left, a.right, b.right) + 3;
    return { tok, an, doc, line, rect: { left, right, top: Math.min(a.top, b.top), bottom: Math.max(a.bottom, b.bottom) } };
  }
  function tokenAt(clientX, clientY) {
    const pos = view.posAtCoords({ x: clientX, y: clientY }, false);
    if (pos == null) return null;
    // المؤشر لازم يكون فعلًا فوق الكلمة (لا فوق فراغ بعد آخر السطر)
    const c = view.coordsAtPos(pos);
    if (!c || clientY < c.top - 2 || clientY > c.bottom + 2) return null;
    const info = infoAt(pos);
    // التأكد أن المؤشر على الكلمة بصريًا: نقارن بأطرافها
    if (!info || clientX < info.rect.left || clientX > info.rect.right) return null;
    return info;
  }

  function build(info, mode) {
    const { tok, an, doc, line, rect } = info;
    const diags = getDiags ? getDiags() : [];
    const err = diags.find((d) => d.severity !== 'warning' && d.from < tok.to && d.to > tok.from);
    if (err && mode !== 'click') return null;
    if (mode === 'click' && !err) return null;
    const box = el('div', 'hover-card' + (err ? ' hc-err' : '') + (mode === 'caret' ? ' hc-caret' : '')); box.setAttribute('role', 'tooltip');
    if (err) {
      const soft = kindOf(err) === 'soft';
      if (soft) box.className += ' hc-soft';
      const r1 = el('div', 'hc-1'); r1.append(el('span', 'hc-name', soft ? SOFT_TITLE : titleOf(err)), el('span', 'hc-kind', soft ? 'تلميح' : 'خطأ'));
      box.append(r1);
      if (err.hint) box.append(fixNode(err.hint));
      else if (err.help) box.append(el('p', 'hc-2', firstSentence(err.help)));
    } else {
      const c = cardFor(doc, tok, an);
      // مؤشر الكتابة: للأسماء فقط (الكلمات المحجوزة في أول كل سطر تقريبًا)
      if (!c || (mode === 'caret' && c.reserved)) return null;
      const r1 = el('div', 'hc-1');
      r1.append(el('span', 'hc-name ' + c.tone, c.name), el('span', 'hc-kind', c.kind));
      box.append(r1);
      if (c.sig) { const s = el('div', 'hc-3 hc-sig'); highlightInto(s, c.sig); box.append(s); }
      if (c.desc) box.append(el('p', 'hc-2', c.desc));
      if (c.example) { const ex = el('div', 'hc-3'); highlightInto(ex, c.example); box.append(ex); }
    }
    return { box, rect, rtl: view.textDirectionAt(line.from) === Direction.RTL };
  }

  function open(info, mode) {
    const built = build(info, mode);
    if (!built) return;
    drop();
    const { box, rect, rtl } = built;
    document.body.append(box); card = box; shownFor = info.tok.from;
    const w = box.offsetWidth, h = box.offsetHeight, vw = innerWidth, vh = innerHeight;
    let top = rect.bottom + 6;
    if (top + h > vh - 8) top = Math.max(8, rect.top - 6 - h); // لا مكان تحت: فوق الكلمة
    let left = rtl ? rect.right - w : rect.left; // بداية البطاقة عند بداية الكلمة (يمينها بالسطر العربي)
    left = Math.min(Math.max(8, left), vw - w - 8);
    box.style.top = top + 'px'; box.style.left = left + 'px';
    requestAnimationFrame(() => box.classList.add('on'));
  }

  function show(mode) {
    timer = 0;
    if (mode !== 'click' && (dragging || performance.now() - lastKey < TYPING_QUIET_MS)) return;
    const info = tokenAt(mx, my);
    if (info) open(info, mode);
  }
  function showAtCaret(doc) {
    caretTimer = 0;
    const sel = view.state.selection;
    // لا بطاقة إن تغيّر النص، أو غاب التركيز، أو وُجد تحديد، أو كانت قائمة الاقتراحات مفتوحة
    if (view.state.doc !== doc || !view.hasFocus || !sel.main.empty || sel.ranges.length > 1 || document.querySelector('.cm-tooltip-autocomplete')) return;
    const info = infoAt(sel.main.head);
    // الكلمة خارج الجزء الظاهر: لا بطاقة
    const box = view.scrollDOM.getBoundingClientRect();
    if (info && info.rect.bottom > box.top && info.rect.top < box.bottom) open(info, 'caret');
  }

  const arm = () => { clearTimeout(timer); timer = setTimeout(() => show('hover'), SHOW_MS); };
  view.dom.addEventListener('mousemove', (e) => {
    if (dragging || (e.buttons & 1)) { hide(); return; }
    if (Math.abs(e.clientX - mx) < 2 && Math.abs(e.clientY - my) < 2) return; // اهتزاز بسيط ما يعيد العدّ
    mx = e.clientX; my = e.clientY;
    if (card) { // تحرك المؤشر: تختفي البطاقة فورًا (وتتعدّل لو استقر على كلمة جديدة)
      const info = tokenAt(mx, my);
      if (info && info.tok.from === shownFor) return;
      hide();
    }
    arm();
  });
  view.dom.addEventListener('mouseleave', hide);
  let down = null;
  view.dom.addEventListener('mousedown', (e) => { dragging = true; down = { x: e.clientX, y: e.clientY }; hideAll(); });
  document.addEventListener('mouseup', (e) => {
    dragging = false;
    // نقرة (بلا سحب) على كلمة عليها خطأ: بطاقة الخطأ
    if (down && e.button === 0 && Math.abs(e.clientX - down.x) < 4 && Math.abs(e.clientY - down.y) < 4 && view.dom.contains(e.target)) { mx = e.clientX; my = e.clientY; setTimeout(() => show('click'), 0); }
    down = null;
  });
  document.addEventListener('keydown', (e) => {
    lastKey = performance.now(); hideAll();
    // تحريك مؤشر الكتابة داخل المحرر: إن سكن على اسم ظهرت بطاقته (أي مفتاح آخر أو أي تعديل يلغيها)
    if (NAV_KEYS.has(e.key) && !e.shiftKey && !e.altKey && view.contentDOM.contains(e.target)) {
      caretTimer = setTimeout(() => showAtCaret(view.state.doc), CARET_MS);
    }
  }, true);
  view.dom.addEventListener('beforeinput', hideAll, true);
  view.contentDOM.addEventListener('blur', hideAll);
  view.scrollDOM.addEventListener('scroll', hide, { passive: true });
  view.scrollDOM.addEventListener('wheel', hideAll, { passive: true });
  return { hide: hideAll, get visible() { return !!card; } };
}
