// فحص «انشر»: برامج متعددة بتنشر من واجهة المحرر الحقيقية (زر «انشر» ثم «صفحة ويب»)، وكل صفحة بتنفتح بكروم headless
// من file:// ومن http، وناتجها بيتقارن بايت ببايت مع ناتج المفسّر الأصلي (lang0.exe بميزة tools) على نفس الملفات.
// تشغيل: node scripts/publish-e2e.mjs   (LANG0_EXE=مسار المفسّر، SHOTS=1 للقطات بـ قرارات/لقطات-النشر)
import { createServer } from 'node:http';
import { spawn, spawnSync } from 'node:child_process';
import os from 'node:os';
try { os.setPriority(0, os.constants.priority.PRIORITY_BELOW_NORMAL); } catch {}
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { join, extname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { launchChrome, connect } from './cdp.mjs';
import words from '../../scripts/words.cjs';

const { w } = words;
const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${info ? '  ' + info : ''}`); if (!ok) bad++; };

const CLI = [process.env.LANG0_EXE, here('../../lang0/target/release/lang0.exe'), (process.env.NAHJ_BUILD_ROOT || 'build') + '/publish-target/release/lang0.exe'].find((p) => p && existsSync(p));
if (!CLI) { console.log('FAIL  no lang0.exe: build it (cargo build --release --features tools) or set LANG0_EXE'); process.exit(1); }

const work = mkdtempSync(join(os.tmpdir(), 'nahj-publish-'));
const outDir = join(work, 'صفحات منشورة');
mkdirSync(outDir);
const dist = here('../dist/');
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png' };
const server = createServer(async (req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/\/$/, '/index.html').replace(/\.\./g, '');
  const file = p.startsWith('/__out/') ? join(outDir, p.slice(7)) : join(dist, p);
  try { const b = await readFile(file); res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream' }); res.end(b); }
  catch { res.writeHead(404); res.end('404'); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const PORT = server.address().port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا

// ───────────── البرامج ─────────────
const pack = (n) => readFileSync(here(`../../حزم/${n}/${n}.nahj`), 'utf8').replace(/\r\n/g, '\n');
const example = (n) => readFileSync(here(`../../حزم/${n}/مثال.nahj`), 'utf8').replace(/\r\n/g, '\n');
const L = (...lines) => lines.join('\n') + '\n';
const say = w('kw.say'), let_ = w('kw.let'), ask = w('fn.ask'), askN = w('fn.ask_number'), use = w('kw.use');

const TRICKY = L(
  `-- تعليق فيه </script><script>window.__hacked = 1</script> و <!-- و \`backticks\` و \${x} و \u202Bمخفي\u202C`,
  `${say} "</script><script>window.__hacked = 1</script>"`,
  `${say} "<!-- <script> --> \` $\\{مش_متغير\\} \\" اقتباس \\\\ شرطة"`,
  `${say} "bidi: \u202Babc\u202C \u2067عربي\u2069 \u200F| 😀 é & &amp; </SCRIPT >"`,
  `${say} "\u2028 و \u2029 بنص واحد"`,
);
const cases = [
  { id: 'loops', name: 'حلقات.nahj', src: L(
    `${let_} مجموع = 0`, `${w('kw.for')} ع ${w('kw.from')} 1 ${w('kw.to')} 10`, `    مجموع = المجموع + ع`, `${say} "المجموع" ${w('kw.and')} مجموع`,
    `${w('kw.repeat')} 3 ${w('kw.times')}`, `    ${say} "سلام"`, `${w('kw.for')} ع ${w('kw.from')} 3 ${w('kw.down')} ${w('kw.to')} 1`, `    ${say} ع`,
    `${say} 10 / 3`, `${say} "12.5 و -7" ${w('kw.and')} 7 - 2`) },
  { id: 'functions', name: 'دوال وتكرار.nahj', src: L(
    `${w('kw.define')} مضروبي ن`, `    ${w('kw.if')} ن < 2`, `        ${w('kw.return')} 1`, `    ${w('kw.return')} ن * مضروبي (ن - 1)`,
    `${w('kw.for')} ع ${w('kw.from')} 1 ${w('kw.to')} 25`, `    ${say} ع ${w('kw.and')} "! =" ${w('kw.and')} مضروبي ع`,
    `${use} إحصاء`, `${let_} علامات = ${w('kw.list')} 70 ${w('kw.and')} 85 ${w('kw.and')} 90`, `${say} متوسط العلامات`, `${say} وسيط العلامات ${w('kw.from')} إحصاء`) },
  { id: 'asks', name: 'أسئلة.nahj', answers: ['مجدي </script>', 'مش رقم', '21', '٧'], src: L(
    `${let_} اسم = ${ask} "ما اسمك؟ "`, `${let_} عمر = ${askN} "كم عمرك؟ "`, `${say} "أهلا يا" ${w('kw.and')} اسم`,
    `${say} "بعد سنة" ${w('kw.and')} عمر + 1`, `${let_} ب = ${ask} "عدد كمان؟ "`, `${say} ب * 6`) },
  { id: 'tricky', name: 'هروب.nahj', src: TRICKY },
  { id: 'nested', name: 'مصفوفات.nahj', src: example('جبر_خطي'), files: { 'جبر_خطي.nahj': pack('جبر_خطي'), 'كسور_دقيقة.nahj': pack('كسور_دقيقة') } },
  { id: 'multi', name: 'متعدد.nahj', src: L(`${use} هندسة`, `${say} "المساحة" ${w('kw.and')} مساحة 3 ${w('kw.with')} 4`, `${say} محيط 3 ${w('kw.with')} 4`),
    files: {
      'هندسة.nahj': L(`${use} أدوات`, `${w('kw.define')} مساحة أ ${w('kw.with')} ب`, `    ${w('kw.return')} أ * ب`, `${w('kw.define')} محيط أ ${w('kw.with')} ب`, `    ${w('kw.return')} ضعف (أ + ب)`),
      'أدوات.nahj': L(`${w('kw.define')} ضعف س`, `    ${w('kw.return')} س * 2`, `${say} "انحمّلت الأدوات"`),
    } },
  { id: 'runtime', name: 'خطأ تشغيل.nahj', error: true, src: L(`${say} "قبل الخطأ"`, `${let_} ص = 0`, `${say} 10 / ص`, `${say} "ما بنوصل هون"`) },
  { id: 'module-error', name: 'خطأ بملف.nahj', error: true, src: L(`${use} قسمة`, `${say} "بدأنا"`, `${say} اقسم 1 ${w('kw.with')} 0`),
    files: { 'قسمة.nahj': L(`${w('kw.define')} اقسم أ ${w('kw.with')} ب`, `    ${w('kw.return')} أ / ب`) } },
  // برنامج «العرض»: المصلّح بيخلص، واللي فيه الخطأ بيوقف على «يضمن» (X022) متل المفسّر
  { id: 'bank', name: 'حوالة.nahj', src: readFileSync(here('../../lang0/tests/fixtures/publish/حوالة.nahj'), 'utf8').replace(/\r\n/g, '\n') },
  { id: 'bank-bug', name: 'حوالة بخطأ.nahj', error: true, src: readFileSync(here('../../lang0/tests/fixtures/publish/حوالة-بخطأ.nahj'), 'utf8').replace(/\r\n/g, '\n') },
  // «مطابقة» فيها CR لحاله جوّا نص، ومحرر المتصفح بيعتبره سطر جديد: بتنفحص بسطح المكتب (tauri-check) من القرص
  ...['تنسيق', 'تجميع', 'تحليل_بيانات', 'توافيق', 'طوابير', 'عربية', 'فواصل', 'كسور_دقيقة', 'هجري', 'وحدات'].map((n) => ({
    id: 'pack-' + n, name: `مثال ${n}.nahj`, src: example(n), files: { [n + '.nahj']: pack(n) }, quick: true })),
];
const loops = [
  { id: 'spin', name: 'دوران.nahj', src: L(`${say} "قبل الحلقة"`, `${let_} س = 0`, `${w('kw.while')} ${w('kw.true')}`, `    س = س + 1`) },
  { id: 'flood', name: 'طوفان.nahj', src: L(`${w('kw.while')} ${w('kw.true')}`, `    ${say} "كمان"`) },
];

function cli(c) {
  const dir = join(work, 'cli-' + c.id);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, c.name), c.src);
  for (const [n, t] of Object.entries(c.files || {})) writeFileSync(join(dir, n), t);
  const r = spawnSync(CLI, [c.name], { windowsHide: true, cwd: dir, input: c.answers ? c.answers.join('\n') + '\n' : '', timeout: 60000, maxBuffer: 1 << 26 });
  return { stdout: r.stdout, code: r.status, stderr: String(r.stderr) };
}

const chrome = await launchChrome('about:blank', 0);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Runtime.enable');
  await c.send('Network.enable');
  const thrown = [], requests = [];
  c.on('Runtime.exceptionThrown', (p) => thrown.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  c.on('Network.requestWillBeSent', (p) => requests.push(p.request.url));
  const until = async (expr, ms = 20000) => { for (let t = 0; t < ms; t += 50) { if (await ev(expr).catch(() => false)) return true; await sleep(50); } return false; };

  // نمرّ بصفحة فاضية: غير هيك السؤال بعد التنقل ممكن يتجاوبه الصفحة القديمة
  async function go(url) {
    await c.send('Page.navigate', { url: 'about:blank' });
    await until(`location.href === 'about:blank'`);
    requests.length = 0; thrown.length = 0;
    await c.send('Page.navigate', { url });
    await until(`location.href !== 'about:blank'`);
  }
  async function editor(cs) {
    await go(`http://127.0.0.1:${PORT}/?first`);
    if (!(await until(`!!(window.__lang && window.__app)`, 60000))) throw new Error('editor not ready');
    await ev(`window.__app.cons.stop()`);
    for (const [n, t] of Object.entries(cs.files || {})) await ev(`void window.__app.tabs.open({ name: ${JSON.stringify(n)}, text: ${JSON.stringify(t)} })`);
    await ev(`void window.__app.tabs.open({ name: ${JSON.stringify(cs.name)}, text: ${JSON.stringify(cs.src)} })`);
  }
  const dl = join(work, 'تنزيلات');
  mkdirSync(dl);
  await c.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: dl });
  /** من واجهة المحرر: «انشر» (بلا أسئلة) ← الملف بينزل وبتطلع الرسالة، أو حوار الرفض */
  async function publishUI(open = `document.getElementById('mi-publish').click()`) {
    for (const f of readdirSync(dl)) rmSync(join(dl, f), { force: true });
    await ev(open);
    if (!(await until(`!!document.querySelector('.pub-toast, .dlg [data-choice="ok"]')`, 30000))) throw new Error('publish: no toast and no dialog');
    const r = await ev(`({ title: document.querySelector('.pub-toast strong, .dlg h2')?.textContent || '', body: document.querySelector('.pub-toast span, .dlg p')?.textContent || '', ok: !!document.querySelector('.pub-toast') })`);
    r.html = null;
    if (r.ok) {
      for (let t = 0; t < 200 && !readdirSync(dl).some((f) => f.endsWith('.html')); t++) await sleep(50);
      r.file = readdirSync(dl).find((f) => f.endsWith('.html'));
      if (r.file) r.html = readFileSync(join(dl, r.file), 'utf8');
    }
    await ev(`document.querySelector('.dlg [data-choice="ok"]')?.click(); document.querySelector('.pub-toast button')?.click()`);
    return r;
  }

  // ───── الأمر ─────
  await editor(cases[0]);
  check('command «publish» is registered', await ev(`!!window.__app.registry.commands.get('publish')`));
  check('publish.js is not loaded before the first click', !requests.some((u) => /publish/.test(u)), requests.filter((u) => /publish/.test(u)).join(' '));
  {
    const t0 = Date.now();
    const r = await publishUI(`void window.__app.registry.commands.run('publish')`);
    check('one command, no questions: downloaded in under 10 s with the toast, no .exe option anywhere', r.ok && r.file === 'حلقات.html' && r.title === 'أرسل الملف لمن تشاء، فهو يعمل بلا إنترنت' && r.body.includes('حلقات') && Date.now() - t0 < 10000 && !(await ev(`(() => { const b = document.body.cloneNode(true); b.querySelector('#g-list')?.remove(); /* the reference pages may name Windows */ return b.textContent.includes('ويندوز'); })()`)), `${Date.now() - t0} ms | ${r.title} | ${r.body}`);
  }

  // ───── النشر ─────
  const pages = [];
  for (const cs of [...cases, ...loops]) {
    await editor(cs);
    const r = await publishUI();
    if (!r.html) { check(`${cs.id}: published`, false, r.title + ' | ' + r.body); continue; }
    const file = cs.name.replace(/\.nahj$/, '.html');
    writeFileSync(join(outDir, file), r.html);
    const m = /<script type="application\/json" id="nahj-data">([\s\S]*?)<\/script>/.exec(r.html);
    const data = m && JSON.parse(m[1]);
    const mods = Object.fromEntries((data?.modules || []).map((x) => [x.file, x.text]));
    const exact = !!data && data.src === cs.src && Object.entries(cs.files || {}).every(([n, t]) => mods[n] === t) && Object.keys(mods).length === Object.keys(cs.files || {}).length;
    check(`${cs.id}: published, sources byte-exact (${Object.keys(mods).length} modules)`, exact && r.file === file, `${(Buffer.byteLength(r.html) / 1024).toFixed(0)} KB`);
    pages.push({ cs, file });
  }

  // ───── طريق سطح المكتب بالبحث (من «قرص» وهمي): ملف حزمة جنب المفسّر بلا أي توحيد أسطر، وحزمة جنب البرنامج وتبعيتها أختها ─────
  const win = (...parts) => parts.join('\\');
  for (const [id, used, where] of [['disk-exe-pack', ['مطابقة'], win('C:', 'app')], ['disk-nested', ['جبر_خطي', 'كسور_دقيقة'], win('C:', 'work')]]) {
    const raw = Object.fromEntries(used.map((n) => [n, readFileSync(here(`../../حزم/${n}/${n}.nahj`), 'utf8')]));
    const disk = Object.fromEntries(used.map((n) => [win(where, 'حزم', n, n + '.nahj'), raw[n]]));
    const src = example(used[0]);
    await editor({ name: 'قرص.nahj', src: L(`${say} 1`) });
    const got = await ev(`(async () => {
      const m = await import(new URL('./publish.js', location.href).href), disk = ${JSON.stringify(disk)};
      const invoke = async (cmd, a) => { if (cmd === 'engine_info') return { path: ${JSON.stringify(win('C:', 'app', 'lang0.exe'))} }; if (cmd === 'read_module_file' && a.path in disk) return disk[a.path]; throw new Error('no file'); };
      try { const p = await m.makePage({ name: 'قرص.nahj', text: ${JSON.stringify(src)}, path: ${JSON.stringify(win('C:', 'work', 'قرص.nahj'))}, desktop: true, invoke, tabs: [] }); return { html: p.html, modules: p.modules }; }
      catch (e) { return { error: String(e.message || e) }; }
    })()`);
    const exact = !!got.html && got.modules.length === used.length && used.every((n) => got.modules.find((x) => x.name === n)?.text === raw[n]);
    check(`${id}: modules found on disk, byte-exact`, exact, got.error || JSON.stringify(got.modules?.map((x) => x.file)));
    if (!got.html) continue;
    const dir = join(work, 'cli-' + id);
    for (const n of used) { mkdirSync(join(dir, 'حزم', n), { recursive: true }); writeFileSync(join(dir, 'حزم', n, n + '.nahj'), raw[n]); }
    writeFileSync(join(dir, 'قرص.nahj'), src);
    const native = spawnSync(CLI, ['قرص.nahj'], { windowsHide: true, cwd: dir, input: '', timeout: 60000 });
    writeFileSync(join(outDir, id + '.html'), got.html);
    pages.push({ cs: { id, name: 'قرص.nahj' }, file: id + '.html', ready: { stdout: native.stdout, code: native.status, stderr: String(native.stderr) } });
  }

  // ───── الرفض ─────
  const refusals = [
    ['python library', `${use} نامباي\n`, 'نامباي'],
    ['python bridge', `${let_} م = ${w('lib.python.import')} "math"\n`, 'بايثون'],
    ['reading a file without importing the module', `${say} ${w('lib.files.read')} "س.txt" ${w('kw.from')} ملفات\n`, 'ملفات'],
    ['files module', `${use} ملفات\n${say} 1\n`, 'ملفات'],
    ['os library', `${use} نظام\n${say} 1\n`, 'نظام'],
    ['arduino', readFileSync(here('../../lang0/tests/fixtures/playground/' + readdirSync(here('../../lang0/tests/fixtures/playground/')).find((f) => f.startsWith('11') && f.endsWith('.l0'))), 'utf8').replace(/\r\n/g, '\n'), 'أردوينو'],
    ['missing file', `${use} مش_موجود\n${say} 1\n`, 'مش_موجود'],
    ['syntax error', `${say} "ناقص\n`, 'السطر 1'],
  ];
  for (const [what, src, needle] of refusals) {
    await editor({ name: 'رفض.nahj', src });
    const r = await publishUI();
    check(`refused: ${what}`, !r.ok && r.title.includes('تعذّر') && r.body.includes(needle), r.body.replace(/\n/g, ' ').slice(0, 130));
  }

  // ───── تشغيل الصفحات ─────
  const offline = (on) => c.send('Network.emulateNetworkConditions', { offline: on, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
  const run = async (url, cs) => {
    await offline(false);
    await offline(url.startsWith('file:')); // «بيشتغل بدون نت»
    await go(url);
    const answers = [...(cs.answers || [])];
    for (let guard = 0; guard < 20; guard++) {
      if (!(await until(`!!window.__nahj && ['asking', 'done', 'failed'].includes(window.__nahj.status)`, 30000))) break;
      if ((await ev(`window.__nahj.status`)) !== 'asking') break;
      const a = answers.shift() ?? '';
      const asked = await ev(`window.__nahj.asked`);
      await ev(`(() => { document.getElementById('answer').value = ${JSON.stringify(a)}; document.getElementById('ask').requestSubmit(); })()`);
      await until(`window.__nahj.status === 'done' || window.__nahj.asked > ${asked}`, 30000);
    }
    return ev(`({ status: window.__nahj?.status, stdout: window.__nahj?.stdout, ok: window.__nahj?.ok, errs: document.getElementById('errors').textContent, say: document.getElementById('status').textContent, hacked: !!window.__hacked, text: document.getElementById('out').textContent })`);
  };
  const urlsOf = (file) => [['file', pathToFileURL(join(outDir, file)).href], ['http', `http://127.0.0.1:${PORT}/__out/${encodeURIComponent(file)}`]];

  for (const { cs, file, ready } of pages) {
    if (cs.id === 'spin' || cs.id === 'flood') continue;
    const native = ready || cli(cs);
    for (const [how, url] of urlsOf(file)) {
      if (cs.quick && how === 'http') continue;
      const r = await run(url, cs);
      const same = r.status === 'done' && Buffer.from(r.stdout ?? '', 'utf8').equals(native.stdout);
      const errOk = cs.error ? native.code !== 0 && r.ok === false && r.errs.length > 10 : native.code === 0 && r.ok === true && r.errs === '';
      check(`${cs.id} (${how}): stdout equals lang0.exe byte for byte`, same && errOk && !r.hacked && !thrown.length,
        same && errOk ? `${native.stdout.length} B` : JSON.stringify({ r: { ...r, stdout: r.stdout?.slice(0, 200), text: undefined }, cli: String(native.stdout).slice(0, 200), code: native.code, err: native.stderr.slice(0, 200), thrown }));
      const outside = requests.filter((u) => !u.startsWith('blob:') && !u.startsWith('data:') && u !== url && !u.endsWith('/favicon.ico'));
      if (how === 'http' || cs.id === 'loops') check(`${cs.id} (${how}): the page asks for nothing else`, !outside.length, outside.join(' '));
    }
    if (cs.id === 'bank-bug') {
      const r = await run(urlsOf(file)[0][1], cs);
      check('a broken promise (X022) is explained to the visitor in Arabic, without the terminal command', r.errs.includes('ضمانها') && !r.errs.includes('lang0') && !r.errs.includes('.l0'), r.errs.slice(0, 300));
    }
    if (cs.id === 'module-error') {
      const r = await run(urlsOf(file)[0][1], cs);
      check('error inside an imported file names that file', r.errs.includes('قسمة.nahj') && r.errs.includes('السطر 2'), r.errs.slice(0, 160));
    }
    if (cs.id === 'asks') {
      const r = await run(urlsOf(file)[0][1], cs);
      check('asks: answers show in the output, second run through «شغّل من جديد» asks again', r.text.includes('مجدي </script>') && !!(await ev(`(() => { document.getElementById('again').click(); return true; })()`)) && await until(`window.__nahj.status === 'asking' && window.__nahj.asked === 1`));
    }
  }

  await offline(false);
  for (const id of ['spin', 'flood']) {
    const p = pages.find((x) => x.cs.id === id);
    if (!p) continue;
    for (const [how, url] of urlsOf(p.file)) {
      await go(url);
      const running = await until(`['running', 'done'].includes(window.__nahj?.status) && window.__nahj.stdout.length > 0`);
      await sleep(id === 'spin' ? 700 : 100);
      const t0 = Date.now();
      await ev(`document.getElementById('halt').click()`);
      const r = await ev(`({ status: window.__nahj.status, code: window.__nahj.codes[0], out: window.__nahj.stdout.slice(0, 30), say: document.getElementById('status').textContent, again: !document.getElementById('again').disabled, halt: document.getElementById('halt').hidden })`);
      const ms = Date.now() - t0;
      const why = id === 'spin' ? r.code === 'stopped' : ['stopped', 'truncated'].includes(r.code); // الطوفان ممكن يوصل سقف الناتج قبل الكبسة
      check(`${id} (${how}): endless loop stops${id === 'spin' ? ' with «وقّف البرنامج»' : ' (button or output cap)'}, page stays alive`, running && r.status === 'done' && why && r.again && r.halt && r.out.length > 0 && ms < 3000 && !thrown.length, `${ms} ms ${r.code} ${r.say} ${thrown.join(' ')}`);
    }
  }
  {
    const p = pages.find((x) => x.cs.id === 'spin');
    if (p) {
      await go(urlsOf(p.file)[0][1]);
      const ok = await until(`window.__nahj?.status === 'done'`, 16000);
      check('spin (file): the 10 s limit stops it by itself', ok && (await ev(`document.getElementById('status').textContent`)).includes('10') && (await ev(`window.__nahj.stdout`)) === 'قبل الحلقة\n');
    }
  }

  // ───── لعبة: سطح رسم، أسهم ومسافة، وأزرار لمس؛ بلا نت ─────
  {
    const game = readFileSync(here('../../lang0/tests/fixtures/publish/لعبتي.nahj'), 'utf8').replace(/\r\n/g, '\n');
    await editor({ name: 'لعبتي.nahj', src: game });
    const r = await publishUI();
    check('game: published as لعبتي.html', r.ok && r.file === 'لعبتي.html' && !!r.html, r.title + ' | ' + r.body);
    writeFileSync(join(outDir, 'لعبتي.html'), r.html || '');
    // «مقلاع النجوم»: خط المقلاع (من 60,400) هو التصويب، وعدّاد الصواريخ نص بآخر إطار
    const aim = () => ev(`(() => { const k = window.__nahj.last.find((c) => c.op === 'خط' && c.n[0] === 60 && c.n[1] === 400 && c.n[4] === 4); return k ? k.n[2] + ' ' + k.n[3] : null; })()`);
    const rocketsShown = (n) => `window.__nahj.last.some((c) => c.t === 'الصواريخ: ${n}')`;
    const rockets = (n) => ev(rocketsShown(n));
    const pixel = (x, y) => ev(`(() => { const c = document.getElementById('stage'), k = c.width / 640; return [...c.getContext('2d').getImageData(Math.round(${x} * k), Math.round(${y} * k), 1, 1).data].slice(0, 3).join(','); })()`);
    const key = (type, k, code, vk, extra = {}) => c.send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: vk, ...extra });
    const padHold = async (k, ms) => {
      const at = await ev(`(() => { const b = document.querySelector('#pad [data-key="${k}"]').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
      await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: at[0], y: at[1], button: 'left', clickCount: 1 });
      await sleep(ms);
      await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at[0], y: at[1], button: 'left', clickCount: 1 });
      await sleep(250);
    };
    for (const [how, url] of urlsOf('لعبتي.html')) {
      await offline(false);
      await go(url);
      if (how === 'file') { await offline(true); await go(url); }
      const playing = await until(`window.__nahj?.status === 'playing' && window.__nahj.frames > 10`, 15000);
      const [f0, t0] = [await ev(`window.__nahj.frames`), Date.now()];
      await sleep(1000);
      const fps = ((await ev(`window.__nahj.frames`)) - f0) / ((Date.now() - t0) / 1000);
      const top = await pixel(5, 5), sling = await pixel(60, 400), a0 = await aim();
      check(`game (${how}): frames are really drawn (${fps.toFixed(0)} fps): the top panel and the sling are on the canvas`, playing && fps > 12 && top === '21,27,61' && sling === '76,201,240' && !!a0 && (await rockets(10)) && !thrown.length, `top=${top} sling=${sling} aim=${a0} ${thrown.join(' ')}`);
      await key('rawKeyDown', 'ArrowRight', 'ArrowRight', 39); await sleep(500); await key('keyUp', 'ArrowRight', 'ArrowRight', 39); await sleep(250);
      const a1 = await aim();
      check(`game (${how}): holding the right arrow turns the sling`, !!a1 && a1 !== a0 && (await ev(`scrollY`)) === 0, `${a0} -> ${a1}`);
      await padHold('ArrowLeft', 500);
      const a2 = await aim();
      await sleep(300);
      check(`game (${how}): the on-screen left button turns it back and stops on release`, !!a2 && a2 !== a1 && (await aim()) === a2, `${a1} -> ${a2}`);
      await key('keyDown', ' ', 'Space', 32, { text: ' ' }); await sleep(80); await key('keyUp', ' ', 'Space', 32);
      check(`game (${how}): Space launches a rocket (10 → 9)`, !!(await until(rocketsShown(9))));
      if (how === 'file') {
        const top = () => ev(`Math.round(document.getElementById('stage').getBoundingClientRect().top)`);
        const top0 = await top();
        await ev(`document.getElementById('halt').click()`);
        const n = await ev(`window.__nahj.frames`);
        await sleep(300);
        const stopped = await ev(`window.__nahj.status === 'done' && window.__nahj.frames === ${n}`);
        check('game: after stopping, the layout does not move and the game buttons are disabled', (await top()) === top0 && (await ev(`!document.getElementById('halt').hidden && document.getElementById('halt').disabled && [...document.querySelectorAll('#pad button')].every((b) => b.disabled)`)));
        await ev(`document.getElementById('again').click()`);
        const restarted = await until(`window.__nahj.status === 'playing' && window.__nahj.frames > 3 && ${rocketsShown(10)}`);
        await padHold('space', 120);
        check('game: «وقّف» stops, «شغّل من جديد» starts over, and the on-screen «مسافة» launches', stopped && restarted && (await rockets(9)));
      }
    }
    await offline(false);
    for (const [width, height] of [[1280, 800], [375, 740]]) {
      await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: width < 600 });
      await go(urlsOf('لعبتي.html')[0][1]);
      await until(`window.__nahj?.frames > 15`, 15000);
      const fit = await ev(`(() => { const r = (id) => document.getElementById(id).getBoundingClientRect(); return { sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, stage: r('stage').width, pad: r('pad').bottom, h: innerHeight, latin: /[A-Za-z]/.test(document.body.innerText) }; })()`);
      check(`game ${width}px: fits the width, the buttons are on the first screen, no English on screen`, fit.sw <= fit.cw && fit.stage >= 260 && fit.pad <= fit.h && !fit.latin, JSON.stringify(fit));
      if (process.env.SHOTS) { const d = here('../../قرارات/لقطات-النشر/'); mkdirSync(d, { recursive: true }); writeFileSync(join(d, `لعبة-${width}.png`), Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); }
    }
    await c.send('Emulation.clearDeviceMetricsOverride');
  }

  // ───── اللقطات والعرض الضيق ─────
  const SHOTS = process.env.SHOTS ? here('../../قرارات/لقطات-النشر/') : '';
  if (SHOTS) mkdirSync(SHOTS, { recursive: true });
  const shot = async (name) => { if (SHOTS) writeFileSync(join(SHOTS, name + '.png'), Buffer.from((await c.send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); };
  const demo = { name: 'علامات الصف.nahj', answers: ['سلمى'], src: L(
    `${let_} اسم = ${ask} "ما اسمك؟ "`, `${say} "أهلا يا" ${w('kw.and')} اسم`, `${let_} مجموع = 0`, `${w('kw.for')} ع ${w('kw.from')} 1 ${w('kw.to')} 5`,
    `    مجموع = المجموع + ع`, `    ${say} "بعد الخطوة" ${w('kw.and')} ع ${w('kw.and')} "صار المجموع" ${w('kw.and')} مجموع`, `${let_} ب = ${ask} "بدك كمان؟ "`, `${say} "تمام:" ${w('kw.and')} ب`) };
  await editor(demo);
  const demoPage = await publishUI();
  writeFileSync(join(outDir, 'علامات الصف.html'), demoPage.html || '');
  for (const [width, height] of [[1280, 800], [375, 740]]) {
    await c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: width < 600 });
    for (const theme of ['light', 'dark']) {
      await c.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: theme }] });
      if (theme === 'light') {
        await editor(demo);
        // تحت 720px الزر بقائمة «ملف»
        await ev(`(() => { document.getElementById('btn-file').click(); document.getElementById('mi-publish').click(); })()`);
        const ok = await until(`!!document.querySelector('.pub-toast')`, 30000);
        const fit = ok && (await ev(`(() => { const r = document.querySelector('.pub-toast').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`));
        check(`${width}px: publish from the ${width < 720 ? 'file menu' : 'top bar button'}, the toast fits the screen`, ok && fit);
        await sleep(200); await shot(`رسالة-${width}`);
        await ev(`document.querySelector('.pub-toast button')?.click()`);
      }
      await go(urlsOf('علامات الصف.html')[0][1]);
      await until(`window.__nahj?.status === 'asking'`);
      await ev(`(() => { document.getElementById('answer').value = 'سلمى'; document.getElementById('ask').requestSubmit(); })()`);
      await until(`window.__nahj.status === 'asking' && window.__nahj.asked === 2`);
      await sleep(200);
      const fit = await ev(`({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, input: document.getElementById('answer').getBoundingClientRect().width })`);
      check(`page ${width}px ${theme}: no sideways scroll, the answer box is usable`, fit.sw <= fit.cw && fit.input > 150, JSON.stringify(fit));
      await shot(`صفحة-${width}-${theme === 'light' ? 'فاتح' : 'داكن'}`);
    }
    const err = pages.find((x) => x.cs.id === 'runtime');
    if (err) {
      await c.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'light' }] });
      await go(urlsOf(err.file)[0][1]);
      await until(`window.__nahj?.status === 'done'`); await sleep(200);
      await shot(`صفحة-خطأ-${width}`);
    }
  }
  console.log('exported sizes (KB):', pages.slice(0, 5).map((p) => `${p.cs.id}=${(statSync(join(outDir, p.file)).size / 1024).toFixed(0)}`).join(' '));
  c.close();
} catch (e) { console.log('FAIL  ' + (e.stack || e.message)); bad++; }
finally {
  await chrome.close();
  server.close();
  try { rmSync(work, { recursive: true, force: true }); } catch {}
}
console.log(bad ? `${bad} FAILED` : 'ALL PASS');
process.exit(bad ? 1 : 0);
