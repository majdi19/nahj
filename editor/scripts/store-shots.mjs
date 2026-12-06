// لقطات المتجر الثمانية بـ1366×768 (حكم المخرج: إطلاق/متجر/حكم-المخرج-لقطات-3-ديسمبر.md). بتشغّلها editor/store-shots.ps1.
//   node store-shots.mjs web <out>      1-4 و6-8: نسخة الويب (editor/dist) بكروم headless
//   node store-shots.mjs desktop <out>  5 «تحقّق»: تطبيق سطح المكتب الشغّال على سطح مكتب مخفي (المنفذ وسيط تالت)
// الصفحة 1093×614 بمقياس 1.25 (صورة 1366×768) وخط 20: الكود حوالي 140% واللوحة 125%. ما في رمز قسمة بالبرامج المعروضة.
// كل لقطة إلها شرط: إذا الحالة المطلوبة ما صارت بيطلع FAIL والسكربت بيرجع 1.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { launchChrome, connect, startServer } from './cdp.mjs';

const [mode, shots] = process.argv.slice(2);
if (!['web', 'desktop'].includes(mode) || !shots) { console.log('usage: store-shots.mjs web|desktop <out>'); process.exit(2); }
mkdirSync(shots, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const DESKTOP_CDP = Number(process.argv[4]); // منفذ حر بيقراه store-shots.ps1 من DevToolsActivePort
let bad = 0;
const example = (p) => readFileSync(fileURLToPath(new URL('../../أمثلة/' + p, import.meta.url)), 'utf8').replace(/\r\n/g, '\n');
const GAME = example('مشاريع/لعبتي/لعبتي.nahj');
const TRANSFER = example('عرض/جولة/جولة.nahj');
const PROVE = `-- مجموع الأعداد من 1 إلى ن، ومُثبت لكل ن
عرّف مجموع ن
    يشترط ن لا تقل عن 0
    يضمن 2 * النتيجة يساوي ن * (ن + 1)
    ليكن م = 0
    لكل ي من 1 إلى ن
        ثابت الحلقة 2 * م يساوي (ي - 1) * ي
        م = م + ي
    أرجع م
`;
const GRADES = `-- علاماتي هالفصل
ليكن علامات = قائمة 70 و 85 و 90 و 55
ليكن مجموع = 0
ليكن أعلى = 0
لكل علامة في علامات
    مجموع = المجموع + علامة
    إذا علامة أكبر من أعلى
        أعلى = علامة
    إذا علامة لا يقل عن 60
        اطبع "{علامة}: ناجح"
    وإلا
        اطبع "{علامة}: راسب"
اطبع "المجموع" و المجموع
اطبع "أعلى علامة" و أعلى
`;
const TYPO = `-- علامة الامتحان بعد البونص
ليكن اسم = "سلمى"
ليكن علامة = 83
ليكن بونص = 5
علامة = العلامة + بونص
اطبع "أهلا" و اسم
إذا علامة لا يقل عن 50
    اطبع "ناجحة"
وإلا
    اطبع "حاولي مرة ثانية"
اطبع العلامه
`;

const server = mode === 'web' ? await startServer() : null;
const chrome = mode === 'web' ? await launchChrome('about:blank', 0, '1366,768') : null;
try {
  const c = await connect(chrome ? chrome.port : DESKTOP_CDP), ev = c.evaluate;
  await c.send('Page.enable');
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1093, height: 614, deviceScaleFactor: 1.25, mobile: false });
  const waitFor = async (expr, ms = 15000) => { for (let t = 0; t < ms; t += 100) { if (await ev(expr).catch(() => false)) return true; await sleep(100); } return false; };
  const ready = () => waitFor(`!!window.__app && !!window.__lang && !!window.__editor`, 40000);
  /** بلا أشرطة تمرير رمادية بالصورة */
  const noBars = () => ev(`(() => { if (document.getElementById('shot-css')) return; const s = document.createElement('style'); s.id = 'shot-css'; s.textContent = '*{scrollbar-width:none!important} *::-webkit-scrollbar{display:none!important}'; document.head.append(s); })()`);
  /** آخر سطر ظاهر بالمحرر كامل: بنقصّر منطقة التمرير لآخر سطر ما بينقص */
  const wholeLines = () => ev(`(() => { const sc = window.__editor.scrollDOM; sc.style.maxHeight = ''; const box = sc.getBoundingClientRect(); let end = 0;
    const r = document.createRange();
    for (const line of sc.querySelectorAll('.cm-line')) { r.selectNodeContents(line); const rows = [...r.getClientRects()]; for (const q of (rows.length ? rows : [line.getBoundingClientRect()])) { const bottom = q.bottom + 4; if (bottom <= box.bottom && bottom > end) end = bottom; } }
    if (end) { sc.style.flex = 'none'; sc.style.maxHeight = sc.style.height = (end - box.top) + 'px'; } })()`);
  const shot = async (name, state, before) => {
    const ok = await waitFor(state);
    await noBars(); await sleep(900);
    if (before) { await before(); await sleep(400); }
    const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, 'base64'));
    console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`); if (!ok) bad++;
  };
  const run = (id) => ev(`window.__app.registry.commands.run(${JSON.stringify(id)})`);
  const light = async () => { await ev(`window.__app.settings.set({ theme: 'light', fs: 20 })`); await sleep(300); };
  /** برنامج بتبويب واحد باسمه، بلا نقطة «ما انحفظ» */
  const load = async (text, name) => { await ev(`window.__app.loadText(${JSON.stringify(text)}, ${JSON.stringify(name + '.nahj')}, null)`); await sleep(600); };
  const calm = async () => { await ev(`window.__app.cons.stop?.()`); await sleep(500); };
  const setCode = (t) => ev(`(() => { const v = window.__editor; v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: ${JSON.stringify(t)} } }); })()`);
  const press = () => ev(`document.getElementById('run').click()`);
  const out = (text) => `document.getElementById('out').innerText.includes(${JSON.stringify(text)})`;
  const answer = async (text) => {
    if (!await waitFor(`!!document.querySelector('.ask-in')`)) return;
    await ev(`document.querySelector('.ask-in').focus()`);
    await c.send('Input.insertText', { text });
    for (const type of ['keyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: type === 'keyDown' ? '\r' : undefined });
    await sleep(900);
  };

  if (mode === 'desktop') {
    await ready(); await sleep(1000); await calm(); await light();
    await load(PROVE, 'مجموع'); await sleep(500);
    await ev(`document.getElementById('mi-verify').click()`);
    await shot('5-تحقق', `!!document.querySelector('.sv-badge.proved')`);
  } else {
    const go = async () => {
      const nav = c.send('Page.navigate', { url: `http://127.0.0.1:${server.port}/` }).catch(() => {});
      await Promise.race([nav, sleep(3000)]);
      await ready(); await sleep(700);
    };
    const fresh = async () => { await go(); await ev(`localStorage.clear(); sessionStorage.clear()`); await go(); await light(); };

    // 1: اللعبة بملف عادي
    await fresh(); await calm();
    await ev(`window.__app.settings.set({ split: 52 })`);
    await load(GAME, 'مقلاع النجوم');
    await ev(`(() => { const s = document.createElement('style'); s.textContent = '#editor .cm-content{white-space:pre-wrap!important;overflow-wrap:anywhere;flex-shrink:1!important;min-width:0!important;width:0} #editor .cm-line{white-space:pre-wrap!important} #stage-fps{visibility:hidden}'; document.head.append(s); window.__editor.requestMeasure(); })()`);
    await press(); await sleep(2500);
    await shot('1-اللعبة', `window.__app.game.active && document.getElementById('stage-err').hidden`, wholeLines);
    await ev(`window.__app.game.stop()`); await ev(`window.__app.settings.reset()`);

    // 2: البرنامج الترحيبي، «أهلا» والجوابين
    await fresh();
    if (!await ev(`!!document.querySelector('.ask-in')`)) await press();
    await answer('سلمى'); await answer('20'); await sleep(1200);
    await shot('2-تشغيل', out('أنت بالغ'), wholeLines);

    // 3: درس؛ بلا تكبير 125%: بارتفاع 614 بطاقة الدرس بتقص المثال، فهاي اللقطة بمقياس 1
    const scale = (width, height, deviceScaleFactor) => c.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor, mobile: false });
    await scale(1366, 768, 1);
    await fresh();
    await ev(`localStorage.setItem('nahj.lessons', JSON.stringify({ done: [1, 2, 3], texts: {}, fails: {} }))`); await go(); await light(); await calm();
    await run('learn');
    await waitFor(`!document.getElementById('learn').hidden`);
    await ev(`document.querySelector('.lr-continue').click()`); await waitFor(`window.__app.lessons.current === 4`); await sleep(500);
    await setCode('ليكن علامة = اسأل "ما علامتك؟ "\nإذا علامة لا يقل عن 50\n    اطبع "ناجح"\nوإلا\n    اطبع "حاول مرة ثانية"\n');
    await press(); await answer('85'); await sleep(2500);
    await shot('3-درس', `JSON.parse(localStorage.getItem('nahj.lessons')).done.includes(4)`, async () => { await ev(`(() => { window.__app.tabs.active.dirty = false; window.__app.tabs.render(); })()`); await wholeLines();
      // سطر عنوان التشغيل اللي بينقص تحت البطاقة: بينخفى كله بدل ما يظهر نصه
      await ev(`(() => { const out = document.getElementById('out'); let box = out; while (box && !/auto|scroll/.test(getComputedStyle(box).overflowY)) box = box.parentElement; const top = (box || out).getBoundingClientRect().top;
        for (const e of out.querySelectorAll('*')) { const r = e.getBoundingClientRect(); if (r.height && r.top < top - 1 && r.bottom > top && !e.children.length) e.style.visibility = 'hidden'; } })()`); });

    await scale(1093, 614, 1.25);

    // 4: القيم جنب الكود
    await fresh(); await calm();
    await load(TRANSFER, 'حوالة'); await ev(`window.__app.settings.set({ liveValues: true })`); await press();
    await shot('4-قيم-حية', `document.querySelectorAll('.cm-line.cm-live').length >= 4 && ${out('سامي 70')}`, wholeLines);

    // 6: بايثون، من أول سطر من البرنامج نفسه (بلا import ولا تجهيز الترميز)
    await fresh(); await calm();
    await load(GRADES, 'علاماتي'); await press(); await sleep(900); await run('topy');
    const fromProgram = () => ev(`(() => { const box = document.querySelector('#py-code');
      box.querySelector('.cm-content').style.paddingBottom = '600px';
      const line = [...box.querySelectorAll('.cm-line')].find((l) => l.textContent.startsWith('alamat'));
      for (let e = line.parentElement; e && e !== document.body; e = e.parentElement) {
        if (e.scrollHeight > e.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(e).overflowY)) { e.scrollTop += line.getBoundingClientRect().top - e.getBoundingClientRect().top - 8; if (e.scrollTop > 0) break; }
      }
      return line.getBoundingClientRect().top - box.getBoundingClientRect().top; })()`);
    await shot('6-بايثون', `!document.getElementById('py').hidden && document.getElementById('py-code').textContent.includes('alamat')`, async () => { await wholeLines(); const top = await fromProgram(); if (!(top >= 0 && top < 40)) { console.log('FAIL  6-بايثون: ما تمرّرت (' + top + ')'); bad++; } });

    // 7: خطأ إملائي باسم متغيّر
    await fresh(); await calm();
    await load(TYPO, 'علامتي'); await press();
    await shot('7-خطأ', out('العلامه'), wholeLines);

    // 8: داكن
    await fresh(); await calm();
    await ev(`window.__app.settings.set({ theme: 'dark' })`);
    await load(GRADES, 'علاماتي'); await press();
    await shot('8-داكن', out('أعلى علامة 90'), wholeLines);
  }
} catch (e) { console.log('FAIL  ' + (e.stack || e)); bad++; }
finally { if (chrome) await chrome.close(); server?.kill(); }
process.exit(bad ? 1 : 0);
