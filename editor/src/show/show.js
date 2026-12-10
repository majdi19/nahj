// «العرض» (قطعة): جولة على برنامج قصير (11 سطر) بخمس محطات: القيم الحيّة، بايثون، النشر، الوعد (سطر زيادة بيكسره)،
// وبعدها لعبة. ولا ناتج مكتوب سلفًا: كل محطة بتشغّل الشي الحقيقي («lang0 verify» بسطح المكتب).
// ملف لحاله (dist/show.js) بيتحمّل عند أول كبسة. البرنامج واللعبة من مجلد «أمثلة» (build.mjs بينسخهم لـdist/show/).
// ملفات المستخدم ما بتنلمس: العرض بيفتح لسان خاص فيه وبيسكّره بالخروج (إلا إذا المستخدم عدّل عليه).
// للشيل: احذف src/show، وأسطر «العرض» بـmain.js وindex.html وbuild.mjs وstyle.css (وsrc/verify وverify.rs مشتركين مع «تحقّق»).
import { W } from '../generated-words.js';
import { verifyReport } from '../verify/report.js';
import { badge, loadStyle, reportRows } from '../verify/view.js';

const BANK_NAME = 'حوالة.nahj';
const GAME_NAME = 'لعبتي.nahj';
const KIND = 'show';
const POLL_MS = 400;

const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const btn = (id, text, run, cls = 'txt') => { const b = el('button', cls, text); b.type = 'button'; b.dataset.show = id; b.onclick = run; return b; };

let S = null;          // حالة العرض الشغّال (null = مسكّر)
let sources = null;    // { tour, broken, game }
let panel = null, ctx = null, opening = false;

async function load() {
  const text = async (f) => {
    const r = await fetch('./show/' + f);
    if (!r.ok) throw new Error('ملف العرض ناقص');
    return ctx.normalizeText(await r.text());
  };
  const [tour, game] = await Promise.all([text('tour.nahj'), text('game.nahj')]);
  // محطة «الوعد»: نفس البرنامج وسطر واحد زيادة بيطلب أكتر من الرصيد
  return { tour, broken: tour.replace(/\n*$/, '') + '\nسامي = سحب 500 من سامي\n', game };
}

/** أمر «انشر» (قطعة src/publish): خطوته وزره بيبانوا بس إذا القطعة موجودة بهالنسخة */
const canPublish = () => !!ctx.registry.commands.get('publish');
const publish = (key) => {
  if (key === 'bank') setBank(sources.tour); else useTab(key);
  ctx.registry.commands.run('publish');
};

function stepList() {
  const verify = ctx.engine.isDesktop
    ? '«تحقّق» يفحص كل الأرقام الممكنة، لا ما جرّبناه فقط.'
    : 'وفي تطبيق سطح المكتب يثبت «تحقّق» الوعد لكل الأرقام الممكنة.';
  return [
    { id: 'live', title: 'القيم بجانب الكود', caption: 'حوالة صغيرة تعمل الآن، وبجانب كل سطر قيمته. غيّر رقمًا وانظر.' },
    { id: 'py', title: 'إلى بايثون (تجريبي)', caption: 'تحويل تجريبي لبرنامج الملف الواحد إلى بايثون.' },
    ...(canPublish() ? [{ id: 'publish', title: 'النشر', caption: 'ضغطة واحدة تجعله صفحة ويب ترسلها لمن تشاء.' }] : []),
    { id: 'verify', title: 'الوعد', caption: `أضفنا سطرًا أخيرًا: يريد سامي سحب 500 ومعه 70. شرط «${W('ctx.requires')}» أوقف البرنامج عنده. ${verify}` },
    { id: 'build', title: 'انظر ما تستطيع بناءه', caption: '«مقلاع النجوم»، مكتوبة كلها بنهج وتعمل الآن: صوّب بالأسهم، وأطلق بالمسافة.' },
  ];
}
const step = () => S.steps[S.at];

// ───────────── الألسنة ─────────────
const alive = (t) => !!t && ctx.tabs.list().includes(t);
/** لسان العرض (البنك أو اللعبة): بيتفتح إذا مش موجود، وبيصير الفعّال */
function useTab(key) {
  let t = S.tabs[key];
  if (!alive(t)) t = S.tabs[key] = ctx.tabs.open({ name: key === 'bank' ? BANK_NAME : GAME_NAME, text: key === 'bank' ? sources.tour : sources.game, kind: KIND });
  else ctx.tabs.activate(t);
  return t;
}
const bankText = () => (alive(S.tabs.bank) ? ctx.tabs.textOf(S.tabs.bank) : null);
const pristine = (text) => text === sources.tour || text === sources.broken || text === sources.game;

// ───────────── البرهان ─────────────
function cancelVerify() {
  if (!S || !S.running) return;
  S.running = false; S.seq++;
  ctx.invoke('verify_stop').catch(() => {});
}
async function runVerify() {
  useTab('bank');
  if (!ctx.engine.isDesktop || S.running) return;
  const src = bankText(), session = S, seq = ++session.seq;
  session.running = true; session.result = null; session.note = '';
  openPanel(); render();
  let raw;
  try { raw = await ctx.invoke('verify_source', { src }); } catch (e) { raw = { launchError: 'تعذّر تشغيل البرهان.' }; }
  if (S !== session || seq !== session.seq) return;
  session.running = false;
  session.result = { src, ...verifyReport(raw) };
  openPanel(); render();
}
/** لسان الحوالة بهالنص بالضبط. إذا المستخدم عدّل عليه بيضل ملفه، والنص المطلوب بلسان جديد */
function setBank(want) {
  useTab('bank');
  const text = bankText();
  if (text === want) return;
  cancelVerify();
  if (pristine(text)) {
    const view = ctx.view();
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: want } });
    return;
  }
  S.tabs.bank.kind = 'file';
  S.tabs.bank = ctx.tabs.open({ name: BANK_NAME, text: want, kind: KIND });
}

// ───────────── لوحة البرهان (بتغطي جسم الناتج) ─────────────
function openPanel() {
  panel.hidden = false;
  ctx.registry.panels.opened('show-verify');
}
function closePanel() {
  if (panel.hidden) return;
  panel.hidden = true;
  ctx.registry.panels.closed('show-verify');
}
function renderPanel() {
  panel.replaceChildren();
  const head = el('div', 'sv-head');
  panel.append(head);
  const say = (text) => panel.append(el('p', 'sv-say', text));
  if (!ctx.engine.isDesktop) {
    head.append(el('strong', '', 'البرهان'));
    say('البرهان يحتاج تطبيق سطح المكتب: فيه برنامج برهان لا يعمل في المتصفح. افتح «العرض» من التطبيق لتراه يعمل.');
    return;
  }
  if (S.running) { head.append(badge('busy', 'جارٍ البرهان…')); return; }
  const r = S.result;
  if (!r) { head.append(el('strong', '', 'البرهان')); say(S.note || 'اضغط «تحقّق».'); return; }
  if (r.src !== bankText()) { head.append(badge('stale', 'النص تغيّر')); say('هذه النتيجة لنص أقدم. تحقّق من جديد.'); return; }
  head.append(badge(r.kind));
  panel.append(...reportRows(r.rows, (line, col) => { useTab('bank'); ctx.jumpTo(line, col); }));
}

// ───────────── الشريط ─────────────
function actions() {
  const s = step().id, out = [];
  if (s === 'live') out.push(btn('run', 'أعد التشغيل', () => { useTab('bank'); ctx.runProgram(); }, 'primary'));
  if (s === 'verify' && ctx.engine.isDesktop) {
    const text = bankText();
    if (S.running) out.push(btn('cancel', 'إلغاء', () => { cancelVerify(); S.note = 'أُلغي البرهان.'; render(); }, 'stop'));
    else {
      const r = S.result && S.result.src === text ? S.result : null;
      if (!r || r.kind !== 'proved') out.push(btn('verify', 'تحقّق', runVerify, r?.kind === 'failed' ? 'txt' : 'primary'));
    }
  }
  if (s === 'py') out.push(btn('py', 'حوّل إلى بايثون (تجريبي)', showPython, 'primary'));
  if (s === 'publish') out.push(btn('publish', 'انشر', () => publish('bank'), 'primary'));
  if (s === 'build') {
    out.push(btn('play', 'أعد اللعب', () => playGame(), 'primary'));
    if (canPublish()) out.push(btn('publish-game', 'انشر اللعبة', () => publish('game')));
  }
  return out;
}
function render() {
  if (!S) return;
  const bar = S.bar, s = step();
  bar.dataset.step = s.id;
  bar.querySelector('.sb-num').textContent = `جولة ${S.at + 1}/${S.steps.length}`;
  bar.querySelector('.sb-title').textContent = s.title;
  bar.querySelector('.sb-cap').textContent = typeof s.caption === 'function' ? s.caption() : s.caption;
  bar.querySelector('.sb-actions').replaceChildren(...actions());
  const prev = bar.querySelector('[data-show="prev"]'), next = bar.querySelector('[data-show="next"]');
  prev.disabled = S.at === 0;
  next.textContent = S.at === S.steps.length - 1 ? 'إنهاء' : 'التالي';
  if (s.id === 'verify' && !panel.hidden) renderPanel();
}
function playGame() {
  useTab('game');
  ctx.cons.stop();
  ctx.runProgram();
  document.getElementById('stage-canvas')?.focus();
}
/** كود بايثون: أول دالة من البرنامج (مش أسطر المساعدة اللي قبلها) */
async function showPython() {
  useTab('bank');
  const session = S;
  window.__lastPython = null;
  ctx.registry.commands.run('topy');
  for (let i = 0; i < 100 && S === session; i++) {
    const line = [...document.querySelectorAll('#py-code .cm-line')].find((l) => l.textContent.startsWith('def ') && !l.textContent.startsWith('def _'));
    if (line) { line.scrollIntoView({ block: 'start' }); return; }
    await new Promise((r) => setTimeout(r, 50));
  }
}
function enterStep() {
  const s = step().id;
  closePanel();
  ctx.py.close(false); ctx.guide.close(false);
  if (s !== 'build') ctx.game.hide();
  // بمحطة الوعد القيم الحيّة مطفية: الخطأ بيبان مرة وحدة، بالناتج
  ctx.holdLive(s !== 'build' && s !== 'verify');
  if (s === 'build') playGame();
  else setBank(s === 'verify' ? sources.broken : sources.tour);
  if (s !== 'build') ctx.reveal(1);
  if (s === 'live' || s === 'verify') { ctx.cons.clearSheet(); ctx.runProgram(); }
  S.seen = '';
  render();
}
function go(d) {
  if (!S) return;
  cancelVerify();
  const to = S.at + d;
  if (to >= S.steps.length) { closeShow(); return; }
  if (to < 0) return;
  S.at = to;
  enterStep();
}
/** كل POLL_MS وهو مفتوح بس: نتيجة البرهان ما بتضل «مُثبت» على نص تغيّر، وزر «شغّل» بيرجّع الناتج لقدّام */
function poll() {
  if (!S) return;
  if (!panel.hidden && ctx.cons.running) closePanel();
  if (step().id !== 'verify') return;
  const now = String(bankText());
  if (now !== S.seen) { const first = S.seen === ''; S.seen = now; if (!first) render(); }
}

function makeBar() {
  const bar = el('div', 'showbar');
  bar.id = 'show-bar';
  bar.setAttribute('role', 'region'); bar.setAttribute('aria-label', 'العرض');
  const text = el('div', 'sb-text');
  const head = el('div', 'sb-head');
  head.append(el('span', 'sb-num'), el('strong', 'sb-title'));
  const cap = el('div', 'sb-cap'); cap.setAttribute('role', 'status');
  text.append(head, cap);
  bar.append(text, el('div', 'sb-actions'), btn('prev', 'السابق', () => go(-1)), btn('next', 'التالي', () => go(1)), btn('exit', 'خروج', () => closeShow()));
  document.getElementById('app').before(bar);
  return bar;
}

function setup() {
  if (panel) return;
  const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href: './show.css' });
  document.head.append(link);
  loadStyle();
  panel = el('section', 'show-verify sv-out');
  panel.id = 'show-verify'; panel.hidden = true; panel.setAttribute('aria-label', 'البرهان');
  document.querySelector('.col-out').append(panel);
  ctx.registry.panels.add({ id: 'show-verify', title: 'البرهان', place: 'out', cover: true, group: 'out', open: () => openPanel(), close: () => closePanel(), isOpen: () => !panel.hidden });
  ctx.registry.commands.add({ id: 'show.exit', name: 'العرض: اخرج منه', group: 'عرض', run: () => closeShow(), when: () => !!S });
}

export async function openShow(context) {
  ctx = context;
  if (S || opening) return;
  opening = true;
  try {
    sources ||= await load();
    setup();
    // اللي كان مفتوح قبل العرض، حتى نرجّعه
    const tabs = ctx.tabs;
    const before = {
      left: tabs.paneTab(0), right: tabs.paneTab(1), focus: tabs.focus,
      zen: ctx.layout.zen.on, guide: ctx.guide.isOpen(), py: ctx.py.isOpen(),
    };
    await ctx.quiet(); // برنامج شغّال أو تتبّع أو لعبة: بيوقفوا
    ctx.guide.close(false); ctx.py.close(false);
    if (tabs.hasSplit()) tabs.closeSplit();
    if (before.zen) ctx.layout.zen.set(false);
    // ألسنة عرض ضلّت من مرة سابقة (تسكّر التطبيق بنصّه) وما انلمست: بنعيد استعمالها
    const left = {};
    for (const t of [...tabs.list()]) {
      if (t.kind !== KIND) continue;
      const text = tabs.textOf(t);
      if (text === sources.game) left.game = t;
      else if (text === sources.tour) left.bank = t;
      else if (text === sources.broken) await tabs.close(t, { force: true });
    }
    document.documentElement.dataset.show = 'on';
    ctx.lockRun(true); // زر التشغيل فوق مطفي طول الجولة: أزرار الشريط هي اللي بتشغّل
    S = { at: 0, steps: stepList(), tabs: left, before, seq: 0, running: false, result: null, note: '', seen: '', bar: makeBar(), timer: setInterval(poll, POLL_MS) };
    enterStep();
    ctx.remeasure();
  } finally { opening = false; }
}

export async function closeShow() {
  if (!S) return;
  cancelVerify();
  const session = S;
  S = null;
  opening = true; // ما بينفتح من جديد قبل ما يخلص الترجيع
  clearInterval(session.timer);
  session.bar.remove();
  panel.hidden = true; ctx.registry.panels.closed('show-verify');
  await ctx.quiet();
  ctx.py.close(false); ctx.guide.close(false);
  ctx.holdLive(false);
  ctx.cons.clearSheet();
  delete document.documentElement.dataset.show;
  ctx.lockRun(false);
  const { tabs } = ctx, { before } = session;
  if (alive(before.left)) tabs.activate(before.left);
  let kept = false;
  for (const t of Object.values(session.tabs)) {
    if (!alive(t)) continue;
    if (pristine(tabs.textOf(t))) await tabs.close(t, { force: true });
    else { t.kind = 'file'; kept = true; } // المستخدم كتب فيه: صار ملفه
  }
  if (alive(before.right) && alive(before.left) && !tabs.hasSplit()) {
    tabs.activate(before.left);
    ctx.openSplit(before.right);
    tabs.focusPane(before.focus);
  }
  if (before.zen) ctx.layout.zen.set(true);
  if (before.guide) ctx.registry.panels.open('guide');
  else if (before.py) ctx.registry.panels.open('py');
  ctx.remeasure();
  ctx.view().focus();
  opening = false;
  if (kept) ctx.flash('بقي ملف العرض مفتوحًا لأنك عدّلته');
}

export const isOpen = () => !!S;
