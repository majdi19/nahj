// عامل ويب: يشغّل مفسّر WASM خارج خيط الواجهة، فحلقة لا تنتهي ما بتجمّد المحرر (زر «إيقاف» بينهي العامل).
// الجلسة (متغيرات آخر تشغيل) بتعيش هون: `run` بيشغّل البرنامج بجلسة، و`eval` بينفّذ سطر «نهج›» عليها.
import { loadLang0 } from '../../web/lang0.js';
import { usesCanvas } from './canvas-lib.js';

// ناتج البرنامج يُبثّ للواجهة وهو يشتغل (حقل `stream`)، فإذا قتلت الواجهة العامل (إيقاف حلقة لا تنتهي أو مهلة) بقي الناتج الجزئي.
// أول 64 ألف حرف تُرسل فورًا (برنامج يطبع قليلًا ثم يعلق ما بيضيّع إشي)؛ بعدها كل 50 مللي ثانية على الأكثر (حتى ما نغرق الواجهة).
let curId = 0, buf = '', sentChars = 0, lastPost = 0, muted = false;
const dec = new TextDecoder();
function flush() { if (buf) { postMessage({ id: curId, stream: buf }); sentChars += buf.length; buf = ''; lastPost = performance.now(); } }
function onOut(bytes) {
  if (muted) return;
  buf += dec.decode(bytes, { stream: true });
  if (buf && (sentChars < 65536 || performance.now() - lastPost >= 50)) flush();
}
const load = (file) => fetch(file).then((r) => r.arrayBuffer()).then((b) => loadLang0(b, { onOut })).then((l) => { l.setEchoInput(2); return l; }); // الصدى: أجوبة «اسأل» تظهر بالناتج (ملوّنة)
const ready = load('./lang0.wasm');
// برنامج بيستخدم «لوحة»: محرك النشر (فيه «لوحة»)، وبيتحمّل بس لما يلزم. الجلسة بتعيش بالمحرك اللي شغّلها.
let canvasReady = null, current = null;
const canvasEngine = () => (canvasReady ||= load('./publish/lang0-publish.wasm').catch((e) => { canvasReady = null; throw e; }));
// ما شغّلناه بالجلسة يتعاد بنفس المحرك (بلا بث)
function replayHistory(lang) {
  muted = true;
  try {
    lang.replReset();
    for (const h of history) {
      if (h.kind === 'run') { if (h.seed) lang.setSeed(h.seed); lang.sessionRun(h.src, h.stdin); } else lang.replEval(h.src, false, h.stdin);
    }
  } finally { muted = false; }
}
// ما شغّلناه بالجلسة (آخر تشغيل + أسطر «نهج›»): سطر «اسأل» بالمتصفح بيعيد التشغيل بجواب زيادة، فنرجّع الجلسة لما قبله بإعادة هذا السجل.
let history = [];
ready.then(() => postMessage({ ready: true }), (e) => postMessage({ ready: false, error: String(e) }));

self.onmessage = async (e) => {
  const { id, type, src, stdin, seed, replay, quiet } = e.data;
  try {
    const core = await ready;
    let lang = current || core, moved = false;
    if (type === 'run') lang = usesCanvas(src) ? await canvasEngine() : core;
    else if (type === 'eval' && lang === core && usesCanvas(src)) { lang = await canvasEngine(); moved = true; }
    current = lang;
    curId = id; buf = ''; sentChars = 0; lastPost = 0; dec.decode();
    if (type === 'frame') { // إطار لعبة: سطرين بالجلسة، بلا بث ولا تسجيل بـhistory (ما في نمو ولا إعادة تشغيل)
      muted = true;
      try {
        const result = lang.replEval(src, false, '');
        const draw = lang.takeDraw(); // أوامر «لوحة» أرقام، مرة وحدة بالإطار
        if (draw) result.draw = draw;
        postMessage({ id, result }, draw ? [draw.nums.buffer] : []);
      } finally { muted = false; }
    } else if (type === 'eval') {
      if (replay || moved) replayHistory(lang); // الجلسة كما كانت قبل السطر: نفس التشغيل (بنفس البذرة) ثم الأسطر الناجحة قبله
      const result = lang.replEval(src, false, stdin || '');
      if (!result.needsInput) history.push({ kind: 'eval', src, stdin: stdin || '' });
      postMessage({ id, result });
    } else {
      if (seed) lang.setSeed(seed);
      history = [{ kind: 'run', src, stdin: stdin || '', seed }];
      muted = !!quiet; // quiet: ناتج التشغيل بالتقرير فقط (اللعبة ما بتبث)
      try { postMessage({ id, result: lang.sessionRun(src, stdin || '') }); } finally { muted = false; }
    }
  } catch (err) {
    postMessage({ id, error: String(err) });
  }
};
