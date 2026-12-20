// واجهة الصفحة المنشورة: الناتج، جواب «اسأل»، «شغّل من جديد»، «وقّف»، والأخطاء. بلا أي ملف من برّا.
import { runGame } from './player-game.js';

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const OPEN = '\uE000', CLOSE = '\uE001'; // حول جواب «اسأل» بالناتج
const LIMIT_MS = 10000, MAX_CHARS = 2e6, MAX_LINES = 5000;

const data = JSON.parse($('nahj-data').textContent);
const out = $('out'), form = $('ask'), input = $('answer'), errors = $('errors'), status = $('status'), again = $('again'), halt = $('halt');

let wasm = null, workerURL = null, worker = null, nextId = 0, pending = 0, timer = 0;
let answers = [], seed = 1, shown = '', partial = '', line = null, ans = null, lines = 0, capped = false, due = 0;
// للفحص الآلي: ناتج البرنامج (بلا الأجوبة) وحالته
const state = { status: 'loading', get stdout() { return plain(shown); }, ok: null, codes: [], asked: 0 };
window.__nahj = state;

const plain = (s) => s.replace(/\uE000[^\uE001]*\uE001\n/g, '');
const dirFor = (t) => { for (const ch of t) { if (/[A-Za-z]/.test(ch)) return 'ltr'; if (/\p{L}/u.test(ch)) return 'rtl'; } return 'rtl'; };

// سطر رسم بلا ولا حرف (رموز الجداول، أو سطر ببلّش بـ| أو +-) بينكتب من اليسار، وإلا زواياه بتنقلب. سطور الأعداد بتضل متل ما هي.
const DRAWING = /[─-▟]|^\s*(?:\||\+[-=])/;

// «كلمة عدد» ما بينفصلوا بآخر السطر (على التليفون كان العدد يضل لحاله بسطر). الغلاف span بلا dir ولا unicode-bidi، فترتيب
// الاتجاه والنص المنسوخ ما بيتغيّروا. الزوج الأطول من PAIR_MAX بيضل ينكسر عادي (ما بيطلع برّا الشاشة).
const PAIR = /(?<!\S)\S{0,24}\p{L}\S{0,24}(?: [=:+×÷*/-])? [-+−]?[0-9٠-٩]\S{0,24}/gu, PAIR_MAX = 24;
function glue(box) {
  const found = [...box.textContent.matchAll(PAIR)].filter((m) => m[0].length <= PAIR_MAX);
  if (!found.length) return;
  /** (عقدة النص، الإزاحة) للحرف رقم i من السطر */
  const at = (i, end) => {
    const walk = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) { if (i < n.length || (end && i === n.length)) return [n, i]; i -= n.length; }
  };
  // من الآخر للأول: إزاحات اللي قبل بتضل صحيحة
  for (const m of found.reverse()) {
    const r = document.createRange();
    r.setStart(...at(m.index)); r.setEnd(...at(m.index + m[0].length, true));
    // طرف جوّا جواب «اسأل» الملوّن أو جوّا غلاف: بناخده كله
    while (r.startContainer.parentNode !== box) r.setStartBefore(r.startContainer.parentNode);
    while (r.endContainer !== box && r.endContainer.parentNode !== box) r.setEndAfter(r.endContainer.parentNode);
    if (r.toString().length > PAIR_MAX) continue;
    const pair = el('span', 'nb');
    pair.append(r.extractContents());
    r.insertNode(pair);
  }
}

// العدد السالب بتضل إشارته على يساره: سطر كله أعداد وحساب وفيه ناقص بينكتب من اليسار، وجوّا سطر من اليمين
// (جملة عربية أو قائمة) كل عدد سالب بينعزل لحاله. النص المنسوخ ما بيتغيّر.
const SUM = /^(?=.*[-−]\s*[0-9٠-٩])[\s0-9٠-٩٫.+\-−*×÷/=()<>%]+$/u;
const SIGNED = /(?<![^\s([،,])[-−][0-9٠-٩]+(?:[.٫][0-9٠-٩]+)*/g;
function signs(box) {
  if (box.dir !== 'rtl') return;
  box.normalize();
  const walk = document.createTreeWalker(box, NodeFilter.SHOW_TEXT), texts = [];
  for (let n = walk.nextNode(); n; n = walk.nextNode()) texts.push(n);
  for (const node of texts) {
    // من الآخر للأول: إزاحات اللي قبل بتضل صحيحة
    for (const m of [...node.data.matchAll(SIGNED)].reverse()) {
      const number = node.splitText(m.index);
      number.splitText(m[0].length);
      const own = el('span');
      own.dir = 'ltr';
      number.replaceWith(own);
      own.append(number);
    }
  }
}

function clear() {out.replaceChildren(); errors.replaceChildren(); shown = ''; line = null; ans = null; lines = 0; capped = false; state.codes = []; state.ok = null; }
function write(text) {
  if (capped) return;
  for (const part of text.split(/([\n\uE000\uE001])/)) {
    if (part === '') continue;
    if (!line) {
      if (lines >= MAX_LINES) { capped = true; out.append(el('div', 'note', 'ولم يُعرض باقي الناتج لكثرته.')); return; }
      line = el('div', 'line'); line.dir = 'rtl'; out.append(line); lines++;
      if (ans) { ans = el('span', 'ans'); ans.dir = 'auto'; line.append(ans); }
    }
    if (part === '\n') {
      if (!line.firstChild) line.append(el('br'));
      else { if (!line._dir && SUM.test(line.textContent)) line.dir = 'ltr'; glue(line); signs(line); }
      line = null; continue;
    }
    if (part === OPEN) { ans = el('span', 'ans'); ans.dir = 'auto'; line.append(ans); continue; }
    if (part === CLOSE) { ans = null; continue; }
    (ans || line).append(part);
    if (!line._dir && /\p{L}/u.test(line.textContent)) { line.dir = dirFor(line.textContent); line._dir = true; }
    else if (!line._dir && DRAWING.test(line.textContent)) line.dir = 'ltr';
  }
}
/** يعرض ناتج الجولة: الجديد بس إذا هو تكملة للي معروض، وإلا من الأول */
function show(text) {
  if (!text.startsWith(shown)) { if (shown.startsWith(text)) return; out.replaceChildren(); line = null; ans = null; lines = 0; capped = false; shown = ''; }
  const follow = innerHeight + scrollY >= document.body.scrollHeight - 60;
  write(text.slice(shown.length));
  shown = text;
  if (follow) scrollTo(0, document.body.scrollHeight);
}

function say(text, kind) { status.textContent = text; status.className = kind || ''; }
function setState(s) {
  state.status = s;
  halt.hidden = !(s === 'running' || s === 'asking' || s === 'playing');
  again.disabled = s === 'loading';
  form.hidden = s !== 'asking';
}

const newWorker = () => { const w = new Worker(workerURL); w.postMessage({ type: 'init', wasm, modules: data.modules }); return w; };
function spawn() {
  worker = newWorker();
  worker.onmessage = onMessage;
  worker.onerror = (e) => { e.preventDefault?.(); broke(e.message); };
}
const settle = () => { clearTimeout(timer); clearTimeout(due); due = 0; pending = 0; };
/** يوقف العامل. اللي وصل من الناتج ولسا ما انرسم بينرسم أول */
function kill() {
  if (pending && partial.length > shown.length) show(partial.slice(0, MAX_CHARS));
  settle();
  if (worker) worker.terminate();
  worker = null;
}
function broke(why) {
  kill(); setState('done'); state.ok = false;
  error('توقف البرنامج بسبب مشكلة في التشغيل', ['الأرجح أنّ دالة تنادي نفسها مرات كثيرة جدًّا، أو نفدت الذاكرة.', String(why || '')].filter(Boolean));
  say('');
}
function error(title, rows) {
  const box = el('article', 'err');
  box.append(el('h2', '', title));
  for (const r of rows) { const p = el('p', '', r); p.dir = 'auto'; box.append(p); }
  errors.append(box);
}
/** تقرير المحرك النصي (فيه اسم الملف والسطر الصح حتى لو الخطأ جوّا ملف مستورد) */
function showErrors(r) {
  const files = new Map(data.modules.map((m) => [m.name.normalize('NFC').replace(/[\u064B-\u0652\u0640]/g, ''), m.file]));
  const noCommand = (t) => t.replace(/\s*\([^()]*lang0[^()]*\)/g, ''); // زائر الصفحة ما عنده سطر أوامر
  const rename = (t) => t.replace(/حزم\/([^\s،]+?)\.(?:nahj|noon)/g, (all, n) => files.get(n) ?? all).replace('برنامج.nahj', data.name);
  const blocks = String(r.diagnostics || '').split(/^(?=(?:خطأ|تنبيه) \[)/m).filter((b) => b.startsWith('خطأ ['));
  for (const b of blocks.slice(0, 3)) {
    const [head, ...rest] = b.replace(/\n+$/, '').split('\n');
    error(head.replace(/^خطأ \[\w+\]: /, ''), rest.map((x) => noCommand(rename(x.trim().replace(/^← /, '').replace(/^شرح: /, '')))));
  }
  if (!blocks.length) error('لم يعمل البرنامج', [String(r.diagnostics || '')]);
}

function onMessage(e) {
  const m = e.data;
  if (m.id !== pending) return;
  if (m.error) { broke(m.error); return; }
  if (m.stream != null) {
    partial += m.stream;
    if (partial.length > MAX_CHARS) { kill(); setState('done'); state.ok = false; state.codes = ['truncated']; say('الناتج كبير جدًّا، فأُوقف البرنامج. الأرجح أنّ هناك حلقة تطبع بلا نهاية.', 'bad'); return; }
    // الرسم مجمّع: برنامج بيطبع كثير بيبعت آلاف القطع
    due ||= setTimeout(() => { due = 0; if (pending && partial.length > shown.length) show(partial); }, 30);
    return;
  }
  const r = m.result;
  settle();
  show(r.stdout || '');
  if (r.needsInput || (r.diags || []).some((d) => d.code === 'X016')) {
    state.asked++;
    setState('asking'); say('في انتظار جوابك');
    input.value = ''; input.focus({ preventScroll: true }); form.scrollIntoView({ block: 'nearest' });
    return;
  }
  state.ok = !!r.ok;
  state.codes = (r.diags || []).filter((d) => d.severity !== 'warning').map((d) => d.code);
  setState('done');
  if (!r.ok) { showErrors(r); say(''); }
  else say(shown ? 'انتهى البرنامج.' : 'انتهى البرنامج ولم يطبع شيئًا.');
}

function step() {
  if (!worker) spawn();
  partial = '';
  pending = ++nextId;
  setState('running'); say('يعمل الآن…');
  timer = setTimeout(() => {
    kill(); setState('done'); state.ok = false; state.codes = ['timeout'];
    say(`أُوقف البرنامج بعد ${LIMIT_MS / 1000} ثوانٍ. الأرجح أنّ فيه حلقة لا تنتهي.`, 'bad');
  }, LIMIT_MS);
  worker.postMessage({ type: 'run', id: pending, src: data.src, stdin: answers.length ? answers.join('\n') + '\n' : '', seed });
}
function start() {
  if (state.status === 'running') kill();
  answers = []; state.asked = 0;
  seed = (Math.random() * 2 ** 32) >>> 0 || 1;
  clear(); step();
}

form.addEventListener('submit', (e) => {
  e.preventDefault();
  if (state.status !== 'asking') return;
  const a = input.value.replace(/[\r\n]+/g, ' ');
  answers.push(a);
  show(shown + OPEN + a + CLOSE + '\n');
  step();
});
if (!data.game) again.addEventListener('click', start);
halt.addEventListener('click', () => {
  if (state.status !== 'running' && state.status !== 'asking') return;
  kill(); setState('done'); state.ok = false; state.codes = ['stopped']; say('أُوقف البرنامج.');
});

// فك حمولة الواسم (publish.js: pack94): 94 حرفًا من ASCII المطبوع بلا «<»، كل 11 حرفًا = 9 بايت.
function unpack94(text, n) {
  const idx = new Uint8Array(128);
  for (let c = 32, k = 0; c < 127; c++) if (c !== 60) idx[c] = k++;
  const out = new Uint8Array(n), P6 = 94 ** 6;
  let at = 0, to = 0;
  for (; to + 9 <= n; to += 9) {
    let a = 0, b = 0;
    for (let j = 0; j < 5; j++) a = a * 94 + idx[text.charCodeAt(at++)];
    for (let j = 0; j < 6; j++) b = b * 94 + idx[text.charCodeAt(at++)];
    let v = BigInt(a) * BigInt(P6) + BigInt(b);
    for (let j = 8; j >= 0; j--) { out[to + j] = Number(v & 255n); v >>= 8n; }
  }
  const r = n - to;
  if (r) {
    let k = 1; while (94n ** BigInt(k) < 256n ** BigInt(r)) k++;
    let v = 0n; for (let j = 0; j < k; j++) v = v * 94n + BigInt(idx[text.charCodeAt(at++)]);
    for (let j = r - 1; j >= 0; j--) { out[to + j] = Number(v & 255n); v >>= 8n; }
  }
  return out;
}

(async () => {
  try {
    const packed = unpack94($('nahj-wasm').textContent, +$('nahj-wasm').dataset.n);
    if (typeof DecompressionStream !== 'function') throw new Error('المتصفح قديم: حدّثه وافتح الصفحة من جديد.');
    wasm = await new Response(new Blob([packed]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    workerURL = URL.createObjectURL(new Blob([$('nahj-worker').textContent], { type: 'text/javascript' }));
    if (data.game) runGame({ data, $, state, say, setState, error, showErrors, again, halt, spawn: newWorker });
    else { spawn(); start(); }
  } catch (err) {
    setState('done'); state.status = 'failed';
    say('تعذّر تشغيل البرنامج في هذا المتصفح. ' + (err?.message || err), 'bad');
  }
})();
