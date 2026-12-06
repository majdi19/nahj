// أمر «تحقّق» بتطبيق سطح المكتب الحقيقي (من tauri-check.mjs، ولحاله من verify-desktop.mjs): lang0.exe وZ3 اللي جنبه.
// ثغرة بأرقام ورابط سطر، «قديمة» بعد التعديل، «مُثبت»، الاستيراد، ملف بلا إشي ينفحص، خطأ صياغة، الإلغاء والتسكير بلا
// عمليات باقية. و«verifyNoSolver»: نسخة من التطبيق بمجلد بلا Z3 بتحكي إنه ناقص.
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { spawn, spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { connect } from './cdp.mjs';
import words from '../../scripts/words.cjs';

const { w } = words;
const read = (p) => readFileSync(fileURLToPath(new URL('../../أمثلة/' + p, import.meta.url)), 'utf8').replace(/\r\n/g, '\n');
const lines = (...l) => l.join('\n') + '\n';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function helpers(c, shots) {
  const ev = c.evaluate;
  mkdirSync(shots, { recursive: true });
  const shot = async (name) => writeFileSync(`${shots}/${name}.png`, Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  const until = async (expr, ms = 8000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const load = (text, name = 'برنامجي.nahj') => ev(`window.__app.loadText(${JSON.stringify(text)}, ${JSON.stringify(name)}, null)`);
  const click = (sel) => ev(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return false; e.click(); return true; })()`);
  const badge = (kind, ms = 70000) => until(`!!document.querySelector('#verify-panel .sv-badge.${kind}')`, ms);
  const text = () => ev(`document.getElementById('verify-panel').innerText`);
  // اسم الملف نفسه (امتداده لاتيني) مستثنى
  const latin = () => ev(`(() => { const p = document.getElementById('verify-panel'), name = p.querySelector('.sv-file')?.innerText || ''; return p.innerText.replace(name, '').match(/[A-Za-z]{2,}/g) || []; })()`);
  return { ev, shot, until, load, click, badge, text, latin };
}

/** عمليات البرهان بس («lang0 verify» وz3) من مجلد التطبيق، حتى لو يتيمة. جلسة «نهج›» (lang0 --live) بتضل بقصد */
function proofs(exe) {
  const dir = resolve(dirname(exe)).toLowerCase();
  const r = spawnSync('powershell', ['-NoProfile', '-Command', "ConvertTo-Json -Compress @(Get-CimInstance Win32_Process -Filter \"Name='lang0.exe' or Name='z3.exe'\" | Select-Object ProcessId,Name,ExecutablePath,CommandLine)"], { windowsHide: true, encoding: 'utf8', timeout: 30000 });
  return JSON.parse(r.stdout).filter((p) => (p.ExecutablePath || '').toLowerCase().startsWith(dir) && (p.Name === 'z3.exe' || /\sverify\s/.test(p.CommandLine || ''))).map((p) => p.Name + ':' + p.ProcessId);
}
const tempDirs = () => { try { return readdirSync(join(tmpdir(), 'nahj-verify')); } catch { return []; } };

// مجموع ثلاث مكعبات = 33: حلّه أرقام فيها 16 خانة، فالمتحقق بيضل يدوّر لحد مهلته (وقت كافي للإلغاء)
const SLOW = lines(
  `${w('kw.define')} مكعبات أ ${w('kw.with')} ب ${w('kw.with')} ج`,
  `    ${w('ctx.ensures')} النتيجة لا يساوي 33`,
  `    ${w('kw.return')} أ * أ * أ + ب * ب * ب + ج * ج * ج`,
);

export async function verifyDesktop({ c, check, shots, exe }) {
  const { ev, shot, until, load, click, badge, text, latin } = helpers(c, shots);
  const BUGGY = read('عرض/تحويل-بنكي/حوالة-بخطأ.nahj'), FIXED = read('عرض/تحويل-بنكي/حوالة.nahj');
  const dirsBefore = tempDirs();
  await ev(`window.__app.cons.stop()`); await sleep(300);
  check('verify: command registered, menu item in the gear menu', await ev(`!!window.__app.registry.commands.get('verify.file') && !!document.querySelector('#menu-gear #mi-verify')`));
  // نافذة ضيقة (1041): الشريط ما بيطلع برّا النافذة، و«شغّل» والترس (فيه «تحقّق») ظاهرين كلهم
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1041, height: 700, deviceScaleFactor: 1, mobile: false }); await sleep(300);
  const bar = await ev(`(() => { const box = (id) => document.getElementById(id).getBoundingClientRect(); const r = box('run'), g = box('btn-gear'); return { sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, run: [r.left, r.right, r.width], gear: [g.left, g.right, g.width] }; })()`);
  check('verify: the top bar fits at 1041px, run and gear fully visible', bar.sw <= bar.cw && [bar.run, bar.gear].every(([l, rt, wd]) => l >= 0 && rt <= bar.cw && wd > 20), JSON.stringify(bar));
  await c.send('Emulation.clearDeviceMetricsOverride'); await sleep(200);
  await ev(`window.__app.registry.commands.run('palette.commands')`); await sleep(100);
  await ev(`(() => { const i = document.querySelector('.pal-in'); i.value = 'تحقق أثبت'; i.dispatchEvent(new Event('input')); })()`);
  check('verify: the command palette lists it', await ev(`[...document.querySelectorAll('.pal-row')].some((r) => r.textContent.includes('أثبت شروط الدوال'))`));
  await ev(`document.querySelector('.pal-in').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`);
  check('verify: the panel file is not loaded before the first use', await ev(`!document.getElementById('verify-panel') && !performance.getEntriesByType('resource').some((r) => r.name.includes('verify-panel'))`));

  await load(BUGGY, 'حوالة.nahj');
  let t0 = Date.now();
  await click('#btn-gear'); await click('#mi-verify');
  const failed = await badge('failed');
  let said = await text();
  check('verify: the real verifier finds the planted bug with its concrete values', !!failed && said.includes('رصيد = 1') && said.includes('مبلغ = 1') && said.includes('رسوم = 1') && said.includes('السطر 10'), `${Date.now() - t0} ms ${said.slice(0, 300)}`);
  check('verify: a negative counterexample value reads «-1», not «1-»', await ev(`[...document.querySelectorAll('#verify-panel .sv-bad bdi[dir="ltr"]')].some((b) => b.textContent === '-1')`));
  check('verify: the failure is all Arabic', (await latin()).length === 0, JSON.stringify(await latin()));
  await sleep(300); await shot('تحقق-1-ثغرة');
  await ev(`window.__editor.dispatch({ selection: { anchor: 0 } })`);
  await click('#verify-panel .sv-where');
  check('verify: the line link puts the cursor on line 10', (await ev(`window.__editor.state.doc.lineAt(window.__editor.state.selection.main.head).number`)) === 10);
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: ' ' } })`);
  check('verify: an edit marks the result stale', !!(await badge('stale', 3000)) && (await text()).includes('نتيجة قديمة'));
  await sleep(200); await shot('تحقق-2-قديمة');

  await load(FIXED, 'حوالة.nahj');
  t0 = Date.now();
  await click('#verify-panel [data-verify="again"]');
  const proved = await badge('proved');
  said = await text();
  console.log(`      proof took ${Date.now() - t0} ms`);
  check('verify: the fixed program is «مُثبت» (2 functions, 0 problems)', !!proved && said.includes('دوال متحقق منها: 2، دوال بها مشكلات: 0') && (await latin()).length === 0, said.slice(0, 300));
  await sleep(200); await shot('تحقق-3-مثبت');

  await load(lines(`${w('kw.use')} مساعد`, '', `${w('kw.define')} زيادة س`, `    ${w('ctx.ensures')} النتيجة أكبر من س`, `    ${w('kw.return')} س + 1`, '',
    `${w('kw.define')} ثانية س`, `    ${w('ctx.ensures')} النتيجة أكبر من س`, `    ${w('kw.return')} زيادة س`), 'مستورد.nahj');
  await click('#btn-gear'); await click('#mi-verify');
  const unsure = await badge('unknown');
  said = await text();
  check('verify: with a sibling import the panel says it is not read, and the call is not called proved', !!unsure && said.includes('«مساعد»') && said.includes('لا يقرأ') && said.includes('تعذّر التحقق من الدالة «ثانية»'), said.slice(0, 400));
  await sleep(200); await shot('تحقق-4-استيراد');

  await load(lines(`${w('kw.say')} 1`), 'بلا.nahj');
  await click('#btn-gear'); await click('#mi-verify');
  check('verify: a file with nothing to verify says so and how to add a condition', !!(await badge('empty')) && (await text()).includes(w('ctx.requires')) && (await latin()).length === 0, await text());
  await sleep(200); await shot('تحقق-5-فاضي');

  await load(lines(`${w('kw.say')} 1`, `${w('kw.say')} (2`), 'غلط.nahj');
  await click('#btn-gear'); await click('#mi-verify');
  const broke = await badge('error');
  check('verify: a syntax error is listed with a line link, in Arabic', !!broke && (await text()).includes('يحتوي البرنامج على أخطاء') && (await ev(`!!document.querySelector('#verify-panel .sv-where')`)) && (await latin()).length === 0, await text());
  await sleep(200); await shot('تحقق-6-خطأ');

  await load(SLOW, 'مكعبات.nahj');
  await click('#btn-gear'); await click('#mi-verify');
  await sleep(2500);
  const busy = await ev(`!!document.querySelector('#verify-panel .sv-badge.busy')`);
  const running = proofs(exe);
  check('verify: busy state while the prover works (a real z3 is running)', busy && running.some((p) => p.startsWith('z3')), `${busy} ${running.join(' ')} ${await text()}`);
  await shot('تحقق-7-انشغال');
  await click('#verify-panel [data-verify="cancel"]');
  check('verify: «إلغاء» shows it was cancelled', !!(await badge('error', 3000)) && (await text()).includes('أُلغي'));
  await sleep(1500);
  check('verify: cancel leaves no lang0.exe or z3.exe', proofs(exe).length === 0, proofs(exe).join(' '));
  await click('#verify-panel [data-verify="again"]');
  await sleep(1500);
  const again = proofs(exe).length;
  await click('#verify-panel [data-verify="close"]');
  await sleep(1500);
  check('verify: closing the panel while it runs also stops the prover', again > 0 && proofs(exe).length === 0 && (await ev(`document.getElementById('verify-panel').hidden`)), `${again} ${proofs(exe).join(' ')}`);
  check('verify: no temporary copy left behind', tempDirs().filter((d) => !dirsBefore.includes(d)).length === 0, tempDirs().join(' '));

  await load(BUGGY, 'حوالة.nahj');
  await click('#btn-gear'); await click('#mi-verify');
  check('verify: the gear-menu item runs it again on a new file', !!(await badge('failed')) && (await ev(`document.getElementById('menu-file').hidden`)));
  await ev(`window.__app.runProgram()`); await sleep(600);
  check('verify: «شغّل» closes the panel so the output shows', await ev(`document.getElementById('verify-panel').hidden && !document.getElementById('out-body').hidden`));
  await ev(`window.__app.cons.stop()`); await sleep(200);
}

/** نسخة من التطبيق ومفسّره بمجلد لحالهم بلا Z3 (ولا NAHJ_Z3 ولا PATH فيه z3) */
export async function verifyNoSolver({ check, shots, exe, port, udf }) {
  const dir = join(tmpdir(), `nahj-noz3-${process.pid}`);
  rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
  for (const f of [basename(exe), 'lang0.exe']) copyFileSync(join(dirname(exe), f), join(dir, f));
  rmSync(udf, { recursive: true, force: true });
  const env = { ...process.env, WEBVIEW2_USER_DATA_FOLDER: udf, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-allow-origins=*` };
  delete env.NAHJ_Z3; delete env.CARGO_MANIFEST_DIR;
  for (const k of Object.keys(env)) if (k.toLowerCase() === 'path') env[k] = env[k].split(';').filter((p) => !existsSync(join(p, 'z3.exe'))).join(';');
  const child = spawn(join(dir, basename(exe)), [], { stdio: 'ignore', env });
  try {
    const c = await connect(port);
    const { ev, shot, load, click, badge, text, latin, until } = helpers(c, shots);
    await until('!!window.__lang', 20000);
    await ev(`window.__app.cons.stop()`); await sleep(300);
    await load(read('عرض/تحويل-بنكي/حوالة.nahj'), 'حوالة.nahj');
    await click('#btn-gear'); await click('#mi-verify');
    const err = await badge('error', 20000);
    check('verify without z3: says the prover is missing and where it goes, nothing is «proved»', !!err && (await text()).includes('غير متاح') && (await text()).includes('z3') && (await latin()).length === 0, await text().catch(() => ''));
    await sleep(200); await shot('تحقق-8-بلا-برهان');
    c.close();
  } finally {
    child.kill();
    spawnSync('powershell', ['-NoProfile', '-Command', `Stop-Process -Id ${child.pid} -Force -ErrorAction SilentlyContinue; Get-CimInstance Win32_Process | Where-Object { ($_.Name -eq 'msedgewebview2.exe' -and $_.CommandLine -like '*${udf.split(/[\\/]/).pop()}*') -or ($_.ExecutablePath -like '${dir}\\*') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`], { windowsHide: true });
    await sleep(1500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    rmSync(udf, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
}
