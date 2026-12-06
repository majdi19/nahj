// المؤشر بسطور فيها عربي ولاتيني وأرقام ورموز: ٢٠ سطر مرجعي من كود نهج، بكروم headless على dist/ وبضغطات مفاتيح حقيقية.
// تشغيل: node scripts/bidi-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        BIDI_LINES=1,19 بيفحص سطور معيّنة. BIDI_SHOT=ملف.png لقطة للسطور. BIDI_ALL=1 بيطبع كل السقطات مش أول ثلاثة.
//
// «المتوقّع» (الحرف = grapheme cluster ومربّعه من Range على الـDOM؛ المؤشر = .cm-cursor-primary المرسوم؛ السماحية ٢ بكسل):
//  ←/→      كل ضغطة بتحرّك المؤشر باتجاه السهم على الشاشة وبتقطع حرف واحد بالضبط. المشي من طرف السطر لطرفه = عدد الحروف
//           (يعني كل موضع على الشاشة بينزار، بلا علقة ولا قفزة لورا)، وبعدها السهم بينقل للسطر المجاور.
//  الجار     بكل وقفة، المؤشر لاصق بحافة الحرف اللي قبله منطقيًا أو اللي بعده (مش مرسوم بعيد عن مكان التعديل).
//  Home/End End = آخر السطر منطقيًا، والمؤشر لاصق بآخر حرف منطقي. Home = أول حرف بعد المسافات البادئة، وضغطة تانية =
//           العمود 0 (أقصى اليمين). وبعد End، الرقم بعد رقم (واللاتيني بتعليق لاتيني) بيطلع لاصق بمكان المؤشر؛ المسافة
//           والعربي بعد رقم أو لاتيني بيطلعوا بطرف السطر الأيسر (تبدّل الاتجاه)، والمؤشر بيلحقهم.
//  ⌫/Del    ⌫ بتمحي اللي قبل المؤشر منطقيًا (حركة تشكيل لحالها، أو وحدة المسافة البادئة)، وDel الحرف اللي بعده كامل.
//           وإذا الحرفين حوالين المؤشر متجاورين على الشاشة، الممحي لازم يكون لاصق بالمؤشر المرسوم.
//           (على حد اتجاهين ما بيتجاوروا: طبيعة النص المختلط بكل المحررات، بنعدّها وما بنسقّطها.)
//  الأعداد   العدد بسطر عربي صندوق من اليسار لليمين: بعده المؤشر على يمينه. وعلى طرفه الأيسر (قبله) ⌫ بتمحي الخانة اللي على
//           يمين المؤشر وDel اللي على يساره (متل النص العربي). Shift من برّا العدد بيضل بموضع كودميرور (طرف العدد التاني منطقيًا،
//           بنفس نقطة الشاشة). ونقرة على الطرف الأيسر لعدد بآخر السطر = End.
//  النقر     نقرة على نص الحرف اليمين/اليسار بتحط المؤشر على هاي الحافة منه (±2)، وبموضع منطقي قبله أو بعده
//           (أو، على حد اتجاهين، موضع تاني حرفه ملاصق لنفس النقطة). والسحب من أول السطر لآخره بيحدده كله.
//  Shift     تحديد واحد متصل منطقيًا، المرساة ثابتة، ورأسه بيمشي نفس مشي السهم بلا Shift، والمظلّل المرسوم هو بالضبط
//           الحروف المحددة (على الشاشة ممكن يبان قطعتين بحدود الاتجاه، وهاد صح).
//  الكتابة   الحرف (عربي بين عربي، لاتيني بين لاتيني، رقم بين رقمين) بينضاف بالموضع المنطقي، وبينرسم بين الحرفين اللي
//           كان المؤشر بينهم، والمؤشر بيضل لاصق فيه.
import { writeFileSync, readFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const TOL = 2;

const FILE = process.env.BIDI_FILE; // سطور من ملف بدل السطور المرجعية (bidi-nasty-e2e.mjs)
const REF = FILE ? readFileSync(FILE, 'utf8').replace(/\r/g, '').split('\n').filter(Boolean) : [
  'ليكن عمر = 18',
  'ليكن السعر = 125.5 + 7',
  'ليكن المتبقي = (السعر - 7) * 3',
  'ليكن النصف = المتبقي / 2',
  'ليكن الباقي = 17 % 5 + 6 ÷ 2 // 3',
  'ليكن فواكه = قائمة "تفاح" و "موز"',
  'أضف "kiwi (كيوي)" إلى الفواكه',
  'اطبع "Hello, World!"',
  'اطبع "نسخة Nahj 2.0 جاهزة."',
  'اطبع "العدد:" و عدد الفواكه',
  'عرّف مربع س',
  '    أرجع س * س',
  'لكل ع من 1 إلى 10',
  '    إذا ع % 2 يساوي 0',
  '        اطبع "زوجي [" و ع و "]"',
  '    وإلا',
  '        اطبع (مربع (ع - 1)) / 2',
  '-- هاد تعليق عربي فيه English و 123.',
  'ليكن total = 3 -- note (v2)',
  'اطبع total + عمر  # آخر سطر؟',
];
const SRC = REF.join('\n');

// عيوب معروفة: {id, line, kind, re, why}. بتنطبع KNOWN بدل FAIL؛ وإذا ما عادت تطلع بتصير FAIL (لازم تنشال من القائمة).
const KNOWN = [];

let bad = 0, known = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const only = (process.env.BIDI_LINES || '').split(',').filter(Boolean).map(Number);
// بالوضع الافتراضي من اليمين السطر اللي بكوده (برّا النصوص والتعليقات) حرف عربي، أو بلا كود وأول حرف فيه عربي (مرجع مستقل
// عن lang-mode.js)؛ الباقي LTR، وبيفحصه bidi-nasty-e2e.mjs
const rtl = (t) => { const code = t.replace(/"(?:[^"\\]|\\.)*"?|(?:--|#).*$/g, ' '); return /[ء-ي]/.test(code) || (!code.trim() && !/^[^\p{L}]*\p{Script=Latin}/u.test(t)); };
const LINES = only.length ? only : REF.map((_, i) => i + 1).filter((n) => rtl(REF[n - 1]));
const info = { boundaryDel: 0, typed: 0, clicks: 0, stops: 0 };

/** نتيجة فحص (سطر، نوع): قائمة السقطات. المعروفة بتنفرز عنها. */
function report(line, kind, fails) {
  const name = `L${String(line).padStart(2, '0')} ${kind} «${REF[line - 1].trim()}»`;
  const mine = (FILE ? [] : KNOWN).filter((k) => k.line === line && k.kind === kind);
  const rest = fails.filter((f) => !mine.some((k) => k.re.test(f)));
  for (const k of mine) {
    const hit = fails.filter((f) => k.re.test(f));
    if (hit.length) { console.log(`KNOWN ${k.id} ${name}  ${hit.length}x  ${k.why}  [${hit[0]}]`); known++; }
    else check(`${name}: known defect ${k.id} no longer shows (remove it from KNOWN)`, false);
  }
  check(name, rest.length === 0, (process.env.BIDI_ALL ? rest : rest.slice(0, 3)).join(' ; ') + (!process.env.BIDI_ALL && rest.length > 3 ? ` (+${rest.length - 3})` : ''));
}

// ───── داخل الصفحة ─────
const PAGE = `window.__bidi = {
  st: {},
  frame: () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  glyphs(n) {
    const v = window.__editor, line = v.state.doc.line(n), el = v.contentDOM.querySelectorAll('.cm-line')[n - 1];
    const nodes = [], w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    let t = '', x; while ((x = w.nextNode())) { nodes.push([t.length, x]); t += x.data; }
    if (t !== line.text) return { error: 'DOM text differs: ' + JSON.stringify(t) };
    const at = (i, end) => { for (let k = nodes.length - 1; k >= 0; k--) if (end ? nodes[k][0] < i : nodes[k][0] <= i) return [nodes[k][1], i - nodes[k][0]]; return [nodes[0][1], 0]; };
    const g = [], r = document.createRange();
    for (const s of new Intl.Segmenter('ar', { granularity: 'grapheme' }).segment(line.text)) {
      const i = s.index, j = i + s.segment.length;
      r.setStart(...at(i, false)); r.setEnd(...at(j, true));
      const b = r.getBoundingClientRect();
      g.push({ i, j, s: s.segment, l: b.left, r: b.right });
    }
    const box = el.getBoundingClientRect();
    return { from: line.from, to: line.to, text: line.text, g, y: box.top + box.height / 2, top: box.top, bottom: box.bottom };
  },
  async cur() {
    await this.frame();
    const v = window.__editor, s = v.state.selection.main, k = v.dom.querySelector('.cm-cursor-primary'), r = k && k.getBoundingClientRect();
    const line = v.state.doc.lineAt(s.head);
    return { head: s.head, anchor: s.anchor, assoc: s.assoc, n: v.state.selection.ranges.length, line: line.number, col: s.head - line.from,
      x: r ? r.left + 0.6 : null, y: r ? r.top + r.height / 2 : null };
  },
  selRects() { return [...window.__editor.dom.querySelectorAll('.cm-selectionBackground')].map((e) => { const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom }; }); },
  save(k) { this.st[k] = window.__editor.state; },
  async restore(k) { window.__editor.setState(this.st[k]); window.__editor.focus(); await this.frame(); },
  async at(n, col) { const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: v.state.doc.line(n).from + col } }); await this.frame(); },
}; true`;

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 480000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1300, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await sleep(300);
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
  await ev(PAGE);
  await ev(`window.__app.loadText(${JSON.stringify(SRC)}, 'مرجع.nahj', null); window.__editor.focus()`);
  await sleep(900);

  const VK = { ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, Backspace: 8, Delete: 46 };
  const press = async (key, shift = false) => {
    const e = { key, code: key, windowsVirtualKeyCode: VK[key], modifiers: shift ? 8 : 0 };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
  };
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  const click = async (x, y) => {
    await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1 });
    await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  };
  const cur = () => ev('__bidi.cur()');
  const glyphs = async (n) => { const g = await ev(`__bidi.glyphs(${n})`); if (g.error) throw new Error('line ' + n + ': ' + g.error); return g; };
  const doc = () => ev('__editor.state.doc.toString()');

  if (!FILE) check('the reference program is valid Nahj (no diagnostics)', (await ev(`window.__app.engine.check(${JSON.stringify(SRC)}).length`)) === 0,
    await ev(`JSON.stringify(window.__app.engine.check(${JSON.stringify(SRC)}))`));
  if (!FILE) check('no error marks on the reference lines', (await ev(`document.querySelectorAll('#editor .cm-errtitle').length`)) === 0);
  if (process.env.BIDI_SHOT) { const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(process.env.BIDI_SHOT, Buffer.from(r.data, 'base64')); }

  const near = (a, b, t = TOL) => Math.abs(a - b) <= t;
  const touches = (x, g) => !!g && (near(x, g.l) || near(x, g.r));
  const mid = (g) => (g.l + g.r) / 2;
  const extent = (G) => ({ l: Math.min(...G.g.map((g) => g.l)), r: Math.max(...G.g.map((g) => g.r)) });
  const beforeG = (G, col) => G.g.find((g) => g.j === col);
  const afterG = (G, col) => G.g.find((g) => g.i === col);
  const adjacent = (a, b) => !!a && !!b && (near(a.l, b.r, 1.5) || near(a.r, b.l, 1.5));
  const show = (p) => `col=${p.col} x=${p.x === null ? null : Math.round(p.x)} a=${p.assoc}`;

  /** طرفا العدد اللي فيه الحرف i (أو فاضي) */
  const numberEnds = (t, i) => { for (const m of t.matchAll(/(?:(?<![0-9A-Za-z_)\]]\s*)-)?[0-9٠-٩۰-۹]+(?:[.,:٫][0-9٠-٩۰-۹]+)*/gu)) if (i >= m.index && i < m.index + m[0].length) {
    // رقم واحد لازق بكلمة («س1») مش صندوق عدد
    if (m[0].length === 1 && /[\p{L}\p{M}_]/u.test(t[m.index - 1] ?? '')) return [];
    return [m.index, m.index + m[0].length]; } return []; };

  /** وقفة على طرف عدد: L = قبله (على يساره)، R = بعده (على يمينه). mirror = الموضع التاني لنفس النقطة بكودميرور */
  const edgeOf = (G, text, p) => {
    const col = p.col, gb = beforeG(G, col), ga = afterG(G, col);
    const [a, b] = numberEnds(text, col);
    if (a === col && p.assoc > 0 && ga && near(p.x, ga.l) && !/\p{L}/u.test(text[col - 1] ?? '') && !touches(p.x, gb)) return { L: true, from: a, to: b, mirror: b };
    const [c, d] = numberEnds(text, col - 1);
    if (d === col && p.assoc < 0 && gb && near(p.x, gb.r) && !/\p{L}/u.test(text[c - 1] ?? '')) return { R: true, from: c, to: d, mirror: c };
    return { mirror: col };
  };

  for (const n of LINES) {
    const G = await glyphs(n), N = G.g.length, E = extent(G), text = G.text;
    const indent = /^\s*/.exec(text)[0].length;

    // ───── المشي بالأسهم: من أول السطر (اليمين) لليسار، وبعدين رجعة لليمين ─────
    const walk = async (key, dir, save) => {
      const stops = [await cur()], fails = [];
      if (save) await ev(`__bidi.save(0)`);
      for (let k = 1; k <= N + 6; k++) {
        await press(key);
        const p = await cur();
        if (p.line !== n) { if (p.line !== n - dir && !(n === (dir < 0 ? REF.length : 1))) fails.push(`left the line to ${p.line}`); return { stops, fails, left: true }; }
        const a = stops[stops.length - 1];
        if (p.head === a.head && near(p.x, a.x, 0.5) && p.assoc === a.assoc) return { stops, fails, left: false };
        const dx = (p.x - a.x) * dir;
        if (dx <= 0.5) fails.push(`press ${k}: ${dx < -0.5 ? 'jumped back' : 'did not move'} (${show(a)} -> ${show(p)})`);
        else {
          const lo = Math.min(a.x, p.x), hi = Math.max(a.x, p.x), over = G.g.filter((g) => mid(g) > lo && mid(g) < hi);
          if (over.length !== 1) fails.push(`press ${k}: crossed ${over.length} chars «${over.map((g) => g.s).join('')}» (${show(a)} -> ${show(p)})`);
        }
        stops.push(p);
        if (save) await ev(`__bidi.save(${k})`);
      }
      fails.push('stuck on the line');
      return { stops, fails, left: false };
    };
    await ev(`__bidi.at(${n}, 0)`);
    // سطر أوله رقم أو لاتيني (كلمة، نص، تعليق): المؤشر المزروع بالبرنامج بلا جهة بينرسم يسار أول حرف؛ المستخدم بيوصل لأول
    // السطر بـHome (طرفه اليمين)
    const ltrFirst = /^\s*(?:\p{Nd}|"?\p{Script=Latin}|(?:--|#)[^\p{L}]*\p{Script=Latin})/u.test(text);
    if (ltrFirst && !indent) await press('Home');
    const L = await walk('ArrowLeft', -1, true);
    const stops = L.stops;
    info.stops += stops.length;
    const walkEnds = (w, from, to) => {
      const s = w.stops, f = [...w.fails];
      if (!near(s[0].x, from)) f.push(`starts at x=${Math.round(s[0].x)} not at the line edge ${Math.round(from)}`);
      if (!near(s[s.length - 1].x, to)) f.push(`ends at x=${Math.round(s[s.length - 1].x)} not at the line edge ${Math.round(to)}`);
      if (s.length !== N + 1) f.push(`${s.length} stops for ${N} chars`);
      // الخروج للسطر المجاور (إلا آخر/أول الملف)
      if (!w.left && !((from > to && n === REF.length) || (from < to && n === 1))) f.push('the next press did not go to the neighbour line');
      return f;
    };
    report(n, 'arrow-left', walkEnds(L, E.r, E.l));

    // الرجعة: من آخر وقفة (الطرف الأيسر) بنمشي يمين
    await ev(`__bidi.restore(${stops.length - 1})`);
    const R = await walk('ArrowRight', 1, false);
    report(n, 'arrow-right', walkEnds(R, E.l, E.r));

    // ───── بكل وقفة: الجار، ⌫، Delete، الكتابة ─────
    const nb = [], bs = [], del = [], typ = [];
    for (let k = 0; k < stops.length; k++) {
      const p = stops[k], col = p.col, gb = beforeG(G, col), ga = afterG(G, col);
      // (آخر السطر مرسوم على طرفه الأيسر مقبول: هو موضع End)
      if (!touches(p.x, gb) && !touches(p.x, ga) && !(col === text.length && near(p.x, E.l)) && !(ltrFirst && col === 0 && near(p.x, E.r))) nb.push(`${show(p)}: touches neither «${gb?.s ?? ''}» nor «${ga?.s ?? ''}»`);
      const adj = adjacent(gb, ga);
      const edge = edgeOf(G, text, p);
      const base = SRC.split('\n');
      const expect = (lineText, join) => { const a = base.slice(); if (join === 'prev') { a.splice(n - 2, 2, a[n - 2] + a[n - 1]); } else if (join === 'next') a.splice(n - 1, 2, a[n - 1] + a[n]); else a[n - 1] = lineText; return a.join('\n'); };

      // ⌫
      let want, gone = null;
      if (edge.L) { gone = ga; want = expect(text.slice(0, col) + text.slice(ga.j)); }
      else if (col === 0) want = n > 1 ? expect(null, 'prev') : SRC;
      else if (!text.slice(0, col).trim()) want = expect(text.slice(0, col - ((col % 4) || 4)) + text.slice(col));
      else {
        const cp = [...text.slice(0, col)].pop(); // نقطة ترميز وحدة: التشكيل بينمحى لحاله قبل حرفه
        want = expect(text.slice(0, col - cp.length) + text.slice(col));
        gone = beforeG(G, col);
      }
      await ev(`__bidi.restore(${k})`); await press('Backspace');
      let got = await doc();
      if (got !== want) bs.push(`${show(p)}: expected line «${want.split('\n')[n - 1]}» got «${got.split('\n')[n - 1]}»`);
      else if (gone) {
        if (adj) { if (!touches(p.x, gone)) bs.push(`${show(p)}: removed «${gone.s}» which is not at the caret`); }
        else if (!touches(p.x, gone)) info.boundaryDel++;
      }

      // Delete
      const at = edge.L ? edge.to : col, nx = afterG(G, at);
      want = at === text.length ? (n < REF.length ? expect(null, 'next') : SRC) : expect(text.slice(0, at) + text.slice(nx ? nx.j : at + 1));
      await ev(`__bidi.restore(${k})`); await press('Delete');
      got = await doc();
      if (got !== want) del.push(`${show(p)}: expected line «${want.split('\n')[n - 1]}» got «${got.split('\n')[n - 1]}»`);
      else if (nx && col > 0) {
        if (adj && !edge.R) { if (!touches(p.x, nx)) del.push(`${show(p)}: removed «${nx.s}» which is not at the caret`); }
        else if (!touches(p.x, nx)) info.boundaryDel++;
      }

      // الكتابة: بس لما الحرفين حوالين الموضع من نفس الخط ومتجاورين على الشاشة
      const a = text[col - 1] ?? '', b = text[col] ?? '';
      const AR = /[ء-ي]/, LA = /[A-Za-z]/, DG = /[0-9]/;
      const ch = DG.test(a) && DG.test(b) ? '7' : LA.test(a) && LA.test(b) ? 'z' : AR.test(a) && AR.test(b) ? 'ب' : null;
      if (ch && adj) {
        info.typed++;
        await ev(`__bidi.restore(${k})`); await typeKey(ch);
        const after = await cur(), now = (await doc()).split('\n')[n - 1];
        const exp = text.slice(0, col) + ch + text.slice(col);
        if (now !== exp) typ.push(`${show(p)} type ${ch}: line «${now}»`);
        else {
          const H = await glyphs(n), at = (i) => H.g.find((g) => g.i <= i && g.j > i);
          const N1 = at(col), B = at(col - 1), A = at(col + 1);
          const [lo, hi] = mid(B) < mid(A) ? [B, A] : [A, B];
          if (!(mid(N1) > mid(lo) && mid(N1) < mid(hi))) typ.push(`${show(p)} type ${ch}: drawn outside the two chars around the caret («${lo.s}» ${Math.round(mid(lo))}, new ${Math.round(mid(N1))}, «${hi.s}» ${Math.round(mid(hi))})`);
          if (after.col !== col + 1 || !touches(after.x, N1)) typ.push(`${show(p)} type ${ch}: caret after is ${show(after)}, new char ${Math.round(N1.l)}..${Math.round(N1.r)}`);
        }
      }
    }
    report(n, 'caret-neighbour', nb);
    report(n, 'backspace', bs);
    report(n, 'delete', del);
    report(n, 'typing', typ);

    // ───── Shift+← من أول السطر لآخره، وبعدين Shift+→ رجعة ─────
    const sh = [];
    const covered = async (p) => {
      const rects = await ev('__bidi.selRects()'), a = Math.min(p.anchor, p.head) - G.from, b = Math.max(p.anchor, p.head) - G.from;
      const wrong = G.g.filter((g) => { const inSel = g.i >= a && g.j <= b; const lit = rects.some((r) => mid(g) > r.l && mid(g) < r.r && G.y > r.t && G.y < r.b); return inSel !== lit && g.r - g.l > 1; });
      return wrong.length ? `selected ${a}..${b} but highlight differs on «${wrong.map((g) => g.s + '@' + g.i).join(' ')}»` : '';
    };
    await ev(`__bidi.restore(0)`);
    const start = await cur();
    for (let k = 1; k < stops.length; k++) {
      await press('ArrowLeft', true);
      const p = await cur();
      if (p.n !== 1 || p.anchor !== start.anchor) sh.push(`shift-left ${k}: anchor moved or ${p.n} ranges`);
      const m = edgeOf(G, text, stops[k]).mirror;
      if (p.head !== stops[k].head && p.head !== G.from + m) sh.push(`shift-left ${k}: head col=${p.col}, plain arrow gives col=${stops[k].col}`);
      const w = await covered(p); if (w) sh.push(`shift-left ${k}: ${w}`);
    }
    // Shift+→ بيتقارن بمشي → العادي (مش بمشي ← : على حدود الاتجاه الموضع المنطقي بيختلف بين الاتجاهين)
    for (let k = 1; k < R.stops.length; k++) {
      await press('ArrowRight', true);
      const p = await cur(), q = R.stops[k];
      if (p.anchor !== start.anchor || (p.head !== q.head && p.head !== G.from + edgeOf(G, text, q).mirror) || !near(p.x, q.x)) sh.push(`shift-right ${k}: col=${p.col} x=${Math.round(p.x)}, plain arrow gives col=${q.col} x=${Math.round(q.x)}`);
      const w = await covered(p); if (w) sh.push(`shift-right ${k}: ${w}`);
    }
    // Shift+End وShift+Home من أول السطر ومن آخره
    await ev(`__bidi.restore(0)`); await press('End', true);
    let p = await cur();
    if (p.anchor !== G.from || p.head !== G.to) sh.push(`shift-End: ${p.anchor - G.from}..${p.head - G.from}, want 0..${text.length}`);
    { const w = await covered(p); if (w) sh.push(`shift-End: ${w}`); }
    await ev(`__bidi.at(${n}, ${text.length})`); await press('Home', true);
    p = await cur();
    if (p.anchor !== G.to || p.head !== G.from + indent) sh.push(`shift-Home: ${p.anchor - G.from}..${p.head - G.from}, want ${text.length}..${indent}`);
    { const w = await covered(p); if (w) sh.push(`shift-Home: ${w}`); }
    // المؤشر على يمين رقم بآخر السطر (End ثم →): Shift+← ما لازم يعلق
    if (/[0-9]$/.test(text)) {
      await ev(`__bidi.restore(0)`); await press('End'); await press('ArrowRight');
      let a = await cur();
      const seen = [a];
      for (let k = 1; k <= 3; k++) {
        await press('ArrowLeft', true);
        const b = await cur();
        if (b.head === a.head && b.assoc === a.assoc && b.anchor === a.anchor) sh.push(`shift-left from the right of the last number: press ${k} did nothing (${show(a)})`);
        a = b; seen.push(b);
      }
      if (a.head === a.anchor) sh.push('shift-left x3 from the right of the last number selected nothing: ' + seen.map(show).join(' | '));
    }
    report(n, 'shift-select', sh);

    // ───── Home/End من أول السطر ونصه وآخره، وبعدين الكتابة بعد End ─────
    const he = [];
    const firstText = G.g.find((g) => g.i === indent), lastG = G.g[N - 1];
    for (const k of [0, Math.floor(stops.length / 3), Math.floor(stops.length / 2), stops.length - 1]) {
      await ev(`__bidi.restore(${k})`); await press('End');
      let q = await cur();
      if (q.line !== n || q.col !== text.length) he.push(`End from col=${stops[k].col}: col=${q.col}`);
      else if (!near(q.x, E.l) && !touches(q.x, lastG)) he.push(`End from col=${stops[k].col}: caret x=${Math.round(q.x)}, line end ${Math.round(E.l)}`);
      await press('Home'); q = await cur();
      if (q.col !== indent || !(near(q.x, firstText.r) || (ltrFirst && (near(q.x, E.r) || near(q.x, firstText.l))))) he.push(`Home from End: col=${q.col} x=${Math.round(q.x)}, want col=${indent} x=${Math.round(firstText.r)}`);
      if (indent) { await press('Home'); q = await cur(); if (q.col !== 0 || !near(q.x, E.r)) he.push(`second Home: col=${q.col} x=${Math.round(q.x)}, want 0 at ${Math.round(E.r)}`); }
    }
    report(n, 'home-end', he);

    // محرف محايد وعربي (بمكان المؤشر، أو بطرف السطر الأيسر لما الاتجاه بيتبدّل)، ومحرف من نفس نوع آخر السطر (لازم بمكان المؤشر)
    const atEnd = async (ch) => {
      await ev(`__bidi.restore(0)`); await press('End');
      const before = await cur();
      await typeKey(ch);
      const now = (await doc()).split('\n')[n - 1];
      if (now !== text + ch) return [`type «${ch}» at End: line «${now}»`];
      const q = await cur(), H = await glyphs(n), N1 = H.g.find((g) => g.i <= text.length && g.j > text.length), HE = extent(H);
      // مربّعات السطر ممكن تتغيّر بعد الإضافة (وصل الحروف)، فالمقارنة بالمكان النسبي مش بالبكسل
      const atLeft = near(before.x, E.l), old = beforeG(H, text.length);
      // رقم بعد رقم بآخر سطر عربي: المؤشر بطرف السطر الأيسر، والرقم الجديد بينضم لطرف العدد الأيمن (على يمين اللي قبله)
      const joins = ch === '7' && atLeft;
      const beside = touches(before.x, lastG) && (near(N1.l, old.r) || near(N1.r, old.l)), turns = (ch === ' ' || ch === 'ب') && near(N1.l, HE.l);
      const ok = joins ? near(N1.l, old.r) : atLeft ? near(N1.l, HE.l) : beside || (turns && touches(before.x, lastG));
      if (!ok) return [`type «${ch}» after End: caret was ${atLeft ? 'at the left end of the line' : 'next to the last char'}, the char appears ${Math.round(N1.l - HE.l)}px right of the left end`];
      // «س1» ثم 7 بيصير عدد من خانتين: المؤشر على يمين الجديد
      return (joins ? near(q.x, HE.l) || near(q.x, N1.r) : touches(q.x, N1)) ? [] : [`type «${ch}» after End: caret after is x=${Math.round(q.x)}, char ${Math.round(N1.l)}..${Math.round(N1.r)}`];
    };
    report(n, 'type-at-end', [...await atEnd(' '), ...await atEnd('ب')]);
    const same = /[0-9]$/.test(text) ? '7' : /(--|#)[^ء-ي]*$/.test(text) ? 'z' : null;
    if (same) report(n, 'type-at-end-same-script', await atEnd(same));

    // ───── النقر على كل حرف: ربعه الأيسر وربعه الأيمن ─────
    const cl = [];
    await ev(`__bidi.restore(0)`);
    let lastX = -99;
    for (const g of G.g) {
      if (g.r - g.l < 3) continue;
      for (const [side, f] of [['left', 0.25], ['right', 0.75]]) {
        const x = g.l + (g.r - g.l) * f;
        if (Math.abs(x - lastX) < 3) await sleep(420); // وإلا بتنحسب نقرة مزدوجة
        lastX = x;
        await click(x, G.y);
        const q = await cur(); info.clicks++;
        const [na, nb_] = numberEnds(text, g.i);
        if (side === 'left' && na === g.i && nb_ === text.length && !/\p{L}/u.test(text[g.i - 1] ?? '') && !/--|#/.test(text)) {
          const last = beforeG(G, text.length);
          if (q.col !== text.length || !near(q.x, last.r)) cl.push(`click left of the line-end number: col=${q.col} x=${Math.round(q.x)}, want ${text.length} at ${Math.round(last.r)}`);
        } else if (q.line !== n || q.head !== q.anchor) cl.push(`click ${side} of «${g.s}»@${g.i}: line ${q.line}, selection ${q.anchor}..${q.head}`);
        else if (!near(q.x, side === 'left' ? g.l : g.r)) cl.push(`click ${side} of «${g.s}»@${g.i}: caret x=${Math.round(q.x)} (col=${q.col}), edge ${Math.round(side === 'left' ? g.l : g.r)}`);
        // على حد اتجاهين، نفس النقطة على الشاشة إلها موضعين منطقيين: أي موضع حرفه ملاصق للنقطة مقبول
        // على طرف عدد: المؤشر على يساره = بعده، وعلى يمينه = قبله (جهة اتجاه السطر)
        else if (q.col !== g.i && q.col !== g.j && !numberEnds(text, g.i).includes(q.col) && !touches(q.x, beforeG(G, q.col)) && !touches(q.x, afterG(G, q.col))) cl.push(`click ${side} of «${g.s}»@${g.i}: col=${q.col}, no char of that position is at x=${Math.round(q.x)}`);
      }
    }
    report(n, 'click', cl);
    await ev(`__bidi.restore(0)`);
  }

  // سحب بالفأرة من أول السطر لآخره: تحديد واحد من العمود 0 للآخر والمظلّل كل السطر
  if (!FILE && LINES.includes(6)) {
    const G = await glyphs(6), first = G.g[0], last = G.g[G.g.length - 1];
    const mouse = (type, x, buttons) => c.send('Input.dispatchMouseEvent', { type, x, y: G.y, button: 'left', buttons, clickCount: 1 });
    await sleep(420);
    const x0 = first.l + (first.r - first.l) * 0.75, x1 = last.l + (last.r - last.l) * 0.25;
    await mouse('mousePressed', x0, 1);
    for (let i = 1; i <= 5; i++) await mouse('mouseMoved', x0 + (x1 - x0) * i / 5, 1);
    await mouse('mouseReleased', x1, 0);
    const p = await cur(), rects = await ev('__bidi.selRects()');
    const lit = G.g.every((g) => rects.some((r) => mid(g) > r.l && mid(g) < r.r && G.y > r.t && G.y < r.b));
    check('mouse drag across a line selects all of it, in one range, fully highlighted', p.n === 1 && p.anchor === G.from && p.head === G.to && lit && near(p.x, last.l), JSON.stringify({ p, from: G.from, to: G.to, lit }));
  }

  // مفتاح «\» بالمكان اللي بيبيّنه المؤشر (بعد المشي بالأسهم) بيكتب «/» هناك
  if (!FILE && LINES.includes(4)) {
    await ev(`__bidi.at(4, 0)`);
    const col = REF[3].indexOf('/') ;
    for (let i = 0; i < col; i++) await press('ArrowLeft');
    await typeKey('\\');
    const now = (await doc()).split('\n')[3];
    check('the \\ key typed where the arrows stopped inserts «/» there', now === REF[3].slice(0, col) + '/' + REF[3].slice(col), now);
  }
  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  console.log(`INFO lines=${LINES.length} stops=${info.stops} typed=${info.typed} clicks=${info.clicks} deletes-away-from-caret-at-direction-boundaries=${info.boundaryDel} known=${known}`);
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
