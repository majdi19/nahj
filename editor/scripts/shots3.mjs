// لقطات لواجهة المحرر بعرض 1174 بكسل في الوضعين الفاتح والداكن: node scripts/shots3.mjs [outDir]
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const outDir = process.argv[2] || fileURLToPath(new URL('../../spikes/editor3-shots/', import.meta.url));
mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  const SIZE = { width: 1174, height: 800, deviceScaleFactor: 1, mobile: false };
  for (const theme of ['dark', 'light']) {
    await c.send('Emulation.setDeviceMetricsOverride', SIZE);
    await c.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });
    const open = async () => {
      await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&theme=${theme}&colours=b&t=${Date.now()}` });
      for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lastRun`).catch(() => false)) break; }
      await sleep(1200);
    };
    const shot = async (name) => { const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${outDir}/${name}-${theme}-1174.png`, Buffer.from(r.data, 'base64')); console.log('shot', name, theme); };
    const load = async (code, answers = [], run = true) => {
      await ev(`window.__lastRun = null; window.__app.loadText(${JSON.stringify(code)}, 'علامات.l0', null); window.__app.cons.stop(); ${run ? 'window.__app.runProgram();' : ''}`);
      if (run) for (let i = 0; i < 60 && !(await ev(`!!window.__lastRun`)); i++) await sleep(100);
      await sleep(600);
    };
    await open();
    await shot('example01-console');
    await ev(`__editor.focus()`);
    await ev(`window.__app.guide.open('لكل')`); await sleep(500); await shot('guide-open-entry');
    await ev(`window.__app.guide.close(false)`);
    await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(300); await shot('settings-popover');
    await ev(`window.__app.registry.commands.run('menu.look')`);
    await load('ليكن س = 5\nاطبع الاسن\nاطبع س'); await shot('error-state');
    await load('ليكن أ = اسأل "رقمك؟ "\nاطبع أ', []); await shot('error-no-answer');
    await ev(`window.__app.registry.commands.run('examples')`); await sleep(300); await shot('examples-rows');
    await ev(`window.__app.registry.commands.run('examples')`);
    await load('ليكن س = 125 + 7\nاطبع س * 2 و س ÷ 4\nاطبع "المجموع:" و س', [], true);
    await ev(`document.getElementById('btn-file').click(); document.getElementById('topy').click()`); await sleep(500); await shot('python-panel');
    await ev(`window.__app.py.close(false)`);
    await ev(`window.__app.loadText('ليكن س = 125 + 7\\nليكن عمر = 18', 'a.l0', null); __editor.focus()`); await sleep(400); await shot('numbers-bidi');
  }
  c.close();
} finally { await chrome.close(); server.kill(); }
