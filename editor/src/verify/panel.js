// «تحقّق» (قطعة، سطح المكتب بس): بيثبت شروط دوال الملف الحالي بـ«lang0 verify» وZ3، والنتيجة بلوحة فوق الناتج.
// ملف لحاله (dist/verify-panel.js) بيتحمّل عند أول استعمال. ما إله دخل بمسار الكتابة: وهو مفتوح بس، مؤقّت بيقارن
// مستند المحرر بالمستند اللي انفحص (Text.eq)، فأي تعديل بيخلّي النتيجة «قديمة».
// الخلفية والرسم مشتركين مع «العرض»: src-tauri/src/verify.rs وreport.js وview.js وverify.css.
// للشيل: احذف هالملف، وكتلة «تحقّق» بـmain.js، وسطرها بـbuild.mjs (والمشترك بيضل طول ما «العرض» موجود).
import { W, SPELLINGS } from '../generated-words.js';
import { verifyReport } from './report.js';
import { el, badge, loadStyle, reportRows, problemRows } from './view.js';

const ID = 'verify';
const POLL_MS = 250;
let ctx = null, panel = null, timer = 0, seq = 0;
/** { tab, doc, started } وهو شغّال، و{ tab, doc, report, imports } بعدها */
let run = null;
let seen = '';

/** أسماء «استخدم» اللي مش وحدة جاهزة بالمحرك: المتحقق ما بيقرأ اللي جوّاها */
function importsOf(src) {
  const strip = (s) => s.normalize('NFC').replace(/[ً-ْـ]/g, '');
  const code = strip(src.replace(/"(?:[^"\\\n]|\\.)*"?|(?:#|--)[^\n]*/g, (m) => (m[0] === '"' ? '""' : '')));
  const use = [...new Set(SPELLINGS('kw.use').map(strip))].join('|');
  const native = new Set(['mod.files', 'mod.math', 'mod.bits', 'mod.memory', 'mod.danger'].map((id) => strip(W(id))));
  const found = [...code.matchAll(new RegExp(`^[ \\t]*(?:${use})[ \\t]+([^\\s]+)`, 'gmu'))].map((m) => m[1]);
  return [...new Set(found)].filter((n) => !native.has(n));
}

const alive = (tab) => ctx.tabs.list().includes(tab);
const shown = () => run && ctx.tabs.active === run.tab;
const fresh = () => shown() && ctx.view().state.doc.eq(run.doc);

function cancel() {
  if (!run || run.report) return;
  seq++;
  run.report = verifyReport({ stopped: true });
  ctx.invoke('verify_stop').catch(() => {});
}

async function start() {
  // طلب جديد بيلغي اللي قبله (ومنستنى الإلغاء يوصل قبل ما نبدأ)
  if (run && !run.report) {
    seq++;
    await ctx.invoke('verify_stop').catch(() => {});
    if (panel.hidden) return; // انسكّرت وإحنا مستنّيين
  }
  const view = ctx.view(), doc = view.state.doc, src = doc.toString(), me = ++seq;
  const job = (run = { tab: ctx.tabs.active, doc, imports: importsOf(src), started: Date.now(), report: null });
  render();
  let raw;
  try { raw = await ctx.invoke('verify_source', { src }); } catch { raw = { launchError: 'تعذّر تشغيل البرهان.' }; }
  if (seq !== me || run !== job) return;
  job.report = verifyReport(raw);
  render();
}

const where = (line, col) => {
  if (!run || !alive(run.tab)) return;
  ctx.tabs.activate(run.tab);
  ctx.jumpTo(line, col);
};

const action = (id, text, cls, onclick) => { const b = el('button', cls, text); b.type = 'button'; b.dataset.verify = id; b.onclick = onclick; return b; };
const secondsSince = (t) => Math.floor((Date.now() - t) / 1000);
const busyText = () => (secondsSince(run.started) >= 2 ? `جارٍ البرهان… ${secondsSince(run.started)} ث` : 'جارٍ البرهان…');
const stateKey = () => (!run ? 'none' : !run.report ? 'busy' : `${alive(run.tab)}|${!!shown()}|${!!fresh()}`);

function render() {
  if (!panel || panel.hidden || !run) return;
  seen = stateKey();
  const top = el('div', 'sv-top');
  const name = ctx.putName(el('span', 'sv-file'), run.tab.name); // من main.js: filename.js بيجرّ CodeMirror كله
  top.append(el('strong', '', 'تحقّق'), name, el('span', 'grow'), action('close', 'إغلاق', 'txt', () => ctx.registry.panels.close(ID, true)));
  const head = el('div', 'sv-head');
  head.setAttribute('role', 'status');
  const body = el('div', 'sv-body');
  const warn = (text) => body.append(el('p', 'sv-warn', text));
  const buttons = el('div', 'sv-actions');
  const r = run.report;
  if (!r) {
    head.append(badge('busy', busyText()));
    body.append(el('p', 'sv-say', 'لا يُشغَّل البرنامج: نبرهن الشروط لكل الأعداد الممكنة.'));
    buttons.append(action('cancel', 'إلغاء', 'stop', () => { cancel(); render(); }));
  } else {
    buttons.append(action('again', 'تحقّق من جديد', 'primary', start));
    if (!shown()) {
      head.append(badge('stale', 'ملف آخر'));
      warn(alive(run.tab) ? 'هذه نتيجة ملف آخر، لا الملف المعروض الآن. الزر أدناه يفحص المعروض.' : 'أُغلق الملف الذي فُحص.');
    } else if (!fresh()) {
      head.append(badge('stale', 'نتيجة قديمة'));
      warn('تغيّر النص بعد الفحص. تحقّق من جديد.');
      const old = el('div', 'sv-old');
      old.append(...reportRows(problemRows(r.rows), where));
      body.append(old);
    } else {
      head.append(badge(r.kind));
      if (run.imports.length && r.kind !== 'error') {
        const names = run.imports.map((n) => `«${n}»`).join(` ${W('kw.and')}`);
        warn(`يستورد الملف ${names}. يفحص «تحقّق» دوال هذا الملف فقط، ولا يقرأ دوال ${names} أو يفحصها. عند الاستيراد قد تظهر «تعذّر التحقق» لدالة تستدعي دالة أخرى، حتى من الملف نفسه.`);
      }
      body.append(...reportRows(r.rows, where));
      if (r.kind === 'empty') body.append(el('p', 'sv-say', `«تحقّق» يفحص الدوال التي لها شروط: تحت سطر «${W('kw.define')}» اكتب «${W('ctx.requires')}» (ما يجب أن يصحّ قبلها) أو «${W('ctx.ensures')}» (ما تَعِد به الدالة).`));
    }
  }
  panel.replaceChildren(top, head, body, buttons);
}

function poll() {
  if (!run) return;
  if (stateKey() !== seen) render();
  else if (!run.report) { const b = panel.querySelector('.sv-badge'); if (b.textContent !== busyText()) b.textContent = busyText(); }
}

function open() {
  panel.hidden = false;
  clearInterval(timer);
  timer = setInterval(poll, POLL_MS);
  ctx.registry.panels.opened(ID);
}
/** تسكير اللوحة (زرها، Esc، لوحة تانية، تشغيل البرنامج) بيلغي الفحص الشغّال: ما في برهان شغّال بالخفاء */
function close(refocus) {
  if (!panel || panel.hidden) return;
  cancel();
  clearInterval(timer);
  panel.hidden = true;
  panel.replaceChildren();
  ctx.registry.panels.closed(ID);
  if (refocus) ctx.view().focus();
}

function setup() {
  if (panel) return;
  loadStyle();
  panel = el('section', 'sv-out verify-panel');
  panel.id = 'verify-panel'; panel.hidden = true; panel.setAttribute('aria-label', 'تحقّق');
  document.querySelector('.col-out').append(panel);
  ctx.registry.panels.add({ id: ID, title: 'تحقّق', place: 'out', cover: true, group: 'out', open: () => { open(); if (!run) start(); else render(); }, close: (r) => close(r), isOpen: () => !panel.hidden });
}

/** الأمر نفسه: يفتح اللوحة ويفحص الملف الحالي */
export function verifyCurrent(context) {
  ctx = context;
  setup();
  ctx.before();
  open();
  return start();
}
