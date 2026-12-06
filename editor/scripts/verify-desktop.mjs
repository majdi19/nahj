// «تحقّق» لحاله على تطبيق مبني: node scripts/verify-desktop.mjs <midad.exe> [مجلد اللقطات]
// ملف تعريف WebView2 مؤقت، وNAHJ_Z3 بينشال: Z3 لازم يكون جنب lang0.exe (مجلد z3).
import { spawn, spawnSync } from 'node:child_process';
import { rmSync } from 'node:fs';
import { connect } from './cdp.mjs';
import { verifyDesktop, verifyNoSolver } from './verify-desktop.part.mjs';

const exe = process.argv[2], shots = process.argv[3] || '.';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const PORT = +(process.env.NAHJ_CHECK_PORT || 9258);
const UDF = process.env.NAHJ_CHECK_UDF || (process.env.NAHJ_BUILD_ROOT || 'build') + '/wv2-verifycmd';
rmSync(UDF, { recursive: true, force: true });
const env = { ...process.env, WEBVIEW2_USER_DATA_FOLDER: UDF, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --remote-allow-origins=*` };
delete env.NAHJ_Z3;
const child = spawn(exe, [], { stdio: 'ignore', env });
const killer = setTimeout(() => { console.log('FAIL timeout'); child.kill(); process.exit(1); }, 240000);
try {
  const c = await connect(PORT);
  for (let i = 0; i < 80 && !(await c.evaluate('!!window.__lang').catch(() => false)); i++) await sleep(250);
  await verifyDesktop({ c, check, shots, exe });
  c.close();
  await verifyNoSolver({ check, shots, exe, port: PORT + 1, udf: UDF + '-noz3' });
} catch (e) {
  check('the run finished', false, String(e?.stack || e));
} finally {
  clearTimeout(killer);
  child.kill();
  spawnSync('powershell', ['-NoProfile', '-Command', `Stop-Process -Id ${child.pid} -Force -ErrorAction SilentlyContinue; Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like '*${UDF.split(/[\\/]/).pop()}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`], { windowsHide: true });
}
await sleep(1500);
rmSync(UDF, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
