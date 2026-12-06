// «لوحة» مبنية مرتين: بالمحرك (lang0-publish.wasm، سطح اللعب) وبالحزمة حزم/لوحة (باقي المحركات). هون بنتأكد إنهم بيرسموا نفس الإشي:
// أوامر المثال من المحرك = أوامر ناتج الحزمة المسجّل (مثال.out، بيفحصه scripts/حزم.py)، والألوان نفسها. بلا متصفح:
// node editor/scripts/lawha-test.mjs
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { loadLang0 } from '../../web/lang0.js';

const at = (p) => fileURLToPath(new URL('../../' + p, import.meta.url));
const read = (p) => readFileSync(at(p), 'utf8').replace(/\r\n/g, '\n');
// game.js بيستورد محرك المحرر (متصفح بس): بنحمّل نسخة بلاه
const tmp = mkdtempSync(join(tmpdir(), 'lawha-'));
const game = join(tmp, 'game.mjs');
writeFileSync(game, read('editor/src/game.js').replace("import * as engine from './engine.js';", 'const engine = {};').replace("'./generated-words.js'", `'${new URL('../src/generated-words.js', import.meta.url)}'`));
const { parseFrame } = await import(pathToFileURL(game));
rmSync(tmp, { recursive: true, force: true });

let bad = 0;
const same = (name, got, want) => { const ok = got === want; console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${ok ? '' : `\n      got  ${got}\n      want ${want}`}`); if (!ok) bad++; };
const lang = await loadLang0(readFileSync(at('web/lang0-publish.wasm')));
const run = (src) => { const r = lang.run(src, ''); return { ...r, draw: lang.takeDraw() }; };

const example = run(read('حزم/لوحة/مثال.nahj'));
same('the example draws the same commands as the pack', JSON.stringify(parseFrame(example.stdout, example.draw)), JSON.stringify(parseFrame(read('حزم/لوحة/مثال.out'))));
const colours = [...read('حزم/لوحة/لوحة.nahj').matchAll(/^ثابت (\S+) = "(#[0-9a-f]{6})"$/gm)];
same('14 colours in the pack', String(colours.length), '14');
same('the engine has the same colour values', run(`استخدم لوحة\nاطبع ${colours.map((m) => m[1]).join(' و ')}`).stdout.trim(), colours.map((m) => m[2]).join(' '));
const mixed = run('استخدم لوحة\nدائرة 1 مع 1 على 1\nاطبع "@دائرة 2 2 2 #000000"\nدائرة 3 مع 3 على 3');
same('calls and printed @ lines keep their order', parseFrame(mixed.stdout, mixed.draw).map((k) => k.n[0]).join(' '), '1 2 3');
process.exit(bad ? 1 : 0);
