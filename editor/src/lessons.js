// «دروس»: 12 درس. لوحة فوق المحرر؛ «شغّل» هو الفحص (lesson-check.js). كل درس بيحفظ نصه لحاله، والتقدم بـlocalStorage.
import { LESSONS } from './generated-lessons.js';
import { checkStep } from './lesson-check.js';
import { appendCode, highlightInto } from './lang-mode.js';

const HINT_AFTER = 2, SOLUTION_AFTER = 4;

export function initLessons(o) {
  const { view, store, engine, btn, panel, el, EXAMPLES, openExample, open } = o;
  let mem = { done: [], texts: {}, fails: {} }; // إذا التخزين مسكّر: كل إشي بيشتغل لحد ما تتسكّر الصفحة
  let failed = false; // آخر كتابة ما انحفظت (تخزين مليان أو مسكّر): اللي بالذاكرة أحدث من المخزّن، ما بنقرا فوقه
  const load = () => {
    if (failed) return mem;
    try {
      const d = JSON.parse(store.get('lessons') || 'null');
      if (d && Array.isArray(d.done) && d.texts && d.fails) mem = d;
    } catch { /* محفوظ خربان: بنكمّل باللي بالذاكرة */ }
    return mem;
  };
  const put = (fn) => { const d = load(); fn(d); mem = d; failed = !store.set('lessons', JSON.stringify(d)); return !failed; };
  let cur = 0, stored = false, opening = 0, token = 0, pendingSrc = null, refs = {};
  const step = (id) => LESSONS[id - 1];
  const doc = () => view.state.doc.toString();
  const isDone = (id) => load().done.includes(id);
  const unlocked = (id) => id === 1 || isDone(id) || isDone(id - 1);
  const nextOpen = () => LESSONS.find((s) => !isDone(s.id))?.id || 0;
  const button = (cls, text, fn) => { const b = el('button', cls, text); b.type = 'button'; b.onclick = fn; return b; };

  /** نص فيه كود بين « »: الكود بخط الكود. */
  function rich(tag, cls, text) {
    const n = el(tag, cls);
    for (const p of text.split(/(«[^»]*»)/)) {
      if (p.startsWith('«')) n.append('«', appendCode(el('code', 'l-code'), p.slice(1, -1)), '»');
      else if (p) n.append(p);
    }
    return n;
  }
  function codeBlock(text) {
    const box = el('div', 'l-src');
    for (const l of text.split('\n')) {
      const d = el('div', 'l-line'), lead = l.match(/^ */)[0].length;
      // إنجليزي صرف: LTR بس مفروش على اليمين وإزاحته على اليمين، متل المحرر
      d.style.paddingRight = lead * 0.55 + 'em'; d.style.textAlign = 'right';
      highlightInto(d, l.slice(lead));
      box.append(d);
    }
    return box;
  }

  function render() {
    const s = step(cur);
    panel.hidden = !s;
    btn.setAttribute('aria-expanded', String(!!s));
    panel.replaceChildren();
    refs = {};
    if (!s) return;
    const head = el('div', 'l-head');
    head.append(rich('h2', 'l-title', `الدرس ${s.id} من ${LESSONS.length} · «${s.title}»`));
    const dots = el('div', 'l-dots'); dots.setAttribute('role', 'group'); dots.setAttribute('aria-label', 'الدروس');
    for (const x of LESSONS) {
      const b = button('l-dot' + (isDone(x.id) ? ' done' : '') + (x.id === s.id ? ' cur' : ''), '', () => go(x.id));
      b.disabled = !unlocked(x.id);
      if (x.id === s.id) b.setAttribute('aria-current', 'step');
      b.title = `الدرس ${x.id}: ${x.title}` + (isDone(x.id) ? ' (مكتمل)' : b.disabled ? ' (مقفل)' : '');
      b.setAttribute('aria-label', b.title);
      dots.append(b);
    }
    head.append(dots, el('span', 'grow'), button('txt', 'إغلاق', () => { closePanel(); view.focus(); }));
    const ex = el('div', 'l-ex'), c1 = el('div'), c2 = el('div'), outBox = el('div', 'l-out');
    for (const l of s.exampleOut.split('\n')) { const d = el('div', 'l-line', l); d.dir = 'rtl'; outBox.append(d); }
    c1.append(el('div', 'l-cap', 'مثال'), codeBlock(s.example));
    c2.append(el('div', 'l-cap', 'الناتج'), outBox);
    ex.append(c1, c2);
    const task = el('div', 'l-task'); task.append(el('strong', '', 'المطلوب'), rich('span', '', s.task));
    const res = el('div', 'l-res'); res.setAttribute('role', 'status'); res.setAttribute('aria-live', 'polite');
    refs = { res, more: el('div', 'l-more'), help: el('div', 'l-help') };
    const foot = el('div', 'l-foot'); foot.append(task, res, refs.more, refs.help); // بيضل ظاهر لما اللوحة أضيق من محتواها
    const body = el('div', 'l-body'); body.append(head, ...s.explain.map((l) => rich('p', 'l-exp', l)), ex);
    panel.append(body, foot);
    if (isDone(s.id)) success(false); else helpers();
  }

  function setRes(text, cls) {
    if (!refs.res) return;
    refs.res.className = 'l-res' + (cls ? ' ' + cls : '');
    refs.res.replaceChildren(...rich('span', '', text).childNodes);
  }
  function helpers() {
    if (!refs.more || isDone(cur)) return;
    const n = load().fails[cur] || 0, s = step(cur);
    refs.more.replaceChildren();
    if (n >= HINT_AFTER) refs.more.append(button('txt l-hint', 'تلميح', () => refs.help.replaceChildren(rich('p', 'l-exp', s.hint))));
    if (n >= SOLUTION_AFTER) refs.more.append(button('txt l-sol', 'أرني الحل', () => refs.help.replaceChildren(codeBlock(s.solution), el('p', 'l-exp', 'اكتبه بيدك وشغّله ليُفتح الدرس التالي.'))));
  }
  /** سطر النجاح وزر اللي بعدها. fresh: نجح هلأ. */
  function success(fresh, msg = '') {
    const last = cur === LESSONS.length;
    refs.help.replaceChildren(); refs.more.replaceChildren();
    if (last && !nextOpen()) {
      setRes(fresh ? 'أحسنت! أنهيت كل الدروس، وصرت تكتب برامج وتجعلها تفي بوعودها. مبارك!' : 'أنهيت كل الدروس. مبارك!', 'ok');
      refs.more.append(el('span', 'l-cap', 'جرّب الآن:'));
      for (const e of EXAMPLES.slice(0, 3)) refs.more.append(button('link l-go', e.title, () => openExample(e)));
      return refs.more.querySelector('.l-go');
    }
    setRes(fresh ? 'أحسنت! ' + msg : 'انتهى هذا الدرس.', 'ok');
    if (last) return null;
    const b = button('primary l-next', `الدرس ${cur + 1} من ${LESSONS.length}`, () => go(cur + 1));
    refs.more.append(b);
    return b;
  }

  /** حفظ نص الخطوة الحالية. */
  function save() {
    if (!cur || opening) return;
    const t = doc();
    stored = put((d) => { d.texts[cur] = t; d.at = cur; });
  }
  /** هل نص المحرر الحالي كله محفوظ بخطوته؟ */
  function saved() { if (!cur) return false; save(); return stored; }
  async function go(id) {
    if (!step(id) || !unlocked(id)) return;
    if (id === cur) { view.focus(); return; }
    save();
    engine.warmHidden();
    await open(load().texts[id] ?? step(id).start, `الدرس ${id} - ${step(id).title}.nahj`, id); // بيرجع بـdocLoaded(id)، إلا إذا المستخدم قال لأ
  }
  /** main.js: نص جديد رح ينحط بالمحرر. lesson = رقم الخطوة، أو 0 لملف أو مثال. */
  function docLoaded(lesson) {
    if (cur !== lesson) save();
    cancel();
    cur = lesson;
    opening++; // التغيير لسا رح يصير: ما نحفظ نص الملف القديم على الخطوة الجديدة
    queueMicrotask(() => { opening--; if (cur) put((d) => { d.at = cur; }); });
    render();
  }
  function closePanel() { save(); cancel(); cur = 0; render(); o.closed?.(); }
  /** تبديل تبويب: لوحة الدرس بتظهر لتبويب الدرس وبتغيب لغيره (النص ما بينلمس: التبويب هو اللي بيحمله) */
  function show(lesson) { cancel(); cur = lesson; render(); if (cur) put((d) => { d.at = cur; }); }
  function cancel() { token++; pendingSrc = null; engine.stopHidden(); }

  function runStarted() {
    if (!cur) return;
    cancel(); save();
    pendingSrc = doc();
    if (isDone(cur)) success(false); else setRes('', '');
  }
  async function runDone(src, r) {
    if (!cur || pendingSrc !== src) return;
    const my = ++token, id = cur;
    pendingSrc = null;
    const slow = setTimeout(() => { if (my === token) setRes('جارٍ الفحص…', ''); }, 250);
    const v = await checkStep(step(id), src, r, engine.runHidden).catch(() => ({ ok: false, skip: true, msg: 'تعذّر الفحص هذه المرة. شغّل مرة أخرى.' }));
    clearTimeout(slow);
    if (my !== token || v.aborted) return;
    window.__lastCheck = v;
    if (v.ok) {
      put((d) => { if (!d.done.includes(id)) d.done.push(id); d.fails[id] = 0; });
      render();
      const b = success(true, v.msg);
      if (b && doc() === src) b.focus(); // Enter بيكمّل؛ إذا رجع يكتب ما بنسحب المؤشر
      return;
    }
    if (!v.skip) put((d) => { d.fails[id] = (d.fails[id] || 0) + 1; });
    helpers();
    setRes(v.msg, 'bad');
    refs.more.querySelector('.l-next')?.classList.add('quiet'); // خطوة خالصة انعادت بغلط: الأخضر المعبّى ما بيجي تحت سطر أحمر
  }

  function start() { return go(nextOpen() || load().at || 1); }
  const toggle = () => { if (cur) { closePanel(); view.focus(); } else start(); }; // الزر بيناديه عبر أمر «lessons» بالسجل

  // رجوع بعد تحديث الصفحة: المسودة كانت خطوة
  if (step(o.resume) && unlocked(o.resume)) { cur = o.resume; engine.warmHidden(); render(); }

  return { go, start, toggle, save, saved, docLoaded, show, runStarted, runDone, close: closePanel, get current() { return cur; }, get failed() { return failed; }, get progress() { return load(); }, LESSONS };
}
