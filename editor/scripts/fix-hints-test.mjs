// «كيف أصلحها» (src/fix-hints.js): كل مثال بالجدول بينشغّل فعلًا بالمفسّر الحالي (web/lang0.wasm) بلا أي تشخيص،
// وأسطر ناقصة وغلطانة حقيقية بتطلع من المحرّك بتنصنّف صح وإلها جملة ومثال. تشغيل: node scripts/fix-hints-test.mjs
import { readFileSync } from 'node:fs';
import { loadLang0 } from '../../web/lang0.js';
import { allEntries, fixFor, isIncomplete } from '../src/fix-hints.js';
import { W } from '../src/generated-words.js';

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const l = await loadLang0(readFileSync(new URL('../../web/lang0.wasm', import.meta.url)));
const diags = (src) => l.check(src).diags;

const entries = allEntries(diags);
const examples = [...new Set(entries.map((e) => e.example).filter(Boolean))];
for (const src of examples) {
  const d = diags(src), r = l.run(src, 'سامي\n');
  check(`example runs: ${JSON.stringify(src)}`, !d.length && r.ok, JSON.stringify(d.map((x) => x.code + ' ' + x.message)) + ' ' + (r.diagnostics || '').slice(0, 200));
}
check('every entry has a sentence', entries.every((e) => e.text.trim()), JSON.stringify(entries.filter((e) => !e.text.trim())));
// فصحى: كلمات عامية ما بتتسرّب للجدول
const SLANG = /(^|\s)(بس|مش|هون|هاد|هاي|ليش|شو|إشي|لازم|بدك|اللي|لقيت|هيك)(\s|$|[.،:])/;
check('no colloquial words in the hints', entries.every((e) => !SLANG.test(e.text)), JSON.stringify(entries.filter((e) => SLANG.test(e.text)).map((e) => e.text)));

const LET = W('kw.let'), AND = W('kw.and'), SAY = W('kw.say'), IF = W('kw.if'), LIST = W('kw.list');
const first = (src) => diags(src).find((d) => d.severity !== 'warning');
for (const src of [`${LET} احمد`, LET, `${LET} احمد =`, `${SAY} "مرحبا`, `${SAY} (1 +`, `${SAY} 1 +`, IF, `${IF} س > 1`, `${LET} ق = ${LIST} 1 ${AND}`]) {
  const d = first(src);
  check(`unfinished line is a soft hint: ${JSON.stringify(src)}`, !!d && isIncomplete(d), JSON.stringify(d));
}
// «قائمة» وحدها قائمة فاضية (قرار 11، ن2): سطر كامل، لا خطأ ولا تلميح
check(`a bare list is the empty list, not an unfinished line: ${JSON.stringify(`${LET} ق = ${LIST}`)}`, !first(`${LET} ق = ${LIST}`), JSON.stringify(first(`${LET} ق = ${LIST}`)));
for (const src of [`${LET} احمد ${AND} اسعد`, `${LET} 5 = 2`, `${SAY} 1 )`, `${LET} س ${AND} ب = 1، 2`]) {
  const d = first(src);
  check(`a real mistake stays an error: ${JSON.stringify(src)}`, !!d && !isIncomplete(d), JSON.stringify(d));
}

const line = `${LET} احمد ${AND} اسعد`;
const hint = fixFor(first(line), line, diags);
check('«two names» hint uses the user names and runs', hint.example.includes('احمد') && hint.example.includes('اسعد') && !diags(hint.example).length && l.run(hint.example).ok, JSON.stringify(hint));
const oneLine = `${LET} أ = 1 ${AND} ب = 2`;
const supported = !diags(oneLine).length;
check(`«two names» hint shows ${supported ? 'the one-line form' : 'two separate lines'} (what this engine accepts)`, hint.example.split('\n').length === (supported ? 1 : 2), JSON.stringify(hint));
check('the misleading engine suggestion is dropped for two names', hint.dropSuggestion === true);
check('an unknown code still gets a sentence', !!fixFor({ code: 'P999', message: '' }).text && !!fixFor({ code: 'Z1', message: '' }).text);
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
