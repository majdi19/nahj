// عامل «التتبّع» (debug.js): بينعمل مع كل جلسة وبينقتل بعد ما يبعت السجل. نسخة لحالها من المحرّك بويب أسمبلي (بسطح المكتب
// كمان)، فما في ملفات ولا بايثون، وما بيلمس تشغيل المستخدم ولا جلسته.   { src } → { started } ثم { trace }
// رسائل الرفض والنقص هون مش بالواجهة (حتى main.js يضل صغير): trace.why أو trace.cut بالعربي.
import { loadLang0 } from '../../web/lang0.js';
import { trace } from './debug-plan.js';

const wasm = fetch('./lang0.wasm').then((r) => r.arrayBuffer());

const CUT = { steps: 'بلغ التتبّع حدّ الخطوات', output: 'الناتج كبير جدًّا', time: 'طال التشغيل' };
function explain(t) {
  if (t.steps) return { ...t, cut: t.cut && CUT[t.cut] };
  const limits = ' لا يدعم التتبّع بعدُ الإدخال ولا الملفات ولا بايثون ولا العشوائية.';
  const why = {
    errors: 'في البرنامج أخطاء. أصلحها أولًا ثم تتبّع.',
    input: `لا يمكن تتبّع برنامج يسأل («${t.word}»).` + limits,
    effect: `لا يمكن تتبّع برنامج فيه «${t.word}».` + limits,
    import: `لا يمكن تتبّع برنامج يستخدم «${t.word}».` + limits,
    unknown: `لا يمكن التتبّع: «${t.word}» غير معروف.`,
  };
  return { why: why[t.skip] }; // غير هيك: الواجهة بتقول «ما قدرنا»
}

self.onmessage = async (e) => {
  try {
    const bytes = await wasm;
    self.postMessage({ started: true });
    self.postMessage({ trace: explain(await trace((onOut) => loadLang0(bytes, { onOut }), e.data.src)) });
  } catch {
    self.postMessage({ trace: {} });
  }
};
