// مربعات الألوان: شو بينحسب لون، وشو بينكتب مكانه (src/colour-find.js)، بلا متصفح. تشغيل: node scripts/colour-find-test.mjs
// وإذا في مفسّر (LANG0_EXE أو lang0/target/release/lang0.exe) كل صيغة مكتوبة بتنشغّل فعليًا مع حزمة «لوحة» بديلة.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fileFacts, findInLine, rewrite, toHex, toRgb } from '../src/colour-find.js';
import { NAMED } from '../src/colour-names.js';

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const j = JSON.stringify;
const USE = 'استخدم لوحة';
/** ألوان آخر سطر من البرنامج: [النوع، النص المقصود، hex] */
const find = (src) => {
  const lines = src.split('\n'), n = lines.length, line = lines[n - 1];
  return findInLine(line, n, fileFacts(lines)).map((i) => [i.kind, line.slice(i.from, i.to), i.hex]);
};
const is = (name, src, want) => check(name, j(find(src)) === j(want), j(find(src)));
const none = (name, src) => is(name, src, []);

// ───── hex: بأي ملف ─────
is('hex string', 'ليكن ل = "#ffd166"', [['hex', '#ffd166', '#ffd166']]);
is('short and upper hex', 'قل "#FfF" و "#ABCDEF"', [['hex', '#FfF', '#ffffff'], ['hex', '#ABCDEF', '#abcdef']]);
is('hex inside a drawing command', 'قل "@دائرة 100 100 20 #ff8800"', [['hex', '#ff8800', '#ff8800']]);
is('two hex in one string, with interpolation between', 'قل "@مستطيل #000000 {س} #11223344"', [['hex', '#000000', '#000000'], ['hex', '#11223344', '#112233']]);
none('hex in a -- comment', '-- اللون "#ffd166"');
none('# starts a comment', 'س = 1 #ffd166');
none('hex in a trailing comment', 'قل 1 -- "#ffd166"');
none('three digits inside longer text are not a colour', 'قل "الطلب #123"');
none('seven digits are not a colour', 'قل "#1234567"');
none('not hex letters', 'قل "#gggggg"');
is('comment marker inside a string does not hide it', 'قل "-- #ff0000"', [['hex', '#ff0000', '#ff0000']]);

// ───── الأسماء: بس مع «استخدم لوحة» ─────
none('a bare name without the pack', 'قل أحمر');
none('the pack word in a comment is not an import', '-- استخدم لوحة\nقل أحمر');
none('another pack', 'استخدم تنسيق\nقل أحمر');
is('a name with the pack', `${USE}\nقل أحمر`, [['name', 'أحمر', '#e63946']]);
is('استعمل works too', 'استعمل لوحة\nقل ذهبي', [['name', 'ذهبي', '#ffd166']]);
is('harakat and ال', `${USE}\nقل الأَحْمَر و كحلي`, [['name', 'الأَحْمَر', '#e63946'], ['name', 'كحلي', '#151b3d']]);
none('a missing hamza is a different name', `${USE}\nقل احمر`);
none('inside a string', `${USE}\nقل "أحمر"`);
none('inside a comment', `${USE}\nقل 1 -- أحمر`);
none('part of a longer name', `${USE}\nقل أحمر_غامق و لون_أحمر`);
none('inside interpolation (left alone)', `${USE}\nقل "{أحمر}"`);
none('a user variable', `${USE}\nليكن أحمر = 5\nقل أحمر`);
none('a user variable with ال', `${USE}\nليكن الأحمر = 5\nقل أحمر`);
none('assigned name', `${USE}\nأحمر = 5\nقل أحمر`);
none('a user function', `${USE}\nعرّف أحمر س\n    أرجع س\nقل أحمر 2`);
none('a parameter, inside its function', `${USE}\nعرّف ارسم أحمر\n    قل أحمر`);
is('a parameter does not hide the name outside', `${USE}\nعرّف ارسم أحمر\n    قل أحمر\nقل أحمر`, [['name', 'أحمر', '#e63946']]);
is('a default value is a use, not a definition', `${USE}\nعرّف ارسم س مع ل = أزرق`, [['name', 'أزرق', '#1d6fe0']]);
none('enum variants on one line', `${USE}\nنوع إشارة إما أحمر أو أخضر\nقل أحمر`);
none('enum variants on their own lines', `${USE}\nنوع إشارة إما\n    أحمر\n    أخضر\nقل أخضر`);
none('a field name', `${USE}\nنوع قلم له أزرق\nليكن ق = قلم له أزرق 3`);
none('a loop variable', `${USE}\nلكل أحمر في قائمة 1 و 2\n    قل أحمر`);
none('a match pattern', `${USE}\nحسب س\n    حالة أحمر`);
none('module-qualified', `${USE}\nقل لوحة.أحمر`);

// ───── لون ومزيج ─────
is('لون with the pack is one colour', `${USE}\nقل لون "#ffd166"`, [['call', 'لون "#ffd166"', '#ffd166']]);
is('لون without the pack is just its hex', 'قل لون "#ffd166"', [['hex', '#ffd166', '#ffd166']]);
is('a user لون: just the hex', `${USE}\nعرّف لون ن\n    أرجع ن\nقل لون "#ffd166"`, [['hex', '#ffd166', '#ffd166']]);
is('a parameter called لون does not hide the pack elsewhere', `${USE}\nعرّف ارسم س مع لون\n    قل لون\nقل لون "#102030"`, [['call', 'لون "#102030"', '#102030']]);
is('مزيج', `${USE}\nليكن ل = مزيج 255 مع 209 على 102`, [['mix', 'مزيج 255 مع 209 على 102', '#ffd166']]);
is('مزيج with Arabic digits', `${USE}\nليكن ل = مزيج ٠ مع ١٠ على ٢٥٥`, [['mix', 'مزيج ٠ مع ١٠ على ٢٥٥', '#000aff']]);
none('مزيج with arithmetic after it', `${USE}\nقل مزيج 1 مع 2 على 3 + 4`);
none('مزيج with a variable', `${USE}\nقل مزيج ر مع 2 على 3`);
none('مزيج out of range', `${USE}\nقل مزيج 256 مع 2 على 3`);
none('مزيج without the pack', 'قل مزيج 1 مع 2 على 3');

// ───── إعادة الكتابة ─────
const rw = (src, choice, pick = 0) => {
  const lines = src.split('\n'), n = lines.length, line = lines[n - 1], facts = fileFacts(lines);
  const c = rewrite(line, n, facts, findInLine(line, n, facts)[pick], choice);
  return c ? line.slice(0, c.from) + c.insert + line.slice(c.to) : null;
};
const GOLD = { name: 'ذهبي' }, CUSTOM = { rgb: [18, 52, 86] };
const rwIs = (name, src, choice, want, pick) => check(name, rw(src, choice, pick) === want, j(rw(src, choice, pick)));
rwIs('hex: custom colour', 'ليكن ل = "#ffd166"', CUSTOM, 'ليكن ل = "#123456"');
rwIs('hex: a named pick stays a hex string', `${USE}\nليكن ل = "#000000"`, GOLD, 'ليكن ل = "#ffd166"');
rwIs('hex: upper case is kept', 'قل "#ABCDEF"', { rgb: [171, 0, 255] }, 'قل "#AB00FF"');
rwIs('hex: alpha is kept', 'قل "#11223344"', CUSTOM, 'قل "#12345644"');
rwIs('hex: only the hex inside a command changes', 'قل "@مسح #000000 الآن"', CUSTOM, 'قل "@مسح #123456 الآن"');
rwIs('name: another name', `${USE}\nقل أحمر`, GOLD, 'قل ذهبي');
rwIs('name: ال stays', `${USE}\nقل الأحمر`, GOLD, 'قل الذهبي');
rwIs('name: custom after = needs no parentheses', `${USE}\nليكن ل = أحمر -- هون`, CUSTOM, 'ليكن ل = لون "#123456" -- هون');
rwIs('name: custom after اطبع needs none', `${USE}\n    اطبع أحمر`, CUSTOM, '    اطبع لون "#123456"');
rwIs('name: custom among arguments is parenthesised', `${USE}\nارسم 5 مع أحمر مع 7`, CUSTOM, 'ارسم 5 مع (لون "#123456") مع 7');
rwIs('name: already parenthesised', `${USE}\nقل طول (أحمر)`, CUSTOM, 'قل طول (لون "#123456")');
rwIs('name: custom when لون is the user\'s own', `${USE}\nليكن لون = 1\nليكن ل = أحمر`, CUSTOM, 'ليكن ل = مزيج 18 مع 52 على 86');
rwIs('name: no form when both are taken', `${USE}\nليكن لون = 1\nليكن مزيج = 2\nليكن ل = أحمر`, CUSTOM, null);
rwIs('لون: custom changes the hex only', `${USE}\nقل لون "#ffd166"`, CUSTOM, 'قل لون "#123456"');
rwIs('لون: a name replaces the call', `${USE}\nقل لون "#ffd166"`, GOLD, 'قل ذهبي');
rwIs('لون: a name drops the parentheses', `${USE}\nارسم (لون "#ffd166") مع 5`, GOLD, 'ارسم ذهبي مع 5');
rwIs('لون: parentheses glued to a word stay', `${USE}\nقل طول(لون "#ffd166")`, GOLD, 'قل طول(ذهبي)');
rwIs('لون: a name the user took is written as hex', `${USE}\nليكن ذهبي = 1\nقل لون "#000000"`, GOLD, 'قل لون "#ffd166"');
rwIs('مزيج: custom keeps the form', `${USE}\nليكن ل = مزيج 1 مع 2 على 3`, CUSTOM, 'ليكن ل = مزيج 18 مع 52 على 86');
rwIs('مزيج: Arabic digits stay Arabic', `${USE}\nقل مزيج ١ مع ٢ على ٣`, CUSTOM, 'قل مزيج ١٨ مع ٥٢ على ٨٦');
rwIs('مزيج: a name', `${USE}\nقل مزيج 1 مع 2 على 3`, GOLD, 'قل ذهبي');
rwIs('second colour of a line', `${USE}\nقل أحمر و أخضر`, GOLD, 'قل أحمر و ذهبي', 1);
check('hex round trip', NAMED.every(([, h]) => toHex(toRgb(h)) === h));

// ───── الأسماء وقيمها هي نفسها تبعت الحزمة ─────
const packText = readFileSync(new URL('../../حزم/لوحة/لوحة.nahj', import.meta.url), 'utf8');
const packColours = [...packText.matchAll(/^ثابت (\S+) = "(#[0-9a-f]{6})"/gm)].map((m) => `${m[1]} ${m[2]}`).sort();
check('named colours equal the pack «لوحة»', j(packColours) === j(NAMED.map(([n, h]) => `${n} ${h}`).sort()), j(packColours));

// ───── كل صيغة مكتوبة بتشتغل بالمفسّر ─────
const exe = [process.env.LANG0_EXE, fileURLToPath(new URL('../../lang0/target/release/lang0.exe', import.meta.url))].find((p) => p && existsSync(p));
if (!exe) console.log('SKIP no lang0 binary: written forms were not run');
else {
  mkdirSync(tmpdir(), { recursive: true });
  const dir = mkdtempSync(join(tmpdir(), 'nahj-colour-'));
  writeFileSync(join(dir, 'لوحة.nahj'), [...NAMED.map(([n, h]) => `ثابت ${n} = "${h}"`), '', 'عرّف لون ن', '    أرجع ن', '', 'عرّف مزيج ر مع خ على ز', '    أرجع "mix {ر} {خ} {ز}"', ''].join('\n'));
  const run = (body) => {
    writeFileSync(join(dir, 'main.nahj'), `${USE}\nعرّف ثلاثة أ مع ب مع ج\n    اطبع "{أ}|{ب}|{ج}"\n${body}\n`);
    const r = spawnSync(exe, [join(dir, 'main.nahj')], { encoding: 'utf8', timeout: 20000, windowsHide: true });
    return r.status === 0 ? r.stdout.trim().replace(/\r/g, '') : 'ERR ' + (r.stdout + r.stderr).trim();
  };
  const programs = [
    ['custom after =', 'ليكن ل = أحمر\nاطبع ل', CUSTOM, 0, '#123456'],
    ['custom after اطبع', 'اطبع أحمر', CUSTOM, 0, '#123456'],
    ['custom as first argument', 'ثلاثة أحمر مع 2 مع 3', CUSTOM, 0, '#123456|2|3'],
    ['custom as middle argument', 'ثلاثة 1 مع أحمر مع 3', CUSTOM, 0, '1|#123456|3'],
    ['custom as last argument', 'ثلاثة 1 مع 2 مع أحمر', CUSTOM, 0, '1|2|#123456'],
    ['custom inside a list', 'اطبع طول (قائمة أحمر و أخضر)', CUSTOM, 0, '2'],
    ['custom before +', 'اطبع أحمر + "!"', CUSTOM, 0, '#123456!'],
    ['custom after +', 'اطبع "!" + أحمر', CUSTOM, 0, '!#123456'],
    ['custom with ال', 'اطبع الأحمر', CUSTOM, 0, '#123456'],
    ['name replaces لون', 'ثلاثة (لون "#000000") مع 2 مع 3', GOLD, 0, '#ffd166|2|3'],
    ['name replaces مزيج', 'ثلاثة 1 مع 2 مع (مزيج 1 مع 2 على 3)', GOLD, 0, '1|2|#ffd166'],
    ['مزيج rewritten', 'اطبع مزيج 1 مع 2 على 3', CUSTOM, 0, 'mix 18 52 86'],
    ['name with ال replaced', 'اطبع الأحمر', GOLD, 0, '#ffd166'],
  ];
  for (const [what, body, choice, pick, want] of programs) {
    const lines = `${USE}\n${body}`.split('\n');
    const at = lines.findIndex((l, i) => i && findInLine(l, i + 1, fileFacts(lines)).length);
    const c = rewrite(lines[at], at + 1, fileFacts(lines), findInLine(lines[at], at + 1, fileFacts(lines))[pick], choice);
    lines[at] = lines[at].slice(0, c.from) + c.insert + lines[at].slice(c.to);
    const out = run(lines.slice(1).join('\n'));
    check(`runs: ${what}`, out === want, `${j(lines.slice(1))} → ${out}`);
  }
  rmSync(dir, { recursive: true, force: true });
}

process.exit(bad ? 1 : 0);
