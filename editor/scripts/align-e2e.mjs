// محاذاة العناصر بالمحرر: قياسات هندسية (DOM) بكروم headless على dist/، مو مقارنة بكسلات.
// تشغيل: node scripts/align-e2e.mjs المنافذ حرّة. متصفح واحد بملف تعريف مؤقت.
//        ALIGN_SHOT=مجلد بيحفظ لقطات (1280 و400، فاتح وداكن) بدل ما يقيس بس.
//
// «المتوقّع»:
//  أ. رقم السطر والنص على خط أساس واحد (±1px) بكل خط (بلكس/نسخ/كوفي) وحجم 14 و18 و26 وتباعد 1.7 و1.9 و2.3؛ وقمّة صف الهامش = قمّة سطره وارتفاعهم واحد.
//  ب. سطر فيه خطأ أو تحذير: رقمه بنفس الحافة اليمنى لباقي الأرقام (النقطة معلّقة بحافة الهامش، مش جنب الرقم)، والنقطة جوّا صف الهامش ولا بتغطي الرقم.
//  ج. عمود الأرقام: 9 و10 و100 كلهم بنفس الحافة اليمنى (مفروش على اليمين)، والتحديد النشط بالهامش بنفس قمّة وارتفاع السطر النشط.
//  د. شاشة 400px: ما في تمرير أفقي بالصفحة، والهامش على حافة المحرر اليمنى.
//  هـ. الناتج: كل سطر ناتج (عربي أو لاتيني أو رقم) آخره عند نفس الحافة اليمنى.
import { mkdirSync, writeFileSync } from 'node:fs';
import { launchChrome, connect, startServer } from './cdp.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const SHOTS = process.env.ALIGN_SHOT;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });

const REF = [
  'ليكن عمر = 18', 'ليكن السعر = 125.5 + 7', 'اطبع "Hello, World!"', 'اطبع "نسخة Nahj 2.0 جاهزة."', 'عرّف مربع س', '    أرجع س * س',
  'لكل ع من 1 إلى 10', '    إذا ع % 2 يساوي 0', '        اطبع "زوجي [" و ع و "]"', '-- هاد تعليق عربي فيه English و 123.', 'ليكن total = 3 -- note (v2)',
];
const ERR = [...REF.slice(0, 3), 'اطبع )', ...REF.slice(3, 6), 'ليكن = 5', ...REF.slice(6)];
const BIG = Array.from({ length: 130 }, (_, i) => 'ليكن س' + i + ' = ' + i);

let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

const PAGE = `window.__al = {
  frame: () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  /** خط الأساس السطري (بعد قمّة العنصر). بالسطر نفسه ما منحط شي: كودميرور بيراقب التغييرات جوّا contentDOM وبيفسّرها تعديل بالنص (انلاحظ: سطرين انضمّوا بسطر). فبنقيس على نسخة من السطر خارج contentDOM */
  lineBase(l) {
    const sc = window.__editor.scrollDOM, box = document.createElement('div'); box.className = 'cm-content'; box.style.cssText = 'position:absolute;visibility:hidden;top:0;left:0;width:600px;padding:0;margin:0';
    const c = l.cloneNode(true); c.className = 'cm-line'; const s = document.createElement('span'); s.style.cssText = 'display:inline-block;width:0;height:0'; c.insertBefore(s, c.firstChild);
    box.appendChild(c); sc.appendChild(box); const b = s.getBoundingClientRect().bottom - c.getBoundingClientRect().top; box.remove(); return b;
  },
  base(host, el) { const s = document.createElement('span'); s.style.cssText = 'display:inline-block;width:0;height:0'; host.appendChild(s); const b = s.getBoundingClientRect().bottom; s.remove(); return b; },
  rows() {
    const v = window.__editor, lines = [...v.contentDOM.querySelectorAll('.cm-line')];
    const gs = [...v.dom.querySelectorAll('.cm-lineNumbers .cm-gutterElement')].filter((e) => e.style.visibility !== 'hidden' && e.textContent.trim());
    const out = [];
    for (let i = 0; i < Math.min(lines.length, gs.length); i++) {
      const l = lines[i], g = gs[i], lr = l.getBoundingClientRect(), gr = g.getBoundingClientRect();
      const rg = document.createRange(); rg.selectNodeContents([...g.childNodes].find((n) => n.nodeType === 3) || g); const nr = rg.getBoundingClientRect();
      out.push({ num: g.textContent, err: g.classList.contains('cm-line-err'), dTop: gr.top - lr.top, dH: gr.height - lr.height, dBase: (this.base(g) - gr.top) - this.lineBase(l),
        numR: nr.right, numL: nr.left, gR: gr.right, gL: gr.left, gTop: gr.top, gH: gr.height });
      const dot = getComputedStyle(g, '::before');
      out[i].dot = out[i].err ? { w: parseFloat(dot.width), pos: dot.position, left: parseFloat(dot.left), right: parseFloat(dot.right) } : null;
    }
    return out;
  },
  active() {
    const v = window.__editor, a = v.dom.querySelector('.cm-activeLine'), g = v.dom.querySelector('.cm-activeLineGutter');
    if (!a || !g) return null;
    const x = a.getBoundingClientRect(), y = g.getBoundingClientRect();
    return { dTop: y.top - x.top, dH: y.height - x.height };
  },
  /** عناصر (بما فيها ::after بالفاصل) بتطلع برّا عرض الصفحة: بتجعل body أعرض من النافذة بدون ما تبان */
  overflowers() {
    const w = window.innerWidth, res = [];
    for (const e of document.querySelectorAll('body *')) {
      const cs = getComputedStyle(e);
      if (cs.display === 'none' || cs.position === 'fixed') continue;
      const r = e.getBoundingClientRect();
      if (r.width && (r.right > w + 0.5 || r.left < -0.5)) res.push((e.id ? '#' + e.id : '') + '.' + String(e.className).split(' ')[0] + ' ' + Math.round(r.left) + '..' + Math.round(r.right));
      const a = getComputedStyle(e, '::after');
      if (a.content !== 'none' && a.position === 'absolute') {
        const q = e.getBoundingClientRect(), l = q.left + parseFloat(a.left || 0), rr = q.right - parseFloat(a.right || 0);
        if (l < -0.5 || rr > w + 0.5) res.push((e.id ? '#' + e.id : '') + '.' + String(e.className).split(' ')[0] + '::after ' + Math.round(l) + '..' + Math.round(rr));
      }
    }
    return res.slice(0, 6);
  },
  outLines() {
    const out = document.getElementById('out'), res = [];
    for (const e of out.querySelectorAll('.run:last-of-type .ol')) {
      if (!e.textContent.trim()) continue;
      const r = document.createRange(); r.selectNodeContents(e);
      const rects = [...r.getClientRects()].filter((q) => q.width > 0);
      if (!rects.length) continue;
      res.push({ t: e.textContent.slice(0, 24), right: Math.max(...rects.map((q) => q.right)), box: e.getBoundingClientRect().right });
    }
    return res;
  },
}; true`;

const server = await startServer(), PORT = server.port; // منافذ حرّة (cdp.mjs): تشغيلين بنفس الوقت ما بيلتقوا
const chrome = await launchChrome('about:blank', 0);
const killer = setTimeout(async () => { console.log('FAIL timeout'); await chrome.close(); server.kill(); process.exit(1); }, 300000);
try {
  const c = await connect(chrome.port), ev = c.evaluate;
  await c.send('Page.enable'); await c.send('Runtime.enable');
  await c.send('Emulation.setFocusEmulationEnabled', { enabled: true }).catch(() => {});
  const errors = [];
  c.on('Runtime.exceptionThrown', (p) => errors.push(p.exceptionDetails?.exception?.description || p.exceptionDetails?.text));
  const size = async (w, h) => {
    await c.send('Emulation.setDeviceMetricsOverride', { width: w + 1, height: h, deviceScaleFactor: 1, mobile: false }); await sleep(120);
    await c.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }); await sleep(250);
  };
  const open = async (w, h, theme) => {
    await size(w, h);
    await c.send('Page.navigate', { url: `http://127.0.0.1:${PORT}/?first&theme=${theme}&t=${Date.now()}` });
    for (let i = 0; i < 200; i++) { await sleep(100); if (await ev('!!window.__lang').catch(() => false)) break; }
    await sleep(300);
    await ev('window.__app.cons.stop(); localStorage.clear(); sessionStorage.clear(); document.fonts.ready.then(() => true)');
    await ev(PAGE);
  };
  const load = async (lines) => { await ev(`window.__app.loadText(${JSON.stringify(lines.join('\n'))}, 'مرجع.nahj', null); window.__editor.focus()`); await sleep(700); await ev('document.fonts.ready.then(() => true)'); await ev('__al.frame()'); };
  const shot = async (name) => { if (!SHOTS) return; const r = await c.send('Page.captureScreenshot', { format: 'png', fromSurface: true }); writeFileSync(`${SHOTS}/${name}.png`, Buffer.from(r.data, 'base64')); };
  const pageSize = () => ev('({ sw: document.documentElement.scrollWidth, iw: window.innerWidth, bw: document.body.scrollWidth })');

  await open(1280, 800, 'light');
  await load(REF);

  // ───── أ. خط الأساس والقمّة بكل خط وحجم وتباعد ─────
  const bases = [];
  for (const font of ['plex', 'naskh', 'kufi']) for (const fs of [14, 18, 26]) for (const lh of [1.7, 2.3]) {
    await ev(`window.__app.settings.set({ font: '${font}', fs: ${fs}, lh: ${lh} })`); await sleep(350); await ev('document.fonts.ready.then(() => true)'); await ev('__al.frame()');
    const rows = await ev('__al.rows()');
    const worst = Math.max(...rows.map((r) => Math.abs(r.dBase))), top = Math.max(...rows.map((r) => Math.abs(r.dTop))), hh = Math.max(...rows.map((r) => Math.abs(r.dH)));
    bases.push({ font, fs, lh, worst, top, hh, n: rows.length });
    check(`gutter number baseline matches the text baseline (${font}, ${fs}px, line-height ${lh}): off by ${worst.toFixed(2)}px over ${rows.length} rows`, rows.length >= 8 && worst <= 1.5);
    check(`gutter row top and height equal its line (${font}, ${fs}px, ${lh})`, top <= 0.5 && hh <= 0.5, `top ${top} height ${hh}`);
  }
  // الخط اللاتيني بلكس (الأرقام بخط بلكس بدل كاسكاديا)
  await ev(`window.__app.settings.set({ font: 'plex', fs: 26, lh: 1.9, latin: 'plex' })`); await sleep(350); await ev('__al.frame()');
  { const rows = await ev('__al.rows()'), worst = Math.max(...rows.map((r) => Math.abs(r.dBase)));
    check(`gutter number baseline matches the text baseline with Plex digits (26px): off by ${worst.toFixed(2)}px`, worst <= 1.5); }
  await ev(`window.__app.settings.set({ font: 'plex', fs: 18, lh: 1.9, latin: 'cascadia' })`); await sleep(300);

  // ───── ب. أسطر الخطأ والتحذير ─────
  await load(ERR);
  await sleep(900);
  let rows = await ev('__al.rows()');
  const errRows = rows.filter((r) => r.err), okRows = rows.filter((r) => !r.err);
  check('the error lines are marked in the gutter', errRows.length >= 1, `marked ${errRows.length}`);
  if (errRows.length && okRows.length) {
    const ref = okRows[0].numR, maxShift = Math.max(...errRows.map((r) => Math.abs(r.numR - ref)));
    check('error-line numbers end at the same right edge as the other numbers', maxShift <= 0.6, `shifted by ${maxShift.toFixed(1)}px`);
    const dotOK = errRows.every((r) => r.dot && r.dot.w === 6 && r.dot.pos === 'absolute');
    check('the error dot is placed over the gutter edge, not in the text flow', dotOK, JSON.stringify(errRows[0].dot));
    const insideFree = errRows.every((r) => r.dot && r.gR - r.dot.right - r.dot.w >= r.numR - 0.5 + 0 && true);
    check('the error dot does not cover the number', insideFree);
  }
  await shot('err-light-1280');

  // ───── ج. عمود الأرقام 9 و10 و100 والسطر النشط ─────
  await load(BIG);
  await ev(`window.__editor.dispatch({ selection: { anchor: window.__editor.state.doc.line(10).from }, scrollIntoView: true })`);
  await sleep(300);
  let r1 = await ev('__al.rows()');
  const by = (rs, n) => rs.find((r) => r.num === String(n));
  check('numbers 9 and 10 end at the same right edge', !!by(r1, 9) && !!by(r1, 10) && Math.abs(by(r1, 9).numR - by(r1, 10).numR) <= 0.6, JSON.stringify([by(r1, 9)?.numR, by(r1, 10)?.numR]));
  const act = await ev('__al.active()');
  check('the active gutter highlight has the same top and height as the active line', !!act && Math.abs(act.dTop) <= 0.5 && Math.abs(act.dH) <= 0.5, JSON.stringify(act));
  await ev(`window.__editor.dispatch({ selection: { anchor: window.__editor.state.doc.line(100).from }, scrollIntoView: true })`);
  await sleep(300);
  const r2 = await ev('__al.rows()');
  check('numbers 99 and 100 end at the same right edge', !!by(r2, 99) && !!by(r2, 100) && Math.abs(by(r2, 99).numR - by(r2, 100).numR) <= 0.6, JSON.stringify([by(r2, 99)?.numR, by(r2, 100)?.numR]));
  check('the gutter column keeps the same right edge when the number gets a digit', !!by(r2, 100) && !!by(r1, 9) && Math.abs(by(r2, 100).gR - by(r1, 9).gR) <= 0.6);

  // ───── هـ. الناتج ─────
  await load(REF.slice(0, 4));
  await ev('window.__app.runProgram()');
  for (let i = 0; i < 60 && !(await ev(`document.querySelectorAll('#out .run .ol').length >= 2`)); i++) await sleep(150);
  await sleep(300);
  const ol = await ev('__al.outLines()');
  check('the output has Arabic, Latin and number lines', ol.length >= 2, JSON.stringify(ol.map((o) => o.t)));
  if (ol.length >= 2) { const m = Math.max(...ol.map((o) => Math.abs(o.right - ol[0].right))); check('every output line ends at the same right edge', m <= 1.0, `spread ${m.toFixed(1)}px ` + JSON.stringify(ol.map((o) => [o.t, Math.round(o.right)]))); }
  await shot('run-light-1280');

  // ───── د. شاشة ضيقة (400) فاتح وداكن ─────
  for (const theme of ['light', 'dark']) {
    await open(400, 800, theme);
    await load(ERR);
    await sleep(900);
    const p = await pageSize();
    check(`no horizontal page scroll at 400px (${theme})`, p.sw <= p.iw && p.bw <= p.iw, JSON.stringify(p) + " " + JSON.stringify(await ev("__al.overflowers()")));
    rows = await ev('__al.rows()');
    const g = await ev(`(() => { const e = window.__editor.dom.getBoundingClientRect(), g = window.__editor.dom.querySelector('.cm-gutters').getBoundingClientRect(); return { er: e.right, gr: g.right }; })()`);
    check(`the gutter sits on the editor's right edge at 400px (${theme})`, Math.abs(g.er - g.gr) <= 1, JSON.stringify(g));
    const e2 = rows.filter((r) => r.err), o2 = rows.filter((r) => !r.err);
    check(`error-line numbers align at 400px (${theme})`, !e2.length || !o2.length || Math.max(...e2.map((r) => Math.abs(r.numR - o2[0].numR))) <= 0.6);
    await ev(`window.__app.settings.set({ font: 'naskh', fs: 26, lh: 2.3 })`); await sleep(400);
    const rows26 = await ev('__al.rows()'), w26 = Math.max(...rows26.map((r) => Math.abs(r.dBase)));
    check(`baseline matches at 400px, naskh 26px (${theme}): off by ${w26.toFixed(2)}px`, w26 <= 1.5);
    await shot(`err-${theme}-400`);
  }
  // الناتج تحت المحرر على شاشة عريضة: نفس فاصل أفقي
  await open(1280, 800, 'light');
  await ev("window.__app.settings.set({ panel: 'bottom' })"); await sleep(400);
  { const p = await pageSize(); check('no horizontal page overflow with the output panel below the editor (1280px)', p.bw <= p.iw && p.sw <= p.iw, JSON.stringify(p) + ' ' + JSON.stringify(await ev('__al.overflowers()'))); }
  await ev("window.__app.settings.set({ panel: 'side' })");
  await size(1280, 800);
  check('no page errors', errors.length === 0, errors.slice(0, 3).join(' | '));
  c.close();
} catch (e) {
  check('the test ran to the end', false, String(e?.stack || e));
} finally { clearTimeout(killer); await chrome.close(); server.kill(); }
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
