// «قيم حيّة»، بلا متصفح: دالة التحليل (live-values-plan.js) على المفسّر الحقيقي (web/lang0.wasm).
//  ١) شو بيطلع جنب كل سطر.  ٢) شو ما بينشغّل.  ٣) فرق: كل برنامج بالمشروع بينقبل، ناتجه بعد شيل أسطرنا = ناتج الأصلي حرفًا بحرف.
// تشغيل: node scripts/live-values-test.mjs   (من editor/، بعد gen-lang.mjs أو البناء)
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { loadLang0 } from '../../web/lang0.js';
import { plan, readOutput } from '../src/live-values-plan.js';

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const root = fileURLToPath(new URL('../../', import.meta.url));
const lang = await loadLang0(readFileSync(join(root, 'web/lang0.wasm')));
const errors = (src) => lang.check(src).diags.filter((d) => d.severity !== 'warning');

/** سطر → «النوع:النص[×العدد]»، أو { skip } */
function live(src) {
  if (errors(src).length) return { skip: 'errors' };
  const p = plan(src);
  if (!p.run) return { skip: p.why, word: p.word };
  if (errors(p.src).length) return { skip: 'instrumented', src: p.src };
  const out = {};
  for (const v of readOutput(lang.run(p.src).stdout, p.marks).values) out[v.line] = `${v.kind}:${v.text}${v.count > 1 ? '×' + v.count : ''}`;
  return out;
}
const same = (name, src, want) => { const got = live(src); check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };
const L = (...l) => l.join('\n');

// ───── القيم ─────
same('bindings and assignment forms', L('ليكن س = 2', 'ليكن ص = س * 3 -- تعليق', 'س = س + 10', 'س += 1', 'ثابت ط = "نص"'),
  { 1: 'value:2', 2: 'value:6', 3: 'value:12', 4: 'value:13', 5: 'value:نص' });
same('print lines show what they print', L('ليكن س = 2', 'اطبع "الناتج" و س * 5', 'اطبع س'), { 1: 'value:2', 2: 'print:الناتج 10', 3: 'print:2' });
same('loop shows the last value and the count', L('ليكن مج = 0', 'لكل س من 1 إلى 5', '    مج = مج + س', 'اطبع مج'),
  { 1: 'value:0', 2: 'loop:5×5', 3: 'value:15×5', 4: 'print:15' });
same('if/else bodies: only the branch that ran', L('ليكن س = 1', 'إذا س أكبر من 0', '    س = 5', 'وإلا', '    س = 9', 'اطبع س'), { 1: 'value:1', 3: 'value:5', 6: 'print:5' });
same('list mutation shows the list', L('ليكن ق = قائمة 3 و 1', 'أضف 2 إلى ق', 'رتّب ق'), { 1: 'value:[3، 1]', 2: 'value:[3، 1، 2]', 3: 'value:[1، 2، 3]' });
same('functions: value inside shows the last call', L('عرّف ضعف س', '    ليكن ن = س * 2', '    أرجع ن', 'اطبع ضعف 4', 'اطبع ضعف 5'),
  { 2: 'value:10×2', 4: 'print:8', 5: 'print:10' });
same('a print inside a function called by a print line: each line shows its own', L('عرّف قولها س', '    اطبع "من جوا"', '    أرجع س', 'اطبع قولها 7'), { 2: 'print:من جوا', 4: 'print:7' });
same('runtime error: values before it stay', L('ليكن س = 1', 'اطبع 1 / 0', 'ليكن ص = 2'), { 1: 'value:1' });
same('one-line «then» form and match arms stay correct', L('ليكن س = 4', 'إذا س أكبر من 1 فاطبع "كبير"', 'وإلا', '    س = 0', 'حسب س', '    حالة 4', '        اطبع "أربعة"', '    وإلا', '        اطبع "غير"'),
  { 1: 'value:4', 7: 'print:أربعة' });
same('several statements on one line are left alone', L('ليكن س = 1. اطبع س', 'ليكن ص = 2'), { 2: 'value:2' });
same('a multi-line bracket is left alone', L('ليكن س = (1 +', '    2)', 'اطبع س'), { 3: 'print:3' });
same('a vertical list is left alone', L('ليكن ق = قائمة', '    1', '    2', 'اطبع ق'), { 4: 'print:[1، 2]' });
same('a function value is not shown', L('ليكن ف = س يعطي س * 2', 'ليكن ق = طبّق ف على قائمة 1 و 2'), { 2: 'value:[2، 4]' });
same('math is allowed when imported', L('استخدم رياضيات', 'ليكن س = جذر 16', 'ليكن ص = أرضية 2.5'), { 2: 'value:4.0', 3: 'value:2' });
check('plan does not change the user text, only adds lines', (() => { const src = L('ليكن س = 1', 'اطبع س'); const p = plan(src); const kept = p.src.split('\n').filter((_, i) => src.split('\n').includes(p.src.split('\n')[i])); return kept.join('\n') === src && p.lineMap.length === p.src.split('\n').length; })());
check('a text value keeps spaces and new lines', live('ليكن ن = "  أ\\س ب  "')[1] === 'value:  أ\n ب  ', JSON.stringify(live('ليكن ن = "  أ\\س ب  "')));

// ───── ما بينشغّل ─────
const no = (name, src, why) => { const got = live(src); check('not run: ' + name, got.skip === why, JSON.stringify(got)); };
no('input', 'ليكن س = اسأل "اسمك؟"', 'input');
no('number input', 'ليكن س = اسأل_عدد', 'input');
no('input inside a string part', 'اطبع "أهلا {اسأل}"', 'input');
no('the prose input word', 'اجعل العمر جواب "كم عمرك؟"', 'input');
no('input with the article and no hamza', 'ليكن س = الاسأل', 'input');
no('file read without import', 'اطبع اقرأ "a.txt" عند الفشل ""', 'effect');
no('file write', 'اكتب "x" في "a.txt"', 'effect');
no('file exists', 'اطبع موجود "a.txt"', 'effect');
no('file module', 'استخدم ملفات\nاطبع 1', 'import');
no('python bridge', 'ليكن م = بايثون "math"', 'effect');
no('python library', 'استخدم إحصاء\nاطبع 1', 'import');
no('some other module (a file next to the program)', 'استخدم أدواتي\nاطبع 1', 'import');
no('memory module', 'استخدم ذاكرة\nاطبع 1', 'import');
no('danger module', 'استخدم خطر\nاطبع 1', 'import');
no('board output', 'شغّل 13', 'effect');
no('board wait', 'انتظر 500', 'effect');
no('every-moment loop', 'كل لحظة\n    اطبع 1', 'effect');
no('random (would differ from a real run)', 'اطبع عشوائي من 1 إلى 6', 'effect');
no('an unknown name', 'اطبع شيءغريب', 'unknown');
no('math without its import', 'اطبع أرضية 2.5', 'unknown');
no('a program with errors', 'ليكن = ', 'errors');

// ───── فرق على كل برامج المشروع ─────
function files(dir) {
  let list = [];
  try { for (const n of readdirSync(dir)) { const p = join(dir, n); if (statSync(p).isDirectory()) list = list.concat(files(p)); else if (/\.(l0|nahj)$/.test(n)) list.push(p); } } catch { /* مجلد مش موجود */ }
  return list;
}
// مجلد الدروس خاص وقد لا يكون موجودًا في نسخة المستودع العامة.
const corpus = ['playground/examples', 'lang0/tests', 'lang0/docs', 'editor/lessons', 'حزم', 'bench', 'lang0/benches']
  .filter((d) => existsSync(join(root, d))).flatMap((d) => files(join(root, d)));
let ran = 0, marked = 0, refused = 0, invalid = 0;
const broken = [], differ = [];
// برامج بتعلق بلا نهاية أو تقيلة: ما إلها لزوم هون (المحرر بيقطعها بالمهلة)
const HEAVY = /bench|scaling|big_loop|deep|stress|perf/i;
for (const f of corpus) {
  if (HEAVY.test(f)) continue;
  const src = readFileSync(f, 'utf8').replace(/^﻿/, '').replace(/\r\n/g, '\n');
  if (errors(src).length) { invalid++; continue; }
  const p = plan(src);
  if (!p.run) { refused++; continue; }
  const name = f.slice(root.length);
  if (errors(p.src).length) { broken.push(name); continue; }
  const a = lang.run(src), b = lang.run(p.src);
  ran++; marked += p.marks.length;
  const codes = (r) => r.diags.map((d) => d.code).join();
  if (readOutput(b.stdout, p.marks).plain !== a.stdout || codes(a) !== codes(b)) differ.push(name);
}
console.log(`corpus: ${corpus.length} files, ${ran} run (${marked} marked lines), ${refused} refused by the whitelist, ${invalid} with errors, ${broken.length} not instrumentable`);
check('corpus: enough programs were really compared', ran >= 60 && marked >= 200, `${ran} ${marked}`);
check('corpus: every instrumented program compiles', broken.length === 0, broken.slice(0, 5).join(' '));
check('corpus: output and diagnostics are identical to the original', differ.length === 0, differ.slice(0, 5).join(' '));

console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
