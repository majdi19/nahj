// المنقّح خطوة خطوة (قرارات/المنقّح.md): «سجّل ثم قلّب». دوال نقية (بلا DOM وبلا CodeMirror)، والمحلّل المختصر وقائمة السماح
// تبعت live-values-plan.js. نص المستخدم ما بينلمس: بنعمل نسخة فيها قبل كل سطر أمر أسطر طباعة (رقم الخطوة، وقيمة كل متغيّر).
//   plan(src, { elif }) → { run: false, why, word } | { run: true, src, marks, lineMap, fnAt, elifs }
//                 marks[i] = { line (0 = خلص البرنامج), end (آخر سطر للأمر), fn, vars: [{ name, kind }], … }   kind: 0 محلي، 1 معطى، 2 من برّا
//                 lineMap[k] = سطر المستخدم لسطر النسخة k، أو 0 إذا السطر من إضافتنا
//   trace(load, src) → { skip, word } | { fail } | { steps: [{ line, end, fn, vars: [[name, text, kind, read?]], out, stale? }], out, cut, error }
//
// «وإلا إذا»: ما في مكان نحط قبلها سطر، فبالنسخة بس بتصير «وإلا» وتحتها «إذا» مزاحة (وباقي السلسلة بينزاح معها). نفس المعنى.
// دالة «عدّل»: المحرّك بياخد نسخة وبيرجّعها لما تخلص، فقراءة متغيّر المنادي من جوّا بتعطي القديم. إذا عرفنا أكيد مين المتغيّر
// المنبعت (سطر النداء، والقيمة وقت الدخول نفسها)، بنعرض قيمته من المعطى (kind 3، و read = اللي بيقراه البرنامج).
//
// شو بينطبع بكل خطوة (مقاس على المحرّك، debug-test.mjs):
//  - متغيرات كتلة السطر وما فوقها اللي تعريفها قبله بالنص (المحرّك ما بيطلّع اسم من كتلته).
//  - جوّا دالة: معطياتها ومحلياتها، وبعدين اللي برّا بشرط إنه معرّف أكيد وقت أي نداء: الدوال بتنرفع لأول الكتلة، فممكن
//    تنادى قبل تعريف المتغيّر. متغيّر أعلى مستوى بينطبع إذا سطر تعريفه قبل أول سطر ممكن تنادى منه الدالة. والدالة المتداخلة
//    بتاخد نسخة من محليات اللي حواليها وقت سطر تعريفها: بتنطبع بس إذا ولا ذكر للدالة قبل تعريفها.
import { MARK, SAY, DECREASES, LOOPWORD, PIPE, isId, isKw, lines, defined, refusal, forms, names } from './live-values-plan.js';
import { SPELLINGS } from './generated-words.js';

export const LIMITS = { steps: 2000, bytes: 4 * 1024 * 1024, ms: 2000 };
const KEEP = 400; // محارف من كل قيمة

const AND = SPELLINGS('kw.and')[0], ELSE = SPELLINGS('kw.else')[0];
const STEP_IN = '    ';
const CLAUSE = new Set([...names('ctx.requires', 'ctx.ensures'), ...DECREASES]);
const PREPS = new Set(['in', 'from', 'to', 'down', 'with', 'on', 'at', 'about']);
const STMT_HEADS = new Set(['if', 'else', 'while', 'for', 'repeat', 'define', 'modify']);

const isFn = (t) => isKw(t, 'define') || isKw(t, 'modify');
const isPipe = (l) => !!l.toks.length && isId(l.toks[0]) && PIPE.has(l.toks[0].f);
/** شرط تحقق أول جسم الدالة أو الحلقة: ما بينحط قبله إشي */
const isClause = (a, b) => (isKw(a, 'const') && isId(b) && LOOPWORD.has(b.f)) || (isId(a) && CLAUSE.has(a.f) && !!b && b.v !== '=');

/** نوع الكتلة تحت سطر العنوان: stmt (أوامر)، match (حالات)، type (دوال النوع)، data (أي إشي تاني: ما بنلمسه) */
function kindOf(head, parent) {
  const t = head[0];
  if (parent === 'type') return isFn(t) ? 'stmt' : 'data';
  if (parent === 'match') return isKw(t, 'case') || isKw(t, 'else') ? 'stmt' : 'data';
  if (parent !== 'stmt') return 'data';
  if (isKw(t, 'match')) return 'match';
  if (isKw(t, 'type')) return 'type';
  return t.t === 'kw' && STMT_HEADS.has(t.k) ? 'stmt' : 'data';
}

/** الأسماء اللي سطر العنوان بيعطيها لكتلته */
function headerNames(toks, self) {
  const out = [];
  const add = (t, kind) => { if (isId(t) && t.v !== '_') out.push({ name: t.v, n: t.n, kind }); };
  if (isKw(toks[0], 'for')) add(toks[1], 0);
  else if (isFn(toks[0])) {
    if (self) out.push(self);
    add(toks[2], 1);
    for (let i = 3; i < toks.length; i++) if (toks[i - 1].t === 'kw' && PREPS.has(toks[i - 1].k)) add(toks[i], 1);
  } else if (isKw(toks[0], 'case') && toks.length === 3 && !isKw(toks[1], 'no')) add(toks[2], 0); // «حالة الشكل س»: س
  return out;
}

export function plan(src, { elif = true } = {}) {
  if (src.includes(MARK)) return { run: false, why: 'unknown', word: 'U+E010' };
  const all = lines(src);
  const flat = [];
  for (const l of all) if (l.toks.length) flat.push(...l.toks, ...l.inner, { t: 'nl' });
  const no = refusal(flat, defined(flat));
  if (no) return { run: false, ...no };

  // ───── البنية: الكتل من الإزاحة، والمتغيرات بترتيب تعريفها ─────
  const block = (width, kind, fn = null, vars = []) => ({ width, kind, fn, vars: new Map(vars.map((v) => [v.n, v])), self: null });
  const stack = [block(0, 'stmt')];
  const items = []; // الأسطر اللي إلها خطوة
  const globals = new Map(); // تعريفات أعلى مستوى: n → { name, n, line }
  const fns = new Map(); // اسم الدالة (مطوي) → { early, firstRef }
  const refs = []; // { f, line, fn }
  const fnAt = {};
  let head = null, fn = null, item = null; // item: الخطوة اللي الأسطر المكمّلة تبعها
  all.forEach((l, i) => {
    const { toks } = l;
    if (!toks.length) return;
    const logical = !l.cont && !isPipe(l);
    // العنوان (إذا السطر فتح كتلة) هو آخر أمر فيه
    const tail = toks.slice(toks.findLastIndex((t) => t.t === 'sep') + 1);
    let nameToken = null;
    if (logical) {
      if (head && l.width > head.l.width) {
        const parent = head.block, h = head.tail, kind = kindOf(h, parent.kind);
        let inner = parent.fn, vars = [];
        if (kind === 'stmt') {
          if (isFn(h[0]) && isId(h[1])) {
            const method = parent.kind === 'type';
            // متداخلة: تعريفها مش بأعلى مستوى (دوال النوع المعرّف بأعلى مستوى مش متداخلة)
            const nested = method ? stack.length > 2 : stack.length > 1;
            inner = { name: h[1].v, key: h[1].f, line: head.i, base: stack.length, nested, inout: null };
            if (!fns.has(inner.key)) fns.set(inner.key, { early: Infinity, firstRef: Infinity, modifies: false });
            // دالة «عدّل»: النفس (دالة النوع) أو أول معطى بلا حرف جر هو اللي بيرجع للمنادي
            const first = method ? parent.self : isId(h[2]) ? { name: h[2].v, n: h[2].n } : null;
            if (isKw(h[0], 'modify') && first) { inner.inout = first; fns.get(inner.key).modifies = true; }
          }
          vars = headerNames(h, parent.kind === 'type' ? parent.self : null);
        }
        const b = block(l.width, kind, inner, vars);
        if (kind === 'type' && isId(h[1])) b.self = { name: SELF + h[1].v, n: SELF + h[1].n, kind: 1 };
        stack.push(b);
      } else while (stack.length > 1 && stack[stack.length - 1].width > l.width) stack.pop();
      const top = stack[stack.length - 1];
      fn = top.fn;
      if (fn) fnAt[i + 1] = fn.name;
      const [a, b] = toks;
      const elseIf = isKw(a, 'else') && isKw(b, 'if');
      const step = top.kind === 'stmt' && (elseIf ? elif : !isKw(a, 'else') && !isKw(a, 'case') && !isFn(a) && !isKw(a, 'type')
        && (!isKw(a, 'use') || toks.some((t) => t.t === 'sep')) && !isClause(a, b));
      if (top.kind !== 'data') item = null;
      else if (item) item.end = i; // قائمة عمودية وأخواتها: لسا نفس الأمر
      if (step) {
        const from = fn ? fn.base : 0;
        const locals = stack.slice(from).flatMap((s) => [...s.vars.values()]);
        const around = fn?.nested ? stack.slice(1, fn.base).flatMap((s) => [...s.vars.values()]) : [];
        item = { i, end: i, indent: l.indent, fn, locals, around, elseIf, toks: [...toks] };
        items.push(item);
      }
      // تعريفات السطر نفسه: بتبان من الخطوة اللي بعده
      toks.forEach((t, k) => {
        const n = toks[k + 1];
        if (!(isKw(t, 'let') || isKw(t, 'const')) || !isId(n) || (isKw(t, 'const') && LOOPWORD.has(n.f))) return;
        top.vars.set(n.n, { name: n.v, n: n.n, kind: 0 });
        if (stack.length === 1 && !globals.has(n.n)) globals.set(n.n, { name: n.v, n: n.n, line: i });
      });
      if (isFn(toks[0])) nameToken = toks[1];
      head = { l, i, block: top, tail };
    } else if (item) { item.end = i; item.toks.push(...toks); } // سطر مكمّل (قوس مفتوح، «ثم»)
    // ذكر اسم دالة (للنداء): جوّا جسمها أو برّا
    const own = logical && isFn(toks[0]) && isId(toks[1]) ? toks[1].f : fn?.key;
    for (const t of [...toks, ...l.inner]) if (isId(t) && t !== nameToken) refs.push({ f: t.f, line: i, fn: own });
  });

  // أبكر سطر ممكن تنادى منه كل دالة: ذكر بأعلى مستوى = سطره، وذكر جوّا دالة = أبكر نداء لهديك الدالة
  const called = refs.flatMap((r) => forms(r.f).filter((k) => fns.has(k)).map((k) => ({ ...r, k })));
  for (const r of called) if (r.fn !== r.k) fns.get(r.k).firstRef = Math.min(fns.get(r.k).firstRef, r.line);
  for (let changed = true; changed;) {
    changed = false;
    for (const r of called) {
      const f = fns.get(r.k), at = r.fn ? fns.get(r.fn)?.early ?? Infinity : r.line;
      if (at < f.early) { f.early = at; changed = true; }
    }
  }

  // ───── نداءات دوال «عدّل»: أي متغيّر انبعت من كل خطوة ─────
  const find = (map, n) => forms(n).map((x) => map.get(x)).find(Boolean);
  const callsOf = (it) => {
    let calls = null;
    const locals = it.fn ? new Map(it.locals.map((v) => [v.n, v])) : null;
    it.toks.forEach((t, k) => {
      const key = isId(t) ? forms(t.f).find((x) => fns.get(x)?.modifies) : null;
      const paren = key && it.toks[k + 1]?.v === '(' ? 1 : 0;
      const a = key && it.toks[k + 1 + paren];
      if (!isId(a)) return;
      let root = null;
      if (!isId(it.toks[k + 2 + paren * 2])) { // اسم بعده اسم = حقل أو نداء: مش المتغيّر نفسه
        // معطى «عدّل» تبع المنادي نفسه (true = نفس متغيّره)، أو متغيّر أعلى مستوى مش محجوب بمحلي
        const mine = it.fn?.inout && forms(a.n).includes(it.fn.inout.n);
        root = mine ? true : (locals && find(locals, a.n)) ? null : find(globals, a.n)?.name ?? null;
      }
      calls ||= {};
      // نداءين بنفس الأمر بمتغيرين مختلفين: ما بنعرف مين فيهم، فولا واحد
      calls[key] = !(key in calls) || calls[key] === root ? root : null;
    });
    return calls;
  };

  // ───── النسخة ─────
  const marks = [], before = new Map();
  const visible = (it) => {
    const seen = new Set(), vars = [];
    const put = (v, kind) => { if (!seen.has(v.n)) { seen.add(v.n); vars.push({ name: v.name, kind }); } };
    for (const v of it.locals) put(v, it.fn ? v.kind : 0);
    if (it.fn) {
      const f = fns.get(it.fn.key);
      if (it.fn.nested && f.firstRef > it.fn.line) for (const v of it.around) put(v, 2);
      for (const g of globals.values()) if (g.line < f.early) put(g, 2);
    }
    return vars;
  };
  const entry = new Map(); // سطر تعريف الدالة → أول خطوة بجسمها
  for (const it of items) {
    before.set(it.i, { indent: it.indent, id: marks.length, elseIf: it.elseIf });
    const f = it.fn;
    if (f && !entry.has(f.line)) entry.set(f.line, it.i + 1);
    marks.push({ line: it.i + 1, end: it.end + 1, fn: f?.name ?? null, vars: visible(it),
      key: f?.key, def: f?.line, entry: f && entry.get(f.line), inout: f?.inout?.name, calls: callsOf(it) });
  }
  // «وإلا إذا»: كل واحدة بتزيح باقي سلسلتها درجة
  const shift = new Array(all.length).fill(0);
  let elifs = 0;
  for (const it of items) {
    if (!it.elseIf) continue;
    elifs++;
    const width = all[it.i].width;
    for (let j = it.i + 1; j < all.length; j++) {
      const l = all[j];
      if (l.toks.length && !l.cont && !isPipe(l) && l.width <= width && !(l.width === width && isKw(l.toks[0], 'else'))) break;
      shift[j]++;
    }
  }
  const out = [], lineMap = [];
  const emit = (indent, id) => {
    out.push(`${indent}${SAY} "${MARK}s${id}"`); lineMap.push(0);
    for (const v of marks[id].vars) { out.push(`${indent}${SAY} "${MARK}v" ${AND} ${v.name} ${AND} "${MARK}e"`); lineMap.push(0); }
  };
  const keep = (text, i) => { out.push(text); lineMap.push(i + 1); };
  all.forEach((l, i) => {
    const m = before.get(i), pad = STEP_IN.repeat(shift[i]);
    if (m?.elseIf) {
      keep(pad + l.indent + ELSE, i);
      emit(pad + l.indent + STEP_IN, m.id);
      keep(pad + l.indent + STEP_IN + l.text.replace(/^\s*\S+\s+/, ''), i);
    } else {
      if (m) emit(pad + m.indent, m.id);
      keep(pad + l.text, i);
    }
  });
  // خطوة أخيرة: خلص البرنامج
  marks.push({ line: 0, end: 0, fn: null, vars: [...globals.values()].map((g) => ({ name: g.name, kind: 0 })) });
  emit('', marks.length - 1);
  return { run: true, src: out.join('\n'), marks, lineMap, fnAt, elifs };
}
/** اسم «النفس» جوّا دالة النوع: أداة التعريف + اسم النوع (متل المحرّك) */
const SELF = 'ال';

// ───── قراءة الناتج ─────
export function readTrace(stdout, marks) {
  const steps = [];
  let plain = '', cur = null, want = [], at = 0;
  while (at < stdout.length) {
    const m = stdout.indexOf(MARK, at);
    if (m < 0) { plain += stdout.slice(at); break; }
    plain += stdout.slice(at, m);
    if (stdout[m + 1] === 's') {
      const nl = stdout.indexOf('\n', m), mk = nl < 0 ? null : marks[+stdout.slice(m + 2, nl)];
      if (!mk) break;
      cur = { line: mk.line, end: mk.end, fn: mk.fn, vars: [], out: plain.length, mark: mk };
      want = mk.vars;
      steps.push(cur);
      at = nl + 1;
    } else {
      const end = stdout.indexOf(' ' + MARK + 'e\n', m + 2);
      if (stdout[m + 1] !== 'v' || !cur || end < 0) break;
      const v = want[cur.vars.length], text = stdout.slice(m + 3, end);
      cur.vars.push([v.name, text.length > KEEP ? text.slice(0, KEEP) + '…' : text, v.kind]);
      at = end + 4;
    }
  }
  if (cur && cur.vars.length < want.length) steps.pop(); // انقطع بنص اللقطة
  live(steps);
  return { steps, out: plain };
}

/** دالة «عدّل»: متغيّر المنادي بيبان بقيمته من المعطى، إذا عرفنا أكيد إنه هو */
function live(steps) {
  const roots = [];
  const value = (s, name) => s.vars.find((v) => v[0] === name)?.[1];
  steps.forEach((s, i) => {
    const { mark } = s;
    if (!mark.inout) return;
    // دخول هالنداء: أقرب خطوة على أول سطر بالجسم، واللي قبلها سطر المنادي
    let k = i;
    while (k >= 0 && !(steps[k].mark.def === mark.def && steps[k].line === mark.entry)) k--;
    const arg = steps[k - 1]?.mark.calls?.[mark.key];
    const root = arg === true ? roots[k - 1] : arg;
    if (!root) return;
    // تأكيد: وقت الدخول المعطى نسخة عن المتغيّر (للنداء المباشر)
    const entered = value(steps[k], root);
    if (arg !== true && entered !== undefined && entered !== value(steps[k], mark.inout)) return;
    roots[i] = root;
    const row = s.vars.find((v) => v[0] === root && v[2] === 2), now = value(s, mark.inout);
    if (row && now !== undefined) { row.push(row[1]); row[1] = now; row[2] = 3; }
  });
  for (const s of steps) delete s.mark;
}

// ───── التشغيل ─────
const firstError = (diags) => (diags || []).find((d) => d.severity !== 'warning');

/** load(onOut) → مفسّر جديد (loadLang0). نفس الدالة بالعامل وبالاختبار. */
export async function trace(load, src, limits = LIMITS, now = () => Date.now()) {
  let sink = null;
  const lang = await load((bytes) => sink?.(bytes));
  if (firstError(lang.check(src).diags)) return { skip: 'errors' };
  let p = plan(src);
  if (!p.run) return { skip: p.why, word: p.word };
  // سلسلة «وإلا إذا» طويلة كتير بتصير تداخل ما بيقبله المحرّك: بنرجع بلا خطواتها
  if (p.elifs && firstError(lang.check(p.src).diags)) p = plan(src, { elif: false });
  // نسختنا ما بتنقرا؟ ما بنعرض سجل (ولا رسالة عن أسطر مش تبعت المستخدم)
  if (firstError(lang.check(p.src).diags)) return { fail: 'plan' };

  const dec = new TextDecoder(), t0 = now();
  let got = '', count = 0, bytes = 0, cut = null;
  sink = (b) => {
    const s = dec.decode(b, { stream: true });
    let n = 0;
    for (let i = s.indexOf(MARK + 's'); i >= 0; i = s.indexOf(MARK + 's', i + 2)) n++;
    if (count + n > limits.steps) cut = 'steps';
    else {
      got += s; count += n; bytes += b.length;
      if (bytes > limits.bytes) cut = 'output'; else if (now() - t0 > limits.ms) cut = 'time';
    }
    if (cut) throw new Error(cut); // بنوقف المحرّك من جوّا: النسخة هاي منه ما بتنستعمل بعدها
  };
  let report = null;
  try { report = lang.run(p.src); } catch { if (!cut) return { fail: 'crash' }; }

  const t = readTrace(got, p.marks), last = t.steps[t.steps.length - 1];
  const d = firstError(report?.diags);
  let error = null;
  if (d) {
    const line = d.line ? p.lineMap[d.line - 1] : last?.line;
    if (!line) return { fail: 'plan' }; // الخطأ بسطر من إضافتنا: السجل مش موثوق
    // أرقام السطور داخل الرسالة («...الكتلة التي في السطر 3») بنسخة التتبّع: ترجع لسطور برنامج المستخدم
    const message = d.message.replace(/السطر (\d+)/g, (m, n) => (p.lineMap[n - 1] ? `السطر ${p.lineMap[n - 1]}` : m));
    error = { line, message };
    // آخر خطوة هي سطر الخطأ. سطر ما إله خطوة هلأ (شرط حلقة بيتكرر): خطوة زيادة بآخر قيم مسجّلة لنفس الدالة
    if (last && line >= last.line && line <= last.end) last.out = t.out.length;
    else {
      const fn = p.fnAt[line] ?? null;
      let prev = null;
      for (const s of t.steps) if (s.fn === fn) prev = s;
      t.steps.push({ line, end: line, fn, vars: prev?.vars ?? [], out: t.out.length, stale: true });
    }
  }
  return { steps: t.steps, out: t.out, cut, error };
}
