// عامل «القيم الحيّة» (live-values.js): نسخة لحاله من المحرّك بويب أسمبلي (بسطح المكتب كمان)، فما في ملفات ولا بايثون،
// وما بيلمس برنامج المستخدم ولا جلسته. الواجهة بتقتله عند أي كتابة أو إذا طوّل.
//   { id, src } → { id, started } ثم { id, values, errorLine } أو { id, skip, word } أو { id, fail: 'flood' | 'crash' }
import { loadLang0 } from '../../web/lang0.js';
import { plan, readOutput } from './live-values-plan.js';

const MAX_BYTES = 4 * 1024 * 1024; // ناتج (مع أسطرنا) بلا توقف: بنوقفه من جوّا قبل ما يكبر بالذاكرة
let printed = 0, flooded = false;
const onOut = (bytes) => { printed += bytes.length; if (printed > MAX_BYTES) { flooded = true; throw new Error('flood'); } };
const ready = fetch('./lang0.wasm').then((r) => r.arrayBuffer()).then((b) => loadLang0(b, { onOut }));
const broken = (lang, src) => lang.check(src).diags.some((d) => d.severity !== 'warning');

self.onmessage = async (e) => {
  const { id, src } = e.data;
  try {
    const lang = await ready;
    self.postMessage({ id, started: true });
    if (broken(lang, src)) { self.postMessage({ id, skip: 'errors' }); return; }
    const p = plan(src);
    if (!p.run) { self.postMessage({ id, skip: p.why, word: p.word }); return; }
    // نسختنا ما بتنقرا؟ ما بنعرض إشي (ولا رسالة خطأ عن أسطر مش تبعت المستخدم)
    if (!p.marks.length || broken(lang, p.src)) { self.postMessage({ id, values: [] }); return; }
    printed = 0; flooded = false;
    const r = lang.run(p.src);
    const error = (r.diags || []).find((d) => d.severity !== 'warning');
    self.postMessage({ id, values: readOutput(r.stdout || '', p.marks).values, errorLine: error ? p.lineMap[error.line - 1] || 0 : 0 });
  } catch {
    self.postMessage({ id, fail: flooded ? 'flood' : 'crash' });
  }
};
