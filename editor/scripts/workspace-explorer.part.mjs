// 6. لوحة الملفات: بالمتصفح (مفتوحة، نسخ سابقة، أمثلة) وبسطح المكتب (مجلد عبر أوامر تاوري، هون بسلوك مزيَّف)
export async function run(S) {
  const { c, ev, go, reload, waitFor, press, doc, check, sleep, shot, size } = S;
  console.log('── 6. لوحة الملفات ──');
  const open = () => ev(`!document.getElementById('explorer').hidden`);
  const names = () => ev(`[...document.querySelectorAll('#explorer .ex-row .ex-name')].map((e) => e.textContent)`);

  await go('?first&theme=light');
  check('a visible «الملفات» button exists', await ev(`(() => { const b = document.getElementById('btn-explorer'); const r = b.getBoundingClientRect(); return r.width > 30 && r.right <= innerWidth && b.dataset.cmd === 'explorer.toggle'; })()`).catch(() => false));
  check('the panel starts closed', !(await open()));
  await ev(`__editor.focus()`); await press('Ctrl+B'); await sleep(200);
  check('Ctrl+B opens the explorer', await open());
  const n0 = await names();
  const examples = await ev('window.__app.EXAMPLES.map((example) => example.name)');
  check('browser: open files first, then all shipped examples', n0[0]?.startsWith('01') && examples.every((name) => n0.includes(name)), JSON.stringify(n0.slice(0, 4)));
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع "مسودتي"' } })`); await sleep(100);
  check('an unsaved file shows its mark in the list', await ev(`!!document.querySelector('#explorer .ex-tab .dot')`));
  await ev(`document.getElementById('tab-new').click()`); await sleep(100);
  check('the list follows the open tabs', (await ev(`[...document.querySelectorAll('#explorer .ex-tab .ex-name')].filter((e) => e.textContent.startsWith('بدون عنوان')).length`)) === 1);
  await ev(`document.querySelector('#explorer .ex-tab').click()`); await sleep(200);
  check('clicking an open file switches to it', (await doc()) === 'اطبع "مسودتي"');
  await ev(`[...document.querySelectorAll('#explorer .ex-ex')].find((r) => r.textContent.startsWith('03')).click()`); await sleep(400);
  check('clicking an example opens it (new tab, my draft untouched)', (await doc()).includes('قائمة') || (await ev(`document.querySelector('#tabbar .tab.on .tab-name').textContent`)).startsWith('03'));
  await ev(`window.__app.tabs.close(window.__app.tabs.active)`); await sleep(200);
  // الاستعراض بلوحة المفاتيح
  await ev(`document.querySelector('#explorer .ex-row[tabindex="0"]').focus()`);
  await press('ArrowDown'); await press('ArrowDown');
  check('keyboard: Arrow keys move through the rows', await ev(`document.activeElement.classList.contains('ex-row') && document.activeElement !== document.querySelector('#explorer .ex-row')`));
  await shot('x1-explorer-browser');
  const w = await ev(`(() => { const e = document.getElementById('explorer').getBoundingClientRect(), p = document.getElementById('panes').getBoundingClientRect(); return { onRight: e.left >= p.right - 1, width: Math.round(e.width) }; })()`);
  check('RTL: the explorer sits at the start (right) side of the editor', w.onRight && w.width >= 180 && w.width <= 330, JSON.stringify(w));
  await reload('?first&theme=light');
  check('its open state survives a reload', await open());
  await press('Ctrl+B'); await sleep(100);
  await ev(`document.getElementById('btn-explorer').click()`); await sleep(100);
  check('the button toggles it too', await open());
  await ev(`document.querySelector('#explorer .ex-close').click()`); await sleep(100);
  check('the × closes it', !(await open()));

  // ═════ سطح المكتب: مجلد وهمي بنفس عقد أوامر تاوري ═════
  await c.send('Page.addScriptToEvaluateOnNewDocument', { source: `
    (() => {
      const FS = { '': [{ name: 'أ.nahj', dir: false }, { name: 'فرعي', dir: true }, { name: 'ملاحظات.txt', dir: false }], 'فرعي': [{ name: 'ب.nahj', dir: false }] };
      const FILES = { 'أ.nahj': 'اطبع "أ"', 'فرعي/ب.nahj': 'اطبع "ب"' };
      window.__calls = [];
      const refuse = (rel) => { if (rel.split('/').includes('..') || rel.startsWith('/') || /^[A-Za-z]:/.test(rel)) throw 'مسار غير مسموح (خارج المجلد المفتوح)'; };
      window.__TAURI_INTERNALS__ = { transformCallback: () => 1, invoke: async (cmd, a) => {
        window.__calls.push(cmd + ':' + JSON.stringify(a || {}));
        if (cmd === 'plugin:event|listen' || cmd === 'run_start' || cmd === 'run_stop' || cmd === 'run_answer' || cmd === 'run_eval') return 1;
        if (cmd === 'pick_folder') return { name: 'مشاريعي' };
        if (cmd === 'list_folder') { refuse(a.rel); return (FS[a.rel] || []).filter((e) => e.dir || !/\\.txt$/.test(e.name)).sort((x, y) => (y.dir - x.dir) || x.name.localeCompare(y.name)).map((e) => ({ name: e.name, rel: a.rel ? a.rel + '/' + e.name : e.name, dir: e.dir })); }
        if (cmd === 'read_text_file') return { path: a.path, name: a.path.split('\\\\').pop(), text: 'اطبع "ب"' };
        if (cmd === 'open_in_folder') { refuse(a.rel); if (!(a.rel in FILES)) throw 'ليس ملف نهج'; return { path: 'C:\\\\مشاريعي\\\\' + a.rel.replace('/', '\\\\'), name: a.rel.split('/').pop(), text: FILES[a.rel] }; }
        throw new Error('no ' + cmd);
      } };
    })();` });
  await go('?first&theme=light');
  await ev(`__editor.focus()`); await press('Ctrl+B'); await sleep(200);
  check('desktop: before choosing a folder the panel invites the user to pick one', (await ev(`document.querySelector('#explorer .ex-pick').textContent`)).includes('اختر مجلدًا'));
  await ev(`document.querySelector('#explorer .ex-pick').click()`); await sleep(300);
  let rows = await names();
  check('desktop: the folder lists its subfolders first, then only nahj files (no .txt)', rows[0] === 'فرعي' && rows[1] === 'أ.nahj' && !rows.includes('ملاحظات.txt'), JSON.stringify(rows));
  await ev(`[...document.querySelectorAll('#explorer .ex-dir')].find((r) => r.textContent.includes('فرعي')).click()`); await sleep(250);
  check('desktop: a subfolder expands in place, one level deeper', (await names()).includes('ب.nahj') && (await ev(`document.querySelector('#explorer .ex-dir').getAttribute('aria-expanded')`)) === 'true');
  await shot('x2-explorer-desktop');
  await ev(`[...document.querySelectorAll('#explorer .ex-file')].find((r) => r.textContent.includes('ب.nahj')).click()`); await sleep(400);
  check('desktop: clicking a file opens it through the folder command with a relative path only', (await doc()) === 'اطبع "ب"' && (await ev(`window.__calls.some((x) => x === 'open_in_folder:{"rel":"فرعي/ب.nahj"}')`)), JSON.stringify([await doc(), await ev(`document.querySelector('.ex-err')?.textContent || ''`), await ev(`window.__app.tabs.list().map((t) => t.name)`)]));
  check('desktop: no call ever carried an absolute path', await ev(`window.__calls.filter((x) => !x.startsWith('run_') && !x.startsWith('plugin:')).every((x) => !/[A-Za-z]:\\\\|"\\/|\\.\\./.test(x))`), JSON.stringify(await ev(`window.__calls.slice(-6)`)));
  const nt = await ev(`window.__app.tabs.list().length`);
  await ev(`[...document.querySelectorAll('#explorer .ex-file')].find((r) => r.textContent.includes('ب.nahj')).click()`); await sleep(300);
  check('desktop: opening the same file again focuses its tab (no duplicate)', (await ev(`window.__app.tabs.list().length`)) === nt);
  // الفتح السريع بيعرض الملفات الأخيرة بسطح المكتب (بعد ما نسكّر تبويبها)
  await ev(`window.__app.tabs.close(window.__app.tabs.list().find((t) => t.handle?.path), { force: true })`); await sleep(200);
  await press('Ctrl+P'); await sleep(150);
  await ev(`(() => { const i = document.querySelector('.pal-in'); i.value = 'ب.nahj'; i.dispatchEvent(new Event('input')); })()`); await sleep(100);
  check('desktop: Ctrl+P lists recently opened files by path, even after their tab is closed', (await ev(`document.querySelector('.pal-row .pal-hint')?.textContent || ''`)).startsWith('أخيرًا'), await ev(`document.querySelector('.pal-row')?.textContent`));
  await press('Enter'); await sleep(400);
  check('…and choosing it reopens the file through the existing read command', (await doc()) === 'اطبع "ب"' && (await ev(`window.__calls.some((x) => x.startsWith('read_text_file'))`)));
  // الرفض: مسار برّا المجلد
  const refused = await ev(`(async () => { try { await window.__TAURI_INTERNALS__.invoke('open_in_folder', { rel: '../سر.nahj' }); return 'opened'; } catch (e) { return String(e); } })()`);
  check('desktop contract: a path outside the folder is refused with an Arabic message', refused.includes('غير مسموح'), refused);
  await size(720); await go('?first&theme=dark', 720);
  await ev(`__editor.focus()`); await press('Ctrl+B'); await sleep(200);
  check('720 px: the explorer opens without a horizontal scrollbar and without hiding the editor completely', await ev(`document.documentElement.scrollWidth <= innerWidth && document.getElementById('editor').getBoundingClientRect().width > 100`));
  await shot('x3-explorer-720-dark');
  await size(1280);
}
