// Runs the programs of tests/vm_parity.rs through lang0.wasm on BOTH engines (tree interpreter, then the VM through `setVm`).
// Usage: node wasm_parity.mjs <lang0.wasm> <web/lang0.js> <jobs.tsv> <results.tsv>
//   jobs.tsv   : suite \t name \t hex(source) \t hex(stdin)       one program per line
//   results.tsv: suite \t name \t engine \t ok(1/0) \t hex(stdout) \t diagnostics (severity:code:line:col, ;-joined) \t -
// A trap of the wasm instance is written as ok=0 with the diagnostic TRAP:<message>, and the module is re-instantiated.
import { readFileSync, writeFileSync, appendFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const [, , wasmPath, gluePath, jobsPath, outPath] = process.argv;
const { loadLang0 } = await import(pathToFileURL(gluePath).href);
const bytes = readFileSync(wasmPath);
let lang = await loadLang0(bytes);
if (!lang.setVm || lang.setVm(false) !== true) {
  console.error('this lang0.wasm has no set_vm export: rebuild it from this source (web/build.sh)');
  process.exit(3);
}
const unhex = (h) => Buffer.from(h, 'hex').toString('utf8');
const hex = (s) => Buffer.from(s, 'utf8').toString('hex');
writeFileSync(outPath, '');
const lines = readFileSync(jobsPath, 'utf8').split('\n').filter((l) => l.length);
let traps = 0;
for (const line of lines) {
  const [suite, name, hsrc, hin] = line.split('\t');
  const src = unhex(hsrc);
  const stdin = unhex(hin);
  for (const engine of ['tree', 'vm']) {
    let rec;
    try {
      lang.setVm(engine === 'vm');
      lang.setSeed(12345);
      const r = lang.run(src, stdin);
      const diags = (r.diags || []).map((d) => `${d.severity}:${d.code}:${d.line}:${d.col}`).join(';');
      rec = [suite, name, engine, r.ok ? 1 : 0, hex(r.stdout ?? ''), diags, '-'];
    } catch (e) {
      traps++;
      rec = [suite, name, engine, 0, '', 'TRAP:' + String(e && e.message ? e.message : e).replace(/[\t\n]/g, ' '), '-'];
      lang = await loadLang0(bytes);
    }
    appendFileSync(outPath, rec.join('\t') + '\n');
  }
}
lang.setVm(false);
console.log(`wasm parity: ${lines.length} programs x 2 engines run, ${traps} traps`);
