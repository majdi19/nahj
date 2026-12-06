// لوحة الملفات (مستكشف). بالمتصفح: الملفات المفتوحة والمسودات والنسخ السابقة والأمثلة (ما في وصول لمجلدات الجهاز).
// بسطح المكتب: مجلد يختاره المستخدم (أمر pick_folder)، وكل التصفح والفتح بأوامر تاوري صغيرة تشتغل جوّا المجلد بس (src-tauri/src/folder.rs).
// اللوحة ما بتلمس عنصر برّا صندوقها: كل شي بيجي عبر callbacks من main.js.
import { putName } from './filename.js';
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export function initExplorer({ root, tabs, backups, examples, openExample, openBackup, openFolderFile, desktop, invoke, onToggle }) {
  const body = root.querySelector('.ex-body'), title = root.querySelector('.ex-title');
  let open = false, folder = null, err = '';
  const kids = new Map();     // rel → [{name, rel, dir}]
  const expanded = new Set(); // rel لمجلدات مفتوحة

  function row(cls, label, { hint, mark, level = 0, onClick, role = 'treeitem', expandedState } = {}) {
    const b = el('div', 'ex-row ' + cls); b.setAttribute('role', role); b.tabIndex = -1;
    b.style.paddingInlineStart = 10 + level * 14 + 'px';
    if (expandedState !== undefined) b.setAttribute('aria-expanded', String(expandedState));
    const tw = el('span', 'ex-tw', expandedState === undefined ? '' : expandedState ? '▾' : '◂');
    const name = el('span', 'ex-name', label);
    if (expandedState === undefined) putName(name, label); // ملف (المجلد اسمه كما هو)
    b.append(tw, name);
    if (hint) b.append(el('small', 'ex-hint', hint));
    if (mark) { const d = el('i', 'dot'); d.title = 'تغييرات غير محفوظة'; b.append(d); }
    b.addEventListener('click', () => { onClick?.(); });
    return b;
  }
  const section = (name) => { const s = el('div', 'ex-sec', name); s.setAttribute('role', 'presentation'); return s; };

  function renderBrowser() {
    body.append(section('مفتوحة'));
    for (const t of tabs.list()) body.append(row('ex-tab' + (t === tabs.active ? ' cur' : ''), t.name, { mark: t.dirty, onClick: () => tabs.activate(t) }));
    const bk = backups();
    if (bk.length) {
      body.append(section('مسودات ونسخ سابقة'));
      for (const b of bk) {
        const first = (b.text.split('\n').find((l) => l.trim()) || '').trim().slice(0, 36);
        body.append(row('ex-bk', b.name || 'بدون عنوان.nahj', { hint: first, onClick: () => openBackup(b) }));
      }
    }
    body.append(section('أمثلة'));
    for (const e of examples) body.append(row('ex-ex', e.name, { onClick: () => openExample(e) }));
  }

  async function list(rel) {
    if (kids.has(rel)) return kids.get(rel);
    const r = await invoke('list_folder', { rel });
    kids.set(rel, r);
    return r;
  }
  async function toggleDir(rel) {
    err = '';
    try {
      if (expanded.has(rel)) expanded.delete(rel);
      else { await list(rel); expanded.add(rel); }
    } catch (e) { err = String(e?.message || e); }
    render();
  }
  async function pick() {
    err = '';
    try {
      const f = await invoke('pick_folder');
      if (f) { folder = f.name; kids.clear(); expanded.clear(); await list(''); }
    } catch (e) { err = String(e?.message || e); }
    render();
  }
  async function openRel(rel) {
    err = '';
    try { const f = await invoke('open_in_folder', { rel }); await openFolderFile(f); }
    catch (e) { err = String(e?.message || e); render(); }
  }
  function tree(rel, level) {
    for (const e of kids.get(rel) || []) {
      if (e.dir) {
        const on = expanded.has(e.rel);
        body.append(row('ex-dir', e.name, { level, expandedState: on, onClick: () => toggleDir(e.rel) }));
        if (on) tree(e.rel, level + 1);
      } else body.append(row('ex-file', e.name, { level, onClick: () => openRel(e.rel) }));
    }
  }
  function renderDesktop() {
    const pickBtn = el('button', 'txt ex-pick', folder ? 'غيّر المجلد…' : 'اختر مجلدًا…'); pickBtn.type = 'button'; pickBtn.onclick = pick;
    body.append(pickBtn);
    if (folder) { body.append(section(folder)); if (!kids.get('')?.length) body.append(el('div', 'ex-empty', 'لا توجد ملفات نهج في هذا المجلد')); tree('', 0); }
    else body.append(el('div', 'ex-empty', 'اختر مجلد مشاريعك لتتصفّحه هنا. لا يُفتح إلا ما بداخله.'));
    body.append(section('مفتوحة'));
    for (const t of tabs.list()) body.append(row('ex-tab' + (t === tabs.active ? ' cur' : ''), t.name, { mark: t.dirty, onClick: () => tabs.activate(t) }));
  }
  function render() {
    if (!open) return;
    const keep = document.activeElement?.closest?.('.ex-row') ? [...body.children].indexOf(document.activeElement.closest('.ex-row')) : -1;
    body.replaceChildren();
    title.textContent = desktop ? 'الملفات والمجلد' : 'الملفات';
    if (desktop) renderDesktop(); else renderBrowser();
    if (err) { const a = el('div', 'ex-err', err); a.setAttribute('role', 'alert'); body.prepend(a); }
    const rows = [...body.querySelectorAll('.ex-row')];
    (rows[keep - (err ? 1 : 0)] || body.querySelector('.ex-row.cur') || rows[0])?.setAttribute('tabindex', '0');
  }
  body.addEventListener('keydown', (e) => {
    const rows = [...body.querySelectorAll('.ex-row')], i = rows.indexOf(e.target.closest('.ex-row'));
    if (i < 0) return;
    const go = (j) => { rows.forEach((r) => (r.tabIndex = -1)); const r = rows[Math.max(0, Math.min(rows.length - 1, j))]; r.tabIndex = 0; r.focus(); };
    if (e.key === 'ArrowDown') { e.preventDefault(); go(i + 1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); go(i - 1); }
    else if (e.key === 'Home') { e.preventDefault(); go(0); }
    else if (e.key === 'End') { e.preventDefault(); go(rows.length - 1); }
    else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); rows[i].click(); }
    else if (e.key === 'ArrowLeft' && rows[i].getAttribute('aria-expanded') === 'false') { e.preventDefault(); rows[i].click(); } // اليسار = فتح (الواجهة عربية)
    else if (e.key === 'ArrowRight' && rows[i].getAttribute('aria-expanded') === 'true') { e.preventDefault(); rows[i].click(); }
  });
  return {
    get isOpen() { return open; },
    open() { open = true; root.hidden = false; render(); onToggle?.(true); },
    close() { open = false; root.hidden = true; onToggle?.(false); },
    refresh: render,
    /** للاختبار: مصدر مجلد جاهز */
    pick,
  };
}
