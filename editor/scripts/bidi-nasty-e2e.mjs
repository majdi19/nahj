// سطور «شرسة» الاتجاه (test/bidi-nasty.nahj): أرقام (سالبة وعشرية و1,000 و1.2.3) وأسماء لاتينية ومختلطة ونصوص وأقواس ورموز.
// تشغيل: node scripts/bidi-nasty-e2e.mjs  (متصفح headless واحد؛ بعده بيشغّل bidi-e2e على نفس الملف للأسهم والنقر والتحديد والمحو)
//   NASTY_ONLY=display,type,insert,ctrl  أقسام معيّنة · NASTY_LINES=1,5 · NASTY_ALL=1 كل السقطات · NASTY_SHOT=ملف.png · NASTY_WALK=off
// «المتوقّع»:
//  العرض    كل رمز (كلمة، رقم، نص، تعليق، علامة) قطعة وحدة متصلة، والقطع من اليمين لليسار بترتيب الكتابة (سطر كوده بلا حرف
//           عربي: العكس؛ وبقسم ltr، اللي بيشغّل «اتجاه مستقل لكل سطر»، كل سطر أوله لاتيني)،
//           وجوّا القطعة: اللاتيني والرقم من اليسار لليمين، والعربي من اليمين.
//  الكتابة  السطر بينكتب حرف حرف: بعد كل ضغطة المؤشر لاصق بالحرف المكتوب (رقم ولاتيني: يمينه؛ عربي: يساره).
//  الإدراج  بكل موضع منطقي: رقم وحرف لاتيني وعربي بينكتبوا بالموضع الصح والمؤشر لاصق فيهم.
//  Ctrl     Ctrl+←/→ بتمشي باتجاه السهم على الشاشة لطرف السطر بلا علقة ولا رجعة.
import { readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer, EDGE_X } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const FILE = fileURLToPath(new URL('../test/bidi-nasty.nahj', import.meta.url));
const LINES = readFileSync(FILE, 'utf8').replace(/\r/g, '').split('\n').filter(Boolean);
const onlyL = (process.env.NASTY_LINES || '').split(',').filter(Boolean).map(Number);
const PICK = onlyL.length ? onlyL : LINES.map((_, i) => i + 1);
const only = (process.env.NASTY_ONLY || '').split(',').filter(Boolean);
const want = (k) => !only.length || only.includes(k);

let bad = 0, total = 0;
const check = (name, ok, info = '') => { total++; console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const report = (name, fails) => check(name, fails.length === 0, (process.env.NASTY_ALL ? fails : fails.slice(0, 3)).join(' ; ') + (!process.env.NASTY_ALL && fails.length > 3 ? ` (+${fails.length - 3})` : ''));

const AR = /[ء-يٱ-ۓ]/, LA = /[A-Za-z]/, DG = /[0-9٠-٩۰-۹]/;
// سطر أوله لاتيني وآخره تعليق عربي: End بيروح لآخر السطر المنطقي (على يسار الكلام العربي، متل أي محرر)، مش للطرف الأيمن.
const arabicTail = (t) => /^\s*\p{Script=Latin}.*(--|#)[^A-Za-z]*[ء-ي][^A-Za-z]*$/u.test(t);
const latinFirst = (t) => /^[^\p{L}]*\p{Script=Latin}/u.test(t);
let eachMode = false; // «اتجاه مستقل لكل سطر» (قسم ltr)
// بالافتراضي: الحكم من الكود (برّا النصوص والتعليقات): بلا حرف عربي = LTR؛ سطر بلا كود بيتبع أول حرف
const defaultLtr = (t) => { const code = t.replace(/"(?:[^"\\]|\\.)*"?|(?:--|#).*$/g, ' '); return !!t.trim() && !/[ء-ي]/.test(code) && (!!code.trim() || latinFirst(t)); };
const isLtrLine = (t) => (eachMode ? latinFirst(t) : defaultLtr(t));

// ───── مقسّم مستقل عن lang-mode.js: [{a, b, kind}] ─────
function tokens(t) {
  // رقم سالب (بعد علامة أو بأول السطر أو بعد كلمة لغة) و«10:30» قطعة وحدة من اليسار لليمين
  const out = [], re = /((?:--|#).*$)|("(?:[^"\\]|\\.)*"?)|((?<=(?:^|[=(\[{,،:<>+\-*\/%^]|(?:^|\s)(?:اطبع|من|مطلق|أرجع|و|أو)(?=\s))\s*)-\p{Nd}+(?:\.\p{Nd}+)*|\p{Nd}+(?::\p{Nd}+)+|[\p{L}\p{M}\p{N}_]+(?:[.٫][\p{L}\p{M}\p{N}_]+)*)|(\/\/|\/=)|(\S)/gu;
  for (const m of t.matchAll(re)) {
    const kind = m[1] ? 'com' : m[2] ? 'str' : m[3] ? (AR.test(m[3]) && /\p{L}/u.test(m[3].replace(/[^ء-ي]/g, '')) ? 'arword' : 'ltr') : 'punct';
    out.push({ a: m.index, b: m.index + m[0].length, s: m[0], kind });
  }
  return out;
}

const PAGE = `window.__n = {
  frame: () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  glyphs(n, v = window.__editor) {
    const line = v.state.doc.line(n), at0 = v.domAtPos(line.from).node, el = (at0.nodeType === 1 ? at0 : at0.parentElement).closest('.cm-line');
    const nodes = [], w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); let t = '', x;
    while ((x = w.nextNode())) { nodes.push([t.length, x]); t += x.data; }
    if (t !== line.text) return { error: 'DOM text differs: ' + JSON.stringify(t) };
    const at = (i, end) => { for (let k = nodes.length - 1; k >= 0; k--) if (end ? nodes[k][0] < i : nodes[k][0] <= i) return [nodes[k][1], i - nodes[k][0]]; return [nodes[0][1], 0]; };
    const r = document.createRange();
    const g = [...new Intl.Segmenter('ar', { granularity: 'grapheme' }).segment(t)].map((s) => { const i = s.index, j = i + s.segment.length; r.setStart(...at(i, false)); r.setEnd(...at(j, true)); const b = r.getBoundingClientRect(); return { i, j, s: s.segment, l: b.left, r: b.right }; });
    const box = el.getBoundingClientRect();
    return { text: t, from: line.from, g, y: box.top + box.height / 2, top: box.top, bottom: box.bottom };
  },
  async cur(v = window.__editor) {
    await this.frame();
    const s = v.state.selection.main, k = v.dom.querySelector('.cm-cursor-primary'), r = k && k.getBoundingClientRect(), line = v.state.doc.lineAt(s.head);
    return { head: s.head, anchor: s.anchor, assoc: s.assoc, n: v.state.selection.ranges.length, line: line.number, col: s.head - line.from, text: line.text, x: r ? r.left + 0.6 : null, edge: window.__edgeX(v) };
  },
}; true`;

const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 560000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1300, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&pairs=off&suggest=off&hint=off&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await sleep(300);
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
  await ev(PAGE); await ev(EDGE_X);

  const VK = { ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, Backspace: 8 };
  const press = async (key, modifiers = 0) => {
    const e = { key, code: key, windowsVirtualKeyCode: VK[key], modifiers };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
  };
  const typeKey = async (ch) => {
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch });
  };
  const load = async (text, caret = text.length) => { await ev(`(() => { window.__app.loadText(${JSON.stringify(text)}, 'شرس.nahj', null); const v = window.__editor; v.focus(); v.dispatch({ selection: { anchor: ${caret} } }); })()`); };
  const cur = () => ev('__n.cur()');
  const glyphs = async (n) => { await ev('__n.frame()'); const g = await ev(`__n.glyphs(${n})`); if (g.error) throw new Error('line ' + n + ': ' + g.error); return g; };
  const px = Math.round, near = (a, b, t = 2) => Math.abs(a - b) <= t;

  /** فحص العرض لسطر: مصفوفة السقطات */
  const display = (G) => {
    const fails = [], ltr = isLtrLine(G.text), box = [];
    const wide = G.g.filter((g) => g.r - g.l > 0.5);
    for (const t of tokens(G.text)) {
      const gs = wide.filter((g) => g.i >= t.a && g.j <= t.b);
      if (!gs.length) continue;
      box.push({ t, l: Math.min(...gs.map((g) => g.l)), r: Math.max(...gs.map((g) => g.r)) });
      if (t.kind === 'com' || t.kind === 'str') continue;
      for (let k = 1; k < gs.length; k++) {
        const a = gs[k - 1], b = gs[k], bothLtr = !AR.test(a.s) && !AR.test(b.s) && /[A-Za-z0-9٠-٩۰-۹]/.test(a.s) && /[A-Za-z0-9٠-٩۰-۹]/.test(b.s);
        const forward = (b.l + b.r) / 2 > (a.l + a.r) / 2;
        if (t.kind === 'ltr' && !forward) { fails.push(`«${t.s}»: «${b.s}» drawn left of «${a.s}» (want left to right)`); break; }
        if (t.kind === 'arword' && bothLtr && DG.test(a.s) && DG.test(b.s) && !forward) { fails.push(`«${t.s}»: digits reversed`); break; }
        if (t.kind === 'arword' && AR.test(a.s) && AR.test(b.s) && (b.l + b.r) > (a.l + a.r) + 1) { fails.push(`«${t.s}»: Arabic letters not right to left`); break; }
        if (t.kind === 'arword' && AR.test(a.s) !== AR.test(b.s) && forward) { fails.push(`«${t.s}»: «${b.s}» drawn right of «${a.s}» (want right to left)`); break; }
      }
    }
    for (let k = 1; k < box.length; k++) {
      const a = box[k - 1], b = box[k];
      if (ltr ? b.l < a.r - 1.5 : b.r > a.l + 1.5) fails.push(`«${b.t.s}» (${px(b.l)}..${px(b.r)}) is not ${ltr ? 'right' : 'left'} of «${a.t.s}» (${px(a.l)}..${px(a.r)})`);
    }
    return fails;
  };

  /** المؤشر لاصق بالحرف اللي قبله بالجهة الصح */
  const atTyped = (p, G) => {
    if (p.x === null) return 'no caret';
    if (!p.col) return '';
    const g = G.g.find((x) => x.j === p.col);
    if (!g) return 'no char before the caret';
    // على حد اتجاهين المؤشر على جهة اتجاه السطر
    if (p.edge !== null && p.edge !== undefined) return near(p.x, p.edge) ? '' : `caret x=${px(p.x)} not on the line-direction side ${px(p.edge)}`;
    const ltr = isLtrLine(G.text), right = near(p.x, g.r), left = near(p.x, g.l);
    const ok = DG.test(g.s) || LA.test(g.s) ? right : AR.test(g.s) && !ltr ? left : left || right;
    return ok ? '' : `caret x=${px(p.x)} not at «${g.s}»@${g.i} ${px(g.l)}..${px(g.r)}`;
  };

  if (want('display')) {
    await load(LINES.join('\n'), 0);
    await sleep(900); // الفحص بالخلفية وعلامات الأخطاء
    if (process.env.NASTY_SHOT) { const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true, clip: { x: 0, y: 0, width: 1280, height: 1150, scale: 1.5 } }); writeFileSync(process.env.NASTY_SHOT, Buffer.from(r.data, 'base64')); }
    for (const n of PICK) report(`display L${n} «${LINES[n - 1].trim()}»`, display(await glyphs(n)));
  }

  // ───── الكتابة حرف حرف من الصفر ─────
  if (want('type')) {
    for (const n of PICK) {
      const src = LINES[n - 1].trim(), fails = [];
      await load('');
      for (const ch of src) {
        await typeKey(ch);
        const p = await cur(), G = await glyphs(1), a = atTyped(p, G);
        if (p.col !== p.text.length) fails.push(`typing «${ch}»: col=${p.col} of «${p.text}»`);
        else if (a) fails.push(`typing «${ch}» after «${p.text.slice(0, -1)}»: ${a}`);
      }
      report(`type L${n} «${src}»`, fails);
      report(`typed-display L${n}`, display(await glyphs(1)));
    }
  }

  // ───── الإدراج بكل موضع ─────
  if (want('insert')) {
    for (const n of PICK) {
      const src = LINES[n - 1], fails = [];
      const bounds = new Set([...new Intl.Segmenter('ar', { granularity: 'grapheme' }).segment(src)].map((s) => s.index)).add(src.length);
      for (let col = 0; col <= src.length; col++) {
        if (!bounds.has(col)) continue; // بين الحرف وتشكيله: ما في طريقة المستخدم يحط المؤشر هناك
        for (const seq of ['75', 'zq', 'بت']) {
          await load(src, col);
          for (const ch of seq) {
            await typeKey(ch);
            const p = await cur(), G = await glyphs(1), a = atTyped(p, G);
            if (a) { fails.push(`col ${col} «${src.slice(0, col)}‸» typing «${ch}» of ${seq}: ${a}`); break; }
          }
          const now = (await cur()).text, exp = src.slice(0, col) + seq + src.slice(col);
          if (now !== exp && !fails.length) fails.push(`col ${col}: line «${now}»`);
        }
      }
      report(`insert L${n} «${src.trim()}»`, fails);
    }
  }

  // ───── Ctrl+الأسهم ─────
  if (want('ctrl')) {
    await load(LINES.join('\n'), 0);
    await sleep(700);
    for (const n of PICK) {
      const G = await glyphs(n), l = Math.min(...G.g.map((g) => g.l)), r = Math.max(...G.g.map((g) => g.r)), ltr = isLtrLine(G.text), fails = [];
      for (const [key, dir] of ltr ? [['ArrowRight', 1], ['ArrowLeft', -1]] : [['ArrowLeft', -1], ['ArrowRight', 1]]) {
        for (const shift of [0, 8]) {
          await ev(`__editor.dispatch({ selection: { anchor: __editor.state.doc.line(${n}).${(ltr ? dir > 0 : dir < 0) ? 'from' : 'to'}, assoc: ${(ltr ? dir > 0 : dir < 0) ? 1 : -1} } })`);
          let a = await cur(), steps = 0;
          const end = dir < 0 ? l : r;
          while (!near(a.x, end) && steps++ < 60) {
            await press(key, 2 | shift);
            const b = await cur();
            // ما ضل بالجهة هاي غير مسافات (الإزاحة بأول السطر): كودميرور بينط للسطر المجاور بأي لغة
            if (b.line !== n && !(b.line < n ? G.text.slice(0, a.col) : G.text.slice(a.col)).trim()) break;
            if (b.line !== n) { fails.push(`${shift ? 'Shift+' : ''}Ctrl+${key}: left the line at x=${px(a.x)} before the line edge ${px(end)}`); break; }
            if ((b.x - a.x) * dir <= 0.5) { fails.push(`${shift ? 'Shift+' : ''}Ctrl+${key}: ${near(b.x, a.x, 0.5) ? 'stuck' : 'jumped back'} col ${a.col}->${b.col} x ${px(a.x)}->${px(b.x)}`); break; }
            if (b.n !== 1) fails.push('several ranges');
            a = b;
          }
        }
      }
      report(`ctrl L${n} «${G.text.trim()}»`, fails);
    }
  }
  // ───── سطور أولها لاتيني: Home لأولها (يسار)، سهم سهم لآخرها، End، ورجعة؛ بكل ضغطة حرف واحد على الشاشة بلا نط ─────
  if (want('ltr')) {
    eachMode = true;
    await ev(`window.__app.settings.set({ lines: 'each' })`);
    await load(LINES.join('\n'), 0);
    await sleep(700);
    for (const n of PICK.filter((k) => isLtrLine(LINES[k - 1]))) {
      const fails = [], text = LINES[n - 1], indent = /^\s*/.exec(text)[0].length;
      for (const [home, key, dir] of [['Home', 'ArrowRight', 1], ['End', 'ArrowLeft', -1]]) {
        await ev(`(() => { const v = window.__editor, l = v.state.doc.line(${n}); v.focus(); v.dispatch({ selection: { anchor: l.from + ${Math.floor(text.length / 2)} } }); })()`);
        await press(home);
        const G = await glyphs(n), E = [Math.min(...G.g.slice(indent).map((g) => g.l)), Math.max(...G.g.map((g) => g.r))];
        const start = dir > 0 ? E[0] : E[1], end = dir > 0 ? E[1] : E[0];
        let a = await cur(), stops = 0;
        const mid = home === 'End' && arabicTail(text); // بيبدأ من آخر السطر المنطقي
        if (!mid && !near(a.x, start)) fails.push(`${home}: caret x=${px(a.x)} not at ${px(start)} (col ${a.col})`);
        while (!near(a.x, end) && stops < text.length + 3) {
          await press(key);
          const b = await cur(); stops++;
          if (b.line !== n || (b.x - a.x) * dir <= 0.5) { fails.push(`${key} after ${home}: col ${a.col}->${b.col} x ${px(a.x)}->${px(b.x)}`); break; }
          a = b;
        }
        const chars = text.length - indent;
        if (!fails.length && !mid && stops !== chars) fails.push(`${key}: ${stops} presses for ${chars} chars`);
      }
      await press('End'); await typeKey('7');
      const p = await cur();
      if (p.text !== text + '7') fails.push(`typing at End: «${p.text}»`);
      else { const a = atTyped(p, await glyphs(n)); if (a) fails.push(`typing at End: ${a}`); }
      await press('Backspace');
      report(`ltr L${n} «${text.trim()}»`, fails);
    }
    eachMode = false;
    await ev(`window.__app.settings.set({ lines: 'rtl' })`);
  }

  // ───── الكتابة بآخر سطر تحته عنوان خطأ: فاصل السطر بيضل (كان كروم يلزق السطرين) ─────
  if (want('errline')) {
    const fails = [];
    for (const line of ['ليكن v = 2x', 'اطبع 1 2', 'اطبع 1 abc', 'اطبع 1 ص', 'ليكن س = 2س', 'اطبع "abc', 'اطبع "مرحبا', 'ليكن س = 5 + -', '2x', 'total = ']) {
      for (const ch of [' ', '7', 'ب']) {
        await load(line + '\nاطبع 1', line.length);
        await sleep(700);
        const waves = await ev(`document.querySelectorAll('#editor .cm-errtitle').length`);
        if (!waves) fails.push(`«${line}»: no error title shown (the case checks nothing)`);
        await typeKey(ch);
        const now = await ev('__editor.state.doc.toString()');
        if (now !== line + ch + '\nاطبع 1') fails.push(`«${line}» + «${ch}»: ${JSON.stringify(now)}`);
        await press('Backspace');
        const back = await ev('__editor.state.doc.toString()');
        if (back !== line + '\nاطبع 1') fails.push(`«${line}» + «${ch}» then Backspace: ${JSON.stringify(back)}`);
      }
    }
    report('typing at the end of a line that has an error title keeps the line break', fails);
  }

  // ───── سطر «نهج›»: نفس العرض والمؤشر والأسهم ─────
  if (want('repl')) {
    await ev(`window.__app.settings.set({ repl: true }); window.__app.cons.focusRepl()`);
    await sleep(300);
    const rg = async () => { await ev('__n.frame()'); const g = await ev('__n.glyphs(1, window.__replView)'); if (g.error) throw new Error('repl: ' + g.error); return g; };
    const rc = () => ev('__n.cur(window.__replView)');
    for (const src of ['س1 = -5 + 3.14', 'اطبع "v2.0 ok" و my_var2', 'total = a.b * -2.5']) {
      const fails = [];
      await ev(`(() => { const v = window.__replView; v.focus(); v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: '' } }); })()`);
      for (const ch of src) {
        await typeKey(ch);
        const p = await rc(), G = await rg(), a = atTyped(p, G);
        if (p.col !== p.text.length) fails.push(`typing «${ch}»: col=${p.col} of «${p.text}»`);
        else if (a) fails.push(`typing «${ch}» after «${p.text.slice(0, -1)}»: ${a}`);
      }
      report(`repl type «${src}»`, fails);
      report(`repl display «${src}»`, display(await rg()));
      const walk = [];
      for (const [key, dir, home] of [['ArrowLeft', -1, 'Home'], ['ArrowRight', 1, 'End']]) {
        const G = await rg(), edge = dir < 0 ? Math.min(...G.g.map((g) => g.l)) : Math.max(...G.g.map((g) => g.r));
        await press(isLtrLine(src) ? (home === 'Home' ? 'End' : 'Home') : home);
        let a = await rc(), steps = 0;
        while (!near(a.x, edge) && steps++ < 60) {
          await press(key);
          const b = await rc();
          if ((b.x - a.x) * dir <= 0.5) { walk.push(`${key}: col ${a.col}->${b.col} x ${px(a.x)}->${px(b.x)}`); break; }
          a = b;
        }
        if (!walk.length && !near(a.x, edge)) walk.push(`${key}: stopped at x=${px(a.x)}, line edge ${px(edge)}`);
      }
      report(`repl arrows «${src}»`, walk);
    }
  }
  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }

if (process.env.NASTY_WALK !== 'off' && !only.length) {
  console.log('--- bidi-e2e على نفس الملف (أسهم ونقر وتحديد ومحو) ---');
  const r = spawnSync(process.execPath, [fileURLToPath(new URL('./bidi-e2e.mjs', import.meta.url))], { windowsHide: true, stdio: 'inherit', timeout: 500000, env: { ...process.env, BIDI_FILE: FILE, BIDI_LINES: onlyL.join(',') } });
  check('bidi-e2e على السطور الشرسة', r.status === 0);
}
console.log(`INFO checks=${total} failed=${bad}`);
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
