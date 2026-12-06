// أمر «تحقّق» والتفاف الصفحة المنشورة، بكروم headless على dist/ (نسخة المتصفح). تشغيل: node scripts/prove-e2e.mjs
// المنافذ حرّة. PROVE_SHOTS=مجلد بيحفظ اللقطات.
//  1) بالمتصفح ما في أمر ولا زر ولا سطر بلوحة الأوامر، واللوحة ما بتتحمّل.
//  2) report.js على أشكال ناتج المتحقق (فاضي، أخطاء بأماكنها، برنامج البرهان ناقص أو خربان).
//  3) اللوحة نفسها بمتحقق وهمي: انشغال، إلغاء، نتيجة وروابط أسطر، «قديمة» بعد التعديل، ملف تاني، الاستيراد.
//     (البرهان الحقيقي بالتطبيق: verify-desktop.part.mjs.)
//  4) صفحة منشورة على 375px و320px: ولا سطر فيه عدد لحاله، والنص وترتيب الاتجاه ما تغيّروا.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect } from './cdp.mjs';
import { verifyReport } from '../src/verify/report.js';
import words from '../../scripts/words.cjs';

const { w } = words;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };
const SHOTS = process.env.PROVE_SHOTS || '';
if (SHOTS) mkdirSync(SHOTS, { recursive: true });

// ───── report.js ─────
{
  const empty = verifyReport({ code: 0, stdout: 'لا توجد دوال لها شروط تحقق (يشترط / يضمن / ثابت الحلقة).\n' });
  check('report: nothing to verify is «empty», not proved and not «unknown»', empty.kind === 'empty' && empty.rows.length === 1, JSON.stringify(empty));
  const err = verifyReport({ code: 1, stderr: 'خطأ [P004]: القوس «(» غير مغلق.\n  ← برنامج.nahj، السطر 3، العمود 6\n  3 │ اطبع (1\n  شرح: أغلق كل قوس «(» بـ«)».\n' });
  check('report: a program error keeps its title, its line link and its help, in Arabic, without the code or the temp file', err.kind === 'error' && err.rows[1].text === 'خطأ: القوس «(» غير مغلق.' && err.rows[2].line === 3 && err.rows[2].col === 6 && err.rows[3].text.startsWith('شرح:') && !/P004|nahj/.test(JSON.stringify(err)), JSON.stringify(err));
  const noz3 = verifyReport({ code: 2, stderr: 'لم يُعثر على Z3\n  2) أو ضع مسار z3.exe الكامل في متغير البيئة NAHJ_Z3.\n' });
  check('report: missing solver says so and what to do', noz3.kind === 'error' && noz3.rows[0].text.includes('غير متاح') && noz3.rows[1].text.includes('z3') && !/[A-Za-z]{2,}/.test(JSON.stringify(noz3.rows.map((r) => r.text))), JSON.stringify(noz3));
  const broken = verifyReport({ code: 1, stdout: '؟ الدالة س: خطأ بالمُحقق عند الضمان «ص»: تعذّر تشغيل Z3 (C:/x/z3.exe): not found\n' });
  check('report: a solver that cannot start is one Arabic message, no path', broken.kind === 'error' && !JSON.stringify(broken).includes('C:/'), JSON.stringify(broken));
  const slim = verifyReport({ code: 2, stderr: 'هذه الأداة غير متاحة في النسخة الخفيفة. استعمل نسخة الأدوات بالأمر cargo build --release --features tools\n' });
  check('report: an engine without the tool says so without the build command', slim.kind === 'error' && !slim.rows[0].text.includes('cargo'), JSON.stringify(slim));
}

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const work = mkdtempSync(join(tmpdir(), 'nahj-prove-'));
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png' };
const server = createServer(async (req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/\/$/, '/index.html').replace(/\.\./g, '');
  const file = p.startsWith('/__out/') ? join(work, p.slice(7)) : join(dist, p);
  try { const b = await readFile(file); res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream' }); res.end(b); }
  catch { res.writeHead(404); res.end('404'); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const PORT = server.address().port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.close(); process.exit(1); }, 240000);

try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable'); await c.send('Network.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [], requests = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  c.on('Network.requestWillBeSent', (p) => requests.push(p.request.url));
  const until = async (expr, ms = 8000) => { let v; for (let t = 0; t <= ms; t += 50) { v = await ev(expr).catch(() => false); if (v) return v; await sleep(50); } return v; };
  const size = (width, height, mobile = false) => c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile });
  const shot = async (name) => { if (SHOTS) writeFileSync(join(SHOTS, name + '.png'), Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); };
  const load = async (query) => {
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/${query}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await ev('window.__app.cons.stop(); document.fonts.ready.then(() => true)');
  };

  // ───── 1) المتصفح: مخفي ─────
  await size(1280, 800);
  await load('?first');
  await ev('localStorage.clear(); sessionStorage.clear()');
  await load('?first&theme=light');
  check('browser: no «تحقّق» command, button or menu item', await ev(`!window.__app.registry.commands.get('verify.file') && !document.getElementById('btn-verify') && !document.getElementById('mi-verify') && !document.querySelector('[data-cmd="verify.file"]')`));
  for (const mode of ['palette.commands', 'keys.edit']) {
    await ev(`window.__app.registry.commands.run('${mode}')`); await sleep(100);
    await ev(`(() => { const i = document.querySelector('.pal-in'); i.value = 'تحقق أثبت'; i.dispatchEvent(new Event('input')); })()`);
    check(`browser: ${mode} does not list it`, await ev(`![...document.querySelectorAll('.pal-row')].some((r) => r.textContent.includes('أثبت'))`), await ev(`document.querySelector('.pal-list').textContent.slice(0, 200)`));
    await ev(`document.querySelector('.pal-in').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))`); await sleep(100);
  }
  check('browser: the panel file is never requested', !requests.some((u) => /verify/.test(u)), requests.filter((u) => /verify/.test(u)).join(' '));

  // ───── 3) اللوحة بمتحقق وهمي ─────
  const program = ['عرّف زيادة س', '    يضمن النتيجة أكبر من س', '    أرجع س - 1', '', 'اطبع 1', ''].join('\n');
  await ev(`window.__app.loadText(${JSON.stringify(program)}, 'برنامجي.nahj', null)`);
  await ev(`(async () => {
    const m = await import('./verify-panel.js');
    const fake = window.__fake = { calls: [], jumps: [], answer: null };
    const ctx = {
      invoke: (cmd, args) => { fake.calls.push(cmd); if (cmd !== 'verify_source') return Promise.resolve(); fake.src = args.src; return new Promise((r) => { fake.answer = r; }); },
      registry: window.__app.registry, tabs: window.__app.tabs, view: () => window.__editor, putName: (e, name) => Object.assign(e, { textContent: name }), jumpTo: (l, col) => fake.jumps.push([l, col]), before: () => {},
    };
    fake.run = () => { void m.verifyCurrent(ctx); };
    fake.run();
  })()`);
  const text = () => ev(`document.getElementById('verify-panel').innerText`);
  const badgeIs = (kind, ms = 3000) => until(`!!document.querySelector('#verify-panel .sv-badge.${kind}')`, ms);
  const press = (id) => ev(`(() => { const b = document.querySelector('#verify-panel [data-verify="${id}"]'); if (!b) return false; b.click(); return true; })()`);
  const latin = () => ev(`(() => { const name = document.querySelector('#verify-panel .sv-file').innerText; return document.getElementById('verify-panel').innerText.replace(name, '').match(/[A-Za-z]{2,}/g) || []; })()`); // اسم الملف نفسه مستثنى
  const failed = { code: 1, stdout: '✗ الدالة زيادة: ينكسر الوعد «النتيجة أكبر من س» عند: س = 1\n  ← برنامج.nahj، السطر 2، العمود 10\n\nالخلاصة: دوال متحقق منها: 0، دوال بها مشكلات: 1.\n' };
  const proved = { code: 0, stdout: '✓ تحقق: الدالة زيادة مُثبتة لكل الأعداد الصحيحة: «النتيجة أكبر من س»\n\nالخلاصة: دوال متحقق منها: 1، دوال بها مشكلات: 0.\n' };
  const answer = (r) => ev(`window.__fake.answer(${JSON.stringify(r)})`);

  check('panel: busy badge and «إلغاء» while the proof runs; it covers the output', !!(await badgeIs('busy')) && (await ev(`!!document.querySelector('#verify-panel [data-verify="cancel"]') && document.getElementById('out-body').hidden`)) && (await ev(`window.__fake.src`)) === program);
  check('panel: the busy badge counts the seconds', !!(await until(`/\\d ث/.test(document.querySelector('#verify-panel .sv-badge').textContent)`, 4000)));
  await shot('متصفح-1-انشغال');
  await press('cancel');
  check('panel: cancel calls verify_stop and says so', !!(await badgeIs('error')) && (await text()).includes('أُلغي') && (await ev(`window.__fake.calls.includes('verify_stop')`)));
  await answer(proved); await sleep(200);
  check('panel: a late answer after cancel is ignored', !(await ev(`!!document.querySelector('#verify-panel .sv-badge.proved')`)));

  await press('again'); await sleep(100);
  await answer({ code: 0, stdout: '✓ تحقق: الدالة نص مُثبتة: «النتيجة يساوي ن // 2» و"أ/ب"\n\nالخلاصة: دوال متحقق منها: 1، دوال بها مشكلات: 0.\n' });
  await badgeIs('proved');
  const div = await ev(`(() => { const s = [...document.querySelectorAll('#verify-panel .op-div')]; return JSON.stringify([s.map((x) => x.textContent), s[0] && getComputedStyle(s[0]).fontFamily.includes('Noon Slash')]); })()`);
  check('panel: the division sign is drawn mirrored like the editor, not inside a quoted string', div === '[["//"],true]' && (await text()).includes('ن // 2'), div);

  await press('again'); await sleep(100);
  await answer(failed);
  check('panel: failed verdict with the concrete values, the file name and a line link', !!(await badgeIs('failed')) && (await text()).includes('س = 1') && (await text()).includes('برنامجي') && (await text()).includes('السطر 2'));
  await ev(`document.querySelector('#verify-panel .sv-where').click()`);
  check('panel: the line link jumps to line and column', (await ev(`JSON.stringify(window.__fake.jumps)`)) === '[[2,10]]');
  check('panel: all Arabic', (await latin()).length === 0, JSON.stringify(await latin()));
  await shot('متصفح-2-ثغرة');
  await ev(`window.__editor.dispatch({ changes: { from: 0, insert: ' ' } })`);
  check('panel: an edit marks the result stale and keeps only the problems, dimmed', !!(await badgeIs('stale')) && (await ev(`!document.querySelector('#verify-panel .sv-badge.failed') && !!document.querySelector('#verify-panel .sv-old .sv-bad') && !!document.querySelector('#verify-panel .sv-old .sv-where') && !document.querySelector('#verify-panel .sv-total')`)));
  await shot('متصفح-3-قديمة');
  await ev(`window.__editor.dispatch({ changes: { from: 0, to: 1, insert: '' } })`);
  check('panel: undoing back to the checked text makes it current again', !!(await badgeIs('failed')));

  await press('again'); await sleep(100); await answer(proved);
  check('panel: proved', !!(await badgeIs('proved')));
  await ev(`window.__editor.dispatch({ changes: { from: window.__editor.state.doc.length, insert: '\\n' } })`);
  check('panel: «مُثبت» and the ✓ lines never survive an edit', !!(await badgeIs('stale')) && (await ev(`!document.querySelector('#verify-panel .sv-ok') && !document.querySelector('#verify-panel .sv-badge.proved')`)));
  await press('again'); await sleep(100); await answer(proved); await badgeIs('proved');
  await ev(`void window.__app.tabs.open({ name: 'تاني.nahj', text: 'اطبع 2\\n' })`);
  check('panel: another file on screen is never shown as proved', !!(await badgeIs('stale')) && (await text()).includes('ملف آخر') && !(await ev(`!!document.querySelector('#verify-panel .sv-ok')`)));
  await ev(`window.__app.tabs.close(window.__app.tabs.active, { force: true })`);
  check('panel: back on the checked file it is proved again', !!(await badgeIs('proved')));

  // استيراد: تنبيه صريح. وحدة جاهزة: بلا تنبيه
  await ev(`window.__app.loadText(${JSON.stringify(`${w('kw.use')} مساعد\n${w('kw.use')} ${w('mod.math')}\n-- ${w('kw.use')} تعليق\nاطبع 1\n`)}, 'مستورد.nahj', null)`);
  await ev(`window.__fake.run()`); await sleep(100); await answer(proved); await badgeIs('proved');
  const warn = await ev(`document.querySelector('#verify-panel .sv-warn')?.textContent || ''`);
  check('panel: a file that imports a sibling says the sibling is not checked (not the built-in module, not a comment)', warn.includes('«مساعد»') && !warn.includes(w('mod.math')) && !warn.includes('تعليق'), warn);
  await press('again'); await sleep(100); await answer({ code: 0, stdout: 'لا توجد دوال لها شروط تحقق (يشترط / يضمن / ثابت الحلقة).\n' });
  check('panel: nothing to verify is explained', !!(await badgeIs('empty')) && (await text()).includes(w('ctx.requires')) && (await text()).includes(w('ctx.ensures')));
  await press('again'); await sleep(100); await answer({ code: 2, stderr: 'NAHJ_Z3' });
  check('panel: missing solver is explained', !!(await badgeIs('error')) && (await text()).includes('غير متاح') && (await latin()).length === 0);

  await press('again'); await sleep(100);
  await ev(`window.__fake.calls.length = 0; window.__app.registry.panels.open('guide')`); await sleep(150);
  check('panel: opening another panel closes it and cancels the running proof', await ev(`document.getElementById('verify-panel').hidden && !document.getElementById('verify-panel').children.length && window.__fake.calls.includes('verify_stop') && !document.getElementById('guide').hidden`));
  await ev(`window.__fake.run()`); await sleep(100);
  await ev(`window.__app.runProgram()`); await sleep(300);
  check('panel: «شغّل» closes it so the output shows', await ev(`document.getElementById('verify-panel').hidden && !document.getElementById('out-body').hidden`));
  await ev(`window.__fake.run()`); await sleep(100);
  await ev(`window.__editor.focus()`);
  for (const type of ['rawKeyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  check('panel: Esc closes it', !!(await until(`document.getElementById('verify-panel').hidden`, 2000)));
  await ev(`window.__fake.run()`); await sleep(100); await press('close');
  check('panel: «إغلاق» closes it and uncovers the output', await ev(`document.getElementById('verify-panel').hidden && !document.getElementById('out-body').hidden`));
  check('no page errors in the editor', errors.length === 0, errors.join(' | '));

  // ───── 4) الصفحة المنشورة على التليفون ─────
  const WORDS = ['رصيد', 'سامي', 'بعد', 'الحوالة', 'صار', 'من', 'ليلى', 'الرسوم', 'على', 'الحساب', 'اليوم', 'مجموع'];
  const lines = [];
  for (let n = 3; n <= 34; n++) lines.push(`${Array.from({ length: n % 17 + 3 }, (_, i) => WORDS[(i * 5 + n) % WORDS.length]).join(' ')} ${n * 7}`);
  for (let n = 6; n <= 14; n++) lines.push(`${'مبلغ '.repeat(n)}= ${n}`);
  for (let n = 4; n <= 12; n++) lines.push(`${'total value '.repeat(n)}${n * 11}`);
  lines.push('بالبداية: سامي 130، ليلى 20، رسوم الحوالة 2');
  const asked = 'اكتب المبلغ اللي بدك تحوّله من حسابك اليوم: ';
  const src = [...lines.map((l) => `${w('kw.say')} "${l}"`), `${w('kw.let')} ب = ${w('fn.ask')} "${asked}"`, `${w('kw.say')} "تم"`, ''].join('\n');
  await load('?first&theme=light');
  const page = await ev(`(async () => {
    const m = await import(new URL('./publish.js', location.href).href);
    return (await m.makePage({ name: 'التفاف.nahj', text: ${JSON.stringify(src)}, path: null, desktop: false, tabs: [] })).html;
  })()`);
  writeFileSync(join(work, 'wrap.html'), page);

  /** لكل سطر: صفوفه المرئية (النص بترتيب القراءة المنطقي)، وترتيب الحروف على الشاشة من اليسار لليمين */
  const measure = () => ev(`[...document.querySelectorAll('#out .line')].map((line) => {
    const lh = parseFloat(getComputedStyle(line).lineHeight), top = line.getBoundingClientRect().top;
    const walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT), rows = [], chars = [];
    const r = document.createRange();
    for (let n = walk.nextNode(); n; n = walk.nextNode()) for (let i = 0; i < n.length; i++) {
      r.setStart(n, i); r.setEnd(n, i + 1);
      const box = r.getClientRects()[0];
      if (!box || !box.width || !n.data[i].trim()) continue;
      const row = Math.floor((box.top + box.height / 2 - top) / lh);
      rows[row] = (rows[row] || '') + n.data[i];
      chars.push([row, Math.round(box.left), n.data[i]]);
    }
    const right = Math.max(...[...line.getClientRects()].map((b) => b.right));
    return { text: line.textContent, rows: rows.filter(Boolean), order: chars.sort((a, b) => a[0] - b[0] || a[1] - b[1]).map((c) => c[2]).join(''), over: chars.some((c) => c[1] < 0 || c[1] > right + 1) };
  })`);
  const lone = (m) => m.filter((l) => l.rows.length > 1 && l.rows.some((r) => /^[-+−]?[0-9٠-٩][0-9٠-٩.,،:)]*$/.test(r))).map((l) => l.text);
  const unwrap = () => ev(`document.querySelectorAll('#out .nb').forEach((s) => s.replaceWith(...s.childNodes)); document.querySelectorAll('#out .line').forEach((l) => l.normalize()); true`);
  let before = 0;
  for (const width of [375, 360, 320]) {
    await size(width, 740, true);
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/__out/wrap.html` });
    await until(`window.__nahj?.status === 'asking'`, 20000);
    await ev(`(() => { document.getElementById('answer').value = '100'; document.getElementById('ask').requestSubmit(); })()`);
    await until(`window.__nahj?.status === 'done'`, 20000);
    await ev(`document.fonts.ready.then(() => true)`);
    const fixed = await measure();
    const texts = fixed.map((l) => l.text);
    check(`${width}px: every line's text is exactly what the program printed`, JSON.stringify(texts) === JSON.stringify([...lines, asked + '100', 'تم']), JSON.stringify(texts.slice(-4)));
    check(`${width}px: no wrapped line leaves a number alone on a row`, lone(fixed).length === 0, JSON.stringify(lone(fixed).slice(0, 5)));
    const fit = await ev(`({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, out: document.getElementById('out').scrollWidth - document.getElementById('out').clientWidth, nb: document.querySelectorAll('#out .nb').length })`);
    check(`${width}px: nothing sticks out sideways`, fit.sw <= fit.cw && fit.out <= 0 && fit.nb > 20, JSON.stringify(fit));
    if (width === 375) { await ev(`scrollTo(0, 0)`); await shot('التفاف-375-بعد'); }
    await unwrap();
    const plain = await measure();
    before += lone(plain).length;
    // السطر اللي بصف واحد بالحالتين لازم يترتّب على الشاشة بنفس الترتيب بالضبط (bidi)
    const same = fixed.map((l, i) => [l, plain[i]]).filter(([a, b]) => a.rows.length === 1 && b.rows.length === 1);
    const multi = fixed.map((l, i) => [l, plain[i]]).filter(([a, b]) => a.rows.length > 1 && a.rows.length === b.rows.length && a.rows.join('|') === b.rows.join('|'));
    check(`${width}px: the wrapper does not change the on-screen (bidi) order (${same.length} one-row and ${multi.length} identically wrapped lines)`, same.length + multi.length > 0 && [...same, ...multi].every(([a, b]) => a.order === b.order), JSON.stringify([...same, ...multi].filter(([a, b]) => a.order !== b.order).slice(0, 2).map(([a, b]) => [a.order, b.order])));
    if (width === 375) { await ev(`scrollTo(0, 0)`); await shot('التفاف-375-قبل'); }
  }
  check('the same page without the fix does leave lone numbers (the check can fail)', before > 0, String(before));
  c.close();
} catch (e) {
  check('the run finished', false, String(e?.stack || e));
} finally {
  clearTimeout(killer);
  await chrome.close();
  server.close();
  try { rmSync(work, { recursive: true, force: true }); } catch {}
}
console.log(bad ? `\n${bad} FAILED` : '\nALL PASSED');
process.exit(bad ? 1 : 0);
