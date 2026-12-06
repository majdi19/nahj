// فحص «مساحة العمل» (editor6): السجلات، ألسنة الملفات، لوحة الأوامر، الإعدادات والمظهر، الشاشة المقسومة، المستكشف.
// تشغيل: node scripts/workspace-e2e.mjs [--only=registry,tabs,palette,looks,split,explorer,topbar,shots] [--shots]
// كل قسم لازم يفشل قبل كتابة ميزته (قاعدة الخطوات). متصفح واحد، أولوية منخفضة.
import { fileURLToPath } from 'node:url';
import { mkdirSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const arg = (n) => process.argv.find((a) => a.startsWith('--' + n + '='))?.split('=')[1];
const only = (arg('only') || 'registry,tabs,palette,looks,split,explorer,topbar').split(',');
const shots = process.argv.includes('--shots');
const SHOT_DIR = fileURLToPath(new URL('../../قرارات/لقطات-المحرر-6/', import.meta.url));
if (shots) mkdirSync(SHOT_DIR, { recursive: true });
const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
let bad = 0;
const T0 = Date.now();
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${((Date.now() - T0) / 1000).toFixed(0)}s ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };
const fatal = [];
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const size = (w, h = 800) => c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
  await size(1280);
  const go = async (q = '?first', w = 1280) => {
    await size(w);
    await ev(`window.__app && window.__app.flush && window.__app.flush()`).catch(() => {});
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${q}${q.includes('?') ? '&' : '?'}t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await sleep(250);
    await ev(`window.__app.cons.stop()`).catch(() => {});
  };
  /** تحميل من جديد بلا أي تفريغ: زي تسكير مفاجئ (صفحة بتروح، pagehide بس) */
  const reload = async (q = '') => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${q}${q.includes('?') ? '&' : '?'}t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await sleep(250);
    await ev(`window.__app.cons.stop()`).catch(() => {});
  };
  const waitFor = async (expr, ms = 5000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };
  const MODS = { Ctrl: 2, Shift: 8, Alt: 1 };
  const VK = { Enter: 13, Escape: 27, Tab: 9, ArrowDown: 40, ArrowUp: 38, ArrowLeft: 37, ArrowRight: 39, F1: 112, Backspace: 8 };
  /** combo مثل 'Ctrl+Shift+P'. نرسل keydown حقيقي (يمر بكل معالجات الصفحة). */
  const press = async (combo) => {
    const parts = combo.split('+'), k = parts.pop();
    const mods = parts.reduce((m, p) => m | MODS[p], 0);
    const vk = VK[k] ?? k.toUpperCase().charCodeAt(0);
    const code = k.length === 1 && /[a-z]/i.test(k) ? 'Key' + k.toUpperCase() : k;
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k.length === 1 && !(mods & 8) ? k.toLowerCase() : k, code, windowsVirtualKeyCode: vk, modifiers: mods });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk, modifiers: mods });
    await sleep(120);
  };
  const type = async (text) => { for (const ch of text) { await c.send('Input.insertText', { text: ch }); } await sleep(80); };
  const doc = () => ev(`__editor.state.doc.toString()`);
  const setDoc = (t) => ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: ${JSON.stringify(t)} } })`);
  const shot = async (name) => {
    if (!shots) return;
    const r = await c.send('Page.captureScreenshot', { format: 'png' });
    (await import('node:fs')).writeFileSync(SHOT_DIR + name + '.png', Buffer.from(r.data, 'base64'));
  };
  c.send('Runtime.enable').catch(() => {});
  const S = { c, ev, go, reload, waitFor, press, type, doc, setDoc, shot, size, check, sleep, port: PORT };

  if (only.includes('registry')) {
    console.log('── 1. السجلات: أوامر، إعدادات، لوحات ──');
    await go('?first&theme=light');
    const ids = await ev(`window.__app.registry.commands.list().map((c) => c.id)`).catch(() => null);
    const hasLessons = await ev('!!window.__app.lessons');
    const need = ['run', 'stop', 'file.open', 'file.save', 'file.saveas', 'find', 'guide', 'topy', 'theme.toggle', 'examples'];
    if (hasLessons) need.push('lessons');
    check('commands registry has every toolbar action', !!ids && need.every((i) => ids.includes(i)), JSON.stringify(ids));
    check('every command has an Arabic name', !!ids && await ev(`window.__app.registry.commands.list().every((c) => /[\\u0600-\\u06FF]/.test(c.name))`));
    // كل زر بـdata-cmd ينادي أمره (ولا معالج نقر خاص): نسجّل النداءات
    await ev(`window.__log = []; window.__app.registry.commands.onRun = (id) => window.__log.push(id); window.showOpenFilePicker = async () => { const e = new Error('x'); e.name = 'AbortError'; throw e; }; window.showSaveFilePicker = window.showOpenFilePicker;`).catch(() => {});
    const btns = await ev(`[...document.querySelectorAll('[data-cmd]')].map((b) => b.dataset.cmd)`);
    check('toolbar buttons carry data-cmd for registered commands', !!ids && btns.length >= 9 && btns.every((b) => ids.includes(b)), JSON.stringify(btns));
    for (const [sel, cmd] of [['#run', 'run'], ['#menu-gear [data-cmd="find"]', 'find'], ['#btn-learn', 'learn'], ['#open', 'file.open'], ['#save', 'file.save'], ['#saveas', 'file.saveas']]) {
      await ev(`window.__log.length = 0; document.querySelector(${JSON.stringify(sel)}).click()`).catch(() => {});
      await sleep(250);
      check(`clicking ${sel} runs command ${cmd} through the registry`, (await ev(`window.__log[0]`)) === cmd, JSON.stringify(await ev(`window.__log`)));
      await ev(`window.__app.cons.stop(); document.activeElement && document.activeElement.blur()`);
    }
    await press('Escape');
    await ev(`window.__log.length = 0`);
    await ev(`__editor.focus()`); await press('Ctrl+S');
    check('Ctrl+S goes through the registry too', JSON.stringify(await ev(`window.__log`)) === '["file.save"]', JSON.stringify(await ev(`window.__log`)));
    // «when»: «شغّل» معطّلة أثناء التشغيل
    check('a command can say when it is available', await ev(`(() => { const r = window.__app.registry.commands; return typeof r.enabled === 'function' && r.enabled('file.save') === true; })()`).catch(() => false));
    // جدول الإعدادات
    const keys = await ev(`window.__app.registry.settings.list().map((s) => s.key)`).catch(() => []);
    check('one settings table holds the current looks', ['font', 'fs', 'lh', 'colours', 'lines', 'mirror', 'theme'].every((k) => keys.includes(k)), JSON.stringify(keys));
    check('each setting has type, default and an Arabic description', await ev(`window.__app.registry.settings.list().every((s) => s.type && 'default' in s && /[\\u0600-\\u06FF]/.test(s.label || ''))`).catch(() => false));
    await ev(`window.__app.settings.set({ fs: 99 })`);
    check('a value over the limit is clamped to it', (await ev(`window.__app.settings.state.fs`)) === 26 && (await ev(`localStorage.getItem('nahj.fs')`)) === '26');
    await ev(`window.__app.settings.set({ font: 'zzz', fs: 'abc' })`);
    check('an invalid value is refused and the old one stays', (await ev(`window.__app.settings.state.font`)) === 'plex' && (await ev(`window.__app.settings.state.fs`)) === 26);
    await ev(`localStorage.setItem('nahj.font', 'zzz'); localStorage.setItem('nahj.fs', 'abc'); localStorage.setItem('nahj.lh', '9')`);
    await go('?first');
    check('a bad stored value falls back to its default, the rest works', (await ev(`JSON.stringify([window.__app.settings.state.font, window.__app.settings.state.fs, window.__app.settings.state.lh])`)) === '["plex",18,2.3]');
    await ev(`localStorage.clear()`);
    // اللوحات
    const pn = await ev(`window.__app.registry.panels.list().map((p) => p.id + ':' + p.place)`).catch(() => []);
    const panels = ['guide', 'py', 'output'];
    if (await ev('!!window.__app.lessons')) panels.push('lesson');
    check('panels registry exposes the panels available in this build', panels.every((i) => pn.some((p) => p.startsWith(i + ':'))), JSON.stringify(pn));
    await ev(`window.__app.registry.panels.open('guide')`);
    check('opening the guide hides the output body (the registry does it, not the panel)', (await ev(`!document.getElementById('guide').hidden && document.getElementById('out-body').hidden`)));
    await ev(`window.__app.registry.panels.open('py')`);
    check('opening python closes the guide', (await ev(`document.getElementById('guide').hidden && !document.getElementById('py').hidden && window.__app.registry.panels.isOpen('py')`)));
    await ev(`window.__app.registry.panels.close('py')`);
    check('closing the last side panel brings the output back', (await ev(`document.getElementById('py').hidden && !document.getElementById('out-body').hidden`)));
  }

  globalThis.__S = S;
  for (const name of ['tabs', 'palette', 'looks', 'split', 'explorer', 'topbar', 'shots']) {
    if (!only.includes(name)) continue;
    const mod = await import(`./workspace-${name}.part.mjs`).catch((e) => { check(`section ${name} exists`, false, String(e.message).slice(0, 120)); return null; });
    if (mod) await mod.run(S);
  }
  c.close();
} catch (e) { console.log('FAIL crashed: ' + (e.stack || e)); bad++; }
finally { await chrome.close(); server.kill(); }
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
