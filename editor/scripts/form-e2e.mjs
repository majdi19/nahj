// فحص زر «صياغة» بكروم headless على dist/: يبدّل مختصر ← مسرود ← مختصر، الناتج نفسه بعد كل تبديل، Ctrl+Z يرجّع، يرفض عند خطأ بالصياغة،
// والتعليقات والمؤشر بيضلوا. تشغيل: node scripts/form-e2e.mjs  (بعد node scripts/build.mjs)
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const SRC = 'ليكن ع = 20\n-- تعليق مهم\nإذا ع >= 18\n    اطبع ع!=0\n    ع += 1\n\nاطبع ع\n';
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang && !!window.__editor`).catch(() => false)) break; }
  await sleep(500);
  const set = (t, head) => ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: ${JSON.stringify(t)} }, selection: { anchor: ${head} } }); v.focus(); })()`);
  const doc = () => ev(`window.__editor.state.doc.toString()`);
  const runDoc = async () => { await ev(`window.__app.cons.stop()`); await sleep(150); await ev(`window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.runProgram()`); for (let t = 0; t < 10000 && !(await ev(`!!window.__lastRun`)); t += 100) await sleep(100); return ev(`window.__lastRun && window.__lastRun.stdout`); };
  const click = async () => { await ev(`document.getElementById('mi-form').click()`); await sleep(1500); };
  await set(SRC, 20);
  await click();
  const prose = await doc();
  check('اتحوّل لمسرود', prose.includes('اجعل ع = 20') && prose.includes('متى كان ع لا يقل عن 18') && prose.includes('زد ع 1'), JSON.stringify(prose.slice(0, 60)));
  check('التعليق وسطر فاضي بقوا', prose.includes('-- تعليق مهم') && prose.includes('\n\nاكتب ع'));
  const head = await ev(`window.__editor.state.selection.main.head`);
  const lineOf = (t, pos) => t.slice(0, pos).split(String.fromCharCode(10)).length;
  check('المؤشر بقي على نفس السطر', lineOf(prose, head) === lineOf(SRC, 20), String(head));
  // نفس الناتج
  const o2 = await runDoc();
  // الأصل بيطبع نتيجة `ع!=0` (٢٠ ≠ ٠ = صح) ثم ع بعد الزيادة
  check('الناتج نفسه بعد التحويل', typeof o2 === 'string' && /صح/.test(o2) && /21|٢١/.test(o2), JSON.stringify(o2));
  // Ctrl+Z
  await ev(`window.__editor.focus()`);
  await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'z', code: 'KeyZ', modifiers: 2, windowsVirtualKeyCode: 90 });
  await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'z', code: 'KeyZ', modifiers: 2, windowsVirtualKeyCode: 90 });
  await sleep(300);
  check('Ctrl+Z بيرجّع النص الأصلي', (await doc()) === SRC);
  // ضغطتين: مسرود ثم مختصر
  await click();
  await click();
  const back = await doc();
  check('الضغطة الثانية بترجّعه مختصر', back.includes('ليكن ع = 20') && back.includes('إذا ع >= 18') && back.includes('ع += 1'), JSON.stringify(back.slice(0, 80)));
  // خطأ بالصياغة: رفض لطيف والنص ما بيتغيّر
  const BAD = 'إذا\nاطبع 1\n';
  await set(BAD, 0);
  await click();
  check('بيرفض عند خطأ ولا بيغيّر النص', (await doc()) === BAD);
  const msg = await ev(`document.body.innerText`);
  check('بيعرض رسالة بالعربي', msg.includes('خطأ في الكود'));
} finally {
  await chrome.close();
  server.kill();
}
console.log(bad ? `FAILED: ${bad}` : 'ALL PASS');
process.exit(bad ? 1 : 0);
