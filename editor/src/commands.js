// أوامر المحرر الأساسية (كل زر وقائمة واختصار بيناديها بالرقم). الدوال الفعلية بتجي من main.js عبر ctx.
export function registerCommands(commands, ctx) {
  const add = (id, name, run, o = {}) => commands.add({ id, name, run, ...o });
  add('run', 'شغّل البرنامج', ctx.runProgram, { keys: ['Ctrl+Enter'], group: 'تشغيل', when: () => !ctx.cons.running && (!ctx.runBtn.disabled || ctx.game.active) });
  add('stop', 'أوقف البرنامج', () => ctx.stopProgram(), { group: 'تشغيل', when: () => ctx.cons.running || ctx.game.active });
  add('file.new', 'ملف جديد', ctx.newFile, { keys: ['Ctrl+N', 'Alt+N'], group: 'ملف' });
  add('tab.close', 'أغلق الملف الحالي', () => ctx.tabs.close(ctx.tabs.active), { keys: ['Ctrl+W', 'Alt+W'], group: 'ملف' });
  add('tab.next', 'الملف التالي', () => { ctx.tabs.step(1); ctx.view.focus(); }, { keys: ['Ctrl+Tab', 'Ctrl+PageDown'], group: 'ملف', when: () => ctx.tabs.list().length > 1 });
  add('tab.prev', 'الملف السابق', () => { ctx.tabs.step(-1); ctx.view.focus(); }, { keys: ['Ctrl+Shift+Tab', 'Ctrl+PageUp'], group: 'ملف', when: () => ctx.tabs.list().length > 1 });
  add('publish', 'صدّر ملفًا: صفحة واحدة تعمل بلا إنترنت', ctx.publish, { group: 'ملف' });
  add('file.open', 'افتح ملف…', ctx.openFile, { keys: ['Ctrl+O'], group: 'ملف' });
  add('file.save', 'احفظ', () => ctx.saveFile(false), { keys: ['Ctrl+S'], group: 'ملف' });
  add('file.saveas', 'احفظ باسم…', () => ctx.saveFile(true), { keys: ['Ctrl+Shift+S'], group: 'ملف' });
  // keyIn: الاختصار إلنا بس والمؤشر بنص المحرر أو سطر «نهج›»؛ بباقي الحقول بيضل تراجع المتصفح (keys.js)
  add('edit.undo', 'تراجع', ctx.undo, { keys: ['Ctrl+Z'], group: 'تحرير', keyIn: ctx.inCode });
  add('edit.redo', 'أعد ما تراجعت عنه', ctx.redo, { keys: ['Ctrl+Shift+Z', 'Ctrl+Y'], group: 'تحرير', keyIn: ctx.inCode });
  add('find', 'بحث بالملف', () => ctx.openSearch(), { group: 'تحرير' });
  add('form.toggle', 'صياغة: بدّل بين المختصرة والمسرودة', () => ctx.toggleForm(), { group: 'تحرير' });
  // مربعات الألوان (colour-picker.js): الكبس على المربع، أو هالأمر من لوحة المفاتيح
  add('colour.pick', 'اختيار اللون عند المؤشر', ctx.pickColour, { keys: ['Alt+C'], group: 'تحرير', keyIn: ctx.inEditor, when: ctx.hasColour });
  add('suggest.open', 'اقترح كلمات هنا (Ctrl+Space)', () => ctx.openSuggest(), { group: 'تحرير', when: () => ctx.settings.state.suggest });
  add('suggest.toggle', 'اقتراح الكلمات أثناء الكتابة: تشغيل أو إيقاف', () => ctx.settings.set({ suggest: !ctx.settings.state.suggest }), { group: 'تحرير' });
  add('guide', 'الدليل', () => ctx.guide.toggle(), { group: 'عرض' });
  // تبويبات عمود اليسار: بتفتح (ما بتقلب)
  add('output.show', 'اعرض الناتج', () => ctx.registry.panels.open('output'), { group: 'عرض' });
  add('learn', 'افتح «تعلّم»', () => { ctx.closeMenus(); ctx.registry.panels.open('learn'); }, { group: 'عرض' });
  add('guide.tab', 'اعرض الدليل', () => { if (!ctx.guide.isOpen()) ctx.guide.open(null); }, { group: 'عرض' });
  add('guide.word', 'دليل الكلمة التي تحت المؤشر', () => ctx.guide.f1(), { keys: ['F1'], group: 'عرض' });
  add('topy', 'حوّل إلى بايثون (تجريبي)', () => { ctx.closeMenus(); ctx.py.open(); }, { group: 'تشغيل' });
  add('theme.toggle', 'بدّل الوضع (فاتح وداكن)', ctx.toggleTheme, { group: 'مظهر' });
  add('examples', 'الأمثلة', () => { ctx.closeMenus(); ctx.openLearn('examples'); }, { group: 'عرض' });
  if (ctx.lessons) add('lessons', 'الدروس', () => ctx.lessons.toggle(), { group: 'عرض' });
  add('menu.file', 'قائمة ملف', () => ctx.popover('file'), { group: 'عرض' });
  add('menu.gear', 'قائمة الإعدادات والأدوات', () => ctx.popover('gear'), { group: 'عرض' });
  add('menu.look', 'المظهر: الوضع والخط والألوان', () => ctx.popover('look'), { group: 'مظهر' });
  add('console.toggle', 'الطرفية: جرّب سطرًا', () => ctx.toggleConsole(), { group: 'تشغيل' });
  add('settings.open', 'الإعدادات', () => ctx.settingsUI.open(), { keys: ['Ctrl+,'], group: 'مظهر' });
  add('view.zen', 'وضع التركيز (المحرر وحده)', () => ctx.layout.zen.toggle(), { keys: ['Alt+Z'], group: 'مظهر' });
  add('layout.panel', 'بدّل مكان الناتج (بجانب المحرر أو تحته)', () => ctx.layout.togglePanel(), { keys: ['Alt+L'], group: 'مظهر' });
  add('font.inc', 'كبّر الخط', () => ctx.settings.set({ fs: ctx.settings.state.fs + 1 }), { keys: ['Ctrl+=', 'Ctrl++'], group: 'مظهر' });
  add('font.dec', 'صغّر الخط', () => ctx.settings.set({ fs: ctx.settings.state.fs - 1 }), { keys: ['Ctrl+-', 'Ctrl+_'], group: 'مظهر' });
  add('font.reset', 'استعد حجم الخط', () => ctx.settings.resetKey('fs'), { keys: ['Ctrl+0'], group: 'مظهر' });
  add('split.toggle', 'قسّم الشاشة: ملفان متجاوران (أو أغلق التقسيم)', ctx.toggleSplit, { keys: ['Ctrl+\\', 'Alt+S'], group: 'عرض' });
  add('pane.other', 'انتقل إلى الجهة الأخرى', ctx.otherPane, { keys: ['Alt+2'], group: 'عرض', when: () => ctx.tabs.hasSplit() });
  add('explorer.toggle', 'لوحة الملفات (المستكشف)', () => ctx.registry.panels.toggle('explorer'), { keys: ['Ctrl+B'], group: 'عرض' });
  add('output.copy', 'انسخ الناتج', () => ctx.copyOutput(), { group: 'تشغيل', when: () => ctx.cons.hasOutput() });
  add('output.clear', 'امسح الناتج', () => ctx.cons.clearSheet(), { group: 'تشغيل', when: () => ctx.cons.hasOutput() });
}
