// حجم الصفحة المنشورة بالبايت (لـscripts/budgets.py): بيجمّعها نفس مصدّر «انشر» المبني (dist/publish.js: المشغّل والعامل
// وتنسيقه والخط والرخصة والقالب) لبرنامج من سطر واحد بلا حزم، فأي زيادة بقطعة من الصفحة بتبان هون. لازم `node scripts/build.mjs` قبله.
//   node scripts/page-size.mjs [lang0-publish.wasm]     (بلا وسيط: نسخة dist، يعني المودَعة بـweb/)
import { readFileSync } from 'node:fs';

const wasm = process.argv[2];
const dist = new URL('../dist/', import.meta.url);
// المصدّر بيجيب قطعه بـfetch نسبي؛ هون من القرص
globalThis.fetch = async (u) => {
  const rel = String(u).replace(/^\.\//, '');
  return new Response(readFileSync(wasm && rel === 'publish/lang0-publish.wasm' ? wasm : new URL(rel, dist)));
};
const { makePage } = await import(new URL('publish.js', dist));
const { html } = await makePage({ name: 'قياس.nahj', text: 'اطبع 1\n', path: null, id: 'size', tabs: [], desktop: false });
console.log(Buffer.byteLength(html));
