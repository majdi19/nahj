// فحص خطوة من «أول خمس خطوات»: بياخد الكود وناتج التشغيل الظاهر، وبيشغّل الكود مخفي بأجوبة أو بأرقام ثانية (`hidden` = engine.runHidden).
// بيرجّع { ok, msg }: صح، أو شو ناقص بالضبط.
import { WORDS } from './generated-lessons.js';
import { W } from './generated-words.js';

const latin = (s) => s.replace(/[٠-٩]/g, (d) => '٠١٢٣٤٥٦٧٨٩'.indexOf(d)).replace(/٫/g, '.');
const lines = (s) => s.replace(/\s+$/, '').split('\n').map((l) => l.trim());
/** للمقارنة: بلا تشكيل ولا تطويل ولا همزة ألف، وفراغ واحد. */
const norm = (s) => s.replace(/[ً-ْٰـ]/g, '').replace(/[أإآ]/g, 'ا').replace(/\s+/g, ' ').trim();
const bare = (s) => norm(s).replace(/^[\s.!،:؟]+|[\s.!،:؟]+$/g, '');
/** الناتج بكلام قصير داخل رسالة. */
const show = (s) => { const one = s.replace(/\s+$/, '').split('\n').join('، '); return one.length > 60 ? one.slice(0, 60) + '…' : one; };
const got = (s) => (s.trim() ? `طبعت «${show(s)}»` : 'لم تطبع شيئًا');
const gotHid = (s) => (s.trim() ? `طبع «${show(s)}»` : 'لم يطبع شيئًا');
/** الكود بلا نصوص ولا تعليقات (بنفس الطول، فالمواقع ما بتتغيّر). */
export const mask = (src) => src.replace(/"(?:\\.|[^"\\\n])*"?|--[^\n]*/g, (m) => ' '.repeat(m.length));
const words = (code) => code.match(/[\p{L}\p{M}_][\p{L}\p{M}\p{N}_]*/gu) || [];
const uses = (code, ...keys) => { const set = new Set(keys.flatMap((k) => WORDS[k])); return words(code).filter((w) => set.has(w)).length; };
const NAMES = new RegExp(`(?:^|\\s)(?:${[...WORDS.Let, ...WORDS.For].join('|')})[ \\t]+([\\p{L}\\p{M}_][\\p{L}\\p{M}\\p{N}_]*)`, 'gu');
// «ليكن» اختيارية: «العمر = 15» بتعرّف كمان
const LET = new RegExp(`^([ \\t]*(?:(?:${WORDS.Let.join('|')})[ \\t]+)?[\\p{L}\\p{M}_][\\p{L}\\p{M}\\p{N}_]*[ \\t]*=[ \\t]*)([0-9٠-٩]+(?:[.٫][0-9٠-٩]+)?)[ \\t]*$`, 'gmu');
/** اسم محفوظ انكتب بين علامتين، فانطبع هو مش قيمته: «شيل العلامتين». */
function quoted(src, out) {
  const al = (w) => w.replace(/^ال(?=..)/, '');
  const names = new Set([...mask(src).matchAll(NAMES)].map((m) => al(m[1])));
  for (const [, t] of src.matchAll(/"([^"\n]*)"/g)) {
    if (!out.includes(t) || t.includes('{')) continue;
    const w = words(t).find((x) => names.has(al(x)));
    if (w) return ` ما بين علامتي الاقتباس يُطبع كما هو: أخرج «${w}» من العلامتين.`;
  }
  return '';
}
/** بالكود كلمة من هدول (مفتاح من WORDS أو الكلمة نفسها)؟ بلا تشكيل ولا همزة. */
const has = (code, list) => { const set = new Set(list.flatMap((k) => WORDS[k] || [k]).map(norm)); return words(code).some((w) => set.has(norm(w))); };
const lastLine = (s) => lines(latin(s)).at(-1) ?? '';
/** مواقع الرقم n المكتوب بالكود (مش بنص ولا تعليق). */
const numsAt = (src, n) => [...mask(src).matchAll(/(?<![\p{L}\p{N}_.٫])[0-9٠-٩]+(?![\p{L}\p{N}_.٫])/gu)].filter((m) => +latin(m[0]) === n).map((m) => ({ at: m.index, len: m[0].length }));
const noSay = (src, out) => (!out.trim() && !uses(mask(src), 'Say', 'ThenSay') ? ` استعمل «${W('kw.say')}» ليطبع.` : '');
const bad = (msg) => ({ ok: false, msg });
const good = (msg) => ({ ok: true, msg });
const OK = good('هكذا تمامًا.');

/** تشغيل مخفي ما نجح: ليش. (null = نجح) */
function hiddenTrouble(r, what) {
  if (r.timedOut) return bad(`${what} لم ينتهِ البرنامج خلال ثانيتين: الأرجح أنّ فيه حلقة لا تنتهي.`);
  if (r.stopped) return { ok: false, aborted: true };
  if (r.truncated) return bad(`${what} طبع كثيرًا ولم يتوقف: الأرجح أنّ فيه حلقة لا تنتهي.`);
  if (r.launchError) return { ...bad('تعذّر الفحص هذه المرة. شغّل مرة أخرى.'), skip: true };
  const e = (r.diags || []).find((d) => d.severity !== 'warning');
  if (e || !r.ok) return bad(`${what} ظهر خطأ${e?.line ? ` في السطر ${e.line}` : ''}${e ? `: ${e.message}` : '.'}`);
  return null;
}

const KINDS = {
  exact(c, src, out) {
    const t = out.replace(/\r?\n$/, '');
    if (t === c.text) return OK;
    const want = `والمطلوب «${c.text}»`;
    if (t.trim().includes('\n')) {
      if (norm(t) === norm(c.text)) return bad(`المطلوب «${c.text}» في سطر واحد، وقد طبعتها في أكثر من سطر.`);
      return bad(`${got(t)}، ${want} وحدها في سطر واحد.`);
    }
    if (t.replace(/\s/g, '') === c.text.replace(/\s/g, '')) return bad(`اقتربت! هناك مسافة زائدة أو ناقصة. ${got(t)}، ${want}.`);
    if (bare(t) === bare(c.text)) return bad(`اقتربت! ${got(t)}، ${want} حرفًا بحرف.`);
    return bad(`${got(t)}، ${want}.${noSay(src, t)}`);
  },

  async 'let-plus'(c, src, out, hidden) {
    const code = mask(src);
    const lits = [...code.matchAll(LET)].map((m) => ({ at: m.index + m[1].length, len: m[2].length, n: +latin(m[2]) }));
    if (!lits.length) return bad(`احفظ عمرك أولًا بـ«${W('kw.let')}»، بسطر مثل ${W('kw.let')} العمر = 15 (الرقم بلا علامتي ").`);
    const ls = lines(out), val = ls.length === 1 && /^-?\d+(\.\d+)?$/.test(latin(ls[0])) ? +latin(ls[0]) : null;
    const want = (n) => `«${n + c.add}»`;
    if (val === null) return bad(`${got(out)}، والمطلوب ${want(lits[0].n)} وحده.${noSay(src, out) || quoted(src, out)}`);
    const match = lits.filter((l) => l.n + c.add === val);
    if (!match.length) return bad(`${got(out)}، والمطلوب ${want(lits[0].n)}: ${lits[0].n} الذي حفظته + ${c.add}.`);
    if (!code.includes('+')) return bad('الرقم صحيح، لكنه مكتوب يدويًا. دع البرنامج يحسبه بـ«+».');
    // نفس الكود برقم ثاني محل الرقم المحفوظ: إذا الجواب محسوب فعلًا، بيتغيّر معه
    let first = null;
    for (const l of match) {
      const n2 = l.n + 23;
      const r = await hidden(src.slice(0, l.at) + n2 + src.slice(l.at + l.len));
      const t = hiddenTrouble(r, `جرّبنا العمر ${n2}:`);
      if (t?.aborted) return t;
      if (!t && latin(r.out).trim() === String(n2 + c.add)) return good(`${l.n} + ${c.add} = ${val}، وقد حسبها البرنامج نفسه.`);
      first ??= t || bad(`جرّبنا العمر ${n2}: ${gotHid(r.out)}، والمطلوب ${want(n2)}. اجمع الاسم نفسه مع ${c.add}، لا رقمًا مكتوبًا.`);
    }
    return first;
  },

  async greet(c, src, out, hidden) {
    for (const a of c.answers) {
      const r = await hidden(src, [a]), t = hiddenTrouble(r, `عندما أجبنا «${a}»،`);
      if (t) return t;
      if (!r.asks) return bad(`لم يسأل البرنامج. استعمل «${W('fn.ask')}» ليسأل عن الاسم.`);
      const said = norm(r.after);
      if (!said.includes(norm(a))) return bad(`عندما أجبنا «${a}» ${gotHid(r.after)}، ويجب أن يطبع «${a}» (الاسم المُدخل).${noSay(src, r.after) || quoted(src, r.after)}`);
      if (!words(said).includes(norm(c.word))) return bad(`عندما أجبنا «${a}» ${gotHid(r.after)}. ينقص «${c.word}» مع الاسم بعد الجواب.`);
    }
    return good(`جرّبناه أيضًا باسم «${c.answers.at(-1)}» فكان صحيحًا.`);
  },

  async branch(c, src, out, hidden) {
    const what = c.what || 'العلامة';
    for (const [a, want] of c.cases) {
      const r = await hidden(src, [a]), t = hiddenTrouble(r, `جرّبنا ${what} ${a}:`);
      if (t) return t;
      if (!r.asks) return bad(`لم يسأل البرنامج. استعمل «${W('fn.ask')}» ليسأل عن ${what}.`);
      if (bare(r.after) !== bare(want)) return bad(`جرّبنا ${what} ${a}: ${gotHid(r.after)}، والمطلوب «${want}».`);
    }
    return good(`جرّبنا ${c.cases.slice(0, 3).map(([a]) => a).join(' و')} وكلها صحيحة.`);
  },

  loop(c, src, out) {
    const code = mask(src), want = Array.from({ length: c.to }, (_, i) => String(i + 1)), ls = lines(latin(out));
    if (ls.join('\n') !== want.join('\n')) {
      const nums = latin(out).match(/\d+/g) || [];
      if (nums.join() === want.join() && ls.length === 1) return bad('الأرقام صحيحة، لكن يجب أن يكون كل رقم في سطر وحده.');
      const miss = want.filter((w) => !ls.includes(w));
      if (miss.length && miss.length < want.length && ls.every((l) => want.includes(l))) return bad(`ينقص «${miss.join('، ')}». ${got(out)}.`);
      if (!miss.length && ls.length > want.length) return bad(`هناك زيادة: ${got(out)}، والمطلوب من 1 إلى ${c.to} فقط.`);
      return bad(`${got(out)}، والمطلوب «${want.join('، ')}» كل رقم في سطر.${noSay(src, out) || quoted(src, out)}`);
    }
    if (!uses(code, 'For', 'While', 'Repeat')) return bad(`الناتج صحيح، لكنه مكتوب رقمًا رقمًا. استعمل «${W('kw.for')}» لتكتبه مرة واحدة.`);
    if (uses(code, 'Say', 'ThenSay') >= c.to) return bad(`الناتج صحيح، لكن هناك «${W('kw.say')}» لكل رقم. دع «${W('kw.for')}» تكرّر «${W('kw.say')}» واحدة.`);
    return OK;
  },

  /** دالة اسمها c.name: الناتج الظاهر c.out، وبعدين بنناديها مخفي بقيم ثانية (c.cases). */
  async function(c, src, out, hidden) {
    const al = (w) => norm(w).replace(/^ال(?=..)/, '');
    const def = new RegExp(`(?:^|\\s)(?:${WORDS.Define.map(norm).join('|')})\\s+(\\S+)`, 'gu');
    if (![...norm(mask(src)).matchAll(def)].some((m) => al(m[1]) === al(c.name))) return bad(`سمِّ الدالة «${c.name}» كما طُلب، بعد «${W('kw.define')}».`);
    if (latin(out).replace(/\s+$/, '') !== c.out) return bad(`${got(out)}، والمطلوب «${c.out}».${noSay(src, out)}`);
    for (const [arg, want] of c.cases) {
      const r = await hidden(`${src.replace(/\s+$/, '')}\n${W('kw.say')} ${c.name} (${arg})\n`), ls = lines(latin(r.out));
      if (r.stopped) return { ok: false, aborted: true };
      if (ls.at(-1) === want && !hiddenTrouble(r, '')) continue;
      if (ls.includes(want)) return bad(`الدالة تطبع الجواب بدل أن تُرجعه: استعمل «${W('kw.return')}» بداخلها.`);
      const t = hiddenTrouble(r, `جرّبنا «${c.name} ${arg}»:`);
      if (t) return t;
      return bad(`جرّبنا «${c.name} ${arg}»: ظهر «${ls.at(-1) ?? ''}»، والمطلوب «${want}».`);
    }
    return good(`جرّبنا أيضًا ${c.cases.map(([a]) => `«${c.name} ${a}»`).join(' و')} وكانت صحيحة.`);
  },

  /** دالة بوعد: تعريف واحد للدالة c.name، وبرأسه (قبل أي أمر) سطر ببدا بـc.head (ومن c.lines إذا انكتبت، وإلا أي شرط)،
   * والناتج c.out، ونداءات صح (c.cases)، ونداءات لازم يرفضها الشرط (c.refuse). الكلمات من ملف الدرس. */
  async promise(c, src, out, hidden) {
    const al = (w) => norm(w).replace(/^ال(?=..)/, '');
    const define = new Set(WORDS.Define.map(norm));
    const rows = mask(src).split('\n').map((l) => norm(latin(l)));
    const defs = rows.flatMap((l, k) => { const [first, name] = l.split(' '); return define.has(first) && name && al(name) === al(c.name) ? [k] : []; });
    if (!defs.length) return bad(`سمِّ الدالة «${c.name}» كما طُلب، بعد «${W('kw.define')}».`);
    if (defs.length > 1) return bad(`للدالة «${c.name}» تعريفان: أبقِ واحدًا فقط.`);
    const head = [];
    for (const l of rows.slice(defs[0] + 1)) {
      if (!l) continue;
      if (!c.heads.some((h) => l.startsWith(norm(h) + ' '))) break;
      head.push(l);
    }
    const mine = head.filter((l) => l.startsWith(norm(c.head) + ' '));
    // السطر مكتوب بس مش بمحله: نقول وين لازم ينكتب
    if (!mine.length && rows.some((l) => l.startsWith(norm(c.head) + ' '))) return bad(`سطر «${c.head}» يجب أن يكون في رأس «${c.name}» نفسها: تحت سطر تعريفها مباشرة، لا في دالة أخرى ولا بعد أوامرها.`);
    if (!mine.length) return bad(`ينقص سطر «${c.head}» تحت سطر «${W('kw.define')}» مباشرة، وقبل باقي أسطر الدالة.`);
    if (c.lines && !mine.some((l) => c.lines.some((x) => norm(x) === l))) return bad(`اكتب الوعد كما طُلب: «${c.lines[0]}».`);
    if (latin(out).replace(/\s+$/, '') !== c.out) return bad(`${got(out)}، والمطلوب «${c.out}».${noSay(src, out)}`);
    const call = (x) => hidden(`${src.replace(/\s+$/, '')}\n${W('kw.say')} ${x}\n`);
    for (const [x, want] of c.cases) {
      const r = await call(x), t = hiddenTrouble(r, `جرّبنا «${x}»:`);
      if (t) return t;
      if (lastLine(r.out) !== want) return bad(`جرّبنا «${x}»: ظهر «${lastLine(r.out)}»، والمطلوب «${want}».`);
    }
    for (const x of c.refuse) {
      const r = await call(x);
      if (r.stopped) return { ok: false, aborted: true };
      if (!(r.diags || []).some((d) => d.code === 'X021')) return bad(`جرّبنا «${x}» فقبلته الدالة. اجعل «${c.line}» يرفض هذا الطلب.`);
    }
    return good(c.refuse.length ? `جرّبنا «${c.refuse[0]}» فرفضته الدالة. هكذا يعمل الوعد.` : 'جرّبنا الحالات الصعبة ولم يُكسر الوعد.');
  },

  /** الناتج c.out، ولما نبدّل رقم مكتوب بالكود (c.swap = [من، إلى، الجواب الجديد]) الجواب بيتغيّر معه: محسوب مش مكتوب. */
  async vary(c, src, out, hidden) {
    if (latin(out).replace(/\s+$/, '') !== c.out) return bad(`${got(out)}، والمطلوب «${c.out}».${noSay(src, out) || quoted(src, out)}`);
    const [from, to, want] = c.swap, hits = numsAt(src, +from);
    if (!hits.length) return bad(c.lost);
    const r = await hidden(hits.reduceRight((s, h) => s.slice(0, h.at) + to + s.slice(h.at + h.len), src));
    const t = hiddenTrouble(r, `جرّبنا ${to} بدل ${from}:`);
    if (t) return t;
    if (lastLine(r.out) === want) return good(`جرّبنا ${to} بدل ${from} فظهر ${want}: البرنامج هو من يحسب.`);
    return bad(`جرّبنا ${to} بدل ${from}: ${gotHid(r.out)}، والمطلوب «${want}». دع البرنامج يحسب الجواب، ولا تكتبه يدويًا.`);
  },

  /** لعبة بتضل تسأل: لكل جولة (أجوبة، تلميحات بالترتيب)، والكلمة c.end بعد آخر جواب. */
  async game(c, src, out, hidden) {
    const hint = new Set(c.words.map(norm));
    for (const [ans, hints] of c.runs) {
      const r = await hidden(src, ans), said = `عندما خمّنّا ${ans.join(' ثم ')}`;
      if (r.stopped) return { ok: false, aborted: true };
      if (!r.asks) return bad(`لم يسأل البرنامج. استعمل «${W('fn.ask')}» ليسأل عن التخمين.`);
      if (r.asks > ans.length) return bad(`${said}، واصل البرنامج السؤال بعد ${ans.at(-1)}: يجب أن يتوقف عند التخمين الصحيح.`);
      if (r.asks < ans.length) return bad(`عندما خمّنّا ${ans[r.asks - 1]} توقف البرنامج مع أن الرقم خاطئ: يجب أن يواصل السؤال حتى يصحّ التخمين.`);
      const t = hiddenTrouble(r, `${said}:`);
      if (t) return t;
      const seen = words(norm(r.out)).filter((w) => hint.has(w));
      if (seen.join() !== hints.map(norm).join()) {
        const need = hints.length ? hints.map((h, i) => `«${h}» بعد ${ans[i]}`).join(' و') : `«${c.end}» فقط`;
        return bad(`${said} ${gotHid(r.out)}، والمطلوب ${need}.`);
      }
      const early = ans.length > 1 && words(norm(r.out.slice(0, r.out.length - r.after.length))).includes(bare(c.end));
      if (early) return bad(`${said} طبع «${c.end}» قبل أن يصحّ التخمين: اطبعها فقط عند ${ans.at(-1)}.`);
      if (!norm(r.after).includes(norm(c.end)) && norm(r.after).includes(bare(c.end))) return bad(`اقتربت! عندما خمّنّا ${ans.at(-1)} ${gotHid(r.after)}، والمطلوب «${c.end}» بالحرف.`);
      if (!norm(r.after).includes(norm(c.end))) return bad(`عندما خمّنّا ${ans.at(-1)} ${gotHid(r.after)}، والمطلوب «${c.end}».`);
    }
    return good(`لعبنا ${c.runs.length} جولات وكلها صحيحة.`);
  },
};

/** r: نتيجة التشغيل الظاهر. */
export async function checkStep(step, src, r, hidden) {
  if (r.stopped) return { ...bad('أوقفت البرنامج قبل أن ينتهي. شغّله مرة أخرى.'), skip: true };
  if (r.launchError) return { ...bad('لم يعمل البرنامج هذه المرة. شغّله مرة أخرى.'), skip: true };
  if (r.timedOut || r.truncated) return bad('لم يتوقف البرنامج من تلقاء نفسه: الأرجح أنّ فيه حلقة لا تنتهي.');
  const e = (r.diags || []).find((d) => d.severity !== 'warning');
  if (e || !r.ok) {
    const fix = Object.entries(step.check.fixes || {}).find(([k]) => e?.message.includes(k));
    return bad((e?.line ? `أصلح السطر ${e.line} ثم جرّب مجددًا.` : 'أصلح الخطأ ثم جرّب مجددًا.') + (fix ? ' ' + fix[1] : ''));
  }
  const need = (step.check.needs || []).find(([keys]) => !has(mask(src), keys));
  if (need) return bad(need[1]);
  return KINDS[step.check.kind](step.check, src, r.stdout || '', hidden);
}
