// Runs many Nahj programs through lang0.wasm in ONE node process (one instantiate, many runs).
// Usage: node wasm_runner.mjs <lang0.wasm> <web/lang0.js> <jobs.json> <results.jsonl>
//   jobs.json    : [{ "src": "...", "stdin": "...", "mode": "run" | "check" }, ...]
//   results.jsonl: one JSON line per job as soon as it finishes (so a hang still leaves partial results):
//                  { i, ok, stdout, codes: [...], severities: [...], diags: [...], diagnostics, ms }
//                  or { i, trap: "message", ms } when the wasm instance trapped (the module is re-instantiated).
import { readFileSync, appendFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const [, , wasmPath, gluePath, jobsPath, outPath] = process.argv;
const { loadLang0 } = await import(pathToFileURL(gluePath).href);
const bytes = readFileSync(wasmPath);
let lang = await loadLang0(bytes);
lang.setSeed(12345);
const jobs = JSON.parse(readFileSync(jobsPath, 'utf8'));
writeFileSync(outPath, '');
for (let i = 0; i < jobs.length; i++) {
  const job = jobs[i];
  const t0 = performance.now();
  let rec;
  try {
    const r = job.mode === 'check' ? lang.check(job.src) : lang.run(job.src, job.stdin || '');
    const diags = r.diags || [];
    rec = {
      i,
      ok: r.ok,
      stdout: r.stdout ?? '',
      codes: diags.map((d) => d.code),
      severities: diags.map((d) => d.severity),
      diags,
      diagnostics: r.diagnostics ?? '',
    };
  } catch (e) {
    rec = { i, trap: String(e && e.message ? e.message : e) };
    lang = await loadLang0(bytes);
    lang.setSeed(12345);
  }
  rec.ms = performance.now() - t0;
  appendFileSync(outPath, JSON.stringify(rec) + '\n');
}
