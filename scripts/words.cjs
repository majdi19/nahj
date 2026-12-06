// The word table (lang0/كلمات.txt) for the JavaScript generators (editor/scripts, editors/vscode/scripts).
//   rows        [{ id, word, accepted, old, forms, start }]
//   kws         { Let: ['ليكن', 'لتكن'], ... }: every accepted spelling, normalized (like `config::KEYWORDS`)
//   w(id)       the word as shown;  wn(id) normalized;  form(id) the first agreement form
//   builtins()  the names of the built-in functions, in the order of the Rust tables
const fs = require('fs');
const path = require('path');
const lang0 = path.join(__dirname, '..', 'lang0');
const norm = (w) => w.replace(/[ً-ْـ]/g, '');

const split = (s) => (s || '').split(/\s+/).filter(Boolean);
const rows = fs.readFileSync(path.join(lang0, 'كلمات.txt'), 'utf8').replace(/^﻿/, '').split(/\r?\n/)
  .filter((l) => l.trim() && !l.trim().startsWith('#'))
  .map((l) => {
    const c = l.split('|').map((x) => x.trim());
    return { id: c[0], word: c[1], accepted: split(c[2]), old: split(c[3]), forms: split(c[4]), start: split(c[5]), prose: split(c[6]) };
  });
const byId = new Map(rows.map((r) => [r.id, r]));
const row = (id) => { const r = byId.get(id); if (!r) throw new Error('كلمات.txt: ما في معرّف ' + id); return r; };
const w = (id) => row(id).word;
const wn = (id) => norm(w(id));
const form = (id) => norm(row(id).forms[0] || w(id));
const camel = (s) => s.split('_').map((p) => p[0].toUpperCase() + p.slice(1)).join('');
const kws = {};
for (const r of rows) if (r.id.startsWith('kw.')) kws[camel(r.id.slice(3))] = [r.word, ...r.forms, ...r.accepted, ...r.old, ...r.prose.filter((p) => !/[~+]/.test(p))].map(norm);

function builtins(all) {
  const dir = path.join(lang0, 'src', 'stdlib');
  const rs = (f) => fs.readFileSync(path.join(dir, f), 'utf8');
  const word = (m, id) => (m === 'wn' ? wn(id) : w(id));
  const mod = rs('mod.rs');
  const b = mod.slice(mod.indexOf('pub static GLOBAL_FNS'));
  const out = [...b.slice(0, b.indexOf('];')).matchAll(/b!\((?:(wn?)!\(([\w.]+)\)|"([^"]+)")/g)].map((m) => m[3] || word(m[1], m[2]));
  if (!out.length) throw new Error('words.cjs: GLOBAL_FNS not found');
  if (!all) return out;
  // the other libraries (Arduino, files...): `BuiltinFn { name: ... }`
  for (const f of fs.readdirSync(dir).filter((n) => n.endsWith('.rs'))) {
    for (const m of rs(f).matchAll(/BuiltinFn \{ name: (wn?)!\(([\w.]+)\)/g)) if (!out.includes(word(m[1], m[2]))) out.push(word(m[1], m[2]));
  }
  return out;
}

module.exports = { rows, kws, w, wn, form, norm, builtins };
