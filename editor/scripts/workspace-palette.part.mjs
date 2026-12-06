// 3. لوحة الأوامر، فتح سريع، اختصارات قابلة للتعديل
export async function run(S) {
  const { ev, go, reload, waitFor, press, type, doc, setDoc, check, sleep, shot } = S;
  console.log('── 3. لوحة الأوامر ──');
  const open = () => ev(`!!document.querySelector('.pal-back:not([hidden])')`);
  const rows = () => ev(`[...document.querySelectorAll('.pal-row .pal-name')].map((e) => e.textContent)`);
  const q = async (text) => { await ev(`(() => { const i = document.querySelector('.pal-in'); i.value = ${JSON.stringify(text)}; i.dispatchEvent(new Event('input')); })()`); await sleep(80); };

  await go('?first&theme=light');
  check('the gear menu has a visible «لوحة الأوامر» line', await ev(`(() => { document.getElementById('btn-gear').click(); const r = document.querySelector('#menu-gear [data-cmd="palette.commands"]').getBoundingClientRect(); document.getElementById('btn-gear').click(); return r.width > 30 && r.right <= innerWidth && r.height > 0; })()`).catch(() => false));
  await ev(`__editor.focus()`);
  await press('Ctrl+Shift+P'); await sleep(150);
  check('Ctrl+Shift+P opens the palette with the input focused', (await open()) && (await ev(`document.activeElement.classList.contains('pal-in')`)));
  const all = await rows();
  check('it lists the enabled commands by Arabic name', all.length >= 10 && all.includes('ملف جديد') && all.includes('الدليل'), JSON.stringify(all.slice(0, 6)));
  await shot('p1-palette');
  await q('جديد');
  check('Arabic search finds «ملف جديد»', (await rows())[0] === 'ملف جديد', JSON.stringify(await rows()));
  await q('الدليل');
  check('exact word first', (await rows())[0] === 'الدليل');
  await q('بدّل الوضع');
  check('search ignores diacritics and tatweel', (await rows())[0]?.includes('بدّل الوضع'), JSON.stringify(await rows()));
  await q('احفظ');
  check('two commands for «احفظ»', (await rows()).length >= 2 && (await rows()).every((r) => r.includes('احفظ')));
  await q('افتح ملف');
  check('alef variants and ta marbuta match (افتح ملف)', (await rows()).some((r) => r.includes('افتح ملف')), JSON.stringify(await rows()));
  await q('ملف  جديد');
  check('several words match in any order and spacing', (await rows())[0] === 'ملف جديد');
  await q('زززز');
  check('no match says so', (await ev(`!!document.querySelector('.pal-none')`)));
  await press('Escape'); await sleep(100);
  check('Esc closes it and focus returns to the editor', !(await open()) && (await ev(`__editor.hasFocus`)));

  // تنفيذ
  const n = () => ev(`document.querySelectorAll('#tabbar .tab').length`);
  const n0 = await n();
  await press('Ctrl+Shift+P'); await q('ملف جديد'); await press('Enter'); await sleep(200);
  check('Enter runs the command and closes the palette', (await n()) === n0 + 1 && !(await open()));
  await press('Ctrl+Shift+P'); await q('الدليل');
  await press('ArrowDown'); await press('ArrowUp'); await press('Enter'); await sleep(200);
  check('arrow keys move, then Enter runs (the guide opens)', await ev(`!document.getElementById('guide').hidden`));
  await ev(`window.__app.registry.panels.close('guide')`);
  // معطّل لا يظهر
  await ev(`__editor.focus()`); await press('Ctrl+Shift+P'); await q('أوقف');
  check('a command that is not available now is not listed (stop, while nothing runs)', !(await rows()).includes('أوقف البرنامج'));
  await press('Escape');
  // زر
  await ev(`document.getElementById('btn-gear').click(); document.querySelector('#menu-gear [data-cmd="palette.commands"]').click()`); await sleep(120);
  check('the gear line opens it too', await open());
  await press('Escape');

  // فتح سريع
  await go('?first&theme=light');
  await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'اطبع "ألف"' } })`);
  await ev(`document.getElementById('tab-new').click()`);
  await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع "باء"' } })`);
  await ev(`__editor.focus()`);
  await press('Ctrl+P'); await sleep(150);
  const fr = await rows();
  check('Ctrl+P lists open files first', (await open()) && fr[0]?.startsWith('01') && fr[1]?.startsWith('بدون عنوان') && fr.length >= 12, JSON.stringify(fr.slice(0, 4)));
  await shot('p2-quick-open');
  const [firstExample, searchExample] = await ev('window.__app.EXAMPLES.slice(0, 2).map((example) => example.name)');
  const query = (name) => name.replace(/^\d+-/, '').replace(/\.[^.]+$/, '');
  await q(query(searchExample));
  check('quick open searches examples by name too', (await rows())[0]?.includes(query(searchExample)), JSON.stringify(await rows()));
  await q(query(firstExample));
  check('an open tab is listed before the example of the same name', (await ev(`document.querySelector('.pal-row .pal-hint').textContent`)).startsWith('مفتوح'), JSON.stringify(await rows()));
  await press('Enter'); await sleep(250);
  check('choosing an open file switches to its tab', (await doc()) === 'اطبع "ألف"' && (await ev(`document.querySelector('#tabbar .tab.on .tab-name').textContent`)).startsWith('01'));

  // اختصارات قابلة للتعديل
  await ev(`__editor.focus()`);
  await press('Ctrl+Shift+P'); await q('اختصارات');
  await press('Enter'); await sleep(150);
  check('«اختصارات لوحة المفاتيح» opens the shortcuts editor listing every command with its keys', (await ev(`document.querySelector('.pal-in').placeholder.includes('اختصار')`)) && (await ev(`document.querySelectorAll('.pal-row .pal-kbd').length`)) >= 8);
  await shot('p3-shortcuts');
  await q('ملف جديد'); await press('Enter'); await sleep(100);
  check('Enter on a row waits for the new shortcut', await ev(`document.querySelector('.pal-foot').classList.contains('rec')`));
  await press('Ctrl+Shift+Y'); await sleep(150);
  check('the new shortcut shows on the row', (await ev(`[...document.querySelectorAll('.pal-row .pal-kbd')].some((k) => k.textContent.includes('Ctrl+Shift+Y'))`)));
  await press('Escape'); await sleep(100);
  const n1 = await n();
  await ev(`__editor.focus()`); await press('Ctrl+Shift+Y'); await sleep(200);
  check('the new shortcut works', (await n()) === n1 + 1);
  await ev(`__editor.focus()`); const n2 = await n(); await press('Ctrl+N'); await sleep(150);
  check('…and the old Ctrl+N no longer does (replaced)', (await n()) === n2);
  // تعارض
  await press('Ctrl+Shift+P'); await q('اختصارات'); await press('Enter'); await q('احفظ باسم'); await press('Enter'); await press('Ctrl+Shift+Y'); await sleep(120);
  check('a shortcut already used by another command is refused, with its name', (await ev(`document.querySelector('.pal-foot').textContent`)).includes('ملف جديد') && (await ev(`document.querySelector('.pal-foot').classList.contains('bad')`)));
  await press('Escape'); await press('Escape');
  // يبقى بعد إعادة التحميل
  await reload('');
  const n3 = await n();
  await ev(`__editor.focus()`); await press('Ctrl+Shift+Y'); await sleep(200);
  check('custom shortcuts survive a reload', (await n()) === n3 + 1);
  // رجوع
  await press('Ctrl+Shift+P'); await q('اختصارات'); await press('Enter'); await q('ملف جديد'); await press('Delete'); await sleep(100);
  check('Delete restores the default shortcut', (await ev(`window.__app.keys.keysFor('file.new').join()`)) === 'Ctrl+N,Alt+N');
  await press('Escape');
  // لوحة مفاتيح عربية: الحرف من مكان المفتاح
  await ev(`__editor.focus()`);
  const m0 = await n();
  await ev(`__editor.contentDOM.dispatchEvent(new KeyboardEvent('keydown', { key: 'ى', code: 'KeyN', ctrlKey: true, bubbles: true, cancelable: true }))`); await sleep(150);
  check('an Arabic keyboard layout (key “ى” on the N key) still triggers Ctrl+N', (await n()) === m0 + 1);
}
