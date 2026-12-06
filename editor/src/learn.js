// لوحة «تعلّم» بعمود اليسار. هالملف بس المكان: المحتوى بيركّبه صاحبه بـmount (WP-C: الدروس والأمثلة).
// العقد:
//   learn.mount((box, learn) => refresh?)  بتنادى مرة وحدة أول ما تنفتح اللوحة؛ box عنصر فاضي إله. إذا رجّعت دالة بتنادى بكل فتح بعدها.
//   openLearn()  من أي مكان: الأمر «learn» بالسجل، أو window.__app.openLearn().
export function createLearn({ panel, onOpen, onClose, focusEditor }) {
  let visible = false, build = null, built = false, refresh = null;
  const api = {
    box: panel,
    isOpen: () => visible,
    mount(fn) { build = fn; built = false; refresh = null; panel.replaceChildren(); if (visible) render(); },
    open() {
      const was = visible;
      visible = true; panel.hidden = false;
      onOpen?.();
      if (!was) render();
    },
    close(refocus) {
      if (!visible) return;
      visible = false; panel.hidden = true;
      onClose?.();
      if (refocus) focusEditor?.();
    },
  };
  function render() {
    if (!build) return;
    if (!built) { built = true; refresh = build(panel, api) || null; } else refresh?.();
  }
  panel.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); api.close(true); } });
  return api;
}
