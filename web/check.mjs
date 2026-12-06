// Node check: the playground test fixtures via wasm vs the native binary. Usage: node web/check.mjs <native-exe>
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { loadLang0 } from './lang0.js';
const exe = process.argv[2];
const dir = new URL('../lang0/tests/fixtures/playground/', import.meta.url);
const lang = await loadLang0(readFileSync(new URL('./lang0.wasm', import.meta.url)));
lang.setSeed(12345);
process.env.LANG0_SEED = '12345';
let bad = 0;
for (const f of readdirSync(dir).filter((n) => n.endsWith('.l0')).sort()) {
  const src = readFileSync(new URL(f, dir), 'utf8');
  const inF = new URL(f.replace(/\.l0$/, '.in'), dir);
  const stdin = existsSync(inF) ? readFileSync(inF, 'utf8') : '';
  const w = lang.run(src, stdin);
  const n = spawnSync(exe, [fileURLToPath(new URL(f, dir))], { input: stdin, encoding: 'utf8' });
  const same = w.stdout === n.stdout && (w.ok === (n.status === 0));
  if (!same) bad++;
  console.log(same ? 'MATCH ' : 'DIFF  ', f, 'ok=' + w.ok, 'bytes=' + w.stdout.length, same ? '' : JSON.stringify([w, n.stdout]).slice(0, 400));
}
process.exit(bad ? 1 : 0);
