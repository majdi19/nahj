// حوار صغير بالتطبيق (بدل confirm الخام): عنوان ونص وأزرار. Esc = إلغاء، Tab بيدور جوّاه، والتركيز بيرجع لمكانه.
// askChoice({ title, body, choices: [{ id, label, primary?, danger? }] }) → Promise<id | null>
export function askChoice({ title, body, choices }) {
  return new Promise((resolve) => {
    const back = document.activeElement;
    const wrap = Object.assign(document.createElement('div'), { className: 'dlg-back' });
    const box = Object.assign(document.createElement('div'), { className: 'dlg', role: 'alertdialog' });
    box.setAttribute('aria-modal', 'true'); box.dir = 'rtl';
    const h = Object.assign(document.createElement('h2'), { textContent: title, id: 'dlg-t' });
    const p = Object.assign(document.createElement('p'), { textContent: body || '', id: 'dlg-b' });
    box.setAttribute('aria-labelledby', 'dlg-t'); box.setAttribute('aria-describedby', 'dlg-b');
    const row = Object.assign(document.createElement('div'), { className: 'dlg-row' });
    const done = (v) => { wrap.remove(); document.removeEventListener('keydown', onKey, true); if (back?.isConnected) back.focus(); resolve(v); };
    const btns = choices.map((c) => {
      const b = Object.assign(document.createElement('button'), { type: 'button', textContent: c.label, className: c.primary ? 'primary' : c.danger ? 'danger' : 'txt-btn' });
      b.dataset.choice = c.id; b.onclick = () => done(c.id);
      return b;
    });
    function onKey(e) {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); done(null); }
      else if (e.key === 'Tab') {
        const i = btns.indexOf(document.activeElement);
        e.preventDefault(); e.stopPropagation();
        btns[(i + (e.shiftKey ? btns.length - 1 : 1)) % btns.length].focus();
      } else if (e.key === 'Enter' && !btns.includes(document.activeElement)) { e.preventDefault(); e.stopPropagation(); btns.find((b, i) => choices[i].primary)?.click(); }
      else e.stopPropagation();
    }
    document.addEventListener('keydown', onKey, true);
    wrap.addEventListener('mousedown', (e) => { if (e.target === wrap) done(null); });
    row.append(...btns); box.append(h, p, row); wrap.append(box); document.body.append(wrap);
    (btns.find((b, i) => choices[i].primary) || btns[0]).focus();
  });
}
