// محتوى «تعلّم» (قرارات/تصميم-المحرر-3-ديسمبر.md، WP-C): صفحة وحدة بتنزل بلوحة عمود اليسار (learn.js من WP-B هو المكان).
// فوق: «كمّل الدرس N من 12» والدروس الـ12 بتقدّمها. بعدين الأمثلة: «برامج تبنيها» أول، وبعدها «ميزات اللغة».
// وبالآخر بطاقة «جولة في دقيقتين» (العرض القديم). كبسة على درس أو مثال بتفتحه وبترجع لـ«الناتج».
// main.js: learn.mount((box) => mountLearnPage(box, ctx)). بترجع دالة بتنعاد بكل فتح (التقدّم بيتغيّر بين الفتحات).

export function mountLearnPage(box, o) {
  const { el, lessons, EXAMPLES, openExample, startTour, showOutput } = o;
  const LESSONS = lessons?.LESSONS ?? [], N = LESSONS.length;
  const button = (cls, fn) => { const b = el('button', cls); b.type = 'button'; b.onclick = fn; return b; };
  const goLesson = (id) => { showOutput(); lessons.go(id); };

  /** أول درس ما خلص، أو 0 إذا خلصوا كلهم */
  const nextLesson = () => { const done = lessons.progress.done; return LESSONS.find((s) => !done.includes(s.id))?.id || 0; };

  function lessonsSection() {
    const { done } = lessons.progress, next = nextLesson();
    const sec = el('section', 'lr-sec lr-lessons'); sec.setAttribute('aria-label', 'الدروس');
    const head = el('div', 'lr-head');
    head.append(el('h2', 'lr-h', 'الدروس'), el('span', 'lr-count', `أنهيت ${done.length} من ${N}`));
    const go = next ? button('primary lr-continue', () => goLesson(next)) : button('lr-continue lr-done', () => goLesson(1));
    go.textContent = next ? (done.length ? `تابع الدرس ${next} من ${N}` : `ابدأ الدرس 1 من ${N}`) : 'أنهيت كل الدروس. عُد إلى الدرس 1';
    const bar = el('div', 'lr-bar'); bar.setAttribute('role', 'progressbar');
    bar.setAttribute('aria-valuemin', '0'); bar.setAttribute('aria-valuemax', String(N)); bar.setAttribute('aria-valuenow', String(done.length));
    bar.setAttribute('aria-label', 'تقدّم الدروس');
    const fill = el('i'); fill.style.inlineSize = (done.length / N) * 100 + '%'; bar.append(fill);
    const list = el('ol', 'lr-list');
    for (const s of LESSONS) {
      const isDone = done.includes(s.id), open = s.id === 1 || isDone || done.includes(s.id - 1);
      const b = button('lr-lesson' + (isDone ? ' done' : '') + (s.id === next ? ' cur' : ''), () => goLesson(s.id));
      b.disabled = !open;
      b.append(el('span', 'lr-n', String(s.id)), el('span', 'lr-t', s.title), el('span', 'lr-st', isDone ? 'مكتمل' : open ? '' : 'مقفل'));
      b.title = `الدرس ${s.id} من ${N}: ${s.title}` + (isDone ? ' (مكتمل)' : open ? '' : ' (يُفتح بعد الدرس ' + (s.id - 1) + ')');
      b.setAttribute('aria-label', b.title);
      if (s.id === next) b.setAttribute('aria-current', 'step');
      const li = el('li'); li.append(b); list.append(li);
    }
    sec.append(head, go, bar, list);
    return sec;
  }

  function exampleRow(e) {
    const b = button('row', () => { openExample(e); showOutput(); });
    b.append(el('span', 'num', e.num), el('span', 'ttl', e.title), el('span', 'dsc', e.desc));
    return b;
  }
  function examplesSection() {
    const sec = el('section', 'lr-sec lr-examples'); sec.id = 'examples'; sec.setAttribute('aria-label', 'أمثلة');
    const list = el('div', 'rows'); list.id = 'examples-list';
    const groups = [['برامج تبنيها', EXAMPLES.filter((e) => e.kind === 'build')], ['ميزات اللغة', EXAMPLES.filter((e) => e.kind !== 'build')]];
    for (const [title, xs] of groups) {
      if (!xs.length) continue;
      list.append(el('h3', 'lr-sub', title), ...xs.map(exampleRow));
    }
    sec.append(el('h2', 'lr-h', 'أمثلة'), list);
    return sec;
  }
  function tourCard() {
    const b = button('lr-tour', () => { showOutput(); startTour(); });
    b.append(el('strong', '', 'جولة في دقيقتين'), el('span', 'dsc', 'برنامج قصير يسير أمامك ليريك ما تستطيعه لغة نهج.'));
    return b;
  }

  function render() {
    box.replaceChildren(...[lessons && lessonsSection(), examplesSection(), startTour && tourCard()].filter(Boolean));
    box.scrollTop = 0;
    box.querySelector('.lr-continue, #examples-list .row')?.focus({ preventScroll: true });
  }
  render();
  return render;
}

/** «أمثلة»: نفس الصفحة، بس نازلة للأمثلة والمؤشر على أول مثال */
export function scrollToExamples(box) {
  box.querySelector('#examples')?.scrollIntoView({ block: 'start' });
  box.querySelector('#examples-list .row')?.focus({ preventScroll: true });
}
