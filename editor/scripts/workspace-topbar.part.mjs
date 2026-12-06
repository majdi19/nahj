// 7. شريط علوي واحد (أول سطر كود عند y<=90 على 1280×800)، كل الوظائف بتنوصل، بلا صناديق أرقام، وأسماء الملفات غير مقلوبة
export async function run(S) {
  const { ev, go, press, check, sleep, shot, size } = S;
  console.log('── 7. الشريط العلوي وأسماء الملفات ──');
  const firstLineY = () => ev(`Math.round(document.querySelector('#editor .cm-line').getBoundingClientRect().top)`);
  const run = (id) => ev(`window.__app.registry.commands.run(${JSON.stringify(id)})`);

  for (const theme of ['light', 'dark']) {
    await size(1280);
    await go(`?first&theme=${theme}`);
    await ev(`localStorage.clear(); sessionStorage.clear()`);
    await go(`?first&theme=${theme}`);
    const y0 = await firstLineY();
    check(`1280×800 ${theme}: first open: the first code line starts at y <= 90`, y0 > 0 && y0 <= 90, `y=${y0}`);
    const bar = await ev(`(() => { const t = document.getElementById('topbar').getBoundingClientRect(), e = document.getElementById('editor').getBoundingClientRect(); return { top: t.top, h: t.height, w: t.width, gap: e.top - t.bottom, tabsInside: !!document.querySelector('#topbar #tabbar'), runInside: !!document.querySelector('#topbar #run') }; })()`);
    check(`${theme}: one top bar (tabs and «شغّل» inside it, full width) and nothing between it and the code`, bar.top === 0 && bar.h <= 44 && bar.w >= 1279 && bar.gap <= 1 && bar.tabsInside && bar.runInside, JSON.stringify(bar));
    await run('split.toggle'); await sleep(200);
    check(`${theme}: split view keeps it (y <= 90)`, (await firstLineY()) <= 90, String(await firstLineY()));
    await run('split.toggle'); await run('explorer.toggle'); await sleep(200);
    check(`${theme}: with the explorer open too`, (await firstLineY()) <= 90 && (await ev(`!document.getElementById('explorer').hidden`)), String(await firstLineY()));
    await run('explorer.toggle');
  }

  // كل وظيفة بتنوصل بزر ظاهر: بالشريط أو بقائمة «ملف»
  const NEED = ['run', 'file.new', 'file.open', 'file.save', 'file.saveas', 'publish', 'learn', 'debug.start', 'find', 'form.toggle', 'topy', 'menu.look', 'settings.open', 'palette.commands', 'console.toggle', 'guide.tab', 'explorer.toggle'];
  const seen = `(el) => { if (!el.getClientRects().length) return false; el.scrollIntoView({ block: 'nearest' }); const r = el.getBoundingClientRect(); if (r.width < 8 || r.left < -1 || r.right > innerWidth + 1) return false; const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!hit && (hit === el || el.contains(hit)); }`;
  for (const w of [1280, 900, 720, 400]) {
    await size(w);
    await go('?first&theme=light', w); await sleep(300);
    const missing = await ev(`(() => { const seen = ${seen}; const need = ${JSON.stringify(NEED)};
      const inBar = need.filter((id) => [...document.querySelectorAll('#topbar [data-cmd="' + id + '"]')].some((b) => !b.closest('.menu') && (id === 'run' ? b.getClientRects().length > 0 : seen(b))));
      let left = need.filter((id) => !inBar.includes(id));
      for (const m of ['file', 'gear']) {
        window.__app.registry.commands.run('menu.' + m);
        left = left.filter((id) => ![...document.querySelectorAll('#menu-' + m + ' [data-cmd="' + id + '"]')].some(seen));
        window.__app.registry.commands.run('menu.' + m);
      }
      return left; })()`);
    check(`${w} px: every function has a visible button (top bar, «ملف» or the gear)`, missing.length === 0, JSON.stringify(missing));
    const fit = await ev(`(() => { const seen = ${seen}; return { sw: document.documentElement.scrollWidth, run: seen(document.getElementById('run')), plus: seen(document.getElementById('tab-new')), tabs: Math.round(document.querySelector('#tabbar .tabs-list').getBoundingClientRect().width), bar: document.getElementById('topbar').getBoundingClientRect().height }; })()`);
    check(`${w} px: one 40 px bar, nothing wider than the page, «شغّل», «+» and a tab in view`, (w < 900 && w > 720 ? true : fit.sw <= w) && fit.run && fit.plus && fit.tabs >= 80 && fit.bar <= 44, JSON.stringify(fit));
    await shot(`b1-bar-${w}`);
  }
  // عرض 400: الأشياء اللي بقائمة الإعدادات بتشتغل منها
  const fromGear = async (id) => { await ev(`document.getElementById('btn-gear').click()`); await sleep(80); await ev(`document.querySelector('#menu-gear [data-cmd="${id}"]').click()`); await sleep(200); };
  await fromGear('menu.look');
  check('400 px: «المظهر» opens from the gear menu and fits the screen', await ev(`(() => { const r = document.getElementById('menu-look').getBoundingClientRect(); return !document.getElementById('menu-look').hidden && r.width > 200 && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`));
  await press('Escape');
  await ev(`document.getElementById('btn-learn').click()`); await sleep(300);
  check('400 px: «تعلّم» opens its panel', await ev(`window.__app.learn.isOpen()`));
  if (await ev('!!window.__app.lessons')) {
    await ev(`document.querySelector('#learn .lr-continue').click()`); await sleep(700);
    check('400 px: a lesson opens and the editor keeps at least 70 px', await ev(`window.__app.lessons.current === 1 && document.getElementById('editor').getBoundingClientRect().height >= 70`));
  } else {
    await ev(`document.querySelector('#examples-list .row').click()`); await sleep(500);
    check('400 px: an example opens and the editor keeps at least 70 px', await ev(`window.__app.tabs.active.name === window.__app.EXAMPLES[0].name && document.getElementById('editor').getBoundingClientRect().height >= 70`));
  }
  // اللسان بيتبع حالة الملف الحقيقية
  await go('?first&theme=light');
  const tabState = () => ev(`(() => { const t = window.__app.tabs.active; return [t.name, t.dirty]; })()`);
  const first = await tabState();
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'x' } })`);
  const typed = await tabState();
  await ev(`__editor.dispatch({ changes: { from: 0, to: 1 } })`);
  const undone = await tabState();
  check('the tab is unsaved only while its text differs', first[1] === false && typed[1] === true && undone[1] === false, JSON.stringify([first, typed, undone]));
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length } })`); await sleep(100);
  const emptied = await tabState();
  check('an emptied example is no longer that example, and is not marked unsaved', emptied[0].startsWith('بدون عنوان') && emptied[1] === false && (await ev(`document.title.includes('بدون عنوان') && !document.title.startsWith('•') && document.querySelector('.tab.on .dot').hidden`)), JSON.stringify([emptied, await ev(`[document.title, document.querySelector('.tab.on .dot').hidden]`)]));
  await run('palette.commands'); await sleep(100);
  check('the palette search box reads right to left while empty', await ev(`getComputedStyle(document.querySelector('.pal-in')).direction === 'rtl'`));
  await press('Escape');
  await size(1280);

  // بلا صناديق أرقام
  await go('?first&theme=light');
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع 12 + 3' } })`); await sleep(150);
  const boxes = [];
  for (const t of ['light', 'dark', 'sepia', 'contrast', 'contrast-light']) for (const colours of ['a', 'b']) {
    await ev(`window.__app.settings.set({ theme: '${t}', colours: '${colours}' })`);
    const bg = await ev(`getComputedStyle(document.querySelector('#editor .tok-num')).backgroundColor`);
    if (bg !== 'rgba(0, 0, 0, 0)') boxes.push([t, colours, bg]);
  }
  check('no number gets a box behind it, in any theme or colour set, and there is no such option left', boxes.length === 0 && (await ev(`!document.getElementById('opt-numbox') && !window.__app.registry.settings.list().some((d) => d.key === 'numbox')`)), JSON.stringify(boxes));
  await ev(`window.__app.settings.reset(); window.__app.settings.set({ theme: 'light' })`);

  // أسماء الملفات
  await ev(`localStorage.clear(); sessionStorage.clear()`);
  await go('?first&theme=light');
  await run('file.new'); await run('file.new');
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع 2' } })`);
  for (const n of ['مشروعي 3.nahj', 'main.nahj', 'قديم 3.l0', 'old.l0']) await ev(`window.__app.tabs.open({ name: ${JSON.stringify(n)}, text: 'اطبع 3' })`);
  await sleep(150);
  // مواضع على الشاشة: الرقم بعد الكلام العربي (على يساره)، والامتداد قطعة وحدة على الجهة الصح ونقطتها قبل حروفها
  const look = (sel, name) => ev(`(() => {
    const host = [...document.querySelectorAll(${JSON.stringify(sel)})].find((e) => e.textContent.replace('• ', '') === ${JSON.stringify(name)});
    if (!host) return { missing: true };
    const stem = host.querySelector('.fn-stem'), ext = host.querySelector('.fn-ext');
    const ch = (node, i) => { const r = document.createRange(); r.setStart(node.firstChild, i); r.setEnd(node.firstChild, i + 1); return r.getBoundingClientRect(); };
    const s = stem.getBoundingClientRect(), x = ext.getBoundingClientRect(), t = stem.textContent, d = t.search(/\\d/);
    return { shown: host.innerText.replace('• ', '').trim(), extShown: x.width > 0, extLeft: x.width > 0 && x.right <= s.left + 1, extRight: x.width > 0 && x.left >= s.right - 1,
      dotFirst: x.width > 0 && ch(ext, 0).left < ch(ext, 1).left, numAfter: d >= 0 && ch(stem, d).left < ch(stem, 0).left };
  })()`);
  const places = [['tab', '#tabbar .tab-name', null], ['explorer', '#explorer .ex-name', 'explorer.toggle'], ['quick open', '.pal-row .pal-name', 'palette.files']];
  for (const [where, sel, cmd] of places) {
    if (cmd) { await run(cmd); await sleep(200); }
    const u = await look(sel, 'بدون عنوان 2.nahj');
    check(`${where}: a new file reads «بدون عنوان 2» (no «.nahj» to be mirrored), the number after the words`, u.shown === 'بدون عنوان 2' && !u.extShown && u.numAfter, JSON.stringify(u));
    const ar = await look(sel, 'مشروعي 3.nahj'), en = await look(sel, 'main.nahj');
    check(`${where}: saved names show without «.nahj» too (Arabic with a number, and Latin)`, ar.shown === 'مشروعي 3' && !ar.extShown && ar.numAfter && en.shown === 'main' && !en.extShown, JSON.stringify([ar, en]));
    const l0 = await look(sel, 'قديم 3.l0'), l1 = await look(sel, 'old.l0');
    check(`${where}: another extension stays, in one piece after the name (Arabic: to its left, Latin: to its right)`, l0.extShown && l0.extLeft && l0.dotFirst && l0.numAfter && l1.extShown && l1.extRight && l1.dotFirst, JSON.stringify([l0, l1]));
    await shot(`b2-names-${where.replace(' ', '-')}`);
    if (cmd === 'palette.files') await press('Escape'); else if (cmd) await run(cmd);
  }
  await ev(`window.__app.tabs.activate(window.__app.tabs.list().find((t) => t.name === 'مشروعي 3.nahj'))`);
  await run('split.toggle'); await sleep(200);
  const heads = await ev(`['pane1-name', 'pane2-name'].map((id) => { const e = document.getElementById(id); return [e.innerText, !!e.querySelector('.fn-stem')]; })`);
  check('split pane headers show names the same way', heads.every((h) => h[1] && !/^nahj|nahj\./.test(h[0])), JSON.stringify(heads));
  await run('split.toggle');
  await ev(`window.__app.tabs.activate(window.__app.tabs.list().find((t) => t.name === 'بدون عنوان 2.nahj'))`);
  await ev(`(window.__p = window.__app.tabs.close(window.__app.tabs.active), 0)`); await sleep(200);
  const title = await ev(`document.querySelector('.dlg h2')?.textContent || ''`);
  check('the close dialog names the file the same way', title.includes('بدون عنوان 2') && !title.includes('nahj'), title);
  check('…and asks its question (the text under the title)', (await ev(`document.querySelector('.dlg p')?.textContent || ''`)).includes('تريد حفظها'));
  await ev(`document.querySelector('.dlg [data-choice=cancel]')?.click()`);
  check('the window title too', await ev(`document.title.includes('بدون عنوان 2') && !document.title.includes('.nahj')`), await ev(`document.title`));
}
