// الكونسول: ورقة الناتج نفسها طرفية بترتيب الزمن. المؤشر بيوقف وين وقف البرنامج («اسأل» بتنتظر جوابك فعلًا)،
// وبآخر الورقة سطر «نهج›» (جلسة تفاعلية بمتغيرات آخر تشغيل). بدون حقل إدخال منفصل ولا مربع أجوبة.
// أربعة أصوات: البرنامج (خط الكود)، المستخدم (نفس الخط بلون التمييز)، المحرر («انتهى · 48 مللي ثانية» بخط الواجهة الخافت)، الأخطاء (حد جانبي).
import { EditorState, Compartment } from '@codemirror/state';
import { EditorView, keymap, drawSelection } from '@codemirror/view';
import { history, historyKeymap, defaultKeymap, insertNewlineAndIndent } from '@codemirror/commands';
import { W } from './generated-words.js';
import { nahjBasic, bidiFor, lineDir, arabicComma, highlightInto, appendNumbers } from './lang-mode.js';
import { shiftArrows } from './shift-arrows.js';

const MAXL = 20000;       // أقصى عدد أسطر نرسمها بالتشغيل الواحد (بعده ملاحظة)
const HIST_MAX = 200;
const OLD_RUNS = 5;       // كم تشغيل قديم (مطوي) بيضل فوق ناتج الأخير
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const fmtMs = (ms) => (ms >= 2000 ? `${(ms / 1000).toFixed(1)} ث` : `${Math.round(ms)} مللي ثانية`);

export function initConsole(o) {
  const { engine, store, bodyEl, outEl, replEl, emptyEl, ui, linesMode } = o;
  const loadHist = (k) => { try { const a = JSON.parse(store.get(k) || '[]'); return Array.isArray(a) ? a.filter((x) => typeof x === 'string').slice(-HIST_MAX) : []; } catch { return []; } };
  const hist = { ans: loadHist('hist.ans'), line: loadHist('hist.line') };
  const pushHist = (kind, text) => {
    if (!text.trim()) return;
    const h = hist[kind];
    if (h[h.length - 1] !== text) h.push(text);
    if (h.length > HIST_MAX) h.splice(0, h.length - HIST_MAX);
    store.set('hist.' + kind, JSON.stringify(h));
  };

  let run = null;        // التشغيل الجاري { sec, st, handle, ... }
  let evalCtx = null;    // سطر جلسة جاري
  let lastSec = null;    // آخر مقطع (تُلحق به أسطر الجلسة)
  let t0 = 0;

  // ───────────── بثّ الناتج إلى أسطر ─────────────
  const makeStream = (box) => ({ box, cur: null, closed: false, n: 0, capped: false, plain: '' });
  function openLine(st) {
    const d = el('div', 'ol'); d.dir = 'rtl';
    st.box.append(d); st.cur = d; st.closed = false; st.n++;
    return d;
  }
  const settleDir = (d) => { if (!d._dir) { const t = d.textContent; if (/\p{L}/u.test(t)) { d.dir = lineDir(t); d._dir = 1; } } };
  let stick = null, raf = 0;
  const nearBottom = () => bodyEl.scrollHeight - bodyEl.scrollTop - bodyEl.clientHeight < 70;
  function scrollSoon(force) {
    if (stick === null) stick = force || nearBottom();
    else stick = stick || !!force;
    if (raf) return;
    raf = requestAnimationFrame(() => { raf = 0; if (stick) bodyEl.scrollTop = bodyEl.scrollHeight; stick = null; ui.updateMore(); });
  }
  function put(st, text) {
    if (st.capped || !text) return;
    scrollSoon(false);
    st.plain += text;
    const parts = text.split('\n');
    parts.forEach((seg, i) => {
      if (st.capped) return;
      if (i > 0) st.closed = true;
      if (!seg && i === parts.length - 1) return;
      if (st.closed || !st.cur) {
        if (st.n >= MAXL) { st.capped = true; st.box.append(el('div', 'ol note-line', 'ولم يُعرض باقي الناتج لكثرته.')); return; }
        openLine(st);
      }
      if (seg) { appendNumbers(st.cur, seg); settleDir(st.cur); }
    });
  }
  const askLine = (st) => (st.closed || !st.cur ? openLine(st) : st.cur);

  // ───────────── مقاطع التشغيل ─────────────
  function newSection(title) {
    const sec = el('section', 'run');
    const head = el('div', 'run-head', title);
    const toggle = () => {
      if (!sec.classList.contains('old')) return;
      const closed = sec.classList.toggle('closed');
      head.setAttribute('aria-expanded', String(!closed));
      ui.updateMore();
    };
    head.addEventListener('click', toggle);
    head.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); toggle(); } });
    const body = el('div', 'run-body');
    sec.append(head, body);
    outEl.append(sec);
    emptyEl.hidden = true;
    lastSec = sec; sec._body = body;
    ui.updateTools();
    return sec;
  }
  /** تشغيل جديد: المقاطع القديمة بتنطوي لسطر عنوانها (بينفتح بالنقر)، فالناتج اللي ببان هو ناتج هالتشغيل بس. */
  function foldOld() {
    for (const s of outEl.querySelectorAll('.run:not(.old)')) {
      const head = s.querySelector('.run-head'), end = [...s.querySelectorAll('.run-end')].pop();
      s.classList.add('old', 'closed');
      if (end) head.dataset.end = end.textContent;
      head.setAttribute('role', 'button'); head.setAttribute('aria-expanded', 'false'); head.tabIndex = 0; head.title = 'اعرض ناتج هذا التشغيل أو أخفِه';
    }
    const old = [...outEl.querySelectorAll('.run.old')];
    old.slice(0, Math.max(0, old.length - OLD_RUNS)).forEach((s) => s.remove());
  }
  function sectionForRepl() {
    if (lastSec && lastSec.isConnected) return lastSec;
    return newSection('جلسة');
  }
  function editorLine(sec, text, cls) { const d = el('div', 'run-end' + (cls ? ' ' + cls : ''), text); sec.append(d); return d; }

  // ───────────── «اسأل»: المؤشر داخل السطر ─────────────
  /** ctx: { st, answer(text), queue[], plain, onAsked() } */
  function showAsk(ctx) {
    const d = askLine(ctx.st);
    const noq = !d.textContent;
    const span = el('span', 'ask-in' + (noq ? ' noq' : ''));
    span.contentEditable = 'plaintext-only'; span.spellcheck = false; span.dir = 'auto';
    span.setAttribute('role', 'textbox'); span.setAttribute('aria-label', 'جواب السؤال');
    d.append(span);
    d.classList.add('asking'); // المربع والتلميح تحت السؤال (style.css)
    ctx.span = span; ctx.asking = true;
    ui.setStatus('في انتظار جوابك', 'wait');
    scrollSoon(true);
    if (ctx.queue.length) { commit(ctx, ctx.queue.shift()); return; }
    span.focus({ preventScroll: true });
    let hi = hist.ans.length, draft = '';
    const setText = (t) => { span.textContent = t; const r = document.createRange(); r.selectNodeContents(span); r.collapse(false); const s = getSelection(); s.removeAllRanges(); s.addRange(r); };
    span.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey) { e.preventDefault(); commit(ctx, span.textContent); }
      else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
        e.preventDefault();
        if (hi === hist.ans.length) draft = span.textContent;
        hi = Math.min(hist.ans.length, Math.max(0, hi + (e.key === 'ArrowUp' ? -1 : 1)));
        setText(hi === hist.ans.length ? draft : hist.ans[hi]);
      } else if (e.key === 'Escape') { e.preventDefault(); ui.focusEditor(); }
    });
    span.addEventListener('paste', (e) => {
      e.preventDefault();
      const t = (e.clipboardData || window.clipboardData).getData('text');
      const lines = t.split(/\r?\n/);
      if (lines.length > 1 && lines[lines.length - 1] === '') lines.pop();
      if (lines.length <= 1) { document.execCommand('insertText', false, lines[0] || ''); return; }
      ctx.queue.push(...lines.slice(1));   // سطر لكل جواب: الأول الآن والباقي للأسئلة اللاحقة
      commit(ctx, span.textContent + lines[0]);
    });
  }
  function commit(ctx, text) {
    if (!ctx.asking) return;
    ctx.asking = false;
    const d = ctx.span?.parentNode || askLine(ctx.st);
    const ans = el('span', 'ans', text); ans.dir = 'auto';
    if (ctx.span) ctx.span.replaceWith(ans); else d.append(ans);
    d.classList.remove('asking');
    settleDir(d);
    ctx.st.closed = true; ctx.st.plain += text + '\n';
    ctx.span = null;
    pushHist('ans', text);
    ui.setStatus('يعمل الآن…', 'busy');
    ctx.answer(text);
    scrollSoon(true);
  }
  /** مؤشر لم يُجَب عليه (إيقاف/خطأ): نجمّد ما كُتب كنص */
  function freezeAsk(ctx) {
    if (!ctx?.asking) return;
    ctx.asking = false;
    const t = ctx.span?.textContent || '';
    ctx.span?.parentNode?.classList.remove('asking');
    if (ctx.span) { if (t) ctx.span.replaceWith(el('span', 'ans', t)); else ctx.span.remove(); }
    ctx.span = null;
  }

  // ───────────── تشغيل برنامج ─────────────
  /** runner: بديل engine.startRun بالشكل نفسه (x64-run.js). */
  function start(src, name, runner) {
    if (run || evalCtx) return false;
    foldOld();
    const title = 'تشغيل · ' + name.replace(/\.[^.]+$/, '');
    const sec = newSection(title);
    const st = makeStream(sec._body);
    const ctx = { st, queue: [], asking: false, span: null, answer: () => {} };
    run = { sec, ctx, src, stopped: false };
    replEl.hidden = true;
    ui.setRunning(true);
    t0 = performance.now();
    // سطر من المحرر أثناء التشغيل («يُترجَم…»)، يزول عند النهاية
    const status = (text) => {
      st.box.querySelector('.run-wait')?.remove();
      st.box.append(el('div', 'ol note-line run-wait', text)); st.closed = true;
      ui.setStatus('يعمل الآن…', 'busy');
      scrollSoon(false);
    };
    const handle = (runner || engine.startRun)({
      src, name,
      onOut: (t) => put(st, t),
      onAsk: () => showAsk(ctx),
      onStatus: status,
    });
    ctx.answer = (t) => handle.answer(t);
    run.handle = handle;
    handle.done.then((r) => finish(run, r));
    scrollSoon(true);
    return true;
  }
  function finish(r0, r) {
    if (!r0 || run !== r0) return;
    freezeAsk(r0.ctx);
    run = null;
    const result = { ...r, stdout: r0.ctx.st.plain };
    window.__lastRun = result;
    const { sec } = r0;
    sec.querySelector('.run-wait')?.remove();
    const diags = r.diags || [];
    const items = [];
    if (r.note) items.push(noteWithAction(r.note));
    if (r.launchError) items.push(ui.noteItem('تعذّر تشغيل البرنامج', r.launchError));
    if (r.timedOut) items.push(ui.noteItem(`توقّف البرنامج بعد ${Math.round(engine.getLimit() / 1000)} ثوانٍ`, 'الأرجح أنّ فيه حلقة لا تنتهي. ما طُبع قبل التوقف ظاهر أعلاه.'));
    if (r.truncated) items.push(ui.noteItem('الناتج كبير جدًّا، فأُوقف البرنامج', 'الأرجح أنّ فيه حلقة تطبع بلا نهاية.'));
    diags.slice(0, 5).forEach((d) => items.push(ui.errorItem(d)));
    if (diags.length > 5) items.push(ui.noteItem(`و${diags.length - 5} أخطاء أخرى`, 'أصلح الأخطاء الأولى ثم شغّل من جديد.'));
    for (const it of items) sec.append(it);
    ui.showDiags(diags);
    const firstErr = diags.find((d) => d.severity !== 'warning');
    let text, cls = '';
    if (r.stopped) text = `أُوقف · ${(r.ms / 1000).toFixed(1)} ث`;
    else if (r.timedOut) { text = `توقّف بعد ${Math.round(engine.getLimit() / 1000)} ث`; cls = 'err'; }
    else if (r.truncated) { text = 'قُطع الناتج'; cls = 'err'; }
    else if (r.launchError) { text = 'لم يعمل'; cls = 'err'; }
    else if (r.label) { text = r.label; cls = 'err'; }
    else if (firstErr || !r.ok) { text = firstErr?.line ? `خطأ بالسطر ${firstErr.line}` : 'خطأ'; cls = 'err'; }
    else text = `انتهى · ${fmtMs(r.ms)}`;
    editorLine(sec, text, cls);
    ui.setStatus(''); // سطر حالة واحد لكل تشغيل: اللي بالورقة (الترويسة للشغّال والناطر بس)
    if (!r0.ctx.st.plain && !items.length && !r.label && !r.stopped && !r.timedOut && r.ok) sec._body.append(el('div', 'ol empty-line', 'عمل البرنامج ولم يطبع شيئًا.'));
    ui.setRunning(false);
    replEl.hidden = false;
    ui.updateTools();
    scrollSoon(true);
    // جولة المبتدئ (قطعة بتنشال، انظر قرارات/قطع.md): الناتج بينزل لآخره، وبلوحة قصيرة (الناتج تحت المحرر) كان عنوان الخطأ يطلع فوق وبيضل بس شرحه. ننزل لأول خطأ بدل الآخر
    const errAt = items[0];
    if (errAt) requestAnimationFrame(() => { const off = errAt.getBoundingClientRect().top - bodyEl.getBoundingClientRect().top; if (off < 0) bodyEl.scrollTop += off - 8; });
    // على اللمس ما بنركّز سطر «نهج›» بعد التشغيل: التركيز بيطلّع لوحة المفاتيح فوق الناتج اللي لسا ما انقرا
    if (!matchMedia('(pointer: coarse)').matches && (!document.activeElement || document.activeElement === document.body || bodyEl.contains(document.activeElement))) replView?.focus();
    ui.runDone?.(r0.src, result);
  }
  /** ملاحظة فيها نص حرفي (أمر، رسالة المترجم) وزر. */
  function noteWithAction(n) {
    const item = ui.noteItem(n.title, n.help);
    if (n.code) { const pre = el('pre', 'note-code', n.code); pre.dir = 'auto'; item.append(pre); }
    if (n.button) {
      const b = el('button', 'link', n.button);
      b.type = 'button';
      b.addEventListener('click', async () => {
        try { await n.act(); if (n.done) { b.textContent = n.done; setTimeout(() => { b.textContent = n.button; }, 1200); } }
        catch { /* الحافظة مرفوضة: النص ظاهر ويُحدَّد باليد */ }
      });
      item.append(b);
    }
    return item;
  }
  function stop() {
    if (run) { run.stopped = true; run.handle.stop(); return true; }
    if (evalCtx) { evalCtx.stopped = true; engine.stopEval(); return true; }
    return false;
  }

  // ───────────── «نهج›»: سطر الجلسة ─────────────
  let replView = null, block = [];       // block: أسطر الكتلة التي نجمعها
  const promptEl = replEl.querySelector('.repl-prompt');
  let lh = hist.line.length, lineDraft = '';
  const replHistory = new Compartment(); // بعد إرسال السطر السجل بيفضى: التراجع ما بيرجّع سطر انبعت
  const freshHistory = () => { replView.dispatch({ effects: replHistory.reconfigure([]) }); replView.dispatch({ effects: replHistory.reconfigure(history()) }); };
  const setReplDoc = (t) => { replView.dispatch({ changes: { from: 0, to: replView.state.doc.length, insert: t }, selection: { anchor: t.length } }); };
  function submitRepl() {
    if (run || evalCtx) return true;
    const line = replView.state.doc.toString();
    const inBlock = block.length > 0;
    if (!inBlock && !line.trim()) return true;
    const full = [...block, line].join('\n');
    // سطر فاضي داخل كتلة = نفّذ؛ سطر غير فاضي داخل كتلة أو كتلة ناقصة = كمّل
    const needMore = inBlock ? !!line.trim() : engine.isIncomplete(full);
    if (line.trim() || !inBlock) echoLine(line, inBlock);
    if (needMore) {
      block.push(line);
      const lead = (line.match(/^[ \t]*/) || [''])[0];
      const open = engine.isIncomplete(full) && !!line.trim() ? '    ' : '';
      promptEl.textContent = '…';
      setReplDoc(lead + open);
      freshHistory();
      return true;
    }
    block = [];
    promptEl.textContent = 'جرّب سطرًا›';
    setReplDoc('');
    freshHistory();
    pushHist('line', full.replace(/\n+$/, ''));
    lh = hist.line.length;
    execRepl(full.trim() ? full.replace(/\n+$/, '') + '\n' : '');
    return true;
  }
  function echoLine(line, cont) {
    const sec = sectionForRepl();
    const row = el('div', 'repl-in');
    const pr = el('span', 'repl-pr', cont || block.length ? '…' : 'نهج›');
    const code = el('span', 'repl-code');
    highlightInto(code, line);
    row.append(pr, ' ', code);
    sec._body.append(row);
    scrollSoon(true);
    ui.updateTools();
  }
  async function execRepl(src) {
    if (!src.trim()) return;
    const sec = sectionForRepl();
    const st = makeStream(sec._body);
    const ctx = { st, queue: [], asking: false, span: null, answer: (t) => engine.answerEval(t), stopped: false };
    evalCtx = ctx;
    replEl.classList.add('busy');
    ui.setRunning(true, true);
    const r = await engine.evalLine(src, { onOut: (t) => put(st, t), onAsk: () => showAsk(ctx) });
    freezeAsk(ctx);
    evalCtx = null;
    replEl.classList.remove('busy');
    ui.setRunning(false);
    if (r.value != null) { const v = appendNumbers(el('div', 'repl-val'), '= ' + r.value); v.dir = lineDir(r.value); sec._body.append(v); }
    const diags = r.diags || [];
    if (r.stopped || ctx.stopped) editorLine(sec._body, 'أُوقف', '');
    else if (r.timedOut) sec._body.append(ui.noteItem('توقّف السطر بعد ' + Math.round(engine.getLimit() / 1000) + ' ثوانٍ', ''));
    else if (r.launchError) sec._body.append(ui.noteItem('تعذّر بدء الجلسة', r.launchError));
    else if (r.needsInput) sec._body.append(ui.noteItem(`«${W('fn.ask')}» غير متاحة في الجلسة على المتصفح`, 'شغّل البرنامج بزر «شغّل» لتجيب عن الأسئلة.'));
    else diags.slice(0, 3).forEach((d) => sec._body.append(ui.errorItem(d, true)));
    ui.setStatus('');
    window.__lastEval = r;
    scrollSoon(true);
    ui.updateTools();
    replView.focus();
  }
  function replKeys() {
    const first = (v) => v.state.doc.lineAt(v.state.selection.main.head).number === 1;
    const last = (v) => v.state.doc.lineAt(v.state.selection.main.head).number === v.state.doc.lines;
    return keymap.of([
      { key: 'Enter', run: () => submitRepl() },
      { key: 'Shift-Enter', run: (v) => insertNewlineAndIndent(v) },
      { key: 'ArrowUp', run: (v) => { if (!first(v) || !hist.line.length) return false; if (lh === hist.line.length) lineDraft = v.state.doc.toString(); lh = Math.max(0, lh - 1); setReplDoc(hist.line[lh]); return true; } },
      { key: 'ArrowDown', run: (v) => { if (!last(v) || lh >= hist.line.length) return false; lh += 1; setReplDoc(lh === hist.line.length ? lineDraft : hist.line[lh]); return true; } },
      { key: 'Escape', run: () => { ui.focusEditor(); return true; } },
    ]);
  }
  const host = replEl.querySelector('.repl-input');
  replView = new EditorView({
    parent: host,
    state: EditorState.create({
      doc: '',
      extensions: [replKeys(), drawSelection(), replHistory.of(history()), EditorView.lineWrapping, arabicComma, bidiFor(linesMode()), nahjBasic,
        keymap.of([...historyKeymap, ...shiftArrows, ...defaultKeymap.filter((k) => k.key !== 'Mod-Enter')]),
        EditorView.contentAttributes.of({ 'aria-label': 'سطر نهج›', spellcheck: 'false' })],
    }),
  });
  window.__replView = replView;

  // ───────────── مسح ونسخ ─────────────
  function clearSheet() {
    for (const s of [...outEl.children]) if (!(run && s === run.sec)) s.remove();
    if (!outEl.children.length) { emptyEl.hidden = false; lastSec = null; } else lastSec = run.sec;
    block = []; promptEl.textContent = 'جرّب سطرًا›';
    if (!run) { ui.setStatus(''); ui.showDiags([]); }
    ui.updateTools(); ui.updateMore();
  }
  const plainText = () => [...outEl.querySelectorAll('.ol:not(.empty-line):not(.note-line), .repl-in, .repl-val')].filter((x) => !x.closest('.run.closed')).map((x) => (x.classList.contains('repl-in') ? x.textContent.replace(/^\S+\s/, '') : x.textContent)).join('\n');
  const hasOutput = () => outEl.children.length > 0;

  // ───────────── اختصارات ─────────────
  /** Ctrl+C: نسخ إن في تحديد، وإلا إيقاف (أو مسح سطر «نهج›» بلا برنامج). يرجّع true إن عالجه. */
  function ctrlC(e, selected) {
    if (selected) return false;
    if (run || evalCtx) { e.preventDefault(); stop(); return true; }
    if (replView.hasFocus) { e.preventDefault(); block = []; promptEl.textContent = 'جرّب سطرًا›'; setReplDoc(''); lh = hist.line.length; return true; }
    return false;
  }

  replEl.addEventListener('mousedown', (e) => { if (!e.target.closest('.cm-editor')) { e.preventDefault(); replView.focus(); } });
  return {
    start, stop, clearSheet, ctrlC, answerNow: (t) => { const c = run?.ctx.asking ? run.ctx : evalCtx?.asking ? evalCtx : null; if (c) commit(c, String(t)); return !!c; }, plainText, hasOutput, focusRepl: () => replView.focus(),
    get running() { return !!(run || evalCtx); },
    get asking() { return !!(run?.ctx.asking || evalCtx?.asking); },
    replView, hist, relayout: () => ui.updateMore(),
    get busy() { return !!run; },
    showReplAfterReset() { replEl.hidden = !!run; },
  };
}
