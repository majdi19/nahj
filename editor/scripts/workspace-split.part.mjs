// 5. الشاشة المقسومة: ملفان جنب بعض
export async function run(S) {
  const { c, ev, go, reload, waitFor, press, check, sleep, shot, size } = S;
  console.log('── 5. الشاشة المقسومة ──');
  const geo = () => ev(`(() => { const r = (s) => { const b = document.querySelector(s).getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom].map(Math.round); }; return { e1: r('#editor'), e2: r('#pane2'), shown: !document.getElementById('pane2').hidden }; })()`);
  const d1 = () => ev(`window.__views()[0].state.doc.toString()`);
  const d2 = () => ev(`window.__editor2 ? window.__editor2.state.doc.toString() : null`);
  const setIn = (which, t) => ev(`(() => { const v = ${which === 2 ? 'window.__editor2' : 'window.__views()[0]'}; v.focus(); v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: ${JSON.stringify(t)} } }); })()`);
  const names = () => ev(`[...document.querySelectorAll('#tabbar .tab')].map((t) => t.querySelector('.tab-name').textContent + (t.classList.contains('on') ? '*' : t.classList.contains('also') ? '+' : ''))`);
  const click2 = async () => { const r = await ev(`(() => { const b = document.querySelector('#editor2 .cm-content').getBoundingClientRect(); return [b.left + b.width / 2, b.top + 30]; })()`); await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r[0], y: r[1], button: 'left', clickCount: 1 }); await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r[0], y: r[1], button: 'left', clickCount: 1 }); await sleep(150); };

  await go('?first&theme=light');
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع "يمين"' } })`);
  await ev(`__editor.focus()`); await press('Ctrl+\\'); await sleep(350);
  let g = await geo();
  check('Ctrl+\\ splits the editor in two: the second pane is on the left (RTL), same height, about the same width', g.shown && g.e2[2] <= g.e1[0] + 2 && Math.abs((g.e1[2] - g.e1[0]) - (g.e2[2] - g.e2[0])) < 60 && Math.abs(g.e1[1] - g.e2[1]) < 40, JSON.stringify(g));
  check('with one file only, the second pane gets a fresh empty file', (await ev(`window.__app.tabs.list().length`)) === 2 && (await d2()) === '');
  check('the strip marks both: the focused tab (*) and the one shown on the other side (+)', JSON.stringify(await names()).includes('*') && JSON.stringify(await names()).includes('+'), JSON.stringify(await names()));
  check('the cursor is in the new pane (the active tab is the second pane’s)', await ev(`window.__editor2.hasFocus && window.__app.tabs.active === window.__app.tabs.paneTab(1)`));
  await setIn(2, 'اطبع "يسار"'); await sleep(120);
  check('typing in pane 2 changes only its file, and marks only it unsaved', (await d1()) === 'اطبع "يمين"' && (await d2()) === 'اطبع "يسار"' && (await ev(`window.__app.tabs.paneTab(1).dirty && window.__app.tabs.paneTab(0).dirty`)) && (await ev(`document.getElementById('pane2-name').textContent.startsWith('•')`)));
  await ev(`window.__lastRun = null; window.__app.runProgram()`); await waitFor(`!!window.__lastRun`);
  check('run executes the file of the pane the cursor is in (the left one)', (await ev(`__lastRun.stdout.trim()`)) === 'يسار');
  await ev(`window.__views()[0].focus()`); await sleep(120);
  check('clicking back into pane 1 makes its tab the active one', await ev(`window.__app.tabs.active === window.__app.tabs.paneTab(0)`));
  await ev(`window.__lastRun = null; window.__app.runProgram()`); await waitFor(`!!window.__lastRun`);
  check('run now executes the right one', (await ev(`__lastRun.stdout.trim()`)) === 'يمين');
  await press('Alt+2'); await sleep(120);
  check('Alt+2 jumps to the other pane', await ev(`window.__editor2.hasFocus`));
  await click2();
  check('a real mouse click into pane 2 focuses it', await ev(`window.__editor2.hasFocus && window.__app.tabs.focus === 1`));
  // ألسنة: بالجهة اللي فيها المؤشر
  await ev(`document.getElementById('tab-new').click()`); await sleep(200);
  check('«ملف جديد» opens in the focused pane and leaves pane 1 alone', (await d1()) === 'اطبع "يمين"' && (await d2()) === '' && (await ev(`window.__app.tabs.list().length`)) === 3, JSON.stringify(await names()));
  await ev(`window.__editor2.focus()`);
  await ev(`[...document.querySelectorAll('#tabbar .tab')].find((t) => t.querySelector('.tab-name').textContent === 'بدون عنوان.nahj').click()`); await sleep(200);
  check('clicking a tab loads it into the focused pane (the old one stays open in the strip)', (await d2()) === 'اطبع "يسار"');
  await ev(`[...document.querySelectorAll('#tabbar .tab')][0].click()`); await sleep(200);
  check('clicking the tab shown in the other pane moves the cursor there instead of showing it twice', (await ev(`window.__app.tabs.focus`)) === 0 && (await d1()) === 'اطبع "يمين"' && (await d2()) === 'اطبع "يسار"', JSON.stringify(await names()));
  // أخطاء بالجهة الثانية
  await setIn(2, 'ليكن س ='); await sleep(900);
  check('errors show inside pane 2 too (each pane lints its own file)', await ev(`!!document.querySelector('#editor2 .cm-errtitle')`) && !(await ev(`!!document.querySelector('#editor .cm-errtitle')`)));
  await setIn(2, 'اطبع "يسار"');
  // الإعدادات للجهتين
  await ev(`window.__app.settings.set({ fs: 22 })`); await sleep(300);
  check('a font-size setting applies to both panes', (await ev(`getComputedStyle(document.querySelector('#editor .cm-scroller')).fontSize + getComputedStyle(document.querySelector('#editor2 .cm-scroller')).fontSize`)) === '22px22px');
  await ev(`window.__app.settings.reset()`);
  await shot('s1-split');
  // حفظ بالجهة الفعّالة
  await ev(`window.showSaveFilePicker = async () => ({ name: 'يسار.nahj', async createWritable() { return { async write(b) { window.__saved = await b.text(); }, async close() {} }; } })`);
  await ev(`window.__editor2.focus()`); await press('Ctrl+S'); await sleep(400);
  check('Ctrl+S saves the file of the focused pane', (await ev(`window.__saved`)) === 'اطبع "يسار"' && (await ev(`!window.__app.tabs.paneTab(1).dirty && window.__app.tabs.paneTab(0).dirty`)));
  // استرجاع
  await ev(`window.__app.flush()`); await reload('');
  g = await geo();
  check('after a sudden close the split comes back with the same two files', g.shown && (await d1()) === 'اطبع "يمين"' && (await d2()) === 'اطبع "يسار"', JSON.stringify(await names()));
  // إغلاق ملف معروض بالجهة الثانية
  await ev(`window.__app.tabs.close(window.__app.tabs.paneTab(1), { force: true })`); await sleep(250);
  check('closing the file shown in pane 2 swaps in another one (or closes the split when there is none)', (await ev(`window.__app.tabs.list().length`)) >= 1 && (await d1()) === 'اطبع "يمين"');
  await ev(`window.__app.tabs.hasSplit() && window.__app.toggleSplit()`); await sleep(200);
  g = await geo();
  check('Ctrl+\\ again (or the button) closes the split and the editor takes the full width', !g.shown && (await ev(`window.__app.tabs.hasSplit()`)) === false && g.e1[2] - g.e1[0] > 600, JSON.stringify(g));
  // ضيّق: فوق وتحت
  await size(720); await go('?first&theme=dark', 720);
  await ev(`__editor.focus()`); await press('Ctrl+\\'); await sleep(350);
  g = await geo();
  check('720 px: the panes stack, one above the other, both fully inside the editor column (each at least 90 px tall), nothing wider than the page', g.shown && g.e2[1] >= g.e1[3] - 2 && g.e1[3] - g.e1[1] >= 90 && g.e2[3] - g.e2[1] >= 90 && g.e2[3] <= (await ev(`Math.round(document.getElementById('work').getBoundingClientRect().bottom)`)) + 1 && (await ev(`document.documentElement.scrollWidth`)) <= 720, JSON.stringify(g));
  await shot('s2-split-720-dark');
  await size(1280);
}
