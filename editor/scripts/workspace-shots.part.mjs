// لقطات للمراجعة بالعين: 1280×800 و720 عرضًا، فاتح وداكن، لكل حالة مهمة. تُحفظ بـقرارات/لقطات-المحرر-6/ (تشغيل: --only=shots --shots)
export async function run(S) {
  const { ev, go, press, check, sleep, shot, size } = S;
  console.log('── لقطات ──');
  const seed = async () => {
    await ev(`__editor.dispatch({ changes: { from: 0, to: __editor.state.doc.length, insert: 'ليكن الاسم = "نهج"\\nاطبع "أهلا " + الاسم\\n-- تعليق\\nلكل س من 1 إلى 3\\n    اطبع س * 2' } })`);
    await ev(`document.getElementById('tab-new').click()`);
    await ev(`__editor.dispatch({ changes: { from: 0, insert: 'اطبع 7 / 2' } })`);
    await ev(`document.getElementById('tab-new').click()`);
    await sleep(200);
  };
  for (const [theme, w] of [['light', 1280], ['dark', 1280], ['light', 720], ['dark', 720]]) {
    const tag = `${theme}-${w}`;
    await size(w, 800); await go(`?first&theme=${theme}`, w);
    await seed();
    await ev(`window.__app.tabs.activate(window.__app.tabs.list()[0])`); await sleep(150);
    await ev(`window.__app.cons.stop()`); await ev(`window.__app.runProgram()`); await sleep(900);
    await shot(`01-tabs-${tag}`);
    // لوحة الأوامر
    await ev(`__editor.focus()`); await press('Ctrl+Shift+P'); await sleep(150);
    await ev(`(() => { const i = document.querySelector('.pal-in'); i.value = 'ملف'; i.dispatchEvent(new Event('input')); })()`); await sleep(150);
    await shot(`02-palette-${tag}`);
    await press('Escape'); await sleep(100);
    // شاشة مقسومة
    if (w >= 900) {
      await ev(`__editor.focus()`); await press('Ctrl+\\'); await sleep(300);
      await shot(`03-split-${tag}`);
      await press('Ctrl+\\'); await sleep(150);
    }
    // المستكشف
    await ev(`__editor.focus()`); await press('Ctrl+B'); await sleep(250);
    await shot(`04-explorer-${tag}`);
    await press('Ctrl+B'); await sleep(100);
    // قائمة المظهر السريعة + الإعدادات
    await ev(`document.getElementById('btn-look').click()`); await sleep(200);
    await shot(`05-quick-menu-${tag}`);
    await ev(`document.getElementById('btn-look').click()`);
    await press('Ctrl+,'); await sleep(250);
    await shot(`06-settings-${tag}`);
    await press('Escape'); await sleep(100);
    // مكان الناتج تحت المحرر
    if (w >= 900) {
      await ev(`window.__app.layout.togglePanel()`); await sleep(300);
      await shot(`07-output-bottom-${tag}`);
      await ev(`window.__app.layout.togglePanel()`); await sleep(150);
    }
    // أوضاع إضافية
    if (w >= 900) for (const t of ['sepia', 'contrast', 'contrast-light']) { await ev(`window.__app.settings.set({ theme: '${t}' })`); await sleep(250); await shot(`08-theme-${t}-${tag}`); }
    await ev(`window.__app.settings.reset(); window.__app.settings.set({ theme: '${theme}' })`);
    // وضع التركيز
    await ev(`__editor.focus()`); await press('Alt+Z'); await sleep(250);
    await shot(`09-zen-${tag}`);
    await press('Escape'); await sleep(100);
    // حوار الإغلاق
    await ev(`(window.__p = window.__app.tabs.close(window.__app.tabs.list()[0]), 0)`); await sleep(300);
    await shot(`10-close-dialog-${tag}`);
    await ev(`document.querySelector('.dlg [data-choice=cancel]')?.click()`);
  }
  check('screenshots taken', true);
}
