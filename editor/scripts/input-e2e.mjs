// مسار الإدخال: ضغطات مسافة حقيقية (Input.dispatchKeyEvent) قصيرة وبأطوار عشوائية على لعبة العدّاد (test/game/keys-counter.nahj)،
// ونعدّ كم ضغطة «ضاعت». كل ضغطتين بينهما 45 إلى 115 مللي ثانية (أطول من إطار 33 مللي) وكل ضغطة تُرفع بعد 1 إلى 25 مللي ثانية.
// تشغيل: node scripts/input-e2e.mjs [عدد_الضغطات=200] [بذرة=1] [أقل_فاصل=45] [أكبر_فاصل=115]
import os from 'node:os';
try { os.setPriority(0, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch {}
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const N = Number(process.argv[2] || 200), SEED = Number(process.argv[3] || 1), GMIN = Number(process.argv[4] || 45), GMAX = Number(process.argv[5] || 115);
const SRC = readFileSync(fileURLToPath(new URL('../test/game/keys-counter.nahj', import.meta.url)), 'utf8');
let s = SEED >>> 0 || 1; const rnd = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `(() => { const OW = window.Worker; window.__lastOut = '';
    window.Worker = function (...a) { const w = new OW(...a); w.addEventListener('message', (e) => { const r = e.data && e.data.result; if (r && typeof r.stdout === 'string' && r.stdout.includes('#N')) window.__lastOut = r.stdout; }); return w; };
    window.Worker.prototype = OW.prototype; })();` });
  await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&t=${Date.now()}` });
  { // إشارة الجاهزية الحقيقية: التطبيق بنى سطح اللعبة (__app.game). بلا مهلة تخمينية صامتة: بعد 90 ث نرمي بتشخيص الصفحة.
    let ok = false;
    for (let i = 0; i < 450 && !ok; i++) { ok = await ev(`!!(window.__lang && window.__app && window.__app.game)`).catch(() => false); if (!ok) await sleep(200); }
    if (!ok) throw new Error('app not ready after 90 s: ' + await ev(`JSON.stringify({ rs: document.readyState, href: location.href, lang: !!window.__lang, app: typeof window.__app })`).catch((e) => String(e)));
  }
  await ev(`window.__app.cons.stop()`);
  await ev(`window.__app.loadText(${JSON.stringify(SRC)}, 'عدّاد.nahj', null)`); await ev(`window.__app.runProgram()`);
  { let t = 0; while ((await ev(`__app.game.shown`)) < 10) { await sleep(50); if ((t += 50) > 60000) throw new Error('game produced no frames in 60 s'); } }
  const key = (type) => c.send('Input.dispatchKeyEvent', { type, key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
  const count = async () => { const m = /#N (\d+) (\d+)/.exec(await ev(`window.__lastOut`)); return m ? [Number(m[1]), Number(m[2])] : [0, 0]; };
  const [c0, f0] = await count();
  for (let i = 0; i < N; i++) {
    await key('rawKeyDown'); await sleep(1 + Math.floor(rnd() * 25)); await key('keyUp');
    await sleep(GMIN + Math.floor(rnd() * (GMAX - GMIN)));
  }
  await sleep(400);
  const [c1, f1] = await count();
  const got = c1 - c0, lost = N - got;
  console.log(`${lost === 0 ? 'PASS' : 'FAIL'}  ${N} quick Space presses (hold 1-25 ms, gap ${GMIN}-${GMAX} ms, random frame phase): registered ${got}, lost ${lost}  (frames ${f1 - f0})`);
  if (lost) bad++;
} catch (e) { console.log('ERROR', e.stack || e.message); bad++; }
finally { await chrome.close(); server.kill(); }
process.exit(bad ? 1 : 0);
