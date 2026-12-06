// فحص سطح اللعبة (تجربة الرسم) بكروم headless على dist/: مفاتيح حقيقية، قياس زمن الإطار، إيقاف، أمر غلط، حلقة لا تنتهي،
// برنامج عادي، تبويب مخفي. لقطات بـ قرارات/تجربة-الرسم/. تشغيل: node scripts/game-e2e.mjs
import os from 'node:os';
try { os.setPriority(0, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch {} // الجهاز مشغول: أولوية منخفضة (الأبناء بيرثوها)
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const fx = (n) => readFileSync(fileURLToPath(new URL('../test/game/' + n, import.meta.url)), 'utf8');
const shotDir = fileURLToPath(new URL('../../قرارات/تجربة-الرسم/', import.meta.url));
mkdirSync(shotDir, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const YEL = '255 && d[i*4+1] === 183 && d[i*4+2] === 3';
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Target.setDiscoverTargets', { discover: true });
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
  await ev(`window.__app.cons.stop()`); await sleep(300);
  const workers = async () => (await c.send('Target.getTargets')).targetInfos.filter((t) => t.type === 'worker').length;
  const settle = async (n, ms = 6000) => { let k = -1; for (let t = 0; t < ms; t += 250) { k = await workers(); if (k <= n) return k; await sleep(250); } return k; }; // العامل المقتول بحلقة لا تنتهي بيختفي بعد ~2 ث
  const load = (code) => ev(`window.__app.loadText(${JSON.stringify(code)}, 'لعبة.nahj', null)`);
  const run = () => ev(`window.__app.runProgram()`);
  const waitFrames = async (n, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if ((await ev(`__app.game.shown`)) >= n) return true; await sleep(50); } return false; };
  const waitInactive = async (ms = 6000) => { for (let t = 0; t < ms; t += 50) { if (!(await ev(`__app.game.active`))) return true; await sleep(50); } return false; };
  const px = (x, y) => ev(`(() => { const cv = document.getElementById('stage-canvas'); const d = cv.getContext('2d').getImageData(${x} * (cv.width / 640), ${y} * (cv.height / 480), 1, 1).data; return [d[0], d[1], d[2]]; })()`);
  const firstYellow = () => ev(`(() => { const cv = document.getElementById('stage-canvas'); const d = cv.getContext('2d').getImageData(0, 240 * cv.height / 480, cv.width, 1).data; for (let i = 0; i < cv.width; i++) if (d[i*4] === ${YEL}) return i; return -1; })()`);
  const keyEv = (type, key, vk) => c.send('Input.dispatchKeyEvent', { type, key, code: key === ' ' ? 'Space' : key, windowsVirtualKeyCode: vk });
  const shot = async (name) => { const r = await c.send('Page.captureScreenshot', { format: 'png' }); writeFileSync(shotDir + name, Buffer.from(r.data, 'base64')); };
  const status = () => ev(`document.getElementById('done').textContent`);

  // كشف
  const demo = fx('demo-square.nahj');
  check('detects the demo as a game', await ev(`__app.game.detect(${JSON.stringify(demo)})`));
  check('detects the harakat-less spelling too', await ev(`__app.game.detect('ليكن لعبة = 1\\nعرف تقدم ل مع مفتاح\\n    أرجع ل\\nعرف أعرض ل\\n    اطبع 1')`));
  check('plain program is not a game', !(await ev(`__app.game.detect('اطبع "مرحبا"')`)));
  check('only one of the two functions is not a game', !(await ev(`__app.game.detect('ليكن لعبة = 1\\nعرّف اعرض ل\\n    اطبع 1')`)));

  // «استخدم لوحة»: المحرك بيجمّع الأوامر (بلا أسطر @)
  const w0 = await workers();
  await load(fx('lawha.nahj')); await run();
  check('«لوحة» game runs', await waitFrames(5));
  check('«لوحة» background and rectangle are painted', JSON.stringify(await px(5, 5)) === '[21,27,61]' && JSON.stringify(await px(302, 222)) === '[255,183,3]', JSON.stringify([await px(5, 5), await px(302, 222)]));
  check('«لوحة» pen colour, width and circle', JSON.stringify(await px(200, 102)) === '[255,255,255]' && JSON.stringify(await px(500, 100)) === '[0,255,0]', JSON.stringify([await px(200, 102), await px(500, 100)]));
  check('«لوحة» frame has 5 commands', (await ev(`__app.game.stats().frames[3].cmds`)) === 5);
  await ev(`document.getElementById('stop').click()`); await waitInactive(); await settle(w0);

  // 1) المربع بالأسهم (مفاتيح حقيقية)
  await load(demo); await run();
  check('game panel opens, console hidden', await waitFrames(5) && await ev(`!document.getElementById('stage').hidden && document.getElementById('out-body').hidden`));
  console.log('      canvas shown at', await ev(`(() => { const r = document.getElementById('stage-canvas').getBoundingClientRect(); return Math.round(r.width) + 'x' + Math.round(r.height); })()`), '(the pane is narrower than 640, so it is scaled; logical size stays 640x480)');
  check('canvas is 640x480 logical, 4:3 on screen', await ev(`(() => { const cv = document.getElementById('stage-canvas'), r = cv.getBoundingClientRect(); return cv.width / devicePixelRatio === 640 && cv.height / devicePixelRatio === 480 && Math.abs(r.width / r.height - 4 / 3) < 0.01 && r.width > 500; })()`));
  check('canvas has focus after run', await ev(`document.activeElement.id === 'stage-canvas'`));
  check('one worker spawned for the game', (await workers()) === w0 + 1, `workers ${w0} -> ${await workers()}`);
  check('square starts at x=300 (yellow at 302,222)', JSON.stringify(await px(302, 222)) === '[255,183,3]', JSON.stringify(await px(302, 222)));
  await shot('01-مربع-بالبداية.png');
  await keyEv('rawKeyDown', 'ArrowRight', 39); await sleep(700); await keyEv('keyUp', 'ArrowRight', 39); await sleep(200);
  const x1 = await firstYellow();
  check('ArrowRight (held 0.7 s) moved the square right', x1 > 340, `x ${x1}`);
  await sleep(300);
  const still = await firstYellow();
  check('square stops when the key is released', still === x1, `${x1} -> ${still}`);
  await keyEv('rawKeyDown', 'ArrowLeft', 37); await sleep(250); await keyEv('keyUp', 'ArrowLeft', 37); await sleep(150);
  const left = await firstYellow();
  check('ArrowLeft moves it back', left < x1, `${x1} -> ${left}`);
  await keyEv('rawKeyDown', ' ', 32); await keyEv('keyUp', ' ', 32); await sleep(300); // ضغطة أقصر من إطار لازم تُحسب
  await keyEv('rawKeyDown', ' ', 32); await keyEv('keyUp', ' ', 32); await sleep(300);
  await shot('02-مربع-بعد-الحركة.png');
  const st = await ev(`__app.game.stats()`);
  console.log(`      demo frame ms: median ${st.median.toFixed(2)}  p95 ${st.p95.toFixed(2)}  n=${st.n}`);
  check('demo runs ~30 fps (frames so far)', st.n > 30);

  // تبويب مخفي: بيوقف الإطارات
  await ev(`Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))`);
  await sleep(400); const h1 = await ev(`__app.game.shown`); await sleep(600); const h2 = await ev(`__app.game.shown`);
  check('hidden tab pauses the loop', h2 - h1 <= 1, `frames while hidden: ${h2 - h1}`);
  await ev(`delete document.hidden; document.dispatchEvent(new Event('visibilitychange'))`);
  await sleep(500);
  check('visible again resumes', (await ev(`__app.game.shown`)) > h2 + 5);

  // الإيقاف
  await ev(`document.getElementById('stop').click()`);
  check('stop ends the game', await waitInactive());
  const s1 = await ev(`__app.game.shown`); await sleep(400); const s2 = await ev(`__app.game.shown`);
  check('no frames after stop', s1 === s2);
  await sleep(300);
  { const k = await settle(w0); check('stop frees the worker', k === w0, `workers ${k} (was ${w0})`); }
  check('run button is back', await ev(`!document.getElementById('run').hidden && !document.getElementById('run').disabled`));

  // 2) 300 أمر بإطار
  await load(fx('perf-300.nahj')); await run();
  check('300-command game starts', await waitFrames(10));
  await sleep(6000);
  const p = await ev(`__app.game.stats()`);
  const part = (k) => { const a = p.frames.map((f) => f[k]).sort((x, y) => x - y); return `${a[Math.floor(a.length / 2)].toFixed(2)}/${a[Math.floor(a.length * 0.95)].toFixed(2)}`; };
  console.log(`      300-cmd frame total ms: median ${p.median.toFixed(2)}  p95 ${p.p95.toFixed(2)}  n=${p.n}  cmds=${p.frames[5].cmds}`);
  console.log(`      parts (median/p95): worker round trip ${part('eval')}  parse ${part('parse')}  draw ${part('draw')}  wasm-in-worker ${part('worker')}`);
  check('300 commands per frame', p.frames[5].cmds === 300);
  check('frame median under 33 ms (30 fps holds)', p.median < 33, p.median.toFixed(2));
  console.log('      hint text:', await ev(`document.getElementById('stage-fps').textContent`));
  await shot('03-ثلاثمئة-أمر.png');
  await ev(`document.getElementById('stop').click()`); await waitInactive();

  // 3) أمر رسم غلط
  await load(fx('badcmd.nahj')); await run();
  check('bad command stops the game', await waitInactive(4000));
  const err = await ev(`document.getElementById('stage-err').innerText`);
  console.log('      bad-command message:', err.replace(/\n/g, ' | '));
  check('one clear Arabic error shown', /@مربع/.test(err) && /غير معروف/.test(err) && await ev(`document.querySelectorAll('#stage-err .err-item').length === 1`));
  check('status says the drawing command is wrong', /أمر رسم خاطئ/.test(await status()), await status());
  check('a bad frame is not drawn at all (the @مسح before the bad line did not paint)', JSON.stringify(await px(5, 5)) === '[0,0,0]', JSON.stringify(await px(5, 5)));
  await shot('04-أمر-غلط.png');
  await load(fx('badcolor.nahj')); await run(); await waitInactive(4000);
  const err2 = await ev(`document.getElementById('stage-err').innerText`);
  console.log('      bad-colour message:', err2.replace(/\n/g, ' | '));
  check('bad colour reports a clear error', /اللون/.test(err2) && /أحمر/.test(err2));
  await sleep(300);
  check('bad command frees the worker', (await settle(w0)) === w0);

  // 4) حلقة لا تنتهي داخل إطار
  await load(fx('infinite.nahj')); const t0 = Date.now(); await run();
  check('infinite loop inside a frame is stopped by the watchdog', await waitInactive(6000), `${Date.now() - t0} ms`);
  const err3 = await ev(`document.getElementById('stage-err').innerText`);
  console.log('      infinite-loop message:', err3.replace(/\n/g, ' | '));
  check('infinite-loop message is Arabic and clear', /ثانية/.test(err3));
  await sleep(300);
  { const k = await settle(w0); check('infinite loop frees the worker (within 6 s)', k === w0, `workers ${k}`); }
  // والإيقاف باليد أثناء حلقة لا تنتهي: نحط مهلة طويلة صناعيًا
  await load(fx('infinite.nahj')); await run(); await sleep(400);
  await ev(`document.getElementById('stop').click()`);
  check('manual stop during an endless frame works at once', await waitInactive(500));
  await sleep(300);
  { const k = await settle(w0); check('and frees the worker', k === w0, `workers ${k}`); }

  // 5) برنامج عادي: كالسابق
  await load('اطبع "مرحبا"\nاطبع 1 + 2'); await run(); await sleep(800);
  check('plain program shows in the console as before', await ev(`document.getElementById('stage').hidden && !document.getElementById('out-body').hidden && document.getElementById('out').innerText.includes('مرحبا')`));
  { const k = await settle(w0); check('plain program spawns no game worker', k <= w0, `workers ${k} (was ${w0})`); }
  await load(demo); await run(); check('game after a plain program works', await waitFrames(5));
  await load('اطبع "مرحبا"'); await run(); await sleep(600);
  check('a plain run after a game hides the stage and stops the game', await ev(`document.getElementById('stage').hidden && !__app.game.active`));
  await sleep(300);
  { const k = await settle(w0); check('and the game worker is gone', k <= w0, `workers ${k}`); }
} catch (e) { console.log('ERROR', e.message); bad++; }
finally {
  await chrome.close();
  server.kill();
}
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
