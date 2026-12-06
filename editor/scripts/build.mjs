// يجمّع المحرر في dist/ (esbuild): الواجهة + عامل WASM + الخطوط المحلية (@fontsource) + lang0.wasm.
import { build, transformSync } from 'esbuild';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const here = (p) => fileURLToPath(new URL('../' + p, import.meta.url));
const t0 = Date.now();
const includeLessons = process.env.NAHJ_PRIVATE_LESSONS === '1';
if (spawnSync(process.execPath, [here('scripts/gen-lang.mjs')], { windowsHide: true, stdio: 'inherit' }).status) process.exit(1);
if (includeLessons && spawnSync(process.execPath, [here('scripts/gen-lessons.mjs')], { windowsHide: true, stdio: 'inherit' }).status) process.exit(1);
if (spawnSync(process.execPath, [here('scripts/gen-guide.mjs')], { windowsHide: true, stdio: 'inherit' }).status) process.exit(1);
rmSync(here('dist'), { recursive: true, force: true });
mkdirSync(here('dist/fonts'), { recursive: true });
// خمس علل بكودميرور (@codemirror/view 6.44.2) بنصلّحهم وقت التجميع. إذا تغيّر كودميرور والموضع ما انلقى، البناء بيفشل:
// افحص العلّة (bidi-nasty-e2e) وشيل التصليح أو عدّله.
//  1. الاتجاه (computeCharTypes): النقطة أو «:» أو «,» بين رقمين بسياق لاتيني (v2.0، 1.2 بنص أو تعليق) بتضل «رقم» والرقمين
//     حواليها بيصيروا «L»، فالسطر بينقص لمقاطع غلط والمؤشر بالأسهم بينط لورا. (قاعدة W7 على الفاصل كمان.)
//  2. قراءة الـDOM بعد الكتابة (DOMReader.readRange): سطر تحته عنصر «كتلة» (عنوان الخطأ) فاصل السطر محسوب على العنصر،
//     والقارئ ما كان يكتبه، فكودميرور بيفكّر إنه انمحى: أي حرف بآخر سطر فيه خطأ كان يلزق السطر اللي بعده فيه.
//  3. تظليل التحديد (rectanglesForRange): مقاطع السطر مرتّبة بصريًا، والحلقة كانت توقف (break) عند أول مقطع بعد نهاية
//     التحديد بدل ما تتخطّاه، فنص فيه إنجليزي وعربي ما بيتظلّل لما التحديد يخلص جوّاه.
//  4. السهم بآخر السطر (moveVisually): آخر ضغطة بترجّع «آخر السطر» المنطقي حتى لو مرسوم بنص السطر (سطر لاتيني آخره تعليق
//     عربي منتهي برقم أو لاتيني): المؤشر بينط لورا. بهالحالة بنوقف بالموضع المرسوم على الطرف.
//  5. السهم لورا (→ بسطر عربي) عند طرف رقم (moveVisually): كان يرجّع موضع «جوّا الرقم» (50 ← بعده) بنفس نقطة الشاشة تبعت
//     «قبله»، فالضغطة الجاية بتنط عن مواضع. الموضع المعتمد على الحد هو تبع المقطع الأقل مستوى، بالاتجاهين (caretSide).
// وإضافة وحدة (مش علّة): بنكشف computeOrder كـEditorView.bidiOrder، فـcaretSide بيحسب المستويات بخوارزمية الرسم نفسها.
const CM_FIXES = [
  [/if \(!nextSpan\)\s*return forward \? EditorSelection\.cursor\(line\.to, 1\) : EditorSelection\.cursor\(line\.from, -1\);/g,
    () => 'if (!nextSpan) return !forward ? EditorSelection.cursor(line.from, -1) : span.to == line.length ? EditorSelection.cursor(line.to, 1) : EditorSelection.cursor(nextIndex + line.from, span.forward(forward, dir) ? -1 : 1, span.level);'],
  [/if \(spanFrom >= endPos\)\s*break;/g, () => 'if (spanFrom >= endPos) continue;'],
  [/type = types\[i\] = prev;/g, () => 'type = prev, types[i] = prev == 8 && prevStrong == 1 ? 1 : prev;'],
  [/if \(nextSpan\.level \+ \(forward \? 0 : 1\) < span\.level\)/g, () => 'if (nextSpan.level < span.level)'],
  [/for \(let i = fromTile\.iter\(\); !i\.next\(\)\.done;\) \{[\s\S]*?this\.append\(i\.value\);\s*\}/g, (m) => m + ' if (tile.breakAfter) this.lineBreak();'],
];
const cmFixes = { name: 'cm-fixes', setup(b) {
  b.onLoad({ filter: /@codemirror[\\/]view[\\/]dist[\\/]index\.js$/ }, (a) => {
    let src = readFileSync(a.path, 'utf8');
    for (const [bad, fix] of CM_FIXES) {
      if (src.match(bad)?.length !== 1) throw new Error(`cm-fixes: ${bad} not found exactly once in ${a.path}`);
      src = src.replace(bad, fix);
    }
    if (src.match(/^function computeOrder\(line, direction, isolates\)/gm)?.length !== 1) throw new Error(`cm-fixes: computeOrder not found in ${a.path}`);
    return { contents: src + ';EditorView.bidiOrder = computeOrder;', loader: 'js' };
  });
} };
const noLessons = { name: 'no-lessons', setup(build) {
  build.onResolve({ filter: /^[.][/]lessons[.]js$/ }, () => ({ path: 'lessons', namespace: 'no-lessons' }));
  build.onLoad({ filter: /.*/, namespace: 'no-lessons' }, () => ({ contents: 'export const initLessons = () => null;' }));
} };
const common = {
  bundle: true, minify: true, sourcemap: false, target: 'es2022', logLevel: 'info',
  define: { __PRIVATE_LESSONS__: JSON.stringify(includeLessons) },
  plugins: includeLessons ? [cmFixes] : [cmFixes, noLessons],
};
await build({ ...common, entryPoints: [here('src/main.js')], format: 'esm', outfile: here('dist/main.js') });
await build({ ...common, entryPoints: [here('src/worker.js')], format: 'iife', outfile: here('dist/worker.js') });
await build({ ...common, entryPoints: [here('src/check-worker.js')], format: 'iife', outfile: here('dist/check-worker.js') });
await build({ ...common, entryPoints: [here('src/live-worker.js')], format: 'iife', outfile: here('dist/live-worker.js') });
await build({ ...common, entryPoints: [here('src/debug-worker.js')], format: 'iife', outfile: here('dist/debug-worker.js') });
// «انشر» (src/publish): المصدّر بيتحمّل عند أول كبسة، والمشغّل والعامل نصّين بينحطّوا جوّا الصفحة المنشورة (فبلا «ar» مهرّبة: charset utf8)
const DISK_LIBS = ['os', 'pathlib'].flatMap((m) => [...readFileSync(here(`../lang0/pylib/${m}.txt`), 'utf8').matchAll(new RegExp(String.raw`^وحدة\s+(\S+)\s*=\s*` + m + String.raw`\s*$`, 'gm'))].map((x) => x[1]));
if (!DISK_LIBS.length) throw new Error('ما لقيت أسماء مكتبتي النظام والمسارات بـlang0/pylib');
// game.js (التحليل والرسم وكشف اللعبة) بيستورد محرّك المحرر لسطحه هو؛ هون ما بنحتاجه
const noEngine = { name: 'no-engine', setup(b) {
  b.onResolve({ filter: /^[.][/]engine[.]js$/ }, () => ({ path: 'engine', namespace: 'stub' }));
  b.onLoad({ filter: /.*/, namespace: 'stub' }, () => ({ contents: 'export const newLane = () => null;' }));
} };
await build({ ...common, plugins: [noEngine], charset: 'utf8', entryPoints: [here('src/publish/publish.js')], format: 'esm', outfile: here('dist/publish.js'), define: { __DISK_LIBS__: JSON.stringify(DISK_LIBS) } });
// الصفحة المنشورة ما بتحمل جدول الكلمات كله: بس المعرّفات اللي game.js بيطلبها بنصّها. طلب بمعرّف مش مكتوب بنصّه، أو
// ملف تاني بالمشغّل بيستورد الجدول، بيفشّل البناء (الأسماء الناقصة، متل SPELLINGS، esbuild ما بيلاقيها).
const gameSrc = readFileSync(here('src/game.js'), 'utf8');
const asked = [...gameSrc.matchAll(/\b(?:word|FORM)\(([^)]*)\)/g)].map((m) => /^'([\w.]+)'$/.exec(m[1])?.[1]);
if (!asked.length || asked.includes(undefined)) throw new Error('player-words: game.js لازم يطلب الكلمة بمعرّفها مكتوب بنصّه');
const table = await import(new URL('../src/generated-words.js', import.meta.url));
const slim = Object.fromEntries([...new Set(asked)].map((id) => [id, [table.W(id), table.FORM(id)]]));
const playerWords = { name: 'player-words', setup(b) {
  b.onLoad({ filter: /generated-words\.js$/ }, () => ({ contents: `const T = ${JSON.stringify(slim)};\nexport const W = (id) => T[id][0];\nexport const FORM = (id) => T[id][1];\n`, loader: 'js' }));
} };
await build({ ...common, plugins: [noEngine, playerWords], charset: 'utf8', entryPoints: [here('src/publish/player.js'), here('src/publish/player-worker.js')], format: 'iife', outdir: here('dist/publish'), define: { __PUBLISHED__: 'true' } });
// التنسيق بينحطّ جوّا كل صفحة منشورة (حد حجمها بـscripts/budgets.json): مضغوط بلا تعليقات
writeFileSync(here('dist/publish/player.css'), transformSync(readFileSync(here('src/publish/player.css'), 'utf8'), { loader: 'css', minify: true, charset: 'utf8' }).code);
cpSync(here('../web/lang0-publish.wasm'), here('dist/publish/lang0-publish.wasm'));
let index = readFileSync(here('src/index.html'), 'utf8');
if (!includeLessons) {
  index = index.replace(/^.*id="(?:btn-lessons|lesson)".*\n/gm, '')
    .replace(/<button id="start-lesson"[^>]*>[^<]*<\/button>/, '')
    .replace('title="الدروس والأمثلة">تعلّم', 'title="أمثلة نهج">أمثلة')
    .replace('data-cmd="learn" aria-selected="false">تعلّم', 'data-cmd="learn" aria-selected="false">أمثلة');
}
writeFileSync(here('dist/index.html'), index);
cpSync(here('src/style.css'), here('dist/style.css'));
cpSync(here('../web/lang0.wasm'), here('dist/lang0.wasm'));
cpSync(here('../web/lang0-tools.wasm'), here('dist/lang0-tools.wasm')); // يُحمَّل كسولًا عند «حوّل لبايثون»
cpSync(here('../playground/icon.png'), here('dist/icon.png'));
for (const f of ['noon-slash-400', 'noon-slash-500']) cpSync(here(`src/fonts/${f}.woff`), here(`dist/fonts/${f}.woff`)); // القسمة المعكوسة (scripts/gen-slash-font.py)
// الخطوط: أسماء قصيرة يشير إليها style.css
const fs = (pkg, file, out) => cpSync(here(`node_modules/@fontsource/${pkg}/files/${file}.woff2`), here(`dist/fonts/${out}.woff2`));
for (const w of [400, 500, 600]) {
  fs('ibm-plex-sans-arabic', `ibm-plex-sans-arabic-arabic-${w}-normal`, `plex-arabic-${w}`);
  fs('ibm-plex-sans-arabic', `ibm-plex-sans-arabic-latin-${w}-normal`, `plex-latin-${w}`);
  fs('noto-naskh-arabic', `noto-naskh-arabic-arabic-${w}-normal`, `naskh-${w}`);
  fs('noto-kufi-arabic', `noto-kufi-arabic-arabic-${w}-normal`, `kufi-${w}`);
}
for (const w of [400, 500]) fs('cascadia-code', `cascadia-code-latin-${w}-normal`, `cascadia-${w}`);
// رخص الخطوط (OFL) جنب ملفاتها: نص كل حزمة كما هو، وإشعار الخط المشتق. إذا غاب نص، البناء بيفشل.
for (const pkg of ['ibm-plex-sans-arabic', 'noto-naskh-arabic', 'noto-kufi-arabic', 'cascadia-code']) cpSync(here(`node_modules/@fontsource/${pkg}/LICENSE`), here(`dist/fonts/${pkg}-OFL.txt`));
cpSync(here('src/fonts/noon-slash-OFL.txt'), here('dist/fonts/noon-slash-OFL.txt'));
for (const f of ['noon-mono-400.woff2', 'noon-mono-OFL.txt']) cpSync(here(`src/fonts/${f}`), here(`dist/fonts/${f}`)); // ناتج الصفحة المنشورة (scripts/gen-mono-font.py)
// «العرض» (src/show: قطعة): ملف لحاله بيتحمّل عند أول كبسة، وبرنامجه ولعبته من مجلد «أمثلة» كما هم
if (includeLessons) {
  await build({ ...common, entryPoints: [here('src/show/show.js')], format: 'esm', outfile: here('dist/show.js') });
  cpSync(here('src/show/show.css'), here('dist/show.css'));
  mkdirSync(here('dist/show'), { recursive: true });
  for (const [from, to] of [['أمثلة/عرض/جولة/جولة.nahj', 'tour.nahj'], ['lang0/tests/fixtures/publish/لعبتي.nahj', 'game.nahj']]) cpSync(here('../' + from), here('dist/show/' + to));
}
// «تحقّق» (src/verify: قطعة): اللوحة ملف لحاله بيتحمّل عند أول استعمال، وتنسيق النتيجة مشترك مع «العرض»
await build({ ...common, entryPoints: [here('src/verify/panel.js')], format: 'esm', outfile: here('dist/verify-panel.js') });
cpSync(here('src/verify/verify.css'), here('dist/verify.css'));
console.log(`built dist/ in ${Date.now() - t0} ms`);
