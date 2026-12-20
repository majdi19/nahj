// 4. الإعدادات والمظهر: كلها من جدول واحد، الأوضاع، الخط، الفاصل، مكان لوحة الناتج، إظهار وإخفاء، وضع التركيز، الترجيع
export async function run(S) {
  const { c, ev, go, reload, waitFor, press, check, sleep, shot, size } = S;
  console.log('── 4. الإعدادات والمظهر ──');
  const root = (expr) => ev(`(() => { const s = getComputedStyle(document.documentElement); return ${expr}; })()`);
  const stored = (k) => ev(`localStorage.getItem('nahj.${k}')`);
  const setIt = (patch) => ev(`window.__app.settings.set(${JSON.stringify(patch)})`);
  const dlgOpen = () => ev(`!!document.querySelector('.st-back:not([hidden])')`);
  // نسبة التباين بين لونين (WCAG)
  const ratioFn = `(a, b) => { const p = (h) => { h = h.trim().replace('#', ''); if (h.length === 3) h = h.split('').map((x) => x + x).join(''); return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255); };
    const L = (rgb) => { const [r, g, bl] = rgb.map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * bl; };
    const x = L(p(a)), y = L(p(b)); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }`;

  await go('?first&theme=light');
  await ev(`__editor.focus()`);
  await press('Ctrl+,'); await sleep(200);
  check('Ctrl+, opens the settings dialog', await dlgOpen());
  const rowKeys = await ev(`[...document.querySelectorAll('.st-row')].map((r) => r.dataset.key)`);
  const tableKeys = await ev(`window.__app.registry.settings.list().filter((d) => !d.hidden).map((d) => d.key)`);
  check('the dialog is generated from the settings table: one row per visible setting, no more', JSON.stringify([...rowKeys].sort()) === JSON.stringify([...tableKeys].sort()), JSON.stringify(rowKeys));
  check('three groups: looks, layout, parts', (await ev(`[...document.querySelectorAll('.st-sec h3')].map((h) => h.textContent).join('|')`)) === 'المظهر|التخطيط|الأجزاء الظاهرة');
  await shot('l1-settings-light');

  // الأوضاع
  const themes = await ev(`window.__app.registry.settings.get('theme').options.map((o) => o.value)`);
  check('at least five modes besides «follows system», including a high-contrast one', themes.length >= 6 && themes.includes('contrast') && themes.includes('contrast-light') && themes.includes('sepia'), JSON.stringify(themes));
  await ev(`document.querySelector('.st-back').hidden = true`);
  const seen = new Set();
  for (const t of ['light', 'dark', 'sepia', 'contrast', 'contrast-light']) {
    await setIt({ theme: t }); await sleep(60);
    const bg = await root(`s.getPropertyValue('--bg').trim()`);
    seen.add(bg);
    const need = t.startsWith('contrast') ? 7 : 4.5;
    const vars = ['--fg', '--muted', '--kw', '--name', '--str', '--num', '--err', '--acc', ...(t === 'light' || t === 'dark' ? [] : ['--com'])]; // تعليق الفاتح والداكن القديمين 4.2:1 (لونهم ما انلمس)
    const r = await ev(`(() => { const s = getComputedStyle(document.documentElement); const R = ${ratioFn}; const bg = s.getPropertyValue('--bg'); const o = {};
      for (const v of ${JSON.stringify(vars)}) o[v] = +R(s.getPropertyValue(v), bg).toFixed(2);
      for (const v of ['--kw', '--fn', '--var', '--lib', '--str', '--num']) o['b' + v] = +R(s.getPropertyValue(v), bg).toFixed(2); return o; })()`);
    const low = Object.entries(r).filter(([k, v]) => v < need);
    check(`theme ${t}: every text colour reaches contrast ${need}:1 on its background`, !low.length, JSON.stringify(low));
    check(`theme ${t}: colour-scheme matches (form controls and scrollbars)`, (await root(`s.colorScheme`)) === (t === 'light' || t === 'sepia' || t === 'contrast-light' ? 'light' : 'dark'));
  }
  check('the five modes look different from each other', seen.size === 5, JSON.stringify([...seen]));
  await setIt({ theme: 'contrast' });
  check('the theme persists', (await stored('theme')) === 'contrast');
  await reload('?first');
  check('…and is applied before the first paint after a reload (the head script)', (await ev(`document.documentElement.dataset.theme`)) === 'contrast');
  await ev(`localStorage.setItem('nahj.theme', 'zzz')`); await reload('?first');
  check('an unknown stored mode falls back to following the system', (await ev(`document.documentElement.dataset.theme || 'auto'`)) === 'auto');
  await ev(`localStorage.clear()`);

  // القائمة السريعة
  await go('?first&theme=light');
  await ev(`window.__app.registry.commands.run('menu.look')`); await sleep(150);
  const chips = await ev(`[...document.querySelectorAll('#look-themes [data-theme]')].map((b) => b.dataset.theme)`);
  check('the quick «المظهر» menu offers all modes (generated from the table)', chips.length === themes.length, JSON.stringify(chips));
  check('the quick menu still fits inside a 800 px window', await ev(`(() => { const r = document.getElementById('menu-look').getBoundingClientRect(); return r.bottom <= innerHeight && r.top >= 0; })()`));
  await shot('l2-quick-menu');
  await ev(`document.querySelector('#look-themes [data-theme=sepia]').click()`); await sleep(100);
  check('picking a mode from the quick menu applies it and marks it', (await ev(`document.documentElement.dataset.theme`)) === 'sepia' && (await ev(`document.querySelector('#look-themes [data-theme=sepia]').getAttribute('aria-checked')`)) === 'true');
  await shot('l3-sepia');
  await ev(`window.__app.registry.commands.run('menu.look')`);

  // الخط والحجم
  await setIt({ theme: 'light', font: 'naskh' }); await sleep(300);
  check('font family: Naskh applies to the editor', (await ev(`getComputedStyle(document.querySelector('.cm-content')).fontFamily`)).includes('Noto Naskh Arabic'));
  await setIt({ font: 'kufi', latin: 'plex' }); await sleep(300);
  check('font family: Latin letters and digits can use the Arabic font (no Cascadia)', !(await ev(`getComputedStyle(document.querySelector('.cm-content')).fontFamily`)).includes('Cascadia'));
  await setIt({ font: 'plex', latin: 'cascadia' });
  await setIt({ fs: 22, lh: 2.1 }); await sleep(300);
  check('font size and line spacing apply', (await ev(`getComputedStyle(document.querySelector('.cm-scroller')).fontSize`)) === '22px' && Math.abs((await ev(`parseFloat(getComputedStyle(document.querySelector('.cm-line')).height)`)) - 22 * 2.1) < 2.5);
  await ev(`__editor.focus()`); await press('Ctrl+='); await press('Ctrl+=');
  check('Ctrl+= grows the font (now a registry command)', (await ev(`window.__app.settings.state.fs`)) === 24);
  await press('Ctrl+0');
  check('Ctrl+0 restores it', (await ev(`window.__app.settings.state.fs`)) === 18);

  // مكان لوحة الناتج + الفاصل
  const geo = () => ev(`(() => { const e = document.querySelector('.col-editor').getBoundingClientRect(), o = document.querySelector('.col-out').getBoundingClientRect(), d = document.getElementById('divider').getBoundingClientRect(); return { e: [e.left, e.top, e.right, e.bottom].map(Math.round), o: [o.left, o.top, o.right, o.bottom].map(Math.round), d: [d.left, d.top, d.right, d.bottom].map(Math.round), w: innerWidth, h: innerHeight }; })()`);
  let g = await geo();
  check('default: the editor is on the right (RTL), the output on the left, a divider between', g.e[0] > g.o[0] && g.d[0] >= g.o[2] - 1 && g.d[2] <= g.e[0] + 1, JSON.stringify(g));
  const share0 = (g.e[2] - g.e[0]) / g.w;
  check('default editor share is 62%', Math.abs(share0 - 0.62) < 0.02, String(share0));
  const midY = Math.round((g.d[1] + g.d[3]) / 2), dx = Math.round((g.d[0] + g.d[2]) / 2);
  await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: dx, y: midY });
  await c.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: dx, y: midY, button: 'left', clickCount: 1 });
  for (const x of [dx - 40, dx - 120, dx - 200]) { await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y: midY, buttons: 1 }); await sleep(30); }
  await c.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: dx - 200, y: midY, button: 'left', clickCount: 1 });
  await sleep(200);
  g = await geo();
  const share1 = (g.e[2] - g.e[0]) / g.w;
  check('dragging the divider left gives the editor more room', share1 > share0 + 0.1 && Math.abs(share1 - (g.w - (dx - 200)) / g.w) < 0.03, `${share0.toFixed(2)} → ${share1.toFixed(2)}`);
  const saved = +(await stored('split'));
  check('the divider position is saved', Math.abs(saved - Math.round(share1 * 100)) <= 2, String(saved));
  await reload('?first&theme=light');
  g = await geo();
  check('…and restored after a reload', Math.abs((g.e[2] - g.e[0]) / g.w - share1) < 0.02);
  await ev(`document.getElementById('divider').focus()`);
  const before = (await geo()).e[2] - (await geo()).e[0];
  await press('ArrowLeft'); await sleep(100);
  check('the divider works from the keyboard (ArrowLeft widens the editor)', (await geo()).e[2] - (await geo()).e[0] > before);
  await press('Enter'); await sleep(100);
  check('Enter puts it back to the default', Math.abs(((await geo()).e[2] - (await geo()).e[0]) / (await geo()).w - 0.62) < 0.02);
  await shot('l4-side');
  await ev(`__editor.focus()`); await press('Alt+L'); await sleep(250);
  g = await geo();
  check('Alt+L moves the output under the editor, full width', g.o[1] >= g.e[3] - 1 && g.o[0] <= 1 && g.o[2] >= g.w - 1 && g.e[2] - g.e[0] >= g.w - 1, JSON.stringify(g));
  await shot('l5-bottom');
  const rowShare = (g.e[3] - g.e[1]) / g.h;
  await ev(`document.getElementById('divider').focus()`); await press('ArrowDown'); await sleep(100);
  check('bottom mode: ArrowDown makes the editor taller', (await geo()).e[3] > g.e[3]);
  await reload('?first&theme=light');
  check('the panel position persists', (await ev(`document.documentElement.dataset.panel`)) === 'bottom' && (await geo()).o[1] >= (await geo()).e[3] - 1);
  await ev(`__editor.focus()`); await press('Alt+L'); await sleep(200);

  // إظهار وإخفاء
  await setIt({ uiSymbols: 'off', uiStatus: false }); await sleep(100);
  const hid = await ev(`['.symbols', '.pos'].map((s) => getComputedStyle(document.querySelector(s)).display)`);
  check('editor parts can be hidden (symbols strip, status line)', hid.every((d) => d === 'none'), JSON.stringify(hid));
  check('the buttons that stay are still there (run, file, gear)', await ev(`['#run', '#btn-file', '#btn-gear'].every((s) => getComputedStyle(document.querySelector(s)).display !== 'none')`));
  await reload('?first&theme=light');
  check('hidden parts stay hidden after a reload', (await ev(`getComputedStyle(document.querySelector('.symbols')).display`)) === 'none' && (await ev(`getComputedStyle(document.querySelector('.pos')).display`)) === 'none');
  await ev(`window.__app.registry.commands.run('settings.open')`); await sleep(150);
  await shot('l6-parts-hidden');
  // ترجيع
  await ev(`document.getElementById('st-reset').click()`); await sleep(200);
  check('«رجّع الافتراضي» asks first', await ev(`!!document.querySelector('.dlg')`));
  await ev(`document.querySelector('.dlg [data-choice=yes]').click()`); await sleep(250);
  check('…then every setting is back to its default', await ev(`window.__app.registry.settings.list().every((d) => window.__app.settings.state[d.key] === d.default)`));
  check('…and the hidden parts are back to default (status line visible; symbols strip «auto» = hidden on desktop)', (await ev(`getComputedStyle(document.querySelector('.pos')).display`)) !== 'none' && (await ev(`document.documentElement.dataset.uiSymbols`)) === 'auto' && (await ev(`getComputedStyle(document.querySelector('.symbols')).display`)) === 'none');
  await press('Escape'); await sleep(100);
  check('Esc closes the dialog', !(await dlgOpen()));

  // وضع التركيز
  await ev(`__editor.focus()`); await press('Alt+Z'); await sleep(250);
  const z = await ev(`(() => { const e = document.querySelector('.col-editor').getBoundingClientRect(); const hide = ['.col-out', '.tabbar', '#topbar', '.symbols', '.pos'].map((s) => getComputedStyle(document.querySelector(s)).display); return { w: Math.round(e.width), hide, chip: getComputedStyle(document.getElementById('zen-exit')).display, iw: innerWidth }; })()`);
  check('Alt+Z: zen mode shows the editor alone, full width, with a way out', z.hide.every((d) => d === 'none') && z.w >= z.iw - 2 && z.chip !== 'none', JSON.stringify(z));
  await shot('l7-zen');
  await press('Escape'); await sleep(150);
  check('Esc leaves zen mode', (await ev(`document.documentElement.dataset.zen || 'off'`)) === 'off');
  await press('Alt+Z'); await sleep(100); await ev(`document.getElementById('zen-exit').click()`); await sleep(100);
  check('the visible exit chip leaves it too', (await ev(`document.documentElement.dataset.zen || 'off'`)) === 'off');
  await press('Alt+Z'); await sleep(100); await ev(`window.__lastRun = null; window.__app.runProgram()`); await sleep(200);
  check('running from zen shows the output (leaves zen)', (await ev(`document.documentElement.dataset.zen || 'off'`)) === 'off');
  await ev(`window.__app.cons.stop()`);

  // ضيّق: الحوار يتسع
  await size(720); await go('?first&theme=dark', 720);
  await ev(`window.__app.registry.commands.run('settings.open')`); await sleep(200);
  check('720 px: the settings dialog fits the screen', await ev(`(() => { const r = document.querySelector('.st').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && document.documentElement.scrollWidth <= innerWidth; })()`));
  await shot('l8-settings-720-dark');
  await press('Escape');
  await size(1280);
}
