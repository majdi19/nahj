// سيناريو «التتبّع» القصير، بتعابير صفحة بس: بينشغّل على نسخة المتصفح (debug-e2e.mjs) وعلى التطبيق المبني (tauri-check.mjs).
//   debugScenario(ev, check, sleep)   ev(تعبير) بيرجّع قيمته · check(اسم، صح، تفصيل)
const SRC = ['ليكن مج = 0', 'لكل ع من 1 إلى 3', '    مج = مج + ع', 'اطبع مج'].join('\n');

export async function debugScenario(ev, check, sleep) {
  const until = async (expr) => { for (let t = 0; t < 150; t++) { if (await ev(expr)) return true; await sleep(100); } return false; };
  const run = (id) => ev(`window.__app.registry.commands.run('${id}')`);
  /** [العدّاد، السطر المظلّل، المتغيرات] */
  const now = () => ev(`[document.querySelector('.dbg-count')?.textContent ?? '',
    [...document.querySelectorAll('#editor .cm-content .cm-line')].findIndex((l) => l.classList.contains('cm-debug-line')) + 1,
    [...document.querySelectorAll('.dbg-vars tr')].map((r) => r.querySelector('th bdi').textContent + '=' + r.querySelector('td bdi').textContent).join(' ')]`);
  const is = async (name, want) => { const got = await now(); check('debugger: ' + name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };

  await ev(`window.__app.cons.stop(); window.__app.loadText(${JSON.stringify(SRC)}, 'فحص-التتبع.nahj', null); window.__editor.focus()`);
  await sleep(300);
  await run('debug.start');
  await until(`(document.querySelector('.dbg-count')?.textContent ?? '').includes(' من ')`);
  await is('start: the first line is next', ['خطوة 1 من 7', 1, '']);
  await run('debug.step'); await run('debug.step');
  await is('two steps: inside the loop', ['خطوة 3 من 7', 3, 'مج=0 ع=1']);
  await run('debug.step');
  await is('one more: the values changed', ['خطوة 4 من 7', 3, 'مج=1 ع=2']);
  await ev(`window.__editor.dispatch({ selection: { anchor: window.__editor.state.doc.line(4).from } })`);
  await run('debug.point');
  check('debugger: a breakpoint dot in the gutter', await ev(`!!document.querySelector('#editor .cm-bp-gutter .cm-gutterElement:not([style*="hidden"]) .cm-bp')`));
  await run('debug.continue');
  await is('continue stops at the breakpoint', ['خطوة 6 من 7', 4, 'مج=6']);
  await run('debug.stop');
  check('debugger: stop removes the bar and the highlight, output is back', await ev(`!document.querySelector('.dbg-bar') && !document.querySelector('.cm-debug-line') && !document.getElementById('out-body').hidden`));
  await run('debug.point'); // المؤشر لسا على السطر 4: بنشيل النقطة
  await sleep(100);
  check('debugger: removing the point leaves no gutter and nothing saved', await ev(`!document.querySelector('.cm-bp-gutter') && !(localStorage.getItem('nahj.bp') || '').includes('فحص-التتبع')`));
}
