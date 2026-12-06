// اختبار المطابِق (src/complete-match.js) بلا متصفح: الخمسين حالة من complete-cases.mjs (ضمن أول ٣ بنسبة ≥ ٩٠٪) + قواعد ثابتة.
// تشغيل: node scripts/complete-match-test.mjs [-v]
import { CASES } from './complete-cases.mjs';
import { suggest, fold, typedWord } from '../src/complete-match.js';

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const mk = (text) => { const ls = text.split('\n'); return { count: ls.length, text: (n) => ls[n - 1] ?? '' }; };
/** يطلب الاقتراحات بنهاية «before + typed» (المؤشر آخر النص) */
const ask = (before, typed, opts) => {
  const full = before + typed, ls = full.split('\n');
  return suggest(mk(full), ls.length, ls[ls.length - 1].length, opts);
};
const labels = (r) => (r ? r.items.map((i) => i.label) : []);

// ───── الحالات الخمسين ─────
let top1 = 0, top3 = 0;
const misses = [];
for (const c of CASES) {
  const got = labels(ask(c.before, c.typed));
  const at = got.indexOf(c.expect);
  if (at === 0) top1++;
  if (at >= 0 && at < 3) top3++; else misses.push(`«${c.typed}» (${c.group}) المتوقع «${c.expect}»، طلع: ${got.slice(0, 5).join('، ') || 'لا شي'}`);
}
const rate = top3 / CASES.length;
console.log(`حالات: ${CASES.length}، الأول: ${top1}، ضمن أول ٣: ${top3} (${(rate * 100).toFixed(1)}٪)`);
for (const m of misses) console.log('  فاتت: ' + m);
check('top-3 hit rate >= 90%', rate >= 0.9, `${(rate * 100).toFixed(1)}%`);

// ───── قواعد ثابتة ─────
check('fold: hamza, taa marbuta, yaa, tashkeel, tatweel', fold('أَإآا') === 'اااا' && fold('مدرسة') === fold('مدرسه') && fold('على') === fold('علي') && fold('رتّب') === 'رتب' && fold('كـتـاب') === 'كتاب');
check('no suggestions inside a string', ask('اطبع "مجم', '') === null);
check('no suggestions inside a comment', ask('-- مجم', '') === null && ask('# مجم', '') === null);
check('no suggestions right after a digit', ask('ليكن س = 5', 'مر') === null && ask('', '٣مج') === null);
check('no suggestions inside a word', suggest(mk('اطبع مجموع'), 1, 7) === null);
check('one letter does not open the list', ask('', 'م') === null);
check('Ctrl+Space opens with one letter', (ask('', 'م', { explicit: true })?.items.length ?? 0) > 0);
check('no suggestions where a new name is invented (after ليكن)', ask('ليكن ', 'مجم') === null);
check('no suggestions for the parameters of a definition', ask('عرّف جمع ', 'مجم') === null);
check('a variable of a sibling block is out of scope', !labels(ask('عرّف حساب\n    ليكن سري = 1\nليكن ثاني = 2\nاطبع ', 'سر')).includes('سري'));
check('a parameter is in scope only inside its body', labels(ask('عرّف ربع عدد_كبير\n    أرجع ', 'عدد_')).includes('عدد_كبير') && !labels(ask('عرّف ربع عدد_كبير\n    أرجع 1\nاطبع ', 'عدد_')).includes('عدد_كبير'));
check('a function defined below is suggested', labels(ask('اطبع مساحة 2\nعرّف مساحة نق\n    أرجع نق\nاطبع ', 'مسا')).includes('مساحة'));
check('names in scope come first', labels(ask('ليكن مجموعي = 0\nاطبع ', 'مجم'))[0] === 'مجموعي');
check('after «استخدم» only modules', labels(ask('استخدم ', 'م')) .length === 0 && labels(ask('استخدم ', 'مل', {})).every((l) => ['ملفات'].includes(l)));
check('a typed prefix of ال finds the word without it', labels(ask('عرّف جمع أ ب\n    أرجع أ\nاطبع ', 'الجمع'))[0] === 'جمع');
check('the list has at most 10 items', (ask('', 'ا', { explicit: true })?.items.length ?? 0) <= 10);
check('items carry kind and description for built-ins', (() => { const i = ask('ليكن ق = قائمة 1\nاطبع ', 'مجم').items.find((x) => x.label === 'مجموع'); return !!(i && i.kind && i.desc && i.example); })());
check('scope items carry kind and line', (() => { const i = ask('ليكن مبلغ = "أ"\nاطبع ', 'مبل').items[0]; return i.kind.length > 0 && /السطر 1/.test(i.desc + ' ' + i.kind); })());
const t0 = performance.now();
const big = Array.from({ length: 5000 }, (_, i) => `ليكن حشو${i} = ${i} + 1`).join('\n') + '\nاطبع حشو49';
ask(big, '');
const first = performance.now() - t0, t1 = performance.now();
for (let i = 0; i < 20; i++) ask(big, '');
const again = (performance.now() - t1) / 20;
console.log(`5000 lines: first ${first.toFixed(1)} ms, repeat ${again.toFixed(1)} ms`);
check("5000-line file: a repeat query under 20 ms", again < 20, `${again.toFixed(1)} ms`);
check('typedWord basics', typedWord('اطبع مجم', 8)?.typed === 'مجم' && typedWord('اطبع "مجم', 9) === null);
if (bad) { console.log(`${bad} failed`); process.exit(1); }
console.log('all passed');
