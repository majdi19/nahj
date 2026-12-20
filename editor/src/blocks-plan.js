// «الأقسام الملوّنة»: تقسيم البرنامج لأقسام على المستوى الأعلى وتلوينها حسب شغلها. دوال نقية (بلا DOM وبلا CodeMirror).
// القسم: دالة («عرّف»/«عدّل»)، أو نوع («نوع»، والأنواع المتلاصقة قسم واحد)، أو مجموعة أوامر متتالية. التعليق اللي فوق القسم مباشرة منه.
// الصنف حسب المعنى، بالأولوية: input (فيه «اسأل») ثم draw (نص أمر رسم «@…»، أو دالة بتنادي دالة رسم) ثم data (نوع، أو قوائم
// وقواميس بكثرة) ثم calc. الكلمات كلها من lang0/كلمات.txt (generated-words.js) ومعها تحليل السطر تبع التلوين (lang-mode.js).
import { SPELLINGS } from './generated-words.js';

export const KINDS = { calc: 'حساب', draw: 'رسم', input: 'إدخال', data: 'بيانات' };
/** أقل برنامج بنلوّنه: قسمين، وهالعدد من الأسطر غير الفاضية. أصغر من هيك الألوان زحمة بلا فايدة */
export const MIN_BLOCKS = 2, MIN_LINES = 8;

/** key: توحيد الاسم (lang-mode.nameKey). drawNames: أسماء أوامر الرسم (game.js) */
export function createPlanner({ key, drawNames }) {
  const set = (...ids) => new Set(ids.flatMap((id) => SPELLINGS(id)).map(key));
  const DEFINE = set('kw.define', 'kw.modify'), TYPE = set('kw.type'), CONTINUES = set('kw.else', 'kw.case');
  const INPUT = set('fn.ask', 'fn.ask_number');
  const DATA = set('kw.list', 'kw.dict', 'type.list', 'type.dict', 'fn.append', 'fn.remove', 'fn.put', 'fn.sort');
  // أمر رسم: دالة من «لوحة» بأول السطر، أو الصيغة القديمة «"@…"»
  const DRAW = new RegExp(`^\\s*(?:امسح_اللوحة|قلم|سماكة|دائرة|خط|مستطيل|كلام)\\s+(?!له |لها |=)|"@(?:${drawNames.join('|')})(?![\\p{L}\\p{N}_])`, 'u');
  const cache = new WeakMap(); // تحليل السطر (toks) كائن جديد لكل سطر متغيّر، فمعلومات السطر بتنحسب مرة

  function info(text, toks) {
    let v = cache.get(toks);
    if (v) return v;
    const trimmed = text.trimStart();
    v = { blank: !trimmed, indent: text.length - trimmed.length, comment: trimmed.startsWith('--') || trimmed.startsWith('#'), type: 'code', input: [], data: [], draw: false, words: [] };
    if (!v.blank && !v.comment) {
      v.words = toks.map((t) => key(t.w));
      const first = v.words[0];
      if (DEFINE.has(first)) v.type = 'fn';
      else if (TYPE.has(first)) v.type = 'type';
      v.cont = /^[)\]}]/.test(trimmed) || (CONTINUES.has(first) && trimmed.startsWith(toks[0].w));
      for (const k of v.words) { if (INPUT.has(k)) v.input.push(k); if (DATA.has(k)) v.data.push(k); }
      v.draw = DRAW.test(text);
    }
    cache.set(toks, v);
    return v;
  }

  const title = (text) => text.replace(/^[\s\-#=*·—]+/, '').replace(/[\s\-#=*·—.:،]+$/, '');
  // اسم قصير بحد كلمة كاملة (ما بنقصّ كلمة من نصها): الباقي بيصير «…»
  const short = (text, n = 28) => {
    if (text.length <= n) return text;
    const cut = text.slice(0, n + 1), sp = cut.lastIndexOf(' ');
    return (sp >= n * 0.5 ? cut.slice(0, sp) : text.slice(0, n - 1)).replace(/[\s،,:؛\-]+$/, '') + '…';
  };
  // سطر أمر بلا تعليق فوقه: اسم يدل على شغله («ليكن علامات = قائمة …» بتصير «ليكن علامات»)
  const headline = (text) => title(text.split(/\s=\s/)[0].replace(/["«»]/g, ''));

  /**
   * texts: أسطر الملف. lines: تحليل كل سطر (analyzeLine) بنفس الترتيب. defs: أسماء الملف المعرّفة.
   * بيرجّع { blocks: [{ start, head, end, kind, type, name }] (أرقام أسطر من 1)، active }
   */
  function plan(texts, lines, defs) {
    const blocks = [];
    let cur = null, pending = 0, blankBefore = false, blank = false, nonBlank = 0;
    for (let i = 0; i < lines.length; i++) {
      const x = info(texts[i], lines[i]), n = i + 1;
      if (x.blank) { blank = true; continue; }
      nonBlank++;
      const inside = x.indent > 0 || x.cont;
      if (!inside && x.comment) { // تعليق على المستوى الأعلى: بنستنّى نشوف لأي قسم
        if (!pending) { pending = n; blankBefore = blank; }
        blank = false;
        continue;
      }
      if (inside) {
        if (!cur) cur = push(blocks, 'code', pending || n, pending || n);
        add(cur, x, i);
        pending = 0; blank = false;
        continue;
      }
      // سطر أمر على المستوى الأعلى
      const join = cur && ((x.type === 'code' && cur.type === 'code' && !(pending && blankBefore))
        || (x.type === 'type' && cur.type === 'type' && !pending && !blank));
      if (!join) {
        const start = pending || n;
        cur = push(blocks, x.type, start, x.type === 'code' ? start : n);
        if (x.type !== 'code') { cur.names.push(lines[i][1]?.w ?? lines[i][0].w); cur.key = x.words[1]; }
      } else if (x.type === 'type') cur.names.push(lines[i][1]?.w ?? lines[i][0].w);
      add(cur, x, i);
      pending = 0; blank = false;
    }
    // تعليقات بآخر الملف: تابعة للقسم الأخير
    if (pending && cur) { let n = lines.length; while (n > cur.end && info(texts[n - 1], lines[n - 1]).blank) n--; cur.end = n; }

    const drawFns = new Set();
    for (const b of blocks) {
      const typed = (list) => list.some((k) => !defs.has(k)); // متغير اسمه زي كلمة اللغة مش «سؤال»
      b.kind = typed(b.input) ? 'input' : b.draw ? 'draw' : b.type === 'type' || (typed(b.data) && b.data.length * 5 >= b.code) ? 'data' : 'calc';
      if (b.kind === 'draw' && b.type === 'fn') drawFns.add(b.key);
    }
    // دالة حساب بتنادي دالة رسم هي كمان رسم (مثل «اعرض» اللي بتجمّع الرسمات)
    for (let moved = drawFns.size > 0; moved;) {
      moved = false;
      for (const b of blocks) {
        if (b.type !== 'fn' || b.kind !== 'calc' || !b.words.some((w) => w !== b.key && drawFns.has(w))) continue;
        b.kind = 'draw'; drawFns.add(b.key); moved = true;
      }
    }
    const plain = blocks.filter((b) => b.type === 'code').length;
    for (const b of blocks) {
      if (b.type === 'fn') b.name = b.names[0];
      else if (b.type === 'type') b.name = b.names[0] + (b.names.length > 1 ? ` و${b.names.length - 1} أخرى` : '');
      else {
        const first = texts[b.start - 1].trim();
        const named = info(texts[b.start - 1], lines[b.start - 1]).comment ? title(first) : '';
        b.name = short(named || (plain === 1 ? 'البرنامج' : headline(texts.slice(b.start - 1, b.end).find((t, j) => !info(t, lines[b.start - 1 + j]).comment && t.trim())?.trim() || first)));
      }
    }
    return {
      blocks: blocks.map(({ start, head, end, kind, type, name }) => ({ start, head, end, kind, type, name })),
      active: blocks.length >= MIN_BLOCKS && nonBlank >= MIN_LINES,
    };
  }
  function push(blocks, type, start, head) {
    const b = { type, start, head, end: head, names: [], key: '', input: [], data: [], draw: false, code: 0, words: [] };
    blocks.push(b);
    return b;
  }
  function add(b, x, i) {
    b.end = i + 1;
    if (x.comment) return;
    b.code++;
    if (x.input.length) b.input.push(...x.input);
    if (x.data.length) b.data.push(...x.data);
    if (x.draw) b.draw = true;
    if (b.type === 'fn') for (const w of x.words) b.words.push(w);
  }
  return plan;
}
