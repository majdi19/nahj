// Call depth on lang0.wasm: the deepest recursion that works on each engine and the error beyond it.
// Usage: node wasm_depth.mjs <lang0.wasm> <web/lang0.js>      (exit 1 when a run traps or fails with anything but X015)
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const [, , wasmPath, gluePath] = process.argv;
const { loadLang0 } = await import(pathToFileURL(gluePath).href);
const bytes = readFileSync(wasmPath);
let lang = await loadLang0(bytes);
if (!lang.setVm || lang.setVm(false) !== true) {
  console.error('this lang0.wasm has no set_vm export: rebuild it from this source (web/build.sh)');
  process.exit(3);
}
const program = (n) => `عرّف مجموع_حتى ن\n    إذا ن يساوي 0\n        أرجع 0\n    أرجع ن + مجموع_حتى (ن - 1)\nقل مجموع_حتى ${n}\n`;
let bad = 0;
function works(engine, n) {
  try {
    lang.setVm(engine === 'vm');
    const r = lang.run(program(n), '');
    if (r.ok) {
      if (String(r.stdout).trim() !== String((n * (n + 1)) / 2)) { console.error(`${engine} n=${n}: wrong answer ${JSON.stringify(r.stdout)}`); bad++; }
      return true;
    }
    const codes = (r.diags || []).map((d) => d.code);
    if (!codes.includes('X015')) { console.error(`${engine} n=${n}: failed with ${codes} instead of X015`); bad++; }
    return false;
  } catch (e) {
    console.error(`${engine} n=${n}: TRAP ${e && e.message ? e.message : e}`);
    bad++;
    return false;
  }
}
const result = {};
for (const engine of ['tree', 'vm']) {
  let lo = 10, hi = 20;
  if (!works(engine, lo)) { console.error(`${engine}: even depth 10 fails`); process.exit(1); }
  while (works(engine, hi)) { lo = hi; hi *= 2; if (hi > 1e6) break; }
  while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (works(engine, mid)) lo = mid; else hi = mid; }
  result[engine] = lo;
  const beyond = works(engine, 100000);
  console.log(`wasm ${engine}: deepest working recursion ${lo}; at 100000 the program ${beyond ? 'still works (!)' : 'fails with X015'}`);
}
lang.setVm(false);
if (result.tree !== result.vm) { console.error(`wasm: the engines disagree on depth (tree ${result.tree}, vm ${result.vm})`); bad++; }
process.exit(bad ? 1 : 0);
