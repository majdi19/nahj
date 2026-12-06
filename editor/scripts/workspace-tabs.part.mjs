// 2. ألسنة الملفات (editor6). يُحمَّل من workspace-e2e.mjs
export async function run(S) {
  const { ev, go, reload, waitFor, press, doc, setDoc, check, sleep, shot, size } = S;
  console.log('── 2. ألسنة الملفات ──');
  const n = () => ev(`document.querySelectorAll('#tabbar .tab').length`).catch(() => -1);
  const names = () => ev(`[...document.querySelectorAll('#tabbar .tab-name')].map((e) => e.textContent)`);
  const activeName = () => ev(`document.querySelector('#tabbar .tab.on .tab-name')?.textContent`);
  const dots = () => ev(`[...document.querySelectorAll('#tabbar .tab')].map((t) => +!t.querySelector('.dot').hidden).join('')`);
  const tabClick = (i) => ev(`document.querySelectorAll('#tabbar .tab')[${i}].click()`);
  const backups = () => ev(`JSON.parse(localStorage.getItem('nahj.backups') || '[]').map((b) => b.text)`);

  await go('?first&theme=light');
  check('one tab at the start, named like the file', (await n()) === 1 && (await activeName()).startsWith('01'), JSON.stringify(await names()));
  const plus = await ev(`(() => { const b = document.getElementById('tab-new'); const r = b.getBoundingClientRect(); return { t: b.textContent.trim(), w: r.width, h: r.height, on: r.right <= innerWidth && r.left >= 0 && r.bottom <= innerHeight, cmd: b.dataset.cmd }; })()`).catch(() => null);
  check('an obvious «ملف جديد» (+) button is visible, big enough, and wired to file.new', !!plus && plus.t.includes('ملف جديد') && plus.w >= 60 && plus.h >= 24 && plus.on && plus.cmd === 'file.new', JSON.stringify(plus));
  const order = await ev(`(() => { const t = document.querySelector('#tabbar .tab').getBoundingClientRect(), b = document.getElementById('tab-new').getBoundingClientRect(), l = document.querySelector('#tabbar').getBoundingClientRect(); return { tabStartsAtRight: l.right - t.right < 4, plusAfter: b.right <= t.left + 1 }; })()`).catch(() => ({}));
  check('RTL: the first tab starts at the right edge and «+» comes after the last tab (left of it)', order.tabStartsAtRight && order.plusAfter, JSON.stringify(order));

  // جديد
  await ev(`document.getElementById('tab-new').click()`); await sleep(200);
  check('«+» opens a second, empty tab and focuses the editor', (await n()) === 2 && (await doc()) === '' && (await ev(`__editor.hasFocus`)) && (await activeName()) === 'بدون عنوان.nahj', JSON.stringify(await names()));
  await press('Ctrl+N');
  check('Ctrl+N opens a third tab with a new name', (await n()) === 3 && (await activeName()) === 'بدون عنوان 2.nahj', JSON.stringify(await names()));
  await ev(`__editor.focus()`);
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع "ثلاثة"' }, selection: { anchor: 3 } })`); await sleep(100);
  check('typing marks only that tab as unsaved', (await dots()) === '001', await dots());
  check('the window title carries the unsaved mark', (await ev(`document.title`)).startsWith('•'));

  // حالة كل تبويب
  await tabClick(0); await sleep(150);
  check('clicking a tab switches the document', (await doc()).includes('اسأل') && (await activeName()).startsWith('01'));
  await ev(`__editor.focus(); __editor.dispatch({ selection: { anchor: 7 } })`);
  await tabClick(2); await sleep(700); // أكثر من مهلة تجميع التراجع (500 م.ث): التعديلان مجموعتان
  await ev(`__editor.focus()`);
  await ev(`__editor.dispatch({ changes: { from: __editor.state.doc.length, insert: ' ز' } })`);
  await tabClick(0); await sleep(100);
  check('each tab keeps its own cursor', (await ev(`__editor.state.selection.main.head`)) === 7);
  await tabClick(2); await sleep(100);
  check('…and its own text', (await doc()) === 'اطبع "ثلاثة" ز');
  await ev(`__editor.focus()`); await press('Ctrl+Z');
  check('undo is per tab: it removes only that tab’s last edit', (await doc()) === 'اطبع "ثلاثة"', await doc());
  await tabClick(1); await sleep(100);
  await ev(`__editor.focus()`); await press('Ctrl+Z');
  check('a fresh tab has nothing to undo (history is not shared)', (await doc()) === '');
  // تمرير
  const long = Array.from({ length: 200 }, (_, i) => `اطبع ${i}`).join('\n');
  await setDoc(long); await sleep(150);
  await ev(`__editor.scrollDOM.scrollTop = 900`); await sleep(100);
  await tabClick(0); await sleep(100); await tabClick(1); await sleep(300);
  check('each tab keeps its scroll position', Math.abs(await ev(`__editor.scrollDOM.scrollTop`) - 900) < 40, String(await ev(`__editor.scrollDOM.scrollTop`)));

  // Ctrl+Tab
  await ev(`__editor.focus()`);
  await press('Ctrl+Tab');
  const a1 = await activeName();
  await press('Ctrl+Tab'); await press('Ctrl+Tab');
  check('Ctrl+Tab cycles through the tabs and wraps', a1 === 'بدون عنوان 2.nahj' && (await activeName()) === 'بدون عنوان.nahj', a1 + ' / ' + (await activeName()));
  await press('Ctrl+Shift+Tab');
  check('Ctrl+Shift+Tab goes back', (await activeName()).startsWith('01'));

  // التشغيل على الفعّال
  await tabClick(1); await ev(`window.__lastRun = null`); await setDoc('اطبع "باء"');
  await tabClick(2); await ev(`window.__lastRun = null`); await ev(`window.__app.runProgram()`);
  await waitFor(`!!window.__lastRun`);
  check('run executes the active tab (third)', (await ev(`__lastRun.stdout.trim()`)) === 'ثلاثة', await ev(`__lastRun.stdout`));
  await tabClick(1); await ev(`window.__lastRun = null`); await ev(`window.__app.runProgram()`);
  await waitFor(`!!window.__lastRun`);
  check('…and after switching, the second', (await ev(`__lastRun.stdout.trim()`)) === 'باء', await ev(`__lastRun.stdout`));

  // إغلاق
  await ev(`__editor.focus()`);
  await press('Ctrl+W'); await sleep(250);
  check('closing an unsaved tab asks (save / don’t save / cancel) and nothing closes yet', (await n()) === 3 && (await ev(`!!document.querySelector('.dlg') && document.querySelectorAll('.dlg button').length === 3`)));
  await shot('t1-close-dialog');
  await ev(`document.querySelector('.dlg [data-choice=cancel]').click()`); await sleep(150);
  check('«إلغاء» keeps the tab and its text', (await n()) === 3 && (await doc()) === 'اطبع "باء"' && !(await ev(`!!document.querySelector('.dlg')`)));
  await press('Ctrl+W'); await sleep(250);
  await ev(`document.querySelector('.dlg').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`); await sleep(150);
  check('Esc is cancel too', (await n()) === 3 && !(await ev(`!!document.querySelector('.dlg')`)));
  await press('Ctrl+W'); await sleep(250);
  await ev(`document.querySelector('.dlg [data-choice=discard]').click()`); await sleep(250);
  check('«لا تحفظ» closes it, and its text lands in the earlier copies', (await n()) === 2 && (await backups()).includes('اطبع "باء"'), JSON.stringify(await backups()));
  await ev(`window.showSaveFilePicker = async () => { const f = { name: 'ملفي.nahj', async createWritable() { return { async write(b) { window.__saved = await b.text(); }, async close() {} }; } }; return f; }`);
  await press('Ctrl+W'); await sleep(250);
  check('closing the unsaved tab (three “ثلاثة”) asks again', await ev(`!!document.querySelector('.dlg')`));
  await ev(`document.querySelector('.dlg [data-choice=save]').click()`); await sleep(500);
  check('«احفظ» saves it, then closes it', (await n()) === 1 && (await ev(`window.__saved`)) === 'اطبع "ثلاثة"', String(await ev(`window.__saved`)));
  await press('Ctrl+W'); await sleep(250);
  check('a clean tab closes with no question; the last tab is replaced by a new empty one', (await n()) === 1 && (await doc()) === '' && !(await ev(`!!document.querySelector('.dlg')`)), JSON.stringify(await names()));

  // فتح ملف مفتوح بالفعل
  await go('?first&theme=light');
  await ev(`(() => { window.__same = (a, b) => a.id === b.id; window.__mk = (id, name, text) => ({ id, name, isSameEntry: async (o) => o.id === id, getFile: async () => ({ text: async () => text }) }); })()`);
  const openAs = (id, name, text) => ev(`(async () => { const h = window.__mk(${JSON.stringify(id)}, ${JSON.stringify(name)}, ${JSON.stringify(text)}); window.showOpenFilePicker = async () => [h]; await window.__app.openFile(); })()`);
  await ev(`__editor.dispatch({ changes: { from: 0, insert: '-- شغلي\\n' } })`);
  await openAs('A', 'أ.nahj', 'اطبع "أ"'); await sleep(200);
  check('a file opens in a new tab and leaves the one being edited alone', (await n()) === 2 && (await doc()) === 'اطبع "أ"' && (await activeName()) === 'أ.nahj');
  await tabClick(0); await sleep(100);
  check('…the edited tab still has its text', (await doc()).startsWith('-- شغلي'));
  await openAs('B', 'ب.nahj', 'اطبع "ب"'); await sleep(200);
  check('a second file: a third tab', (await n()) === 3);
  await openAs('A', 'أ.nahj', 'اطبع "أ"'); await sleep(200);
  check('opening a file that is already open focuses its tab (no new one)', (await n()) === 3 && (await activeName()) === 'أ.nahj', JSON.stringify(await names()));

  // أمثلة ودروس
  await go('?first&theme=light');
  await ev(`window.__q = 0; window.confirm = () => { window.__q++; return true; }`);
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع "خاص بي"' } })`); await sleep(100);
  await ev(`window.__app.registry.commands.run('examples'); (window.__app.openLearn(), document.querySelectorAll('#examples-list .row'))[2].click()`); await sleep(400);
  check('an example opens in a new tab without any question; my tab is untouched', (await n()) === 2 && (await ev(`window.__q`)) === 0 && (await activeName()).startsWith('03'), JSON.stringify(await names()));
  await ev(`window.__app.registry.commands.run('examples'); (window.__app.openLearn(), document.querySelectorAll('#examples-list .row'))[3].click()`); await sleep(400);
  check('a second example reuses the untouched example tab instead of piling up', (await n()) === 2 && (await activeName()).startsWith('04'), JSON.stringify(await names()));
  await tabClick(0); await sleep(100);
  check('my tab still has my text and its mark', (await doc()) === 'اطبع "خاص بي"' && (await dots()) === '10');
  if (await ev('!!window.__app.lessons')) {
    await ev(`document.getElementById('btn-lessons').click()`); await waitFor(`window.__app.lessons.current === 1`);
    check('a lesson opens in its own tab; the panel shows', (await n()) === 3 && (await ev(`!document.getElementById('lesson').hidden`)) && (await ev(`window.__q`)) === 0, JSON.stringify(await names()));
    await tabClick(0); await sleep(150);
    check('switching to my tab hides the lesson panel and shows my text', (await ev(`document.getElementById('lesson').hidden`)) && (await doc()) === 'اطبع "خاص بي"');
    await ev(`[...document.querySelectorAll('#tabbar .tab')].find((t) => t.textContent.includes('الدرس')).click()`); await sleep(150);
    check('switching back to the lesson tab brings its panel back', (await ev(`!document.getElementById('lesson').hidden && window.__app.lessons.current === 1`)));
    await shot('t2-three-tabs');
  }

  // نجاة المسودات
  await go('?first&theme=light');
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع "واحد"' } })`);
  await ev(`document.getElementById('tab-new').click()`);
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع "اثنين"' } })`);
  await ev(`document.getElementById('tab-new').click()`);
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع "ثلاثة"' } })`);
  await ev(`document.querySelectorAll('#tabbar .tab')[1].click()`);
  await reload('');  // فورًا: قبل مهلة الحفظ، بلا أي تفريغ يدوي
  check('after a sudden close every unsaved tab is back with its text and mark', (await n()) === 3 && (await dots()) === '111', JSON.stringify(await names()) + await dots());
  check('…the same tab is active, with its own text', (await activeName()) === 'بدون عنوان.nahj' && (await doc()) === 'اطبع "اثنين"', await doc());
  await tabClick(0); await sleep(100);
  check('…and the first one', (await doc()) === 'اطبع "واحد"');
  await tabClick(2); await sleep(100);
  check('…and the third', (await doc()) === 'اطبع "ثلاثة"');
  await ev(`sessionStorage.clear()`);
  await reload('');
  check('a closed and reopened browser (no session storage) brings them all too', (await n()) === 3 && (await dots()) === '111');
  check('restored text is not tied to a file (saving asks where)', await ev(`window.__app.tabs.list().every((t) => !t.handle)`));

  // لوحة المفاتيح: الشريط
  await ev(`document.querySelector('#tabbar .tab.on').focus()`);
  await press('ArrowRight'); await sleep(100);
  const before = await activeName();
  check('the tab strip is keyboard reachable: Arrow moves between tabs', !!before && (await ev(`document.activeElement.classList.contains('tab')`)), before);

  // ضيّق
  await size(720);
  await go('?first&theme=dark', 720);
  await ev(`document.getElementById('tab-new').click(); document.getElementById('tab-new').click(); document.getElementById('tab-new').click()`);
  await sleep(200);
  check('720 px: nothing is wider than the page and «+» stays in view', (await ev(`document.documentElement.scrollWidth`)) <= 720 && (await ev(`(() => { const r = document.getElementById('tab-new').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })()`)));
  await shot('t3-720-dark');
  await size(1280);
}
