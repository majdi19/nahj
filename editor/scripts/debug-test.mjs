// المنقّح خطوة خطوة، بلا متصفح: التحليل والسجل (debug-plan.js) على المفسّر الحقيقي (web/lang0.wasm).
//  ١) شو بيعمل المحرّك فعلًا (رؤية متغيرات الخارج، الإغلاقات، «:»…): القواعد اللي اللقطة مبنية عليها.
//  ٢) الخطوات والقيم بكل خطوة.  ٣) اللقطة ما بتعمل خطأ ما كان بالأصل.  ٤) فرق على كل برامج المشروع: ناتج النسخة بلا أسطرنا = الأصلي.
// تشغيل: node scripts/debug-test.mjs   (من editor/، بعد gen-lang.mjs أو البناء)
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { loadLang0 } from '../../web/lang0.js';
import { plan, trace, LIMITS } from '../src/debug-plan.js';

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const root = fileURLToPath(new URL('../../', import.meta.url));
const wasm = readFileSync(join(root, 'web/lang0.wasm'));
const load = (onOut) => loadLang0(wasm, { onOut });
const lang = await loadLang0(wasm);
const L = (...l) => l.join('\n');
const run = (src, limits) => trace(load, src, limits);
const errorsOf = (r) => r.diags.filter((d) => d.severity !== 'warning');

/** كل خطوة بسطر: «رقم السطر[@الدالة] اسم=قيمة …» (معطى بـ«*»، من برّا بـ«^»، عم تتعدّل بـ«~» وبين قوسين اللي بيقراه البرنامج،
 *  خطوة بلا لقطة جديدة بـ«?») */
const show = (t) => t.steps.map((s) => [s.line + (s.fn ? '@' + s.fn : '') + (s.stale ? '?' : ''),
  ...s.vars.map(([n, v, k, read]) => ['', '*', '^', '~'][k] + n + '=' + v + (k === 3 ? `(${read})` : ''))].join(' '));
const same = async (name, src, want) => {
  const t = await run(src);
  const got = t.steps ? show(t) : [JSON.stringify(t)];
  check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got));
  return t;
};

// ───── ١) سلوك المحرّك (الأسئلة المفتوحة بالمواصفة) ─────
const raw = (src) => { const c = errorsOf(lang.check(src)); if (c.length) return 'check ' + c[0].code; const r = lang.run(src); return r.stdout + errorsOf(r).map((d) => '!' + d.code).join(''); };
const engine = (name, src, want) => check('engine: ' + name, raw(src) === want, JSON.stringify(raw(src)));
engine('a function sees an outer variable', L('ليكن عام = 5', 'عرّف ف س', '    اطبع عام و س', 'ف 1'), '5 1\n');
engine('a function cannot assign an outer variable', L('ليكن عام = 5', 'عرّف ف س', '    عام = س', 'ف 1'), '!X007');
engine('a function cannot append to an outer list', L('ليكن ق = قائمة 1', 'عرّف ف س', '    أضف س إلى ق', 'ف 2'), '!X007');
engine('a plain parameter is a copy', L('عرّف ف ق', '    أضف 9 إلى ق', 'ليكن أ = قائمة 1', 'ف أ', 'اطبع أ'), '[1]\n');
engine('a modifying function changes the caller value', L('عدّل ف ق', '    أضف 9 إلى ق', 'ليكن أ = قائمة 1', 'ف أ', 'اطبع أ'), '[1، 9]\n');
engine('functions are hoisted, outer variables are not', L('ف', 'ليكن س = 1', 'عرّف ف', '    اطبع س'), '!X001');
engine('a variable of a block is gone after it', L('إذا صح', '    ليكن ص = 2', 'اطبع ص'), '!X001');
engine('a nested function copies the locals before its definition', L('عرّف خارجي', '    ليكن أ = 1', '    عرّف داخلي', '        اطبع أ', '    أ = 5', '    داخلي', 'خارجي'), '1\n');
engine('a nested function does not see a later local', L('عرّف خارجي', '    عرّف داخلي', '        اطبع ب', '    ليكن ب = 2', '    داخلي', 'خارجي'), '!X001');
engine('a lambda captures the value', L('ليكن ن = 10', 'ليكن ف = س يعطي س + ن', 'ن = 100', 'اطبع طبّق ف على قائمة 1'), '[11]\n');
engine('a block cannot open with a colon', L('إذا صح: اطبع 1'), 'check P002');

// ───── ٢) الخطوات والقيم ─────
await same('straight lines: the line of a step has not run yet', L('ليكن س = 2', 'ليكن ص = س * 3 -- تعليق', '', '-- سطر تعليق', 'س = س + ص', 'اطبع س'),
  ['1', '2 س=2', '5 س=2 ص=6', '6 س=8 ص=6', '0 س=8 ص=6']);
const loop = await same('loop: the body each time, the loop variable only inside', L('ليكن مج = 0', 'لكل ع من 1 إلى 3', '    مج = مج + ع', 'اطبع مج'),
  ['1', '2 مج=0', '3 مج=0 ع=1', '3 مج=1 ع=2', '3 مج=3 ع=3', '4 مج=6', '0 مج=6']);
check('output up to each step', loop.steps.map((s) => loop.out.slice(0, s.out)).join('|') === '|||||' + '|6\n', JSON.stringify(loop.steps.map((s) => s.out)));
await same('function: params first, then locals, then what is outside', L('ليكن عام = 10', 'عرّف مربع س', '    ليكن ن = س * س', '    أرجع ن + عام', 'ليكن ص = مربع 3', 'اطبع ص'),
  ['1', '5 عام=10', '3@مربع *س=3 ^عام=10', '4@مربع *س=3 ن=9 ^عام=10', '6 عام=10 ص=19', '0 عام=10 ص=19']);
await same('two params with a preposition, and a default', L('عرّف جمع أ مع ب = 2', '    أرجع أ + ب', 'اطبع جمع 1'),
  ['3', '2@جمع *أ=1 *ب=2', '0']);
await same('recursion', L('عرّف مض ن', '    إذا ن لا يزيد عن 1', '        أرجع 1', '    أرجع ن * مض (ن - 1)', 'اطبع مض 2'),
  ['5', '2@مض *ن=2', '4@مض *ن=2', '2@مض *ن=1', '3@مض *ن=1', '0']);
await same('while, if, else: no step on «else», only the branch that ran', L('ليكن س = 2', 'طالما س أكبر من 0', '    إذا س يساوي 2', '        اطبع "أ"', '    وإلا', '        اطبع "ب"', '    س = س - 1'),
  ['1', '2 س=2', '3 س=2', '4 س=2', '7 س=2', '3 س=1', '6 س=1', '7 س=1', '0 س=0']);
await same('else-if has a step before its condition', L('ليكن س = 1', 'إذا س أكبر من 2', '    اطبع "أ"', 'وإلا إذا س أكبر من 0', '    اطبع "ب"'),
  ['1', '2 س=1', '4 س=1', '5 س=1', '0 س=1']);
await same('one-line «then» is one step', L('ليكن س = 4', 'إذا س أكبر من 1 فاطبع "كبير"', 'وإلا', '    س = 0'), ['1', '2 س=4', '0 س=4']);
await same('match: steps inside the arms, the binder is visible', L('ليكن ر = نجاح 5', 'حسب ر', '    حالة نجاح ق', '        اطبع ق', '    حالة فشل خ', '        اطبع خ'),
  ['1', '2 ر=نجاح 5', '4 ر=نجاح 5 ق=5', '0 ر=نجاح 5']);
await same('a method sees itself, and a modifying method shows the change', L('نوع صندوق له قيمة', '    عدّل زيادة', '        قيمة الصندوق = قيمة الصندوق + 1', '        اطبع "تم"', 'ليكن ع = صندوق له قيمة 0', 'زيادة ع', 'اطبع ع'),
  ['5', '6 ع=صندوق له قيمة 0', '3@زيادة *الصندوق=صندوق له قيمة 0 ~ع=صندوق له قيمة 0(صندوق له قيمة 0)', '4@زيادة *الصندوق=صندوق له قيمة 1 ~ع=صندوق له قيمة 1(صندوق له قيمة 0)', '7 ع=صندوق له قيمة 1', '0 ع=صندوق له قيمة 1']);
await same('a modifying function', L('عدّل ضف ق', '    أضف 9 إلى ق', 'ليكن أ = قائمة 1', 'ضف أ', 'اطبع أ'),
  ['3', '4 أ=[1]', '2@ضف *ق=[1] ~أ=[1]([1])', '5 أ=[1، 9]', '0 أ=[1، 9]']);
await same('multi-line values and continuation lines have no step', L('ليكن ق = قائمة', '    1', '    2', 'ليكن ن = ق', '    ثم معكوسة', 'ليكن س = (1 +', '    2)', 'اطبع ن'),
  ['1', '4 ق=[1، 2]', '6 ق=[1، 2] ن=[2، 1]', '8 ق=[1، 2] ن=[2، 1] س=3', '0 ق=[1، 2] ن=[2، 1] س=3']);
await same('several statements on a line: one step before the line', L('ليكن س = 1. ليكن ص = 2', 'اطبع س + ص'), ['1', '2 س=1 ص=2', '0 س=1 ص=2']);
await same('contract clauses and loop clauses stay first', L('عرّف ف س', '    يشترط س أكبر من 0', '    أرجع س', 'ليكن م = 2', 'طالما م أكبر من 0', '    ينقص م', '    م = م - ف 1'),
  ['4', '5 م=2', '7 م=2', '3@ف *س=1 ^م=2', '7 م=1', '3@ف *س=1 ^م=1', '0 م=0']);
await same('use line has no step', L('استخدم رياضيات', 'ليكن س = جذر 16'), ['2', '0 س=4.0']);
await same('a boolean and a text value', L('ليكن أ = صح', 'ليكن ن = "مرحبا بك"', 'اطبع أ'), ['1', '2 أ=صح', '3 أ=صح ن=مرحبا بك', '0 أ=صح ن=مرحبا بك']);

// ───── «وإلا إذا» ─────
engine('else-if is the same as an «if» inside «else»', L('ليكن س = 1', 'إذا س أكبر من 2', '    اطبع "أ"', 'وإلا', '    إذا س أكبر من 0', '        اطبع "ب"', '    وإلا', '        اطبع "ج"'), 'ب\n');
const chain = (x) => L('عرّف صنف س', '    إذا س أكبر من 10', '        أرجع "كبير"', '    -- تعليق بين الفروع', '    وإلا إذا س أكبر من 5', '        ليكن وسط = س', '        أرجع "وسط {وسط}"',
  '    وإلا إذا (س أكبر من', '            2)', '        أرجع "صغير"', '    وإلا إذا س أكبر من 0 فأرجع "قليل"', '    وإلا', '        أرجع "صفر"', `اطبع صنف ${x}`);
const path = async (x) => (await run(chain(x))).steps.filter((s) => s.fn).map((s) => s.line);
for (const [x, lines] of [[20, [2, 3]], [7, [2, 5, 6, 7]], [3, [2, 5, 8, 10]], [1, [2, 5, 8, 11]], [0, [2, 5, 8, 11, 13]]]) {
  const t = await run(chain(x));
  check(`else-if chain with ${x}: a step for every condition tried`, JSON.stringify(await path(x)) === JSON.stringify(lines) && t.out === lang.run(chain(x)).stdout && !t.error, JSON.stringify([await path(x), t.out, t.error]));
}
check('a condition on two lines: the step covers both', (await run(chain(3))).steps.some((s) => s.line === 8 && s.end === 9));
await same('else-if inside a loop: break and continue still work', L('لكل ع من 1 إلى 4', '    إذا ع يساوي 1', '        تابع', '    وإلا إذا ع يساوي 3', '        توقف', '    وإلا إذا ع يساوي 2', '        اطبع "اثنين"'),
  ['1', '2 ع=1', '3 ع=1', '2 ع=2', '4 ع=2', '6 ع=2', '7 ع=2', '2 ع=3', '4 ع=3', '5 ع=3', '0']);
const elifErr = await same('error inside an else-if condition lands on its own step', L('ليكن س = 0', 'إذا س يساوي 1', '    اطبع 1', 'وإلا إذا 1 / س أكبر من 0', '    اطبع 2'), ['1', '2 س=0', '4 س=0']);
check('error in the condition: line, no old values', elifErr.error?.line === 4 && !elifErr.steps.at(-1).stale, JSON.stringify(elifErr.error));
const longChain = L('ليكن س = 150', 'إذا س يساوي 0', '    اطبع 0', ...Array.from({ length: 200 }, (_, i) => [`وإلا إذا س يساوي ${i + 1}`, `    اطبع ${i + 1}`]).flat());
const lc = await run(longChain);
check('a very long chain is still traced (with or without its condition steps)', lc.out === '150\n' && !lc.error && lc.steps.length >= 3, JSON.stringify([lc.fail, lc.out, lc.steps?.length]));

// ───── أكثر من أمر بالسطر، وأمر على أكثر من سطر ─────
await same('a line that starts with a statement and opens a block', L('ليكن س = 1. إذا س أكبر من 0', '    اطبع "نعم"'), ['1', '2 س=1', '0 س=1']);
await same('the Arabic semicolon, inside a block too', L('إذا صح', '    ليكن أ = 1؛ اطبع أ', 'اطبع 2'), ['1', '2', '3', '0']);
await same('«use» with a statement after it has a step', L('استخدم رياضيات. ليكن س = جذر 4', 'اطبع س'), ['1', '2 س=2.0', '0 س=2.0']);
const spans = async (src) => (await run(src)).steps.map((s) => s.line + '-' + s.end).join(' ');
check('a statement on several lines: one step covering all of them', (await spans(L('ليكن ق = قائمة', '    1', '    2', 'ليكن ن = ق', '    ثم معكوسة', 'ليكن س = (1 +', '    2)', 'اطبع ن'))) === '1-3 4-5 6-7 8-8 0-0');
check('a header over two lines covers the header only, not its body', (await spans(L('ليكن س = 1', 'إذا (س أكبر من', '        0)', '    اطبع س'))) === '1-1 2-3 4-4 0-0');

// ───── دالة «عدّل»: متغيّر المنادي بقيمته الحيّة ─────
engine('inside a modifying function the caller variable still reads old', L('ليكن أ = قائمة 1', 'عدّل ضف ق', '    أضف 9 إلى ق', '    اطبع أ', '    اطبع ق', 'ضف أ', 'اطبع أ'), '[1]\n[1، 9]\n[1، 9]\n');
await same('live value after each change, with what the program reads', L('ليكن أ = قائمة 1', 'عدّل ضف ق', '    أضف 9 إلى ق', '    أضف 8 إلى ق', '    اطبع ق', 'ضف أ'),
  ['1', '6 أ=[1]', '3@ضف *ق=[1] ~أ=[1]([1])', '4@ضف *ق=[1، 9] ~أ=[1، 9]([1])', '5@ضف *ق=[1، 9، 8] ~أ=[1، 9، 8]([1])', '0 أ=[1، 9، 8]']);
await same('through a second modifying function', L('ليكن أ = 1', 'عدّل داخلي س', '    س = س + 1', '    اطبع س', 'عدّل خارجي ص', '    ص = ص + 10', '    داخلي ص', '    اطبع ص', 'خارجي أ'),
  ['1', '9 أ=1', '6@خارجي *ص=1 ~أ=1(1)', '7@خارجي *ص=11 ~أ=11(1)', '3@داخلي *س=11 ~أ=11(1)', '4@داخلي *س=12 ~أ=12(1)', '8@خارجي *ص=12 ~أ=12(1)', '0 أ=12']);
const rec = await run(L('ليكن أ = 0', 'عدّل زيد س', '    س = س + 1', '    إذا س أقل من 3', '        زيد س', '    اطبع س', 'زيد أ', 'اطبع أ'));
check('recursion that passes its own parameter', show(rec).filter((x) => x.includes('@')).every((x) => /\*س=(\d) ~أ=\1\(0\)$/.test(x)) && rec.out.endsWith('3\n'), JSON.stringify(show(rec)));
await same('two variables: each call marks its own', L('ليكن أ = 1', 'ليكن ب = 5', 'عدّل كبّر س', '    س = س + 1', '    اطبع س', 'كبّر أ', 'كبّر ب'),
  ['1', '2 أ=1', '6 أ=1 ب=5', '4@كبّر *س=1 ~أ=1(1) ^ب=5', '5@كبّر *س=2 ~أ=2(1) ^ب=5', '7 أ=2 ب=5', '4@كبّر *س=5 ^أ=2 ~ب=5(5)', '5@كبّر *س=6 ^أ=2 ~ب=6(5)', '0 أ=2 ب=6']);
await same('a local passed in: no outer variable is touched', L('ليكن أ = 1', 'عدّل كبّر س', '    س = س + 1', '    اطبع س', 'عرّف جرّب', '    ليكن م = 1', '    كبّر م', '    اطبع م', 'جرّب'),
  ['1', '9 أ=1', '6@جرّب ^أ=1', '7@جرّب م=1 ^أ=1', '3@كبّر *س=1 ^أ=1', '4@كبّر *س=2 ^أ=1', '8@جرّب م=2 ^أ=1', '0 أ=1']);
await same('a local with the name of an outer variable is not the outer one', L('ليكن أ = 1', 'عدّل كبّر س', '    س = س + 1', '    اطبع س', 'عرّف جرّب', '    ليكن أ = 1', '    كبّر أ', 'جرّب'),
  ['1', '8 أ=1', '6@جرّب ^أ=1', '7@جرّب أ=1', '3@كبّر *س=1 ^أ=1', '4@كبّر *س=2 ^أ=1', '0 أ=1']);
const both = await run(L('ليكن أ = 1', 'ليكن ب = 1', 'عدّل كبّر س', '    س = س + 1', '    اطبع س', 'كبّر أ. كبّر ب'));
check('two calls on one line with different variables: neither is claimed', both.steps.every((s) => s.vars.every((v) => v[2] !== 3)) && !both.error, JSON.stringify(show(both)));
const part = await run(L('نوع صندوق له محتوى', 'ليكن ع = صندوق له محتوى 1', 'عدّل كبّر س', '    س = س + 1', '    اطبع س', 'كبّر محتوى ع', 'اطبع ع'));
check('a field passed in: nothing is claimed about the whole variable', part.steps.every((s) => s.vars.every((v) => v[2] !== 3)) && !part.error, JSON.stringify([show(part), part.error, part.fail]));

// ───── ٣) اللقطة ما بتعمل خطأ ─────
const clean = async (name, src, want) => { const t = await same(name, src, want); check(name + ': no error added', t.error === null && raw(src).indexOf('!') < 0, JSON.stringify(t.error) + raw(src)); };
await clean('called before an outer variable exists: it is not printed', L('ف', 'ليكن س = 1', 'عرّف ف', '    اطبع 2'),
  ['1', '4@ف', '2', '0 س=1']);
await clean('called between two variables: only the earlier one', L('ليكن أ = 1', 'ف', 'ليكن ب = 2', 'عرّف ف', '    اطبع أ'),
  ['1', '2 أ=1', '5@ف ^أ=1', '3 أ=1', '0 أ=1 ب=2']);
await clean('called early through another function', L('عرّف أول', '    ثاني', 'عرّف ثاني', '    اطبع 1', 'أول', 'ليكن س = 1', 'ثاني'),
  ['5', '2@أول', '4@ثاني', '6', '7 س=1', '4@ثاني', '0 س=1']);
await clean('a variable defined after the function but before the call is printed', L('عرّف ف', '    اطبع عام', 'ليكن عام = 7', 'ف'),
  ['3', '4 عام=7', '2@ف ^عام=7', '0 عام=7']);
await clean('a call inside a text part counts as a call', L('اطبع "{ف}"', 'ليكن س = 1', 'عرّف ف', '    أرجع 3'),
  ['1', '4@ف', '2', '0 س=1']);
await clean('nested function: the locals before it', L('عرّف خارجي', '    ليكن أ = 1', '    عرّف داخلي', '        اطبع أ', '    ليكن ب = 2', '    أ = 5', '    داخلي', 'خارجي'),
  ['8', '2@خارجي', '5@خارجي أ=1', '6@خارجي أ=1 ب=2', '7@خارجي أ=5 ب=2', '4@داخلي ^أ=1', '0']);
await clean('nested function called before its line: no locals from around', L('عرّف خارجي', '    داخلي', '    ليكن أ = 1', '    عرّف داخلي', '        اطبع 2', 'خارجي'),
  ['6', '2@خارجي', '5@داخلي', '3@خارجي', '0']);
await clean('nested function inside an if block', L('إذا صح', '    ليكن أ = 1', '    عرّف داخلي', '        اطبع أ', '    داخلي'),
  ['1', '2', '5 أ=1', '4@داخلي ^أ=1', '0']);
await clean('a name that is also a built-in word is not printed before it exists', L('عرّف ف', '    اطبع 1', 'ف', 'ليكن العدد = 3', 'اطبع العدد'),
  ['3', '2@ف', '4', '5 العدد=3', '0 العدد=3']);
await clean('a parameter hides an outer variable with the same name', L('ليكن س = 100', 'عرّف ف س', '    اطبع س', 'ف 1'),
  ['1', '4 س=100', '3@ف *س=1', '0 س=100']);

// ───── أخطاء وقت التشغيل ─────
const e1 = await same('error: the last step is the failing line', L('ليكن س = 1', 'ليكن ص = 0', 'اطبع س / ص', 'اطبع 9'), ['1', '2 س=1', '3 س=1 ص=0']);
check('error: line and message', e1.error?.line === 3 && e1.error.message.length > 3, JSON.stringify(e1.error));
const e2 = await same('error inside a function', L('عرّف ف س', '    أرجع 10 / س', 'ليكن ص = ف 0'), ['3', '2@ف *س=0']);
check('error inside a function: line', e2.error?.line === 2);
const e3 = await same('error in a loop condition (a line with no step): an extra step, marked old', L('ليكن س = 1', 'طالما 10 / س أكبر من 0', '    س = س - 1'), ['1', '2 س=1', '3 س=1', '2? س=1']);
check('error in a loop condition: line', e3.error?.line === 2);
const e4 = await run(L('ليكن س = 1', 'اطبع "قبل"', 'اطبع س / 0'));
check('output before the error is kept', e4.out === 'قبل\n' && e4.steps.at(-1).out === e4.out.length, JSON.stringify(e4.out));

// ───── ما بينتتبّع ─────
const no = async (name, src, why) => { const t = await run(src); check('not traced: ' + name, t.skip === why, JSON.stringify(t)); };
await no('input', 'ليكن س = اسأل "اسمك؟"', 'input');
await no('files', 'استخدم ملفات\nاطبع 1', 'import');
await no('file write', 'اكتب "x" في "a.txt"', 'effect');
await no('python', 'ليكن م = بايثون "math"', 'effect');
await no('random', 'اطبع عشوائي من 1 إلى 6', 'effect');
await no('another module', 'استخدم إحصاء\nاطبع 1', 'import');
await no('a program with errors', 'ليكن = ', 'errors');

// ───── الحدود ─────
const many = await run(L('ليكن س = 0', 'طالما صح', '    س = س + 1'));
check('endless loop: cut at the step limit, all steps whole', many.cut === 'steps' && many.steps.length === LIMITS.steps && many.error === null && many.steps.at(-1).vars.length === 1, `${many.cut} ${many.steps?.length}`);
check('step limit: the values are right up to the end', many.steps.at(-1).vars[0][1] === String(LIMITS.steps - 3), many.steps.at(-1).vars[0][1]);
const flood = await run(L('طالما صح', `    اطبع "${'ص'.repeat(3000)}"`), { steps: 1e9, bytes: 100000, ms: 5000 });
check('print flood: cut at the output limit', flood.cut === 'output' && flood.steps.length > 5, `${flood.cut} ${flood.steps?.length}`);
let clock = 0;
const slow = await trace(load, L('ليكن س = 0', 'طالما صح', '    س = س + 1'), { steps: 1e9, bytes: 1e9, ms: 50 }, () => clock++);
check('time limit', slow.cut === 'time' && slow.steps.length > 5, `${slow.cut} ${slow.steps?.length}`);
const long = await run('ليكن ن = "' + 'ا'.repeat(1000) + '"\nاطبع 1');
check('a long value is clipped', long.steps[1].vars[0][1].length <= 401, String(long.steps[1].vars[0][1].length));
const p = plan(L('ليكن س = 1', 'إذا س يساوي 1', '    اطبع س'));
const kept = p.src.split('\n').filter((_, i) => p.lineMap[i]);
check('the user lines are untouched, ours are marked in the line map', kept.join('\n') === L('ليكن س = 1', 'إذا س يساوي 1', '    اطبع س') && p.lineMap.length === p.src.split('\n').length);

// ───── ٤) فرق على كل برامج المشروع ─────
function files(dir) {
  let list = [];
  try { for (const n of readdirSync(dir)) { const q = join(dir, n); if (statSync(q).isDirectory()) list = list.concat(files(q)); else if (/\.(l0|nahj)$/.test(n)) list.push(q); } } catch { /* مجلد مش موجود */ }
  return list;
}
// مجلد الدروس خاص وقد لا يكون موجودًا في نسخة المستودع العامة.
const corpus = ['playground/examples', 'lang0/tests', 'lang0/docs', 'editor/lessons', 'حزم', 'bench', 'lang0/benches']
  .filter((d) => existsSync(join(root, d))).flatMap((d) => files(join(root, d)));
const HEAVY = /bench|scaling|big_loop|deep|stress|perf/i;
let ran = 0, stepped = 0, whole = 0, cutN = 0, refused = 0, invalid = 0, failedRuns = 0;
const broken = [], differ = [];
for (const f of corpus) {
  if (HEAVY.test(f)) continue;
  const src = readFileSync(f, 'utf8').replace(/^﻿/, '').replace(/\r\n/g, '\n');
  if (errorsOf(lang.check(src)).length) { invalid++; continue; }
  const name = f.slice(root.length);
  const t = await run(src);
  if (t.skip) { refused++; continue; }
  if (t.fail) { if (t.fail === 'crash') failedRuns++; else broken.push(name); continue; }
  ran++; stepped += t.steps.length;
  if (t.cut) { cutN++; continue; } // البرنامج الأصلي ممكن ما يخلص: ما منقارن
  whole++;
  const a = lang.run(src), err = errorsOf(a)[0];
  if (t.out !== a.stdout || (err?.message ?? null) !== (t.error?.message ?? null)) differ.push(name);
}
console.log(`corpus: ${corpus.length} files, ${ran} traced (${stepped} steps, ${whole} whole, ${cutN} cut), ${refused} refused, ${invalid} with errors, ${failedRuns} crashed, ${broken.length} not instrumentable`);
check('corpus: enough programs were really compared', whole >= 250 && stepped >= 2000, `${whole} ${stepped}`);
check('corpus: every instrumented program compiles and no error comes from our lines', broken.length === 0, broken.slice(0, 5).join(' '));
check('corpus: output without our lines and the error are identical to the original', differ.length === 0, differ.slice(0, 8).join(' '));

console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
