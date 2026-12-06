// Runs shipped pack examples through the actual desktop Run button.
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { readFileSync, readdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { connect } from './cdp.mjs';

const [, , launcher, packsDir, resultFile] = process.argv;
if (!launcher || !packsDir || !resultFile)
  throw new Error('node editor/scripts/run-packs-desktop.mjs <مِداد.exe> <مجلد حزم> <نتائج.json>');
const packs = readdirSync(packsDir, { withFileTypes: true }).filter((item) => item.isDirectory()).map((item) => item.name).sort();
const PORT = +(process.env.NAHJ_CHECK_PORT || 9678);
const profile = mkdtempSync(join(tmpdir(), 'nahj-pack-check-'));
const exe = resolve(launcher);
const child = spawn(exe, [], {
  cwd: dirname(exe), stdio: 'ignore', windowsHide: true,
  env: {
    ...process.env, WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + PORT + ' --remote-allow-origins=*',
  },
});
const exited = once(child, 'exit');
child.on('error', error => { console.error(error.message); });
exited.catch(() => {});
const sleep = (ms) => new Promise((finish) => setTimeout(finish, ms));
const lf = (s) => s.replace(/\r\n/g, '\n');
const rows = [];
let c;
try {
  c = await connect(PORT);
  const ev = c.evaluate;
  async function wait(expr, limit = 20000) {
    const end = Date.now() + limit;
    while (Date.now() < end && child.exitCode === null) {
      const result = await ev(expr).catch(() => false);
      if (result) return result;
      await sleep(50);
    }
    return null;
  }
  if (!await wait('!!window.__app && !!window.__lang') || await ev('window.__app.engine.engineKind') !== 'native')
    throw new Error('تعذّر بدء مِداد بالمفسّر الأصلي');
  await ev('window.__app.cons.stop()');
  if (!await wait('!document.getElementById("run").disabled')) throw new Error('زر شغّل غير متاح.');
  for (const pack of packs) {
    const code = readFileSync(join(packsDir, pack, 'مثال.nahj'), 'utf8');
    const expected = lf(readFileSync(join(packsDir, pack, 'مثال.out'), 'utf8'));
    await ev('window.__lastRun = null; window.__app.cons.clearSheet(); window.__app.loadText('
      + JSON.stringify(code) + ', ' + JSON.stringify('مثال-' + pack + '.nahj') + ', null); document.getElementById("run").click();');
    const result = await wait('window.__lastRun && ({ ok: __lastRun.ok, output: __lastRun.stdout, diagnostics: __lastRun.diags.map(d => ({ code: d.code, message: d.message })), error: __lastRun.launchError })');
    const ok = !!result?.ok && lf(result.output) === expected;
    rows.push({ pack, ok, result });
    console.log((ok ? 'PASS ' : 'FAIL ') + pack + (ok ? '' : ' ' + JSON.stringify(result)));
    if (!result) {
      await ev('window.__app.cons.stop()');
      if (!await wait('!document.getElementById("run").disabled')) break;
    }
  }
} finally {
  c?.close();
  if (child.pid && child.exitCode === null) {
    spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
    await Promise.race([exited, sleep(1000)]).catch(() => {});
  }
  writeFileSync(resultFile, JSON.stringify(rows, null, 2) + '\n', 'utf8');
}
if (packs.length !== 15 || rows.length !== packs.length || rows.some(row => !row.ok)) process.exitCode = 1;
