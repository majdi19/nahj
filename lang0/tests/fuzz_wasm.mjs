// Helper of syntax_fuzz.rs: reads a JSON array of programs on stdin, runs each on web/lang0.wasm and formats it in both styles with
// lang0-tools.wasm. Prints a JSON array of 3 strings per program (stdout, short form, prose form), ASCII-escaped.
import fs from 'node:fs';
import { pathToFileURL, fileURLToPath } from 'node:url';
import path from 'node:path';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..', 'web');
const { loadLang0 } = await import(pathToFileURL(path.join(web, 'lang0.js')).href);
const l = await loadLang0(fs.readFileSync(path.join(web, 'lang0.wasm')), { tools: fs.readFileSync(path.join(web, 'lang0-tools.wasm')) });
await l.loadTools();
const programs = JSON.parse(fs.readFileSync(0, 'utf8'));
const out = [];
for (const p of programs) {
  const r = l.run(p, '');
  out.push(r.stdout ?? '');
  out.push(l.formatStyle(p, 'short').text);
  out.push(l.formatStyle(p, 'prose').text);
}
const esc = (s) => JSON.stringify(s).replace(/[^\x00-\x7f]/g, (c) => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'));
process.stdout.write('[' + out.map(esc).join(',') + ']');
