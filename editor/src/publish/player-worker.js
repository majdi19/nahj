// عامل الصفحة المنشورة (من Blob): المفسّر بعيد عن خيط الصفحة، فحلقة لا تنتهي ما بتجمّدها و«وقّف» بينهي العامل.
// نفس طريقة المحرر مع «اسأل»: التشغيل بيقف عند السؤال اللي ما إله جواب، وبعد الجواب بينعاد بكل الأجوبة وبنفس البذرة.
import { loadLang0 } from '../../../web/lang0.js';

const dec = new TextDecoder();
let lang = null, ready = null, id = 0, buf = '', sent = 0, last = 0, muted = false;
function flush() { if (!buf) return; postMessage({ id, stream: buf }); sent += buf.length; buf = ''; last = performance.now(); }
function onOut(bytes) {
  if (muted) return; // إطارات اللعبة: الناتج بالتقرير فقط
  buf += dec.decode(bytes, { stream: true });
  if (sent < 65536 || performance.now() - last >= 50) flush(); // أول الناتج فورًا، وبعدها كل 50 م.ث
}

self.onmessage = async (e) => {
  const m = e.data;
  try {
    if (m.type === 'init') {
      ready = loadLang0(m.wasm, { onOut }).then((l) => {
        l.setEchoInput(2);
        for (const x of m.modules) l.addModule(x.name, x.text);
        lang = l;
      });
      await ready;
      return;
    }
    await ready;
    id = m.id; buf = ''; sent = 0; last = 0; dec.decode();
    muted = m.type === 'start' || m.type === 'frame';
    if (m.type === 'frame') { // سطرين بجلسة اللعبة، ومعهم ما رسمته «لوحة» بالإطار
      const result = lang.replEval(m.src, false, '');
      const draw = lang.takeDraw();
      if (draw) result.draw = draw;
      postMessage({ id, result }, draw ? [draw.nums.buffer] : []);
      return;
    }
    lang.setSeed(m.seed);
    const r = m.type === 'start' ? lang.sessionRun(m.src, '') : lang.run(m.src, m.stdin);
    postMessage({ id, result: r });
  } catch (err) {
    postMessage({ id: m.id ?? id, error: String(err) });
  }
};
