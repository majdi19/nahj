// تراجع وأعد: Ctrl+Z وCtrl+Shift+Z وCtrl+Y بالمحرر والشاشة المقسومة وسطر «نهج›»، كمان واللوحة عربي، وسجل كل لسان لحاله.
// تشغيل: node scripts/redo-e2e.mjs (كروم headless على dist/).
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0, total = 0;
const check = (name, ok, info = '') => { total++; console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 240000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&suggest=off&pairs=off&t=${Date.now()}` });
  for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
  await sleep(300);
  await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');

  // modifiers: Ctrl=2, Shift=8. arabic: e.key حرف عربي (لوحة 101) وe.code مكان المفتاح
  const KEYS = { z: ['KeyZ', 90, 'z', 'ئ', '~'], y: ['KeyY', 89, 'y', 'غ', 'إ'] };
  const hit = async (k, { shift = false, arabic = false } = {}) => {
    const [code, vk, en, ar, arShift] = KEYS[k];
    const e = { key: arabic ? (shift ? arShift : ar) : shift ? en.toUpperCase() : en, code, windowsVirtualKeyCode: vk, modifiers: 2 | (shift ? 8 : 0) };
    await c.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...e });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', ...e });
    await sleep(60);
  };
  const type = async (s) => { for (const ch of s) { await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: ch, text: ch, unmodifiedText: ch }); await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: ch }); } };
  const GAP = 700; // أكثر من مهلة تجميع التراجع
  const doc = () => ev('__editor.state.doc.toString()');
  const load = async (t) => { await ev(`window.__app.loadText(${JSON.stringify(t)}, 'تراجع.nahj', null); __editor.focus(); __editor.dispatch({ selection: { anchor: __editor.state.doc.length } })`); await sleep(100); };

  /** نص ثم خطوتين كتابة، وبعدين كل اختصارات التراجع والإعادة */
  const cycle = async (where, read) => {
    const base = await read();
    await type('12'); await sleep(GAP); await type('34');
    const full = await read();
    check(`${where}: typed`, full === base + '1234', full);
    for (const [name, opt] of [['Ctrl+Shift+Z', ['z', { shift: true }]], ['Ctrl+Y', ['y', {}]]]) {
      for (const arabic of [false, true]) {
        const lay = arabic ? ' (لوحة عربي)' : '';
        await hit('z', { arabic });
        check(`${where}: Ctrl+Z undoes the last step${lay}`, (await read()) === base + '12', await read());
        await hit(opt[0], { ...opt[1], arabic });
        check(`${where}: ${name} redoes it${lay}`, (await read()) === full, await read());
      }
    }
    await hit('z'); await hit('z'); await hit('y'); await hit('z', { shift: true });
    check(`${where}: two undos then two redos`, (await read()) === full, await read());
  };

  await load('ليكن س = ');
  await cycle('المحرر', doc);

  // لوحة الأوامر
  const names = await ev(`JSON.stringify(['edit.undo','edit.redo'].map((id) => [window.__app.registry.commands.get(id)?.name, window.__app.keys.keysFor(id)]))`);
  check('the commands «تراجع» and «أعد» are in the registry with their keys', /تراجع/.test(names) && /أعد/.test(names) && /Ctrl\+Shift\+Z/.test(names) && /Ctrl\+Y/.test(names), names);
  const before = await doc();
  await ev(`__editor.focus(); window.__app.registry.commands.run('edit.undo')`);
  const undone = await doc();
  await ev(`window.__app.registry.commands.run('edit.redo')`);
  check('running the commands undoes and redoes', undone !== before && (await doc()) === before, `${undone} / ${await doc()}`);

  // loadText: سجل جديد
  await load('اطبع 1');
  await hit('z');
  check('loading a new text starts a fresh history (undo does not bring the old file back)', (await doc()) === 'اطبع 1', await doc());

  // تبديل الألسنة
  await type('5'); await sleep(GAP);
  await ev(`window.__app.tabs.open({ name: 'تاني.nahj', text: 'اطبع 9' }); __editor.focus(); __editor.dispatch({ selection: { anchor: 6 } })`);
  await type('8'); await sleep(200);
  await ev(`window.__app.tabs.activate(window.__app.tabs.list()[0]); __editor.focus()`); await sleep(150);
  await hit('z');
  check('history survives switching tabs: undo', (await doc()) === 'اطبع 1', await doc());
  await ev(`window.__app.tabs.activate(window.__app.tabs.list()[1]); __editor.focus()`); await sleep(150);
  await ev(`window.__app.tabs.activate(window.__app.tabs.list()[0]); __editor.focus()`); await sleep(150);
  await hit('z', { shift: true });
  check('history survives switching tabs: redo after leaving and coming back', (await doc()) === 'اطبع 15', await doc());

  // الشاشة المقسومة
  await ev(`window.__app.toggleSplit()`); await sleep(300);
  await ev(`window.__editor2.focus(); window.__editor2.dispatch({ selection: { anchor: window.__editor2.state.doc.length } })`); await sleep(150);
  const first = await ev(`window.__app.tabs.textOf(window.__app.tabs.paneTab(0))`);
  await cycle('الجهة التانية', () => ev('window.__editor2.state.doc.toString()'));
  check('the other pane was not touched', (await ev(`window.__app.tabs.textOf(window.__app.tabs.paneTab(0))`)) === first);

  // سطر «نهج›»
  await ev('window.__app.toggleSplit(); window.__app.settings.set({ repl: true }); window.__app.cons.focusRepl()'); await sleep(300);
  const repl = () => ev('window.__replView.state.doc.toString()');
  const main = await doc();
  await type('س = '); await sleep(GAP);
  await cycle('سطر «نهج›»', repl);
  check('undo in the console line leaves the editor alone', (await doc()) === main, await doc());

  // حقل غير المحرر: تراجع المتصفح نفسه، والمحرر ما بينلمس
  await ev(`__editor.focus(); window.__app.registry.commands.run('find')`); await sleep(250);
  await type('اط'); await hit('z'); await sleep(100);
  check('Ctrl+Z inside the search field does not touch the editor', (await doc()) === main, await doc());

  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(`INFO checks=${total} failed=${bad}`);
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
