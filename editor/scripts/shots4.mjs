// لقطات لوضعَي اتجاه الأسطر في الوضعين الفاتح والداكن بعرض 1174 بكسل.
// تشغيل: node scripts/shots4.mjs [outDir]
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const outDir = process.argv[2] || fileURLToPath(new URL('../../spikes/editor4-shots/', import.meta.url));
mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
const SAMPLE = [
  'ليكن فواكه = قائمة "تفاح" و "موز" و "Orange"',
  'لكل فاكهة في الفواكه',
  '    اطبع "عندي" و فاكهة',
  '    x = x + 1',
  '    -- note: print each fruit',
  'ليكن name = 5',
  'اطبع "hi يا مجدي" و name',
  'اطبع "Hello, world!"',
  '-- English comment on its own line',
  'ليكن أرقام = قائمة 2 و 4 و 6 و 8',
  'اطبع أرقام',
].join('\n');
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  for (const theme of ['dark', 'light']) for (const lines of ['rtl', 'each']) {
    await c.send('Emulation.setDeviceMetricsOverride', { width: 1174, height: 800, deviceScaleFactor: 1, mobile: false });
    await c.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });
    await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&theme=${theme}&colours=b&lines=${lines}&t=${Date.now()}` });
    for (let i = 0; i < 100; i++) { await sleep(200); if (await ev(`!!window.__lang`).catch(() => false)) break; }
    await sleep(800);
    await ev(`window.__lastRun = null; window.__app.loadText(${JSON.stringify(SAMPLE)}, 'اتجاه.l0', null); window.__app.runProgram(); __editor.focus(); __editor.dispatch({ selection: { anchor: 0 } })`);
    for (let i = 0; i < 60 && !(await ev(`!!window.__lastRun`)); i++) await sleep(100);
    await sleep(900);
    const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    writeFileSync(`${outDir}/lines-${lines}-${theme}-1174.png`, Buffer.from(r.data, 'base64'));
    console.log('shot', lines, theme);
  }
  c.close();
} finally { await chrome.close(); server.kill(); }
