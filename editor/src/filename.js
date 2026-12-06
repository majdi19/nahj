// اسم الملف كما بيظهر. بجملة من اليمين، «بدون عنوان 2.nahj» كان بيبان «nahj.2 بدون عنوان». الحل: امتداد نهج «.nahj» (و«.noon» القديم)
// ما بيظهر (كل ملفاتنا منه)، وأي امتداد تاني (.l0 مثلًا) قطعة معزولة بعد الاسم، واتجاه الاثنين من حروف الاسم.
// الاسم المخزّن ما بيتغيّر (textContent بيضل الاسم الكامل)، بس شكله.
import { lineDir } from './lang-mode.js';

const HIDDEN = /^\.(nahj|noon)$/i;
const split = (name) => /^(.+)(\.[^.\\/ ]+)$/.exec(name)?.slice(1) ?? [name, ''];
const part = (tag, cls, text, dir) => { const e = document.createElement(tag); e.className = cls; e.dir = dir; e.textContent = text; return e; };

/** يكتب الاسم جوّا عنصر (لسان، ترويسة جهة، المستكشف، الفتح السريع). lead = علامة قبله مثل «• » */
export function putName(host, name, lead = '') {
  const [stem, ext] = split(name);
  host.classList.add('fn');
  host.classList.toggle('fn-noext', HIDDEN.test(ext));
  host.dir = lineDir(stem);
  host.replaceChildren(...(lead ? [lead] : []), part('bdi', 'fn-stem', stem, 'auto'), part('span', 'fn-ext', ext, 'ltr'));
  return host;
}
/** نفس الشكل كنص عادي (عنوان النافذة، حوار، رسالة) بعلامات عزل الاتجاه */
export function plainName(name) {
  const [stem, ext] = split(name);
  if (HIDDEN.test(ext)) return `\u2068${stem}\u2069`;
  return lineDir(stem) === 'ltr' ? `\u2066${name}\u2069` : `\u2067\u2068${stem}\u2069\u2066${ext}\u2069\u2069`;
}
