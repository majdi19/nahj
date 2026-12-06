// لقطات وقياسات للنسخة الويب (dist/) بكروم headless: node scripts/shots.mjs [outDir]
// لكل عرض (900/1174/1600) ولكل مظهر (dark/light): لقطة PNG + scrollWidth/clientWidth + هل زر «شغّل» ظاهر كاملًا + نص حالة التشغيل.
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const outDir = process.argv[2] || fileURLToPath(new URL('../../spikes/editor2-shots/', import.meta.url));
mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const server = await startServer();
const chrome = await launchChrome('about:blank', 0);
const report = [];
try {
  const c = await connect(chrome.port);
  await c.send('Page.enable');
  for (const theme of ['dark', 'light']) {
    for (const w of [900, 1174, 1600]) {
      await c.send('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 1, mobile: false });
      await c.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });
      await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&theme=${theme}&t=${Date.now()}` });
      for (let i = 0; i < 80; i++) { await sleep(250); if (await c.evaluate(`!!document.querySelector('#done:not([hidden])')`).catch(() => false)) break; }
      await sleep(1600); // الخطوط + نهاية نبضة الزر
      const m = await c.evaluate(`(() => { const r = document.getElementById('run').getBoundingClientRect();
        return { sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, bsw: document.body.scrollWidth, bcw: document.body.clientWidth,
          run: [Math.round(r.left), Math.round(r.right)], runVisible: r.left >= 0 && r.right <= innerWidth && r.width > 0,
          done: document.getElementById('done').textContent, theme: document.documentElement.dataset.theme,
          fonts: [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family + ' ' + f.weight).join(', ') }; })()`);
      m.fit = m.sw === m.cw && m.bsw === m.bcw;
      report.push({ w, theme, ...m });
      const shot = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true, captureBeyondViewport: false });
      writeFileSync(`${outDir}/after-${theme}-${w}.png`, Buffer.from(shot.data, 'base64'));
      console.log(theme, w, JSON.stringify(m));
    }
  }
  // ───── لقطات إضافية بعرض 1174: الألوان A/B، الأخطاء، الأمثلة، قائمة المظهر، خط النسخ ─────
  const SHOW = `-- علامات الطلاب
ثابت حد = 50
عرّف ناجح علامة
    أرجع علامة لا تقل عن حد

ليكن علامات = قائمة 70، 85، 45 و 92
لكل ع في علامات
    إذا ناجح ع
        اطبع "ناجح:" و ع
    وإلا
        اطبع "راسب:" و ع
اطبع "المتوسط:" و متوسط العلامات
`;
  const TYPO = SHOW.replace('اطبع "المتوسط:" و متوسط العلامات', 'اطبع "المتوسط:" و متوسط العلامت');
  const open = async (q) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width: 1174, height: 800, deviceScaleFactor: 1, mobile: false });
    await c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/?first&${q}&t=${Date.now()}` });
    for (let i = 0; i < 80; i++) { await sleep(250); if (await c.evaluate(`!!document.querySelector('#done:not([hidden])')`).catch(() => false)) break; }
    await sleep(1200);
  };
  const shot = async (name) => { const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${outDir}/${name}.png`, Buffer.from(r.data, 'base64')); console.log('shot', name); };
  const load = async (code, run) => {
    await c.evaluate(`window.__lastRun = null; window.__app.loadText(${JSON.stringify(code)}, 'علامات.l0', null); ${run ? 'window.__app.runProgram();' : ''}`);
    if (run) for (let i = 0; i < 60 && !(await c.evaluate(`!!window.__lastRun`)); i++) await sleep(100);
    await sleep(700);
  };
  for (const theme of ['dark', 'light']) {
    for (const col of ['a', 'b']) {
      await open(`theme=${theme}&colours=${col}`);
      await load(SHOW, true);
      await shot(`colours-${col.toUpperCase()}-${theme}-1174`);
      if (col === 'b') { await load(TYPO, false); await shot(`colours-B-unknown-name-${theme}-1174`); }
    }
  }
  await open('theme=dark');
  await load(`ليكن س = 5
اطبع الاسن
اطبع س`, true);
  await shot('error-dark-1174');
  await load(SHOW, true);
  await c.evaluate(`window.__app.registry.commands.run('examples')`); await sleep(400); await shot('examples-dark-1174');
  await c.evaluate(`window.__app.registry.commands.run('examples'); window.__app.registry.commands.run('menu.look')`); await sleep(400); await shot('menu-look-dark-1174');
  await c.evaluate(`window.__app.registry.commands.run('menu.look'); document.querySelector('[data-font=naskh]').click()`); await sleep(900); await shot('font-naskh-dark-1174');
  await c.evaluate(`window.__app.registry.commands.run('menu.look'); document.querySelector('[data-font=kufi]').click()`); await sleep(900); await shot('font-kufi-dark-1174');
  writeFileSync(`${outDir}/measure.json`, JSON.stringify(report, null, 1));
  c.close();
} finally { await chrome.close(); server.kill(); }
