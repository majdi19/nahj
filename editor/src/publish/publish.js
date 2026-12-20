// «انشر»: برنامج المستخدم → ملف HTML واحد بيشغّله بدون نت. القطعة كلها بهالمجلد، وبتتحمّل بس لما يكبس «انشر» (dist/publish.js).
// بسطح المكتب بينحفظ على سطح المكتب وبينفتح بالمتصفح، وبالمتصفح بينزل. ما في نشر أو رفع لأي مكان.
import { askChoice } from '../dialog.js';
import { loadLang0 } from '../../../web/lang0.js';
import { collectModules, Refusal } from './resolve.js';
import { buildPage } from './page.js';
import { isGameSource } from '../game.js';
import { W } from '../generated-words.js';

export const TOAST = 'أرسل الملف لمن تشاء، فهو يعمل بلا إنترنت';

// خط الصفحة: IBM Plex Sans Arabic جوّا الملف نفسه (data URI) مع نص رخصته OFL بتعليق، لأنه الخط عم ينوزّع معها
const RANGES = {
  arabic: 'U+0600-06FF, U+0750-077F, U+0870-088E, U+0890-0891, U+0897-08E1, U+08E3-08FF, U+200C-200E, U+2010-2011, U+204F, U+2E41, U+FB50-FDFF, U+FE70-FE74, U+FE76-FEFC',
  latin: 'U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+2000-206F, U+20AC, U+2122, U+2212, U+FEFF',
};
async function fontCss() {
  const asset = async (file) => { const r = await fetch('./fonts/' + file); if (!r.ok) throw new Error(`ملف الخط «${file}» غير موجود`); return r; };
  const faces = await Promise.all(Object.keys(RANGES).flatMap((set) => [400, 600].map(async (w) => {
    const data = base64(new Uint8Array(await (await asset(`plex-${set}-${w}.woff2`)).arrayBuffer()));
    return `@font-face { font-family: "IBM Plex Sans Arabic"; font-weight: ${w}; font-display: swap; src: url(data:font/woff2;base64,${data}) format("woff2"); unicode-range: ${RANGES[set]}; }
`;
  })));
  const licence = (await (await asset('ibm-plex-sans-arabic-OFL.txt')).text()).replace(/\*\//g, '* /').replace(/<\//g, '< /');
  // خط ثابت العرض لناتج البرنامج (أعمدة النجوم والمسافات بتضل مصطفّة): قطعة صغيرة بس للاتيني والأرقام والرموز
  const mono = base64(new Uint8Array(await (await asset('noon-mono-400.woff2')).arrayBuffer()));
  faces.push(`@font-face { font-family: "Noon Mono"; font-weight: 400; font-display: swap; src: url(data:font/woff2;base64,${mono}) format("woff2"); }
`);
  const monoNotice = (await (await asset('noon-mono-OFL.txt')).text()).split('=====')[0].replace(/\*\//g, '* /').replace(/<\//g, '< /');
  return `/* ${monoNotice}*/
/* IBM Plex Sans Arabic
${licence}*/
${faces.join('')}`;
}

let kit = null;
const get = async (file) => { const r = await fetch('./publish/' + file); if (!r.ok) throw new Error(`ملف التصدير «${file}» غير موجود`); return r; };
// حمولة الواسم: gzip لـlang0 مكتوبة بـ94 حرفًا من ASCII المطبوع (بلا «<»): كل 9 بايت = 11 حرفًا (1.22 بدل 1.33 بالـbase64).
// فك الترميز بالصفحة نفسها (player.js: unpack94)، فأي تعديل هون لازم يتعدّل هناك بنفس الجدول والأبجدية.
const A94 = Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)).filter((c) => c !== '<').join('');
const W94 = [0, ...Array.from({ length: 9 }, (_, r) => { let k = 1; while (94n ** BigInt(k) < 256n ** BigInt(r + 1)) k++; return k; })];
function pack94(bytes) {
  const out = [];
  for (let i = 0; i < bytes.length; i += 9) {
    const r = Math.min(9, bytes.length - i);
    let v = 0n, s = '';
    for (let j = 0; j < r; j++) v = (v << 8n) | BigInt(bytes[i + j]);
    for (let j = 0; j < W94[r]; j++) { s = A94[Number(v % 94n)] + s; v /= 94n; }
    out.push(s);
  }
  return out.join('');
}
async function packGzip(bytes) {
  const packed = new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new CompressionStream('gzip'))).arrayBuffer());
  return { n: packed.length, text: pack94(packed) };
}
function base64(bytes) {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
function loadKit() {
  kit ||= (async () => {
    const [bytes, player, worker, css, fonts] = await Promise.all([
      get('lang0-publish.wasm').then((r) => r.arrayBuffer()),
      ...['player.js', 'player-worker.js', 'player.css'].map((f) => get(f).then((r) => r.text())),
      fontCss(),
    ]);
    return { engine: await loadLang0(bytes.slice(0)), wasm: await packGzip(bytes), player, worker, css: fonts + css };
  })().catch((e) => { kit = null; throw e; });
  return kit;
}

const baseName = (n) => n.replace(/\.[^.\\/]*$/, '') || 'برنامج';

/** بصمة المشروع (ملفه، أو لسانه إذا لسا ما انحفظ): بها بنعرف صفحتنا القديمة على سطح المكتب فنستبدلها. المسار ما بينكتب بالصفحة. */
async function projectKey(ctx) {
  const id = ctx.path ? 'file:' + ctx.path.toLowerCase() : 'tab:' + (ctx.id || '') + ':' + ctx.name;
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(id)));
  return [...hash.slice(0, 8)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** ctx: { name, text, path, id, tabs, desktop, invoke }. يرجّع { html, title, project, modules } أو يرمي Refusal (رسالتها للمستخدم). */
export async function makePage(ctx) {
  const { engine, wasm, player, worker, css } = await loadKit();
  const src = ctx.text.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
  if (!src.trim()) throw new Refusal('الملف فارغ: اكتب برنامجك أولًا.');
  let read = null, exeDir = '';
  if (ctx.desktop) {
    read = async (path) => { try { return await ctx.invoke('read_module_file', { path }); } catch { return null; } };
    try { exeDir = (await ctx.invoke('engine_info')).path.replace(/[\\/][^\\/]*$/, ''); } catch { /* بلا مفسّر جنب المحرر: بلا حزمه */ }
  }
  const modules = await collectModules({
    src, name: ctx.name, path: ctx.path, tabs: ctx.tabs, read, exeDir,
    engine: { check: (s) => engine.check(s), usedModules: (s) => engine.usedModules(s), run: (s) => engine.run(s) },
  });
  const title = baseName(ctx.name);
  const project = await projectKey(ctx);
  const data = { name: ctx.name, src, modules };
  // برنامج لعبة (نفس كشف المحرر): الصفحة بتشغّله على سطح رسم. السطرين اللي بيتنفذوا كل إطار هم نفسهم تبعون game.js
  if (isGameSource(src)) data.game = { before: 'لعبة = تقدّم لعبة ' + W('kw.with') + ' "', after: '"\nاعرض لعبة' };
  const html = buildPage({ title, project, data, css, player, worker, wasm });
  return { html, title, project, modules, file: title + '.html' };
}

/** سطح المكتب: ملف على سطح مكتب المستخدم وبينفتح بمتصفحه. المتصفح: تنزيل. يرجّع سطر «وين صار الملف». */
export async function deliver(ctx, { html, title, project }) {
  const iso = (s) => '⁨' + s + '⁩';
  if (ctx.desktop) {
    const r = await ctx.invoke('publish_to_desktop', { stem: title, project, html });
    return `ملف «${iso(r.name.replace(/\.html$/, ''))}» على سطح المكتب${r.opened ? '، وقد فُتح في المتصفح' : ''}.`;
  }
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([html], { type: 'text/html;charset=utf-8' })), download: title + '.html' });
  document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 4000);
  return `ملف «${iso(title)}» في مجلد التنزيلات.`;
}

let toastTimer = 0;
function toast(title, note) {
  document.querySelector('.pub-toast')?.remove();
  clearTimeout(toastTimer);
  const box = Object.assign(document.createElement('div'), { className: 'pub-toast' });
  box.setAttribute('role', 'status'); box.dir = 'rtl';
  const close = Object.assign(document.createElement('button'), { type: 'button', textContent: '×', title: 'أغلق' });
  close.setAttribute('aria-label', 'أغلق');
  close.onclick = () => box.remove();
  box.append(Object.assign(document.createElement('strong'), { textContent: title }), Object.assign(document.createElement('span'), { textContent: note }), close);
  document.body.append(box);
  toastTimer = setTimeout(() => box.remove(), 12000);
}

let busy = null;
/** الأمر «publish»: بلا أسئلة. يرجّع وعدًا بـtrue لما يصير الملف جاهز، وfalse إذا انرفض (والسبب بحوار). */
export function openPublish(ctx) {
  busy ||= (async () => {
    try {
      const where = await deliver(ctx, await makePage(ctx));
      toast(TOAST, where);
      return true;
    } catch (e) {
      await askChoice({ title: 'تعذّر تصدير البرنامج', body: e instanceof Refusal ? e.message : 'حدث خطأ: ' + (e?.message || e), choices: [{ id: 'ok', label: 'حسنًا', primary: true }] });
      return false;
    }
  })().finally(() => { busy = null; });
  return busy;
}
