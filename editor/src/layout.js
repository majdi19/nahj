// التخطيط: الفاصل القابل للسحب بين المحرر والناتج (جنب بعض أو فوق وتحت)، ومكان لوحة الناتج، ووضع التركيز.
export function initLayout({ root, settings, divider, app, onResize }) {
  const narrow = matchMedia('(max-width: 720px)');
  /** التخطيط الحالي أفقي (الناتج جنب المحرر)؟ */
  const sideBySide = () => settings.state.panel === 'side' && !narrow.matches;
  const key = () => (sideBySide() ? 'split' : 'splitBottom');
  const paint = () => {
    const side = sideBySide(), v = settings.state[key()];
    divider.setAttribute('aria-orientation', side ? 'vertical' : 'horizontal');
    divider.setAttribute('aria-valuenow', String(v));
    divider.setAttribute('aria-valuemin', '25'); divider.setAttribute('aria-valuemax', side ? '80' : '85');
    divider.setAttribute('aria-label', side ? 'تغيير عرض المحرر' : 'تغيير ارتفاع المحرر');
    divider.title = 'اسحب لتغيير الحجم، أو استعمل الأسهم · Enter يعيد الحجم الافتراضي';
  };
  settings.subscribe(paint); narrow.addEventListener('change', paint); paint();

  let dragging = false;
  const fromPointer = (e) => {
    const r = app.getBoundingClientRect();
    // بالواجهة العربية المحرر على اليمين: حصته = المسافة من الحافة اليمنى
    const pct = sideBySide() ? ((r.right - e.clientX) / r.width) * 100 : ((e.clientY - r.top) / r.height) * 100;
    settings.set({ [key()]: Math.round(pct) });
  };
  // المتابعة على النافذة (مش على الفاصل): تشتغل حتى لو ما ثبّت المتصفح المؤشر على الفاصل
  const move = (e) => { fromPointer(e); onResize?.(); };
  const stop = () => { if (!dragging) return; dragging = false; divider.classList.remove('drag'); window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', stop); window.removeEventListener('pointercancel', stop); onResize?.(); };
  divider.addEventListener('pointerdown', (e) => {
    dragging = true; divider.classList.add('drag'); e.preventDefault();
    try { divider.setPointerCapture(e.pointerId); } catch { /* ما بيأثر */ }
    window.addEventListener('pointermove', move); window.addEventListener('pointerup', stop); window.addEventListener('pointercancel', stop);
  });
  divider.addEventListener('keydown', (e) => {
    const k = key(), side = sideBySide();
    const more = side ? 'ArrowLeft' : 'ArrowDown', less = side ? 'ArrowRight' : 'ArrowUp';
    if (e.key === more) settings.set({ [k]: settings.state[k] + 2 });
    else if (e.key === less) settings.set({ [k]: settings.state[k] - 2 });
    else if (e.key === 'Enter' || e.key === 'Home') settings.resetKey(k);
    else return;
    e.preventDefault(); onResize?.();
  });

  // وضع التركيز: المحرر وحده. لا يُحفظ (كل فتح من الأول)
  const zen = {
    get on() { return root.dataset.zen === 'on'; },
    set(v) { if (v) root.dataset.zen = 'on'; else delete root.dataset.zen; onResize?.(); },
    toggle() { zen.set(!zen.on); },
  };
  return { zen, sideBySide, togglePanel: () => settings.set({ panel: settings.state.panel === 'side' ? 'bottom' : 'side' }) };
}
