// مِداد: CodeMirror 6 + محرّك تشغيل (أصلي بسطح المكتب، WASM بالمتصفح). الواجهة عربية (RTL).
import { Compartment, EditorState, EditorSelection, StateEffect, StateField, RangeSet } from '@codemirror/state';
import { EditorView, Decoration, WidgetType, GutterMarker, keymap, lineNumbers, lineNumberMarkers, highlightActiveLine, highlightActiveLineGutter, drawSelection } from '@codemirror/view';
import { indentUnit, bracketMatching } from '@codemirror/language';
import { defaultKeymap, history, historyKeymap, indentWithTab, undo, redo } from '@codemirror/commands';
import { search, searchKeymap, openSearchPanel } from '@codemirror/search';
import { EXAMPLES as ALL_EXAMPLES } from './generated-lang.js';
import { nahwLanguage, bidiFor, lineDir, arabicComma, createSearchPanel, appendCode } from './lang-mode.js';
import { gutterSelect, multiEditing } from './editing.js';
import { initSettings } from './settings.js';
import { initGuide } from './guide.js';
import { createLearn } from './learn.js';
import { initPy } from './pyview.js';
import { toggleForm } from './form.js';
import * as engine from './engine.js';
import { initConsole } from './console.js';
import { x64Libs, x64Runner } from './x64-run.js';
import { initGame } from './game.js';
import { initHover } from './hover.js';
import { initLessons } from './lessons.js';
import { mountLearnPage, scrollToExamples } from './learn-page.js';
import { W } from './generated-words.js';
import { createRegistry } from './registry.js';
import { createKeymap } from './keys.js';
import { registerCommands } from './commands.js';
import { completeExtension, openSuggest } from './complete.js';
import { pairsExtension } from './pairs.js';
import { indentGuides } from './indent-guides.js';
import { emptyHintExtension } from './empty-hint.js';
import { initPhone, dropKeyboard, touch } from './phone.js';
import { initTabs } from './tabs.js';
import { askChoice } from './dialog.js';
import { initPalette } from './palette.js';
import { initLayout } from './layout.js';
import { initSettingsUI } from './settings-ui.js';
import { initExplorer } from './explorer.js';
import { restoreMirror, mirrorSet } from './mirror.js';
import { createLinter } from './lint-bg.js';
import { fixFor } from './fix-hints.js';
import { IDLE_MS, setErrors, releaseHold, diagnostics, shownDiags, heldLines, isHeld, holding, annotate, fixNode, kindOf } from './diag-view.js';
import { shiftArrows } from './shift-arrows.js';
import { putName, plainName } from './filename.js';
import { liveValues, initLiveValues, holdLiveValues } from './live-values.js';
import { initDebugger } from './debug.js';
import { blocksExtension, blocksField, initBlockMap } from './blocks.js';
import { colourSwatches, colourAtCursor, pickColourAtCursor } from './colour-picker.js';

const $ = (id) => document.getElementById(id);
const root = document.documentElement;
const params = new URLSearchParams(location.search);
const store = {
  get(k) { try { return localStorage.getItem('nahj.' + k); } catch { return null; } },
  /** false: التخزين غير متاح أو مليان */
  set(k, v) { try { localStorage.setItem('nahj.' + k, v); } catch { return false; } mirrorSet(k, v); return true; },
};
// المفسّر بيتحمّل بالتوازي مع الاسترجاع وبناء الواجهة (بيستنّاه «بدء التشغيل» بالآخر، وهناك بينعرض الخطأ)
const checkerLoad = engine.loadChecker();
checkerLoad.catch(() => {});
// بعد قتل المتصفح ممكن localStorage يرجع قديم: بنرجّع الأحدث من النسخة الثانية قبل ما نقرا إشي (mirror.js)
if (!params.has('first')) await restoreMirror(); else restoreMirror();

// لا نعرض مثالًا لا يشتغل بهذا الإصدار: أمثلة بايثون بسطح المكتب فقط. الأرقام بتنعطى بعد التصفية، فما بتنط
// «برامج تبنيها» أول وبعدها ميزات اللغة (صفحة «تعلّم»)، والترقيم بيمشي على هالترتيب
const build = (e) => (e.kind === 'build' ? 0 : 1);
const EXAMPLES = ALL_EXAMPLES.filter((e) => engine.isDesktop || !e.needs).sort((a, b) => build(a) - build(b)).map((e, i) => {
  const num = String(i + 1).padStart(2, '0');
  return { ...e, num, name: e.name.replace(/^\d+/, num) };
});

// ───────────── المظهر: الوضع (يتبع النظام، والاختيار يُحفظ) والخط والحجم والألوان (settings.js) ─────────────
const sysDark = matchMedia('(prefers-color-scheme: dark)');
const effectiveTheme = () => { const t = root.dataset.theme; return t === 'dark' || t === 'contrast' ? 'dark' : t ? 'light' : (sysDark.matches ? 'dark' : 'light'); };
const toggleTheme = () => settings.set({ theme: effectiveTheme() === 'dark' ? 'light' : 'dark' });
// تغيّر الخط أو حجمه أو تباعد السطور: نجبر CodeMirror على إعادة قياس ارتفاع السطر (يفعل الشيء نفسه بعد تحميل الخطوط)،
// وإلا بقيت أرقام السطور على ارتفاع قديم ولم تحاذِ النص.
function remeasureEditor() {
  for (const v of window.__views?.() || []) {
    v.viewState.mustMeasureContent = 'refresh';
    v.requestMeasure();
    document.fonts?.ready?.then(() => { v.viewState.mustMeasureContent = 'refresh'; v.requestMeasure(); });
  }
}
const bidiMode = new Compartment();
const historyMode = new Compartment(); // نص جديد بمكان القديم (loadText) = سجل تراجع جديد
/** يفضّي سجل التراجع: التراجع ما بيرجّع نص ملف تاني */
const freshHistory = (v) => { v.dispatch({ effects: historyMode.reconfigure([]) }); v.dispatch({ effects: historyMode.reconfigure(history()) }); };
const suggestMode = new Compartment(); // قائمة الاقتراح (complete.js): قطعة، الإعداد suggest بيشغّلها أو بيشيلها
const COMPLETE = completeExtension();
// الأقسام الملوّنة وخريطتها (blocks.js): قطعة، الإعداد blocks بيشغّلها أو بيشيلها
const blocksMode = new Compartment();
const BLOCKS = blocksExtension((v) => blockMap.render(v));
// السجلات: أوامر وإعدادات ولوحات (registry.js). الجسم المغطّى = ناتج البرنامج حين تفتح لوحة «الدليل» أو «بايثون» فوقه
const registry = createRegistry({ hostFor: (cover) => { bodyEl.hidden = cover; syncPanelTabs(); updateMore(); } });
// بطاقة البداية (الناتج الفاضي): بتقول شو الخطوة الجاية حسب الملف
function syncStartCard() {
  const welcome = focusedV.state.doc.toString() === ex1.src;
  const press = `«${runBtn.textContent.trim()}»`; // اسم الزر من الزر نفسه: «شغّل» كلمة بجدول اللغة كمان، وما بتنكتب هون
  $('empty-t').textContent = welcome ? `هذا برنامج يسألك عن اسمك. اضغط ${press}.` : `اكتب برنامجك ثم اضغط ${press}. يظهر الناتج هنا.`;
}
// تبويبات عمود اليسار «الناتج · تعلّم · الدليل»: المختار هو اللوحة المفتوحة (بايثون و«تحقّق» بيغطّوا بلا تبويب)
function syncPanelTabs() {
  const on = registry.panels.isOpen('learn') ? 'learn' : registry.panels.isOpen('guide') ? 'guide' : bodyEl.hidden ? '' : 'output';
  for (const id of ['output', 'learn', 'guide']) $('tab-' + id).setAttribute('aria-selected', String(id === on));
}
const settings = initSettings({ store, params, root, table: registry.settings, onChange: (st) => { applyLines(st); remeasureEditor(); } });
let shownLines = settings.state.lines;
let shownSuggest = settings.state.suggest;
settings.subscribe((st) => {
  if (st.suggest === shownSuggest) return;
  shownSuggest = st.suggest;
  for (const v of window.__views?.() || []) v.dispatch({ effects: suggestMode.reconfigure(st.suggest ? COMPLETE : []) });
});
/** يطابق قطعة الأقسام بالمحرر مع الإعداد (الملفات المفتوحة حالتها ممكن أقدم من آخر تغيير) */
function applyBlocks(v) {
  const on = settings.state.blocks;
  if (!!v.state.field(blocksField, false) !== on) v.dispatch({ effects: blocksMode.reconfigure(on ? BLOCKS : []) });
}
let shownBlocks = settings.state.blocks;
settings.subscribe((st) => {
  if (st.blocks === shownBlocks) return;
  shownBlocks = st.blocks;
  for (const v of window.__views?.() || []) applyBlocks(v);
  blockMap.render();
});
function applyLines(st) {
  if (st.lines === shownLines) return;
  shownLines = st.lines;
  for (const v of window.__views?.() || []) v.dispatch({ effects: bidiMode.reconfigure(bidiFor(st.lines)) });
}

// ───────────── القوائم المنبثقة ─────────────
const POPOVERS = {
  file: { btn: $('btn-file'), panel: $('menu-file') },
  gear: { btn: $('btn-gear'), panel: $('menu-gear') },
  look: { btn: $('btn-gear'), panel: $('menu-look') },
};
const popovers = Object.values(POPOVERS);
function closeMenus(except) {
  for (const p of popovers) if (p !== except) { p.panel.hidden = true; p.btn.setAttribute('aria-expanded', 'false'); }
}
function popover(name) {
  const p = POPOVERS[name], open = p.panel.hidden;
  closeMenus(p);
  p.panel.hidden = !open; p.btn.setAttribute('aria-expanded', String(open));
}
document.addEventListener('mousedown', (e) => { if (!e.target.closest('.menuwrap')) closeMenus(); });

// ───────────── Enter بعد سطر عنوان (إذا، لكل، عرّف…): السطر الجديد مزاح لحاله ─────────────
// المحلّل نفسه بيحكم: السطر عنوان إذا ناقصه جسم (P006) وهو لحاله، أو بعد «إذا» (وإلا)، أو جوّا «حسب» (حالة، وإلا)
const HEADER_CONTEXTS = ['', `${W('kw.if')} ${W('kw.true')}\n    ${W('kw.say')} 1\n`, `${W('kw.match')} 1\n    `];
function needsBody(line) {
  const t = line.trim();
  if (!t) return false;
  return HEADER_CONTEXTS.some((ctx) => engine.check(ctx + t).some((d) => d.code === 'P006' && d.from >= ctx.length));
}
function indentAfterHeader(v) {
  const { state } = v, sel = state.selection;
  if (sel.ranges.length > 1 || !sel.main.empty || state.readOnly) return false;
  const line = state.doc.lineAt(sel.main.head), at = sel.main.head - line.from;
  if (line.text.slice(at).trim() || !needsBody(line.text.slice(0, at))) return false;
  const insert = '\n' + /^ */.exec(line.text)[0] + '    ';
  v.dispatch({ changes: { from: sel.main.head, to: line.to, insert }, selection: { anchor: sel.main.head + insert.length }, scrollIntoView: true, userEvent: 'input' });
  return true;
}

// ───────────── المحرر ─────────────
// الحفظ التلقائي: نص هالتبويب (sessionStorage: بيرجع مع التحديث) وآخر نص انكتب بأي تبويب (localStorage: بيرجع بعد التسكير).
// الاسترجاع عمره ما بيكتب فوق ملف: النص الراجع بلا ملف مربوط، فالحفظ بيسأل وين.
const sess = {
  get(k) { try { return sessionStorage.getItem('nahj.' + k); } catch { return null; } },
  set(k, v) { try { sessionStorage.setItem('nahj.' + k, v); return true; } catch { return false; } },
  remove(k) { try { sessionStorage.removeItem('nahj.' + k); } catch { /* مسكّر */ } },
};
const asDraft = (raw) => { try { const d = JSON.parse(raw || 'null'); return d && typeof d.text === 'string' ? d : null; } catch { return null; } };
const loadDraft = () => asDraft(sess.get('draft')) ?? asDraft(store.get('draft'));
// نُسجّل إغلاق الصفحة لتمييز استئناف التبويب نفسه عن استعادة مسودة من نافذة أخرى.
const closedPage = sess.get('closed-page');
sess.remove('closed-page');
// رقم لكل صفحة مفتوحة (مش sessionStorage: «تكرار التبويب» بينسخه)
const TAB = Math.random().toString(36).slice(2);
// نسخ سابقة، وبتبان بقائمة «ملف». نوعين: اللي المستخدم رماها («لا تحفظ»): آخر 8. واللي أنقذناها من نافذة تانية (keep): ما رماها
// حدا، فالمرميّات ما بتطردها (لحد 24).
const BACKUPS = 8, RESCUED = 24;
const loadBackups = () => { try { const a = JSON.parse(store.get('backups') || '[]'); return Array.isArray(a) ? a.filter((b) => b && typeof b.text === 'string') : []; } catch { return []; } };
/** false: ما قدرنا نكتبها (التخزين مليان أو مسكّر) */
function pushBackup({ text, name, tab }, keep = false) {
  if (!text.trim() || EXAMPLES.some((e) => e.src === text)) return true;
  // المنقذة: نسخة وحدة لكل ملف بكل نافذة (الأحدث بتحل محلها)
  const rest = loadBackups().filter((b) => b.text !== text && !(keep && b.keep && b.tab === tab));
  const entry = { text, name, tab, at: Date.now(), ...(keep ? { keep: true } : {}) };
  const list = [entry, ...rest];
  const oldest = (kept) => list.findLastIndex((b) => b !== entry && !!b.keep === kept);
  while (list.filter((b) => b.keep).length > RESCUED) list.splice(oldest(true), 1);
  while (list.length > BACKUPS && oldest(false) >= 0) list.splice(oldest(false), 1);
  // التخزين مليان: أقدم المرميّات بتروح أول، والمنقذة ما بتنلمس
  while (!store.set('backups', JSON.stringify(list))) {
    const i = oldest(false);
    if (i < 0) return false;
    list.splice(i, 1);
  }
  return true;
}
// الجلسة: كل الألسنة (نصها وحالتها) بتنحفظ بـ«tabs»، وبـ«draft» نسخة للتبويب الفعّال (متوافقة مع القديم)
// سجل خربان بتبويب واحد: الباقيين السليمين بيرجعوا
const goodTab = (t) => !!t && typeof t.text === 'string';
const asSession = (raw) => { try { const d = JSON.parse(raw || 'null'); const list = Array.isArray(d?.tabs) ? d.tabs.filter(goodTab) : []; return list.length ? { ...d, tabs: list } : null; } catch { return null; } };
// محفوظ ما بينقرا (كله أو جزء منه): بنحطه على جنب بـ«….bad» قبل ما نكتب فوقه
for (const [k, readable] of [
  ['tabs', (d) => Array.isArray(d?.tabs) && d.tabs.every(goodTab)],
  ['draft', (d) => typeof d?.text === 'string'],
  ['backups', (d) => Array.isArray(d) && d.every(goodTab)],
  ['lessons', (d) => Array.isArray(d?.done) && !!d.texts && !!d.fails],
]) {
  const raw = store.get(k);
  if (raw === null) continue;
  let ok = false;
  try { ok = readable(JSON.parse(raw)); } catch { /* مقطوع أو مش JSON */ }
  if (!ok) store.set(k + '.bad', raw);
}
function loadSession() {
  const a = asSession(sess.get('tabs')), b = asSession(store.get('tabs'));
  // نفس الصفحة كتبتهم وlocalStorage أحدث (متصفح انهار ورجّع sessionStorage قديم): الأحدث. غير هيك: سجل هالتبويب أول
  const s = a && b && a.owner === b.owner && b.at > a.at ? b : a ?? b;
  if (!s) return null;
  // التخزين شبه مليان: ممكن المسودة (الأصغر) انكتبت وسجل الألسنة لأ. الأحدث بيغلب
  for (const d of [asDraft(sess.get('draft')), asDraft(store.get('draft'))]) {
    if (!d || !d.id || d.tab !== s.owner || !(d.at > s.at)) continue;
    const r = s.tabs.find((t) => t.id === d.id);
    if (r) { r.text = d.text; r.dirty = d.dirty; } else s.tabs.push({ id: d.id, name: d.name, text: d.text, dirty: d.dirty, lesson: d.lesson });
    s.at = d.at;
  }
  return s;
}
const restored = params.has('first') ? null : loadSession();
const activeRec = restored ? (restored.tabs.find((t) => t.id === restored.active) ?? restored.tabs[0]) : null;
const draft = params.has('first') ? null : (activeRec ?? loadDraft());
let firstLaunch = !draft;
const ex1 = EXAMPLES[0];
const initial = draft ?? { text: ex1.src, name: ex1.name };

const posEl = $('pos');
const lintTimers = new WeakMap();
const cancelLint = (v = focusedV) => { clearTimeout(lintTimers.get(v)); lintTimers.delete(v); linter.cancel(v); };
/** الفحص المستنّي (إن في) بيصير هلق: ما بنبيّن تشخيص أقدم من آخر ضغطة */
const flushLint = (v) => { if (lintTimers.has(v)) lintNow(v); };
function lintNow(v) { clearTimeout(lintTimers.get(v)); lintTimers.delete(v); lint(v); }
// ───────────── السطر اللي عم ينكتب: بلا تشخيص لحد ما يسكت المستخدم أو يترك السطر (diag-view.js) ─────────────
const idleTimers = new WeakMap();
/** بيّن كل إشي هلق (سكت، أو شغّل، أو حفظ) */
function reveal(v = focusedV) {
  clearTimeout(idleTimers.get(v));
  flushLint(v);
  if (!holding(v.state)) return;
  v.dispatch({ effects: releaseHold.of(null) });
  if (v === focusedV) py?.schedule();
}
function holdTick(u) {
  const v = u.view, was = heldLines(u.startState).line, now = heldLines(u.state).line;
  clearTimeout(idleTimers.get(v));
  if (holding(u.state)) idleTimers.set(v, setTimeout(() => reveal(v), IDLE_MS));
  if (was && was !== now) queueMicrotask(() => { flushLint(v); if (v === focusedV) py?.schedule(); }); // ترك السطر
}
let guide = null, py = null, lessons = null, explorer = null, dbg = null;
const clampSel = (sel, len) => { if (!sel) return undefined; const c = (n) => Math.min(Math.max(+n || 0, 0), len); return { anchor: c(sel.anchor), head: c(sel.head) }; };
const EXTS = [
      bidiMode.of(bidiFor(settings.state.lines)), arabicComma, suggestMode.of(settings.state.suggest ? COMPLETE : []),
      lineNumbers({ domEventHandlers: { mousedown: gutterSelect } }), multiEditing, highlightActiveLine(), highlightActiveLineGutter(), drawSelection(), historyMode.of(history()), bracketMatching(),
      indentUnit.of('    '), EditorState.tabSize.of(4), indentGuides,
      pairsExtension(params.get('pairs') === 'off'), emptyHintExtension(params.get('hint') === 'off', () => { try { return tabs.active?.lesson || 0; } catch { return 0; } }), // tabs بيتعرّف تحت
      nahwLanguage, diagnostics, liveValues, colourSwatches,
      blocksMode.of(settings.state.blocks ? BLOCKS : []),
      search({ top: true, createPanel: createSearchPanel }),
      keymap.of([
        { key: 'Enter', run: indentAfterHeader },
        indentWithTab, ...searchKeymap, ...historyKeymap, ...shiftArrows, ...defaultKeymap,
      ]),
      EditorView.updateListener.of((u) => {
        if (u.docChanged) {
          const tb = tabs.tabOfView(u.view);
          if (tb) syncDirty(tb, u.state.doc);
          saveDraftSoon();
          if (u.view === focusedV) py?.schedule();
          if (u.view === focusedV && !emptyEl.hidden) syncStartCard();
          clearTimeout(lintTimers.get(u.view)); lintTimers.set(u.view, setTimeout(() => lintNow(u.view), 350));
        }
        if (u.docChanged || u.selectionSet) holdTick(u);
        if ((u.selectionSet || u.docChanged) && u.view === focusedV) {
          const h = u.state.selection.main.head, ln = u.state.doc.lineAt(h);
          posEl.textContent = `السطر ${ln.number}، العمود ${h - ln.from + 1}`;
        }
      }),
];
const makeState = (text, sel) => EditorState.create({ doc: text, selection: clampSel(sel, text.length), extensions: EXTS });
const view1 = new EditorView({ parent: $('editor'), state: makeState(initial.text, activeRec?.sel) });
let focusedV = view1, view2 = null;
// «view»: بيشاور دايمًا على محرر الجهة اللي فيها المؤشر (الشاشة المقسومة). باقي الكود (الدليل، بايثون، الدروس…) بيتعامل معه كمحرر واحد
const view = new Proxy({}, { get: (_, p) => { const x = focusedV[p]; return typeof x === 'function' ? x.bind(focusedV) : x; } });
window.__editor = view; // للاختبار الآلي
window.__views = () => tabs.views();
const blockMap = initBlockMap({ box: $('blockmap'), view: () => focusedV, touch });

// ───────────── ألسنة الملفات (tabs.js) ─────────────
const tabs = initTabs({
  view: view1, strip: $('tabbar'), makeState,
  hooks: {
    beforeLeave: (prev) => { if (prev?.lesson) lessons?.save(); },
    afterEnter: (t) => {
      focusedV = tabs.focusedView;
      lessons?.show(t.lesson || 0);
      dbg?.sync(); // نقاط التوقف تبعت هالملف (debug.js)
      focusedV.dispatch({ effects: releaseHold.of(null) }); // لسان كان محجوز فيه سطر: ما عاد حدا عم يكتب عليه
      view.dispatch({ effects: bidiMode.reconfigure(bidiFor(settings.state.lines)) }); shownLines = settings.state.lines;
      applyBlocks(focusedV); blockMap.render();
      syncHeader(); syncStartCard(); cancelLint(); lint(); py?.schedule(); saveDraft(); explorer?.refresh();
    },
    splitChanged: (on) => {
      $('pane2').hidden = !on; $('pane1-head').hidden = !on; root.dataset.split = on ? 'on' : 'off';
      dbg?.sync();
      if (on && view2) { view2.dispatch({ effects: bidiMode.reconfigure(bidiFor(settings.state.lines)) }); applyBlocks(view2); lint(view2); }
      blockMap.render();
      syncHeader(); remeasureEditor(); saveDraft();
    },
    confirmClose: (t) => askChoice({
      title: `في «${plainName(t.name)}» تغييرات غير محفوظة`, // الاسم معزول الاتجاه عن باقي الجملة
      body: 'هل تريد حفظها قبل إغلاق الملف؟',
      choices: [{ id: 'save', label: 'احفظ', primary: true }, { id: 'discard', label: 'لا تحفظ', danger: true }, { id: 'cancel', label: 'إلغاء' }],
    }),
    saveActive: () => saveFile(false),
    lessonUnsafe: (t) => draftFailed || (tabs.active === t ? !lessons?.saved() : !!lessons?.failed),
    beforeRemove: (t) => { if (t.lesson && tabs.active === t) { lessons?.save(); lessons?.show(0); } },
    discard: (t, text) => pushBackup({ text, name: t.name }),
    changed: () => { syncHeader(); saveDraft(); explorer?.refresh(); },
  },
});
tabs.restore(restored ? restored.tabs : [{ name: initial.name || 'بدون عنوان.nahj', dirty: !!initial.dirty, lesson: initial.lesson || 0, text: '' }], restored ? Math.max(0, restored.tabs.indexOf(activeRec)) : 0);
if (!tabs.active.dirty) tabs.active.base = view.state.doc.toString(); // نص أول لسان بالمحرر مش بسجله
syncHeader();
function newFile() { tabs.open({ name: tabs.freshName(), text: '' }); view.focus(); }
// ───────────── الشاشة المقسومة: ملفان جنب بعض (الجهة الثانية = محرر ثاني بنفس الإضافات) ─────────────
view1.dom.addEventListener('focusin', () => tabs.focusPane(0));
function openSplitWith(t) {
  if (!view2) {
    view2 = new EditorView({ parent: $('editor2'), state: makeState('', null) });
    window.__editor2 = view2;
    initHover({ view: view2, getDiags: () => shownDiags(view2.state) });
    view2.dom.addEventListener('focusin', () => tabs.focusPane(1));
  }
  tabs.openSplit(view2, t);
}
/** يفتح التقسيم: التبويب التالي غير المعروض، أو ملف جديد فاضي إذا ما في */
function toggleSplit() {
  if (tabs.hasSplit()) { tabs.closeSplit(); view.focus(); return; }
  const cur = tabs.active, list = tabs.list();
  const next = list.slice(list.indexOf(cur) + 1).concat(list.slice(0, list.indexOf(cur))).find((t) => t !== cur) || tabs.add({ name: tabs.freshName(), text: '' });
  openSplitWith(next);
  view2.focus();
}
function otherPane() { if (tabs.hasSplit()) { tabs.views()[1 - tabs.focus].focus(); } }

// الملف الكبير بينفحص بعامل (lint-bg.js، «?lint=main» بيطفيها). للشيل: lint بتصير engine.check مباشرة
const linter = createLinter({ checkSync: engine.check, off: params.get('lint') === 'main' });
function lint(v = focusedV) {
  linter.check(v, (d) => { v.dispatch({ effects: setErrors.of(annotate(d, v.state.doc, engine.check)) }); });
}
initHover({ view: view1, getDiags: () => shownDiags(view1.state) });

let draftTimer = 0, draftFailed = false;
/** الحفظ التلقائي واقف؟ سطر مرة بلوحة الناتج، وتحذير ثابت لحد ما يرجع يشتغل */
function storageState(ok) {
  if (!ok && !draftFailed) flash('الحفظ التلقائي لا يعمل في هذا المتصفح. احفظ عملك في ملف (Ctrl+S).');
  draftFailed = !ok;
  $('store-warn').hidden = ok;
}
function sessionRecord() {
  return {
    v: 1, owner: TAB, active: tabs.paneTab(0).id, focus: tabs.focus,
    tabs: tabs.list().map((t) => ({
      id: t.id, name: t.name, text: tabs.textOf(t), dirty: t.dirty, lesson: t.lesson, kind: t.kind,
      sel: tabs.selOf(t), top: tabs.scrollOf(t),
    })),
    second: tabs.paneTab(1)?.id ?? null,
  };
}
/** تبويب درس نصه هو نص خطوته المحفوظ؟ (محفوظ هناك، ما بده نسخة) */
const inLesson = (id, text) => { if (!id) return false; try { return JSON.parse(store.get('lessons'))?.texts?.[id] === text; } catch { return false; } };
/** سجل آخر جلسة كتبها تبويب متصفح ثاني: ألسنته اللي ما انحفظت بملف بتنسخ قبل ما نكتب فوقها */
function rescueForeign() {
  const last = asSession(store.get('tabs'));
  if (!last || last.owner === TAB) return true;
  if (last.owner === closedPage && restored?.owner === closedPage) return true;
  const mine = new Set(tabs.list().map((t) => tabs.textOf(t)));
  let ok = true;
  for (const r of last.tabs) if (r.dirty && !inLesson(r.lesson, r.text) && !mine.has(r.text)) ok = pushBackup({ text: r.text, name: r.name, tab: last.owner + r.id }, true) && ok;
  return ok;
}
// نافذة تانية كتبت فوق سجلنا وإحنا لسا فاتحين: شغلنا اللي مش بسجلها بنحطه بالنسخ فورًا (إذا تسكّرنا بعدها ما رح نكتب إشي)
window.addEventListener('storage', (e) => {
  if (e.key !== 'nahj.tabs') return;
  const other = asSession(e.newValue);
  if (!other || other.owner === TAB) return;
  const theirs = new Set(other.tabs.map((t) => t.text));
  const have = new Set(loadBackups().filter((b) => b.keep).map((b) => b.text));
  for (const t of tabs.list()) {
    const text = tabs.textOf(t);
    if (t.dirty && !theirs.has(text) && !have.has(text) && !inLesson(t.lesson, text)) pushBackup({ text, name: t.name, tab: TAB + t.id }, true);
  }
});
function saveDraft() {
  clearTimeout(draftTimer); draftTimer = 0; draftSince = 0;
  lessons?.save();
  const t = tabs.active;
  if (!t) return;
  const text = view.state.doc.toString();
  const at = Date.now();
  const mine = JSON.stringify({ text, name: t.name, dirty: t.dirty, tab: TAB, lesson: t.lesson, id: t.id, at });
  const last = asDraft(store.get('draft'));
  // آخر نص محفوظ من تبويب ثاني (أو جلسة قديمة) وما حُفظ بملف: ما بنكتب فوقه قبل ما ننسخه
  let safe = true; // false: شغل غيرنا ما قدرنا ننسخه (التخزين مليان)، فما بنكتب فوقه
  if (last && last.dirty && last.tab !== TAB && last.text !== draft?.text && last.text !== text) safe = pushBackup({ ...last, tab: last.tab + (last.id || '') }, true);
  safe = rescueForeign() && safe;
  const all = JSON.stringify({ ...sessionRecord(), at });
  const s1 = sess.set('draft', mine), s2 = sess.set('tabs', all);
  const ok1 = safe && store.set('draft', mine), ok2 = safe && store.set('tabs', all);
  // sessionStorage ما قبل الجديد: القديم اللي ضل فيه ما لازم يغلب الأحدث بـlocalStorage عند التحديث
  if (!s1 && ok1) sess.remove('draft');
  if (!s2 && ok2) sess.remove('tabs');
  storageState(ok1 && ok2);
}
// بعد 300 م.ث هدوء، وبكل الأحوال خلال ثانية من أول تغيير: بدون السقف، الكتابة المتواصلة ما بتنحفظ أبدًا
let draftSince = 0;
function saveDraftSoon() {
  clearTimeout(draftTimer);
  draftSince ||= Date.now();
  draftTimer = setTimeout(saveDraft, Math.max(0, Math.min(300, draftSince + 1000 - Date.now())));
}
// تسكير مفاجئ أو تبديل تطبيق (التليفون ما بيبعت beforeunload): اللي لسا مستنّي بينكتب فورًا
const flushDraft = () => { if (draftTimer) saveDraft(); };
window.addEventListener('pagehide', () => {
  flushDraft();
  sess.set('closed-page', TAB);
});
window.addEventListener('pageshow', (event) => {
  if (event.persisted) sess.remove('closed-page');
});
document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') flushDraft(); });

// ───────────── شريط الرموز (رموز لا تُكتب بسهولة من لوحة المفاتيح فقط) ─────────────
const SYMBOLS = [
  { l: '*', t: 'علامة الضرب (الأساسية)' }, { l: '/', t: 'علامة القسمة (الأساسية)' }, { l: '×', t: 'علامة الضرب (بديلة)' }, { l: '÷', t: 'علامة القسمة (بديلة)' }, { l: '،', show: 'أ، ب', t: 'الفاصلة العربية (بين العناصر)' },
  { l: '٫', show: '٣٫٥', t: 'الفاصلة العشرية' }, { l: '""', pair: '""', t: 'علامتا اقتباس' }, { l: '(', br: true, t: 'قوس مفتوح' }, { l: ')', br: true, t: 'قوس مغلق' },
];
function insertSymbol(s) {
  view.dispatch(view.state.changeByRange((r) => {
    const sel = view.state.doc.sliceString(r.from, r.to);
    if (s.pair) {
      const text = s.pair[0] + sel + s.pair[1];
      return { changes: { from: r.from, to: r.to, insert: text }, range: sel ? EditorSelection.range(r.from + text.length, r.from + text.length) : EditorSelection.cursor(r.from + 1) };
    }
    return { changes: { from: r.from, to: r.to, insert: s.l }, range: EditorSelection.cursor(r.from + s.l.length) };
  }), { userEvent: 'input.type' });
  view.focus();
}
for (const s of SYMBOLS) {
  const b = Object.assign(document.createElement('button'), { type: 'button', textContent: s.show ?? s.l, title: s.t });
  if (s.br) b.classList.add('sym-br');
  if (s.show) b.classList.add('sym-hint');
  b.setAttribute('aria-label', s.t);
  b.addEventListener('mousedown', (e) => e.preventDefault()); // لا نفقد المؤشر
  b.addEventListener('click', () => insertSymbol(s));
  $('symbols').append(b);
}

initPhone({ view: () => view, symbols: $('symbols') });

// ───────────── الناتج: الكونسول (انظر console.js) ─────────────
const outEl = $('out'), runBtn = $('run'), stopBtn = $('stop'), doneEl = $('done'), emptyEl = $('empty'), bodyEl = $('out-body');
const moreEl = $('more');
let busyTimer = 0;

function el(tag, cls, text) { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }
function jumpTo(line, col) {
  const doc = view.state.doc, ln = doc.line(Math.min(Math.max(line, 1), doc.lines));
  view.dispatch({ selection: { anchor: Math.min(ln.from + Math.max(col - 1, 0), ln.to) }, effects: EditorView.scrollIntoView(ln.from, { y: 'center' }) });
  view.focus();
}
function replaceReturn(line, word) {
  const doc = view.state.doc;
  if (line > doc.lines) return;
  const ln = doc.line(line), m = /(ف?)([أا]رجع)(?![\p{L}\p{M}_])(?:[ \t]+(?!وإلا|والا|#|--)[^#]*?(?=\s+(?:وإلا|والا)|\s*#|\s*$))?/u.exec(ln.text);
  if (!m) return;
  view.dispatch({ changes: { from: ln.from + m.index, to: ln.from + m.index + m[0].length, insert: m[1] + word } });
  view.focus();
}
function setStatus(text, cls) { stopBtn.classList.toggle('waiting', cls === 'wait'); doneEl.textContent = text || ''; doneEl.className = 'status' + (cls ? ' ' + cls : ''); doneEl.hidden = !text; }
function updateMore() {
  const over = bodyEl.scrollHeight > bodyEl.clientHeight + 2, atEnd = bodyEl.scrollTop + bodyEl.clientHeight >= bodyEl.scrollHeight - 24;
  moreEl.hidden = !(over && !atEnd && !bodyEl.hidden);
}
bodyEl.addEventListener('scroll', updateMore);
new ResizeObserver(updateMore).observe(bodyEl);
$('to-end').onclick = () => { bodyEl.scrollTop = bodyEl.scrollHeight; };
function updateTools() { $('copy').hidden = $('clear').hidden = !cons.hasOutput(); }
function errorItem(d, repl) {
  const kind = kindOf(d);
  const item = el('article', 'err-item' + (kind === 'err' ? '' : ' ' + kind));
  item.title = d.code || '';
  item.append(el('h3', 'err-title', d.message));
  const doc = view.state.doc, lineText = !repl && d.line && d.line <= doc.lines ? doc.line(d.line).text : '';
  const hint = d.hint || fixFor(d, lineText, engine.check);
  if (d.line && !repl) {
    const row = el('div', 'err-where');
    const btn = el('button', 'link', `السطر ${d.line}`);
    btn.type = 'button'; btn.onclick = () => jumpTo(d.line, d.col);
    row.append(btn);
    const text = d.line <= view.state.doc.lines ? view.state.doc.line(d.line).text.trim() : '';
    if (text) row.append(appendCode(el('code', 'err-src'), text));
    item.append(row);
  }
  // الترتيب: الرسالة ← السطر ← سبب الخطأ (شرح المحرّك) ← «كيف أصلحها» بمثال واحد. مثال المحرّك (suggestion) بيبقى إلا إذا هو نفسه مثال التلميح (ما نكرره).
  const near = d.code === 'X001' && d.line && !repl ? nearNames(d) : null; // اسم مكتوب غلط وله أسماء قريبة: كبسة بتصلّحه بدل ما يعيد المستخدم كتابته
  if (near) item.append(nameFixes(d, near));
  else if (d.help && !hint.ownHelp && d.code !== 'X001') item.append(el('p', 'err-help', d.help)); // X001: «كيف أصلحها» تحته بتقول نفس الإشي (مرتين ببطاقة وحدة كانت تلخبط)
  item.append(fixNode(hint));
  if (d.suggestion && !near && !hint.dropSuggestion && !(hint.example || '').split('\n').some((l) => l.trim() === d.suggestion.trim())) { const s = el('p', 'err-help'); s.append('مثال: ', appendCode(el('code', 'err-src'), d.suggestion)); item.append(s); }
  if (d.code === 'P039' && d.line && !repl) item.append(typoFixes(d));
  // «أرجع» جوا حلقة وبرا دالة: كبسة بتبدّلها بالكلمة المقترحة
  if (d.code === 'X019' && d.suggestion && d.line && !repl) {
    const fix = el('button', 'link', `استبدلها بـ«${d.suggestion}»`);
    fix.type = 'button'; fix.onclick = () => replaceReturn(d.line, d.suggestion);
    item.append(fix);
  }
  return item;
}
/** أسماء قريبة من اسم غير معرّف (X001): من «هل تقصد «أ» أو «ب»؟» اللي بيرجّعه المحرّك */
function nearNames(d) {
  const [, name] = (d.message || '').match(/«([^»]+)»/) || [];
  const m = /هل تقصد\s+(.+?)؟/.exec(d.help || '');
  const list = m ? [...m[1].matchAll(/«([^»]+)»/g)].map((x) => x[1]).slice(0, 3) : [];
  return name && list.length ? { name, list } : null;
}
function nameFixes(d, { name, list }) {
  const row = el('p', 'err-help err-fixes');
  row.append('هل تقصد: ');
  for (const near of list) {
    const b = el('button', 'fix-btn', `«${near}»`);
    b.type = 'button'; b.title = `صحّح «${name}» إلى «${near}» بالسطر ${d.line}`;
    b.onclick = () => {
      if (d.line > view.state.doc.lines) return;
      const line = view.state.doc.line(d.line), re = new RegExp(`(?<![\\p{L}\\p{M}\\p{N}_])${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{M}\\p{N}_])`, 'u'), at = re.exec(line.text)?.index ?? -1;
      if (at < 0) return;
      view.dispatch({ changes: { from: line.from + at, to: line.from + at + name.length, insert: near }, selection: { anchor: line.from + at + near.length } });
      view.focus();
    };
    row.append(b, ' ');
  }
  return row;
}
/** غلطة إملاء باسم جديد (P039): زر بيصلّح الاسم، وزر بيعرّفه متغيّرًا جديدًا فعلًا (بيضيف «ليكن»). */
function typoFixes(d) {
  const row = el('p', 'err-help');
  const [, name, near] = d.message.match(/«([^»]+)»[^«]*«([^»]+)»/) || [];
  const add = (label, change) => {
    const b = el('button', 'link', label);
    b.type = 'button';
    b.onclick = () => {
      if (!name || d.line > view.state.doc.lines) return;
      const line = view.state.doc.line(d.line), at = line.text.indexOf(name);
      if (at < 0) return;
      view.dispatch({ changes: change(line.from + at, name) });
      view.focus();
    };
    row.append(b, ' ');
  };
  add(`صحّحه إلى «${near}»`, (from, word) => ({ from, to: from + word.length, insert: near }));
  add('عرّفه متغيّرًا جديدًا', (from) => ({ from, insert: W('kw.let') + ' ' }));
  return row;
}
function noteItem(title, help) {
  const item = el('article', 'err-item note');
  item.append(el('h3', 'err-title', title));
  if (help) item.append(el('p', 'err-help', help));
  return item;
}
let tourLock = false; // «العرض» شغّال: زر التشغيل فوق مطفي
function setRunning(v) {
  runBtn.hidden = v; stopBtn.hidden = !v;
  runBtn.disabled = v || tourLock;
  clearTimeout(busyTimer);
  if (v) busyTimer = setTimeout(() => { if (cons.running && !cons.asking) setStatus('يعمل الآن…', 'busy'); }, 300);
}
const cons = initConsole({
  engine, store, bodyEl, outEl, replEl: $('repl'), emptyEl, linesMode: () => settings.state.lines,
  ui: {
    setStatus, setRunning, updateTools, updateMore, noteItem, errorItem,
    // تقرير التشغيل ما فيه تنبيهات: بدون ضمّها من الفحص، كل تشغيل كان بيمسح التنبيه من تحت السطر. الأخطاء أول (سطر فيه الاثنين بيعرض الخطأ)
    showDiags: (diags) => {
      const warns = engine.check(view.state.doc.toString()).filter((d) => d.severity === 'warning');
      const errs = diags.filter((d) => d.severity !== 'warning');
      const all = annotate([...errs, ...warns], view.state.doc, engine.check);
      clearTimeout(idleTimers.get(focusedV));
      view.dispatch({ effects: [releaseHold.of(null), setErrors.of(all)] });
    },
    focusEditor: () => view.focus(),
    runDone: (src, r) => lessons?.runDone(src, r),
  },
});
// سطح اللعبة (تجربة الرسم، game.js): برنامج بيعرّف «لعبة» و«تقدّم» و«اعرض» بيفتح سطح رسم بدل الكونسول
const game = initGame({
  stage: $('stage'), canvas: $('stage-canvas'), errBox: $('stage-err'), hint: $('stage-fps'),
  ui: {
    setStatus, setRunning, renderError: (d) => errorItem(d, true),
    onShow: () => { bodyEl.hidden = true; updateMore(); }, onHide: () => { bodyEl.hidden = false; updateMore(); },
  },
});
function runProgram() {
  runBtn.classList.remove('pulse');
  dbg?.stop(); // الناتج لازم يبان
  reveal(); // شغّل: تشخيص السطر اللي عم تكتبه بيبان
  const src = view.state.doc.toString();
  const libs = x64Libs(src); // مكتبة ليست في مفسّر المحرر («نافذة»…): مترجم x64، أو رسالة تقول كيف يعمل
  if (!libs.length && game.detect(src)) {
    if (cons.running) return;
    learn.close(false); guide?.close(false); py?.close(false); registry.panels.close('verify'); cancelLint();
    if (layout.zen.on) layout.zen.set(false);
    game.start(src); // لعبة شغّالة: بتنعاد من الأول
    return;
  }
  game.hide(); // برنامج عادي: لعبة شغّالة بتوقف وسطحها بيروح
  if (cons.running || runBtn.disabled) return;
  if (layout.zen.on) layout.zen.set(false); // الناتج لازم يبان
  learn.close(false); guide?.close(false); py?.close(false); registry.panels.close('verify');
  cancelLint();
  lessons?.runStarted();
  const x64 = libs.length ? x64Runner({
    engine, libs, path: tabs.active.handle?.path || null,
    runLabel: runBtn.textContent.trim(), stopLabel: stopBtn.textContent.trim(), save: () => saveFile(),
  }) : undefined;
  cons.start(src, tabs.active.name, x64);
}
const stopProgram = () => (game.active ? game.stop() : cons.stop());
async function copyOutput() {
  const b = $('copy'), text = cons.plainText();
  try { await navigator.clipboard.writeText(text); }
  catch { const t = Object.assign(document.createElement('textarea'), { value: text }); document.body.append(t); t.select(); document.execCommand('copy'); t.remove(); }
  b.textContent = 'نُسخ'; setTimeout(() => { b.textContent = 'نسخ'; }, 1200);
}
// «صياغة»: زر واحد بيبدّل البرنامج بين الصياغة المختصرة والمسرودة (نفس البرنامج). Ctrl+Z بيرجّعه، والخطأ بالصياغة بيرفضه بلطف.
async function toggleFormNow() {
  await engine.ensureTools();
  const r = toggleForm(engine.formatStyleFn(), view.state.doc.toString());
  if (!r.ok) { flash(r.refusal); return; }
  if (r.text !== view.state.doc.toString()) {
    // المؤشر بيضل على نفس السطر (والعمود إن بقي مكانه)
    const head = view.state.selection.main.head, ln = view.state.doc.lineAt(head), col = head - ln.from;
    const lines = r.text.split(String.fromCharCode(10)), idx = Math.min(ln.number - 1, lines.length - 1);
    const anchor = lines.slice(0, idx).reduce((n, l) => n + l.length + 1, 0) + Math.min(col, lines[idx].length);
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: r.text }, selection: { anchor }, userEvent: 'input.format' });
  }
  flash(r.to === 'prose' ? 'أصبحت الصياغة مسرودة' : 'أصبحت الصياغة مختصرة');
}

// ───────────── «الدليل» ─────────────
const learn = createLearn({
  panel: $('learn'), focusEditor: () => view.focus(),
  onOpen: () => { closeMenus(); registry.panels.opened('learn'); },
  onClose: () => registry.panels.closed('learn'),
});
/** where = 'examples': نفس الصفحة، نازلة للأمثلة */
const openLearn = (where) => { registry.panels.open('learn'); if (where === 'examples') scrollToExamples($('learn')); };
guide = initGuide({
  view, btn: $('btn-guide'), panel: $('guide'), input: $('g-q'), countEl: $('g-count'), list: $('g-list'),
  onOpen: () => { closeMenus(); registry.panels.opened('guide'); },
  onClose: () => registry.panels.closed('guide'),
});

// ───────────── «حوّل لبايثون» ─────────────
py = initPy({
  view, engine, panel: $('py'), codeHost: $('py-code'), errsEl: $('py-errs'), contestBtn: $('py-contest'), copyBtn: $('py-copy'), saveBtn: $('py-save'), closeBtn: $('py-close'),
  renderDiag: errorItem, saveText: (t) => savePython(t),
  held: (d) => isHeld(heldLines(focusedV.state), d.line, d),
  onOpen: () => { closeMenus(); registry.panels.opened('py'); },
  onClose: () => registry.panels.closed('py'),
});


// ───────────── الملفات: Tauri (حوار النظام + قراءة/كتابة UTF-8 بلا BOM وبـLF) أو File System Access API بالمتصفح ─────────────
const FILE_TYPES = [{ description: 'ملفات نهج (*.nahj)', accept: { 'text/plain': ['.nahj', '.noon', '.l0'] } }];
const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
/** الشكل الذي نحفظ به الملف: UTF-8 بلا BOM، وفواصل أسطر LF. */
export const normalizeText = (t) => t.replace(/^﻿/, '').replace(/\r\n?/g, '\n');
const withExt = (n) => (/\.[^.\\/]+$/.test(n) ? n : n + '.nahj');
function syncHeader() {
  const t = tabs.active;
  $('fname').textContent = t.name; $('dirty').hidden = !t.dirty;
  document.title = (t.dirty ? '• ' : '') + plainName(t.name) + ' — مِداد';
  const t2 = tabs.paneTab(1);
  if (t2) {
    for (const [id, x] of [['pane1-name', tabs.paneTab(0)], ['pane2-name', t2]]) putName($(id), x.name, x.dirty ? '• ' : '');
  }
  $('pane1-head').classList.toggle('on', tabs.focus === 0); $('pane2-head').classList.toggle('on', tabs.focus === 1);
}
function setName(n) { tabs.active.name = n; syncHeader(); tabs.render(); }
function setDirty(d, t = tabs.active) { if (!t || d === t.dirty) return; t.dirty = d; syncHeader(); tabs.render(); explorer?.refresh(); }
/** نص ما إله مكان محفوظ (نسخة سابقة رجعت): بيضل «ما انحفظ» حتى لو رجع لأوله */
function markUnsaved() { tabs.active.base = undefined; setDirty(true); }
/**
 * حالة اللسان من حالة الملف الحقيقية: «ما انحفظ» بس إذا النص غير آخر نص انفتح أو حُفظ (t.base).
 * مثال انمسح كله ما عاد مثال: بيصير «بدون عنوان» بلا نقطة.
 */
function syncDirty(t, doc) {
  if (!doc.length && !t.handle && !t.lesson && EXAMPLES.some((e) => e.name === t.name)) {
    t.name = tabs.freshName(); t.base = ''; t.dirty = false;
    // بعد ما يخلص تحديث المحرر الحالي
    queueMicrotask(() => { syncHeader(); tabs.render(); explorer?.refresh(); });
    return;
  }
  // الطول أول: ما بنبني النص كله مع كل ضغطة
  setDirty(!(t.base !== undefined && !t.lesson && doc.length === t.base.length && doc.toString() === t.base), t);
}
/** يستبدل محتوى التبويب الفعّال مكانه (للاختبار ولفتح ملف على تبويب فاضي أو مثال ما انلمس) */
function loadText(text, name, h, lesson = 0) {
  lessons?.docLoaded(lesson);
  dbg?.drop(focusedV);
  tabs.active.lesson = lesson; // قبل النص: تلميح الملف الفاضي (empty-hint.js) بينرسم وقت الإرسال وبيقرا رقم الدرس
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: normalizeText(text) }, selection: { anchor: 0 } });
  freshHistory(focusedV);
  const t = tabs.active;
  t.handle = h; t.base = normalizeText(text); t.dirty = false; t.lesson = lesson; t.kind = lesson ? 'lesson' : 'file'; setName(name); dbg?.sync(); saveDraftSoon();
}
/** تبويب ما كتب عليه المستخدم إشي (فاضي أو مثال كما هو، بلا ملف): مكان آمن لفتح مثال أو درس فوقه */
const reusable = (t) => { if (t.dirty || t.handle || t.lesson) return false; const x = tabs.textOf(t); return !x.trim() || EXAMPLES.some((e) => e.src === x); };
/**
 * فتح ملف أو مثال أو درس: بتبويب جديد (شغل المستخدم ما بينلمس)، إلا إذا الحالي فاضي أو مثال ما انلمس فنفتح فوقه.
 * الدرس: بيعيد استعمال تبويب الدرس الموجود. البرنامج الشغّال (أو المستني جواب) بيوقف أول، وبنستنى لحد ما يخلص إيقافه.
 */
async function openDoc(text, name, h, lesson = 0) {
  view.focus(); // قبل الإيقاف: حتى ما يروح المؤشر لسطر «نهج›»
  game.hide();
  if (cons.running) {
    cons.stop();
    for (let i = 0; cons.running && i < 200; i++) await new Promise((r) => setTimeout(r, 10));
  }
  const cur = tabs.active;
  let target = lesson ? tabs.list().find((t) => t.lesson) : null;
  if (!target && reusable(cur)) target = cur;
  if (target) {
    if (target !== cur) tabs.activate(target);
    loadText(text, name, h, lesson);
  } else {
    tabs.open({ name, text: normalizeText(text), handle: h, lesson, kind: lesson ? 'lesson' : 'file' });
  }
  saveDraftSoon();
}
/** «نسخ سابقة» بقائمة «ملف»: كل نسخة بتنفتح كنص ما انحفظ، بلا ملف مربوط. */
function renderBackups() {
  const box = $('backups'), list = loadBackups();
  box.hidden = !list.length;
  box.replaceChildren();
  if (!list.length) return;
  box.append(el('div', 'sec', 'نسخ سابقة غير محفوظة'));
  for (const b of list) {
    const first = (b.text.split('\n').find((l) => l.trim()) || '').trim();
    const when = new Date(b.at || 0).toLocaleString('ar-u-nu-latn', { day: 'numeric', month: 'numeric', hour: '2-digit', minute: '2-digit' });
    const row = Object.assign(el('button', 'bk'), { type: 'button', title: b.text.slice(0, 400) });
    row.setAttribute('role', 'menuitem');
    row.append(el('span', '', first.slice(0, 40)), el('small', '', when));
    row.onclick = async () => {
      closeMenus();
      await openDoc(b.text, b.name || 'بدون عنوان.nahj', null);
      markUnsaved(); saveDraft(); view.focus();
    };
    box.append(row);
  }
  box.append(document.createElement('hr'));
}
$('btn-file').addEventListener('click', renderBackups);
const flash = (msg) => { setStatus(msg); };
/** تبويب مفتوح على نفس الملف؟ (بسطح المكتب: نفس المسار. بالمتصفح: isSameEntry) */
async function findOpen(h) {
  for (const t of tabs.list()) {
    const o = t.handle;
    if (!o || !h) continue;
    if (o.path && h.path) { if (o.path === h.path) return t; continue; }
    try { if (typeof o.isSameEntry === 'function' && (await o.isSameEntry(h))) return t; } catch { /* نكمّل */ }
  }
  return null;
}
// ملفات فتحتها أو حفظتها مؤخرًا (بسطح المكتب بس: بالمتصفح ما في مسار نرجع له). آخر 10، بتبان بالفتح السريع
const loadRecent = () => { try { const a = JSON.parse(store.get('recent') || '[]'); return Array.isArray(a) ? a.filter((r) => r && typeof r.path === 'string') : []; } catch { return []; } };
function noteRecent(name, path) {
  if (!path) return;
  store.set('recent', JSON.stringify([{ name, path, at: Date.now() }, ...loadRecent().filter((r) => r.path !== path)].slice(0, 10)));
}
async function openFileDoc(text, name, h) {
  const dup = await findOpen(h);
  if (dup) { tabs.activate(dup); view.focus(); return; }
  await openDoc(text, name, h);
  noteRecent(name, h?.path);
}
async function openFile() {
  closeMenus();
  try {
    if (engine.isDesktop) {
      const f = await invoke('open_file_dialog');
      if (f) await openFileDoc(f.text, f.name, { path: f.path });
    } else if (window.showOpenFilePicker) {
      const [h] = await window.showOpenFilePicker({ types: FILE_TYPES });
      await openFileDoc(await (await h.getFile()).text(), h.name, h);
    } else {
      const inp = Object.assign(document.createElement('input'), { type: 'file', accept: '.nahj,.نهج,.noon,.نون,.l0,.txt' });
      inp.onchange = async () => { const f = inp.files[0]; if (f) await openDoc(await f.text(), f.name, null); };
      inp.click();
    }
  } catch (e) { if (e.name !== 'AbortError') flash('تعذّر فتح الملف: ' + (e.message || e)); }
}
/** بعد ما ينحفظ التبويب t (مش بالضرورة الفعّال: ممكن المستخدم بدّل وهو بينحفظ). «ما انحفظ» بتضل إذا كتب أثناء الحفظ. */
function savedAs(t, name, text) {
  t.name = name; t.base = text;
  t.dirty = normalizeText(tabs.textOf(t)) !== text;
  syncHeader(); tabs.render(); explorer?.refresh(); dbg?.sync(); saveDraftSoon();
}
/** يحفظ التبويب الفعّال. يرجّع true إذا حُفظ (أو نُزّل). */
async function saveFile(forceAs) {
  closeMenus();
  reveal();
  const t = tabs.active, text = normalizeText(view.state.doc.toString());
  try {
    if (engine.isDesktop) {
      let path = t.handle?.path;
      if (!path || forceAs) { path = await invoke('save_file_dialog', { suggested: withExt(t.name) }); if (!path) return false; }
      const saved = await invoke('write_text_file', { path, text });
      t.handle = { path: saved.path }; savedAs(t, saved.name, text); noteRecent(saved.name, saved.path); flash('تم الحفظ');
    } else if (window.showSaveFilePicker) {
      if (!t.handle || forceAs) t.handle = await window.showSaveFilePicker({ suggestedName: withExt(t.name), types: FILE_TYPES });
      const w = await t.handle.createWritable(); await w.write(new Blob([text], { type: 'text/plain;charset=utf-8' })); await w.close();
      savedAs(t, t.handle.name, text); flash('تم الحفظ');
    } else {
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' })), download: withExt(t.name) });
      a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
      savedAs(t, withExt(t.name), text); flash('نُزّل الملف');
    }
    return true;
  } catch (e) { if (e.name !== 'AbortError') flash('تعذّر الحفظ: ' + (e.message || e)); return false; }
}
/** يحفظ نص بايثون المولَّد: بالمتصفح عبر حوار الحفظ أو تنزيل، وبسطح المكتب عبر حوار النظام. */
async function savePython(text) {
  const name = tabs.active.name.replace(/\.[^.]*$/, '') + '.py', body = normalizeText(text);
  try {
    if (engine.isDesktop) {
      const path = await invoke('save_file_dialog', { suggested: name, ext: 'py' });
      if (!path) return;
      const saved = await invoke('write_text_file', { path, text: body });
      flash('حُفظ ' + plainName(saved.name));
    } else if (window.showSaveFilePicker) {
      const h = await window.showSaveFilePicker({ suggestedName: name, types: [{ description: 'ملفات بايثون (*.py)', accept: { 'text/x-python': ['.py'] } }] });
      const w = await h.createWritable(); await w.write(new Blob([body], { type: 'text/plain;charset=utf-8' })); await w.close();
      flash('حُفظ ' + plainName(h.name));
    } else {
      const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([body], { type: 'text/plain;charset=utf-8' })), download: name });
      a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000); flash('نُزّل ' + plainName(name));
    }
  } catch (e) { if (e.name !== 'AbortError') flash('تعذّر الحفظ: ' + (e.message || e)); }
}
window.addEventListener('beforeunload', (e) => {
  lessons?.save(); flushDraft(); // أول بنحاول نحفظ، حتى نعرف إذا التخزين قابل
  if (lessons?.failed || tabs.list().some((t) => t.dirty && (!t.lesson || draftFailed))) e.preventDefault();
});

if (restored?.second) { const t2 = tabs.byId(restored.second); if (t2 && t2 !== tabs.paneTab(0)) { openSplitWith(t2); if (restored.focus === 1) view2.focus(); } }
// ───────────── «دروس»: 12 درس (lessons.js) ─────────────
async function openExample(e) {
  const same = tabs.list().find((t) => !t.dirty && !t.handle && !t.lesson && t.name === e.name && tabs.textOf(t) === e.src);
  if (same) tabs.activate(same); else await openDoc(e.src, e.name, null);
  cons.clearSheet(); closeMenus(); view.focus(); dropKeyboard();
}
// بطاقة الدرس مثبّتة بعمود اليسار فوق الناتج (المحرر بيعرض الكود بس). بالشاشة الضيقة، ولما الناتج تحت المحرر، وبوضع التركيز
// بتضل فوق الكود متل قبل: عمود الناتج هناك قصير أو مخفي
if (__PRIVATE_LESSONS__) {
  const narrow = matchMedia('(max-width: 720px)');
  function placeLessonCard() {
    const card = $('lesson'), side = !narrow.matches && root.dataset.panel !== 'bottom' && root.dataset.zen !== 'on';
    const before = side ? $('out-body') : $('work');
    if (card.nextElementSibling !== before) before.before(card);
  }
  narrow.addEventListener('change', placeLessonCard);
  new MutationObserver(placeLessonCard).observe(root, { attributes: true, attributeFilter: ['data-panel', 'data-zen'] });
  placeLessonCard();
  lessons = initLessons({
    view, store, engine, btn: $('btn-lessons'), panel: $('lesson'), el, EXAMPLES, openExample,
    // «resume» من التبويب اللي فيه المؤشر فعلًا (بالتقسيم ممكن يكون الجهة الثانية): غير هيك بينكتب نص ملف تاني على الخطوة
    resume: tabs.active.lesson || 0,
    closed: () => { const t = tabs.active; if (t) { t.lesson = 0; t.kind = 'file'; } },
    open: async (text, name, id) => {
      closeMenus(); registry.panels.open('output'); await openDoc(text, name, null, id); cons.clearSheet();
      view.dispatch({ selection: { anchor: view.state.doc.length } }); view.focus(); dropKeyboard();
    },
  });
}
// ───────────── الأمثلة في لوحة الجانب (learn-page.js): الدروس والأمثلة والجولة بصفحة وحدة، بلوحة learn.js ─────────────
learn.mount((box) => mountLearnPage(box, {
  el, lessons, EXAMPLES, openExample,
  startTour: __PRIVATE_LESSONS__ ? () => registry.commands.run('show.start') : null,
  showOutput: () => registry.panels.open('output'),
}));
// ───────────── لوحة الأوامر والفتح السريع (palette.js) ─────────────
/** الفتح السريع: الملفات المفتوحة أول، وبعدها نسخ سابقة (ما انحفظت) والأمثلة */
function quickFiles() {
  const rows = [];
  for (const t of tabs.list()) rows.push({ id: 'tab:' + t.id, label: t.name, hint: t === tabs.active ? 'مفتوح · الحالي' : 'مفتوح', mark: t.dirty, run: () => { tabs.activate(t); view.focus(); } });
  for (const r of engine.isDesktop ? loadRecent() : []) {
    if (tabs.list().some((t) => t.handle?.path === r.path)) continue;
    rows.push({ id: 'rc:' + r.path, label: r.name, hint: 'أخيرًا · \u2066' + r.path + '\u2069', run: async () => { try { const f = await invoke('read_text_file', { path: r.path }); await openFileDoc(f.text, f.name, { path: f.path }); } catch (e) { flash('تعذّر فتح الملف: ' + (e.message || e)); } } });
  }
  for (const b of loadBackups()) {
    const first = (b.text.split('\n').find((l) => l.trim()) || '').trim().slice(0, 40);
    rows.push({ id: 'bk:' + b.at, label: b.name || 'بدون عنوان.nahj', hint: 'نسخة سابقة · ' + first, run: async () => { await openDoc(b.text, b.name || 'بدون عنوان.nahj', null); markUnsaved(); saveDraft(); view.focus(); } });
  }
  for (const e of EXAMPLES) rows.push({ id: 'ex:' + e.num, label: e.name, hint: 'مثال · ' + e.title, run: () => openExample(e) });
  return rows;
}
// ───────────── ربط السجلات بالواجهة: الأوامر، اللوحات، الاختصارات، الأزرار (data-cmd) ─────────────
const layout = initLayout({ root, settings, divider: $('divider'), app: $('app'), onResize: () => remeasureEditor() });
const settingsUI = initSettingsUI({ table: registry.settings, settings, askChoice });
const keys = createKeymap({ commands: registry.commands, store });
// «صدّر كملف» (src/publish: قطعة): المصدّر ملف لحاله (publish.js) بيتحمّل عند أول كبسة
async function publish() {
  closeMenus();
  const t = tabs.active;
  const ctx = {
    name: t.name, id: t.kind === 'show' ? 'show' : t.id, text: view.state.doc.toString(), path: t.handle?.path || null, desktop: engine.isDesktop, invoke,
    tabs: tabs.list().map((x) => ({ name: x.name, path: x.handle?.path || null, dirty: x.dirty, text: tabs.textOf(x) })),
  };
  const file = './publish.js'; // اسم بمتغير: esbuild ما بيضمّه لـmain.js
  try { return await (await import(file)).openPublish(ctx); } catch (e) { flash('تعذّر تصدير الملف: ' + (e.message || e)); return false; }
}
// «الطرفية»: بتظهر وبتخفي سطر «جرّب سطر» تحت الناتج (الإعداد repl، مطفي افتراضيًا)
function toggleConsole() {
  const on = !settings.state.repl;
  settings.set({ repl: on });
  if (on) { registry.panels.open('output'); $('repl').hidden = cons.busy; window.__replView?.focus(); }
}
if (engine.isDesktop) {
  $('mi-folder').hidden = false;
  $('mi-folder').dataset.cmd = 'folder.open'; // بالمتصفح ما في أمر، فما في data-cmd
  registry.commands.add({ id: 'folder.open', name: 'فتح مجلد…', group: 'ملف', run: () => { closeMenus(); registry.panels.open('explorer'); explorer.pick(); } });
}
// تراجع وأعد: على سطر «نهج›» إذا المؤشر فيه، وإلا على محرر الجهة الفعّالة
const editTarget = () => (window.__replView?.hasFocus ? window.__replView : focusedV);
const inCode = (target) => !!target?.closest?.('.cm-content[contenteditable="true"]') && !!target.closest('#editor, #editor2, #repl');
const undoNow = () => { const v = editTarget(); undo(v); v.focus(); };
const redoNow = () => { const v = editTarget(); redo(v); v.focus(); };
registerCommands(registry.commands, {
  publish, undo: undoNow, redo: redoNow, inCode, inEditor: (t) => !!t?.closest?.('#editor, #editor2'),
  registry, tabs, newFile, view, settings, layout, settingsUI, runProgram, stopProgram, game, cons, runBtn, openFile, saveFile, guide, py, lessons, openLearn, closeMenus, popover, toggleTheme, toggleConsole, copyOutput,
  openSearch: () => openSearchPanel(focusedV), openSuggest: () => openSuggest(focusedV), toggleForm: toggleFormNow, toggleSplit, otherPane,
  pickColour: () => pickColourAtCursor(focusedV), hasColour: () => !!colourAtCursor(focusedV),
});
keys.install();
initLiveValues({ settings, commands: registry.commands });
// «تتبّع» (debug.js): قطعة، الإعداد debugger
dbg = initDebugger({
  settings, commands: registry.commands, panels: registry.panels, tabs, store, view: () => focusedV, ready: () => !runBtn.disabled,
  before: () => { closeMenus(); learn.close(false); game.hide(); setStatus(''); if (layout.zen.on) layout.zen.set(false); },
});
// لوحة الملفات: بالمتصفح الملفات المفتوحة والنسخ السابقة والأمثلة؛ بسطح المكتب مجلد يختاره المستخدم (أوامر folder.rs)
explorer = initExplorer({
  root: $('explorer'), tabs, backups: loadBackups, examples: EXAMPLES, openExample,
  openBackup: async (b) => { await openDoc(b.text, b.name || 'بدون عنوان.nahj', null); markUnsaved(); saveDraft(); view.focus(); },
  openFolderFile: (f) => openFileDoc(f.text, f.name, { path: f.path }),
  desktop: engine.isDesktop, invoke,
  onToggle: (on) => { store.set('explorer', on ? 'on' : 'off'); $('btn-explorer').setAttribute('aria-expanded', String(on)); remeasureEditor(); },
});
registry.panels.add({ id: 'explorer', title: 'الملفات', place: 'left', open: () => explorer.open(), close: () => explorer.close(), isOpen: () => explorer.isOpen });
if (store.get('explorer') === 'on') explorer.open();
const palette = initPalette({ commands: registry.commands, keys, fileItems: quickFiles });
// «العرض» (src/show: قطعة): جولة على قوة اللغة. ملف لحاله (show.js) بيتحمّل عند أول كبسة
if (__PRIVATE_LESSONS__) {
  const showCtx = {
    engine, invoke, registry, tabs, cons, game, py, guide, layout, jumpTo, flash, normalizeText, view: () => focusedV,
    holdLive: holdLiveValues, openSplit: openSplitWith,
    lockRun: (v) => { tourLock = !!v; runBtn.disabled = tourLock || cons.running; },
    /** تشغيل من شريط الجولة: القفل بينفك لحظة النداء بس */
    runProgram: () => { const locked = tourLock; tourLock = false; runBtn.disabled = cons.running; runProgram(); tourLock = locked; runBtn.disabled = locked || cons.running; }, remeasure: remeasureEditor,
    /** السطر n بأعلى المحرر */
    reveal: (n) => { const at = view.state.doc.line(Math.min(n, view.state.doc.lines)).from; view.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: 'start' }) }); },
    /** برنامج شغّال أو تتبّع أو لعبة: بيوقفوا، وبنستنى لحد ما يخلص الإيقاف */
    quiet: async () => {
      closeMenus(); dbg?.stop(); game.hide(); registry.panels.close('verify');
      if (cons.running) { cons.stop(); for (let i = 0; cons.running && i < 200; i++) await new Promise((r) => setTimeout(r, 10)); }
    },
  };
  registry.commands.add({
    id: 'show.start', name: 'جولة في اللغة في دقيقتين', group: 'عرض', when: () => !runBtn.disabled,
    run: async () => {
      closeMenus();
      const file = './show.js'; // اسم بمتغير: esbuild ما بيضمّه لـmain.js
      try { await (await import(file)).openShow(showCtx); } catch (e) { flash('تعذّر فتح الجولة: ' + (e.message || e)); }
    },
  });
}
// «تحقّق» (src/verify: قطعة): سطح المكتب بس (البرهان بـlang0.exe وZ3)، فبالمتصفح ما في أمر ولا زر ولا سطر قائمة
if (engine.isDesktop) {
  const verifyCtx = {
    invoke, registry, tabs, jumpTo, putName, view: () => focusedV,
    before: () => { closeMenus(); learn.close(false); dbg?.stop(); game.hide(); setStatus(''); if (layout.zen.on) layout.zen.set(false); },
  };
  registry.commands.add({
    id: 'verify.file', name: 'تحقّق: أثبت شروط الدوال في هذا الملف', group: 'تشغيل', when: () => !runBtn.disabled && !root.dataset.show,
    run: async () => {
      const file = './verify-panel.js'; // اسم بمتغير: esbuild ما بيضمّه لـmain.js
      try { await (await import(file)).verifyCurrent(verifyCtx); } catch (e) { flash('تعذّر فتح البرهان: ' + (e.message || e)); }
    },
  });
  const button = (attrs, ...kids) => { const b = Object.assign(el('button'), { type: 'button', ...attrs }); b.dataset.cmd = 'verify.file'; b.append(...kids); return b; };
  const item = button({ id: 'mi-verify' }, el('span', '', 'تحقّق: أثبت الشروط'));
  item.setAttribute('role', 'menuitem');
  $('mi-form').before(item);
}
registry.commands.add({ id: 'palette.commands', name: 'لوحة الأوامر', keys: ['Ctrl+Shift+P', 'Alt+P'], group: 'عرض', run: () => palette.open('cmd') });
registry.commands.add({ id: 'palette.files', name: 'فتح سريع لملف', keys: ['Ctrl+P', 'Alt+O'], group: 'ملف', run: () => palette.open('file') });
registry.commands.add({ id: 'keys.edit', name: 'اختصارات لوحة المفاتيح', group: 'عرض', run: () => palette.open('keys') });
keys.rebuild();
registry.panels
  .add({ id: 'output', title: 'الناتج', place: 'out', open: () => { learn.close(false); guide.close(false); py.close(false); registry.panels.close('verify'); }, close: () => {}, isOpen: () => !bodyEl.hidden })
  .add({ id: 'learn', title: 'تعلّم', place: 'out', cover: true, group: 'out', open: () => learn.open(), close: (r) => learn.close(r), isOpen: () => learn.isOpen() })
  .add({ id: 'guide', title: 'الدليل', place: 'out', cover: true, group: 'out', open: (w) => guide.open(w ?? null), close: (r) => guide.close(r), isOpen: () => guide.isOpen() })
  .add({ id: 'py', title: 'بايثون', place: 'out', cover: true, group: 'out', open: () => py.open(), close: (r) => py.close(r), isOpen: () => py.isOpen() });
if (lessons) registry.panels  .add({ id: 'lesson', title: 'دروس', place: 'top', open: () => lessons.start(), close: () => lessons.close(), isOpen: () => lessons.current > 0 });
document.addEventListener('click', (e) => {
  const b = e.target.closest?.('[data-cmd]');
  if (b && !b.disabled) { e.stopPropagation(); if (b.closest('.menu')) closeMenus(); registry.commands.run(b.dataset.cmd); }
});
// الحرف حسب مكان المفتاح كمان: واللوحة عربي، Ctrl+S بيوصل «س» مش s
const isKey = (e, k) => e.key.toLowerCase() === k || (!/^[a-z]$/i.test(e.key) && e.code === 'Key' + k.toUpperCase());
// ───────────── اختصارات خاصة (الباقي بالسجل: keys.js): Esc، Ctrl+C، Ctrl+L ─────────────
document.addEventListener('keydown', (e) => {
  if (e.defaultPrevented) return;
  const mod = e.ctrlKey || e.metaKey;
  if (e.key === 'Escape' && layout.zen.on && !guide.isOpen() && !py.isOpen()) { e.preventDefault(); layout.zen.set(false); view.focus(); }
  else if (e.key === 'Escape') { closeMenus(); if (guide.isOpen()) { e.preventDefault(); guide.close(true); } else if (py.isOpen()) { e.preventDefault(); py.close(true); } else if (registry.panels.isOpen('verify')) { e.preventDefault(); registry.panels.close('verify', true); } else if (learn.isOpen()) { e.preventDefault(); registry.panels.close('learn', true); view.focus(); } else if (e.target.closest?.('.col-out, #run, #stop')) { e.preventDefault(); view.focus(); } }
  else if (mod && !e.shiftKey && !e.altKey && isKey(e, 'c')) {
    // Ctrl+C: نسخ إن في تحديد، وإلا إيقاف البرنامج (أو مسح سطر «نهج›»)
    const inEditor = !!e.target.closest?.('#editor, #editor2');
    const selected = inEditor ? !view.state.selection.main.empty : !!String(getSelection()).length;
    cons.ctrlC(e, selected);
  }
  else if (mod && !e.shiftKey && !e.altKey && isKey(e, 'l') && !e.target.closest?.('#editor, #editor2')) { e.preventDefault(); cons.clearSheet(); }
});

// ───────────── بدء التشغيل ─────────────
/** نسخة ثانية من مِداد (نقر مزدوج على ملف والمحرر مفتوح) سلّمت ملفاتها لنافذتنا: نفتحها بتبويبات (المفتوح أصلًا يُفعَّل). */
async function drainOpenedFiles() {
  try {
    const { files, errors } = await invoke('take_opened_files');
    for (const f of files) await openFileDoc(f.text, f.name, { path: f.path });
    if (files.length) { firstLaunch = false; syncStartCard(); }
    for (const e of errors) flash('تعذّر فتح الملف: ' + e);
  } catch (e) { flash('تعذّر فتح الملف: ' + (e.message || e)); }
}
function listenForOpenedFiles() {
  const handler = window.__TAURI_INTERNALS__.transformCallback(() => { drainOpenedFiles(); });
  invoke('plugin:event|listen', { event: 'midad-open-files', target: { kind: 'Any' }, handler }).catch(() => {});
  drainOpenedFiles(); // ملف وصل والواجهة ما جهزت بعد
}
if (lessons) $('start-lesson').onclick = () => { lessons.start(); };
window.__app = {
  learn, openLearn, toggleSplit, explorer, registry, keys, palette, layout, settingsUI, engine, EXAMPLES, runProgram, lineDir, get firstLaunch() { return firstLaunch; }, loadText, settings, guide, py, cons, lessons,
  normalizeText, openFile, saveFile, game, tabs, flush: () => { if (draftTimer) saveDraft(); },
};
if (!store.set('probe', '1')) storageState(false); // مسكّر من الأول: بنحكي قبل ما يكتب إشي
(async () => {
  try {
    await Promise.all([checkerLoad, document.fonts.ready]);
    engine.warm();
    if (engine.isDesktop) { // ملف نهج مفتوح من سطر الأوامر (نقر مزدوج بالمستكشف)
      try {
        const file = await invoke('initial_file');
        if (file) {
          await openDoc(file.text, file.name, { path: file.path });
          firstLaunch = false;
        }
      } catch (error) { flash('تعذّر فتح الملف: ' + (error.message || error)); }
      listenForOpenedFiles();
    }
    runBtn.disabled = false;
    syncStartCard();
    if (!touch && (!document.activeElement || document.activeElement === document.body)) view.focus({ preventScroll: true }); // المؤشر بالمحرر من أول لحظة: الكتابة مباشرة (اللمس لا: لوحة المفاتيح بتطلع)
    window.__lang = true;
    lint();
    if (firstLaunch) runBtn.classList.add('pulse'); // نبضة وحدة: هاد الزر هو الخطوة الجاية
    if (draft?.dirty && view.state.doc.toString() === draft.text) flash('استُعيد آخر نص كنت تكتبه');
  } catch (e) {
    emptyEl.hidden = true;
    outEl.append(noteItem('تعذّر تحميل المفسّر', String(e)));
  } finally {
    if (engine.isDesktop) await invoke('show_start_window').catch(() => {});
  }
})();
