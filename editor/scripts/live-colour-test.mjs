// التلوين الحي (semantic-live.js) مقابل التحليل الكامل (analyze) بعد تعديلات عشوائية: ولا فرق بأي سطر ولا بأي دور.
// تشغيل: node scripts/live-colour-test.mjs [عدد التعديلات]   (بلا متصفح)
import { EditorState } from '@codemirror/state';
import { liveColour, analyze } from '../src/lang-mode.js';
import { W } from '../src/generated-words.js';

const STEPS = +(process.argv[2] || 4000);
let seed = 20261201;
const rnd = (n) => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor((seed / 2147483648) * n); };
const pick = (a) => a[rnd(a.length)];
const names = ['س', 'ص', 'مجموع', 'المجموع', 'مربع', 'طالب', 'علامة', 'نق', 'أ', 'ا', 'دائرة'];
const words = [W('kw.let'), W('kw.const'), W('kw.define'), W('kw.modify'), W('kw.type'), W('kw.for'), W('kw.case'), W('kw.use'), W('kw.has'), W('kw.either'), W('kw.or'), W('kw.and'), W('kw.gives'), W('kw.say'), W('kw.from'), W('kw.to'), W('kw.down')];
const line = () => {
  const r = rnd(10);
  if (r === 0) return '';
  if (r === 1) return '-- ' + pick(names) + ' ' + pick(words);
  if (r === 2) return '    ' + W('kw.say') + ' "' + pick(names) + '" ' + W('kw.and') + ' ' + pick(names) + ' ' + rnd(99);
  const parts = [pick(words)];
  for (let i = rnd(5); i >= 0; i--) parts.push(rnd(3) ? pick(names) : pick(words));
  return (rnd(4) ? '' : '    ') + parts.join(' ') + (rnd(3) ? '' : ' = ' + rnd(100));
};
const bits = () => pick([' ', '\n', '"', '-', '#', '=', '1', 'س', 'ال', 'x', pick(names), pick(words) + ' ', line(), line() + '\n', '\n' + line()]);

const flatten = (lines) => lines.map((toks) => [toks.str, toks.num, toks.kw, toks.map((t) => `${t.w}@${t.from}-${t.to}${t.def ? '!' : ''}`).join(' ')].join('|'));
const roles = (m) => [...m].map(([k, v]) => k + '=' + v).sort().join(',');
function compare(state, step, what) {
  const model = state.field(liveColour.model), full = analyze(state.doc.toString());
  const want = flatten(full.lines.map((toks, i) => { const from = state.doc.line(i + 1).from; const c = toks.map((t) => ({ ...t, from: t.from - from, to: t.to - from })); return Object.assign(c, { str: toks.str, num: toks.num, kw: toks.kw }); }));
  const got = flatten(model.lines);
  const fail = (msg) => { console.log(`FAIL step ${step} (${what}): ${msg}\n${JSON.stringify(state.doc.toString())}`); process.exit(1); };
  if (got.length !== want.length) fail(`lines ${got.length} != ${want.length}`);
  for (let i = 0; i < got.length; i++) if (got[i] !== want[i]) fail(`line ${i + 1}: ${got[i]} != ${want[i]}`);
  if (roles(model.defs) !== roles(full.defs)) fail(`roles ${roles(model.defs)} != ${roles(full.defs)}`);
}

const fresh = (n) => EditorState.create({ doc: Array.from({ length: n }, line).join('\n'), extensions: [liveColour.model, EditorState.allowMultipleSelections.of(true)] });
let state = fresh(40), roleChanges = 0;
compare(state, 0, 'create');
for (let step = 1; step <= STEPS; step++) {
  if (step % 400 === 0) state = fresh(pick([1, 2, 5, 60, 300]));
  const len = state.doc.length, changes = [];
  const kind = pick(['type', 'type', 'type', 'delete', 'line', 'dropLine', 'multi', 'big']);
  if (kind === 'type') changes.push({ from: rnd(len + 1), insert: bits() });
  else if (kind === 'delete') { const from = rnd(len + 1); changes.push({ from, to: Math.min(len, from + 1 + rnd(rnd(5) ? 3 : 60)) }); }
  else if (kind === 'line') { const l = state.doc.line(1 + rnd(state.doc.lines)); changes.push({ from: l.from, to: rnd(2) ? l.to : l.from, insert: line() + (rnd(2) ? '\n' : '') }); }
  else if (kind === 'dropLine') { const l = state.doc.line(1 + rnd(state.doc.lines)); changes.push({ from: l.from, to: Math.min(len, l.to + 1) }); }
  else if (kind === 'multi') { // عدة مؤشرات / استبدال الكل
    let at = rnd(20);
    while (at <= len && changes.length < 6) { const to = Math.min(len, at + rnd(4)); changes.push({ from: at, to, insert: bits() }); at = to + 1 + rnd(80); }
  } else { const from = rnd(len + 1); changes.push({ from, to: rnd(len - from + 1) + from, insert: Array.from({ length: rnd(8) }, line).join('\n') }); }
  const before = state.field(liveColour.model).defs;
  state = state.update({ changes }).state;
  if (state.field(liveColour.model).defs !== before) roleChanges++;
  compare(state, step, kind);
}
console.log(`PASS live colouring equals full analysis after ${STEPS} random edits (roles changed ${roleChanges} times)`);
