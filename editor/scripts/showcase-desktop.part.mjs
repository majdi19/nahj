// «العرض» بتطبيق سطح المكتب الحقيقي (من tauri-check.mjs، ولحاله من showcase-desktop.mjs): البرهان الحقيقي بـlang0.exe وZ3
// اللي جنبه: القيم، بايثون، النشر، محطة الوعد (الخطأ مرة وحدة وبعدها «مُثبت» والإلغاء)، اللعبة والخروج. ما بيضل ولا lang0 ولا z3.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';

const read = (p) => readFileSync(fileURLToPath(new URL('../../أمثلة/' + p, import.meta.url)), 'utf8').replace(/\r\n/g, '\n');

export async function showcaseDesktop({ c, check, sleep, shots, exe, publishDir }) {
  const ev = c.evaluate;
  const TOUR = read('عرض/جولة/جولة.nahj');
  const BROKEN = TOUR.replace(/\n*$/, '') + '\nسامي = سحب 500 من سامي\n';
  mkdirSync(shots, { recursive: true });
  const shot = async (name) => writeFileSync(`${shots}/${name}.png`, Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64'));
  const until = async (expr, ms = 8000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const act = async (id) => { const ok = await ev(`(() => { const b = document.querySelector('#show-bar [data-show="${id}"]'); if (!b || b.disabled) return false; b.click(); return true; })()`); if (!ok) check(`native show: button «${id}» is there`, false); await sleep(150); };
  const buttons = () => ev(`[...document.querySelectorAll('#show-bar button')].map((b) => b.dataset.show)`);
  const doc = () => ev('window.__editor.state.doc.toString()');
  const panel = () => ev(`document.getElementById('show-verify').innerText`);
  const badge = (kind, ms = 70000) => until(`!!document.querySelector('.sv-badge.${kind}')`, ms);
  const latin = () => ev(`(() => { const out = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) { const e = n.parentElement; if (!/[A-Za-z]{2,}/.test(n.textContent) || e.closest('script, style, .cm-editor, #py-code')) continue;
      if (e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden') out.push(n.textContent.trim().slice(0, 60)); }
    return out; })()`);
  // عمليات البرهان بس: «lang0 verify» وz3 من مجلد التطبيق (حتى لو يتيمة). جلسة «نهج›» (lang0 --live --repl) بتضل بقصد
  const left = () => {
    const dir = resolve(dirname(exe)).toLowerCase();
    const r = spawnSync('powershell', ['-NoProfile', '-Command', "ConvertTo-Json -Compress @(Get-CimInstance Win32_Process -Filter \"Name='lang0.exe' or Name='z3.exe'\" | Select-Object ProcessId,Name,ExecutablePath,CommandLine)"], { windowsHide: true, encoding: 'utf8', timeout: 30000 });
    return JSON.parse(r.stdout).filter((p) => (p.ExecutablePath || '').toLowerCase().startsWith(dir) && (p.Name === 'z3.exe' || /\sverify\s/.test(p.CommandLine || ''))).map((p) => p.Name + ':' + p.ProcessId);
  };

  await ev(`window.__app.cons.stop()`); await sleep(300);
  await ev(`window.__app.loadText('اطبع "شغلي"\\n', 'شغلي.nahj', null)`);
  const mine = () => ev('JSON.stringify(window.__app.tabs.list().map((t) => [t.name, window.__app.tabs.textOf(t)]))');
  const before = await mine();
  await ev(`window.__app.registry.commands.run('show.start')`);
  const noRun = () => ev(`document.getElementById('run').disabled`);
  const errors = () => ev(`[document.querySelectorAll('#out .err-item').length, [...document.querySelectorAll('.cm-errtitle')].filter((e) => e.offsetParent).length]`);
  check('native show 1: opens on the tour program, the top run button disabled', !!(await until(`!!document.getElementById('show-bar')`)) && (await doc()) === TOUR && (await noRun()));
  check('native show 1: live values and the real run, no error', !!(await until(`document.querySelectorAll('.cm-line.cm-live').length >= 4 && document.getElementById('out').innerText.includes('سامي 70، ليلى 50')`)) && JSON.stringify(await errors()) === '[0,0]');
  check('native show 1: no English on screen', (await latin()).length === 0, JSON.stringify(await latin()));
  await sleep(400); await shot('سطح-1-قيم-حية');

  await act('next');
  await act('py');
  const py = await until(`window.__lastPython?.ok && document.querySelector('#py-code .cm-content')?.textContent`);
  check('native show 2: Python of the program', !!py && py.includes('def '), String(py).slice(0, 80));
  await sleep(500); await shot('سطح-2-بايثون');
  // خطوة «انشر»: بنكبسها بس لما المجلد الهدف إلنا (tauri-check: NAHJ_PUBLISH_DIR وبلا فتح متصفح)؛ غير هيك تصوير بس،
  // لأن النشر الحقيقي بيكتب على سطح مكتب المستخدم
  const pageSrc = (name) => (existsSync(`${publishDir}/${name}`) ? JSON.parse(/<script type="application\/json" id="nahj-data">([\s\S]*?)<\/script>/.exec(readFileSync(`${publishDir}/${name}`, 'utf8'))[1]) : {});
  const publishNow = async (button) => { await ev(`document.querySelector('.pub-toast')?.remove()`); await act(button); return !!(await until(`!!document.querySelector('.pub-toast')`, 15000)); };
  if (await ev(`!!window.__app.registry.commands.get('publish')`)) {
    await act('next'); await sleep(300); await shot('سطح-3-انشر');
    if (publishDir) check('native show 3: «انشر» writes the working program to the publish folder', (await publishNow('publish')) && pageSrc('حوالة.html').src === TOUR);
  }

  await act('next');
  check('native show 4: the contract stops the added line, shown once', (await doc()) === BROKEN && !!(await until(`!!document.querySelector('#out .err-item')`)) && JSON.stringify(await errors()) === '[1,0]', JSON.stringify(await errors()));
  check('native show 4: «تحقّق» is offered, no verdict before it runs', (await buttons()).includes('verify') && !(await ev(`!!document.querySelector('.sv-badge')`)));
  check('native show 4: no English on screen at the contract error', (await latin()).length === 0, JSON.stringify(await latin()));
  await sleep(300); await shot('سطح-4أ-الوعد');
  const t0 = Date.now();
  await act('verify');
  const proved = await badge('proved');
  const ok = await panel();
  console.log(`      proof took ${Date.now() - t0} ms`);
  check('native show 4: the real verifier proves the function («مُثبت», 1 function, 0 problems)', !!proved && ok.includes('مُثبت') && ok.includes('دوال متحقق منها: 1، دوال بها مشكلات: 0'), `${Date.now() - t0} ms ${ok.slice(0, 300)}`);
  check('native show 4: the proof is all Arabic on screen', (await latin()).length === 0, JSON.stringify(await latin()));
  await sleep(200); await shot('سطح-4ب-مثبت');
  // «مُثبت» ما بتضل على نص تغيّر
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: '\\n' } })`);
  check('native show 4: after an edit the badge «مُثبت» is withdrawn', !!(await until(`!document.querySelector('.sv-badge.proved')`, 3000)));
  await ev(`window.__editor.dispatch({ changes: { from: 0, to: 1, insert: '' } })`); await sleep(600);
  // الإلغاء: الأمر نفسه
  const stopped = await ev(`(async () => { const inv = window.__TAURI_INTERNALS__.invoke; const p = inv('verify_source', { src: window.__editor.state.doc.toString() }); await new Promise((r) => setTimeout(r, 40)); await inv('verify_stop'); return p; })()`);
  check('native verify: cancel kills the run', stopped.stopped === true, JSON.stringify({ stopped: stopped.stopped, code: stopped.code, ms: stopped.ms }));
  await sleep(1500);
  check('native verify: no lang0.exe or z3.exe left behind', left().length === 0, left().join(' '));
  await act('next');
  const lit = `(() => { const cv = document.getElementById('stage-canvas'); if (document.getElementById('stage').hidden) return 0; const d = cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data; const s = new Set(); for (let i = 0; i < d.length; i += 4 * 97) s.add(d[i] + ',' + d[i + 1] + ',' + d[i + 2]); return s.size >= 5; })()`;
  check('native show: the game runs on the game surface', !!(await until(lit)) && (await ev(`window.__app.game.active && document.getElementById('stage-err').hidden`)));
  await ev(`(() => { const o = CanvasRenderingContext2D.prototype.fillText; window.__texts = new Set(); CanvasRenderingContext2D.prototype.fillText = function (t, ...a) { window.__texts.add(String(t)); return o.call(this, t, ...a); }; })()`);
  const rockets = (n) => `[...window.__texts].some((t) => t.trim().endsWith('الصواريخ: ${n}'))`;
  const ten = !!(await until(rockets(10)));
  await sleep(300); await shot('سطح-5-اللعبة');
  for (const type of ['keyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: ' ', code: 'Space', windowsVirtualKeyCode: 32, ...(type === 'keyDown' ? { text: ' ' } : {}) });
  check('native show: Space launches a rocket (10 → 9)', ten && !!(await until(rockets(9))), JSON.stringify(await ev(`[...window.__texts].slice(0, 12)`)));
  check('native show: no English on screen at the game', (await latin()).length === 0, JSON.stringify(await latin()));
  if (publishDir && (await ev(`!!window.__app.registry.commands.get('publish')`))) {
    check('native show 5: «انشر اللعبة» writes the game page', (await publishNow('publish-game')) && !!pageSrc('لعبتي.html').game);
    await ev(`document.querySelector('.pub-toast')?.remove()`);
  }
  await act('exit');
  await until(`!document.documentElement.dataset.show`);
  await sleep(500);
  check('native show: exit restores the user tabs and settings', (await mine()) === before && (await ev(`!window.__app.settings.state.liveValues && !window.__app.game.active && !document.querySelectorAll('.cm-line.cm-live').length`)), await mine());
}
