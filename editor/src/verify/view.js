// رسم نتيجة البرهان (report.js)، مشترك بين أمر «تحقّق» و«العرض». ملف التنسيق verify.css بيتحمّل أول استعمال.
export const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

export const BADGES = { proved: 'مُثبت', failed: 'فيه ثغرة', unknown: 'تعذّر إثباته', empty: 'لا شيء يُفحص', error: 'لا نتيجة' };
export const badge = (kind, text = BADGES[kind]) => el('strong', 'sv-badge ' + kind, text);

export function loadStyle() {
  if (document.querySelector('link[data-verify]')) return;
  const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href: './verify.css' });
  link.dataset.verify = '';
  document.head.append(link);
}

/** علامة القسمة («/» «//» «/=») بسطر عربي بتنرسم معكوسة متل المحرر (.op-div بـstyle.css)؛ اللي جوّا نص بين اقتباس بيضل.
 *  هون ومش appendMirrored من lang-mode.js: هداك بيجرّ CodeMirror كله لقطعة اللوحة. */
const division = (text) => text.split(/("(?:[^"\\]|\\.)*"|\/\/|\/=|\/)/).map((part, i) => (i % 2 && part[0] === '/' ? el('span', 'op-div', part) : part));

/** صفوف النتيجة. onWhere(line, col): كبسة على «السطر N» */
export function reportRows(rows, onWhere) {
  return rows.map((row) => {
    if (row.line) {
      const b = el('button', 'link sv-where', `السطر ${row.line}`);
      b.type = 'button'; b.dataset.show = 'where'; b.onclick = () => onWhere(row.line, row.col);
      return b;
    }
    const p = el('p', 'sv-row ' + (row.cls || ''));
    p.dir = 'rtl';
    // قيمة سالبة بالمثال المضاد («= -1»): معزولة، وإلا بالسطر العربي بتطلع «1-»
    p.append(...row.text.split(/(?<== )(-[0-9]+)/).map((part, i) => (i % 2 ? [Object.assign(el('bdi', '', part), { dir: 'ltr' })] : division(part))).flat());
    return p;
  });
}

/** المشاكل وأماكنها بس (بلا ✓ ولا خلاصة): هاد اللي بيضل معروض بعد ما يتغيّر النص */
export const problemRows = (rows) => rows.filter((r, i) => /sv-(bad|unsure)/.test(r.cls || '') || (r.line && /sv-(bad|unsure)/.test(rows[i - 1]?.cls || '')));
