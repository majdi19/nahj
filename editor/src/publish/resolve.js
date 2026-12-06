// «انشر»: شو لازم ينحط بالصفحة مع البرنامج (كل «استخدم» لملف أو حزمة، وللنهاية)، وشو ما بينفع ينشر (رفض برسالة بتسمّيه).
// بلا DOM: القراءة من القرص والمحرّك بيجوا من برّا. ترتيب البحث نفس المحرك (lang0/src/packs.rs وinterp/modules.rs):
// وحدة جاهزة، ثم ملف جنب الملف اللي بيستخدمه، ثم «حزم/اسم» جنبه، ثم حزم أخت الحزمة، ثم «حزم» جنب المفسّر.
import { W, SPELLINGS } from '../generated-words.js';

/* global __DISK_LIBS__ */
const DISK_LIBS = __DISK_LIBS__; // أسماء مكتبتي النظام والمسارات (من lang0/pylib، وقت البناء)

export const PACK_DIR = 'حزم';
import { CANVAS_LIB } from '../canvas-lib.js';
const EXTS = ['l0', 'nahj', 'noon', 'نهج', 'نون']; // بترتيب المحرك لما يكون للاسم أكتر من ملف
const MAX_MODULE = 48 * 1024; // حد المحرك للملف المعطى من الذاكرة (MAX_PACK_BYTES)

export class Refusal extends Error {}

const strip = (s) => s.normalize('NFC').replace(/[\u064B-\u0652\u0640]/g, '');
const fold = (s) => strip(s).replace(/[أإآ]/g, 'ا').replace(/ة/g, '\u0647');
/** نص البرنامج بلا تعليقات، وكل نص بين علامتين صار "" (حتى ما تنحسب الكلمة اللي جوّا نص) */
const bare = (src) => strip(src.replace(/"(?:[^"\\\n]|\\.)*"?|(?:#|--)[^\n]*/g, (m) => (m[0] === '"' ? '""' : '')));

const alt = (list) => '(?:' + [...new Set(list.map(strip))].join('|') + ')';
const word = (body) => new RegExp('(?<![\\p{L}\\p{N}_])(?:' + body + ')(?![\\p{L}\\p{N}_])', 'u');
const said = (id) => alt(SPELLINGS(id));

function refuseCode(src, file) {
  const code = bare(src), has = (body) => word(body).test(code);
  const where = file ? `الملف «${file}»` : 'برنامجك';
  const useW = said('kw.use');
  const bridge = alt([W('lib.python.import'), W('lib.python.call'), W('lib.python.attr')]);
  if (has(bridge + '\\s+""')) throw new Refusal(`${where} ينادي بايثون، وبايثون لا يعمل داخل صفحة ويب. استبدل بهذا السطر دوال نهج الجاهزة وصدّر من جديد.`);
  const files = strip(W('mod.files'));
  const fileFns = alt(['lib.files.read', 'lib.files.read_lines', 'lib.files.write', 'lib.files.append', 'lib.files.exists'].map(W));
  if (has(useW + '\\s+' + files) || (has(said('kw.from') + '\\s+' + files) && has(fileFns))) {
    throw new Refusal(`${where} يستعمل «${W('mod.files')}»، والصفحة لا تقرأ ولا تكتب ملفات على جهاز من يفتحها. احذف هذا الجزء وصدّر من جديد.`);
  }
  const pins = alt([W('lib.arduino.output'), W('lib.arduino.input'), W('lib.arduino.pullup')]);
  if (has(said('ctx.every') + '\\s+' + said('ctx.moment')) || has(said('kw.on') + '\\s+' + pins)) {
    throw new Refusal(`${where} برنامج أردوينو، ويُحمَّل على اللوحة لا على صفحة ويب.`);
  }
}

const winParts = (p) => { const i = Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/')); return i < 0 ? ['', p] : [p.slice(0, i), p.slice(i + 1)]; };
const samePath = (a, b) => !!a && !!b && strip(a.replace(/\//g, '\\')).toLowerCase() === strip(b.replace(/\//g, '\\')).toLowerCase();
const stem = (name) => name.replace(/\.[^.]*$/, '');
const extOf = (name) => (/\.([^.]*)$/.exec(name)?.[1] ?? '').toLowerCase();
export const dirOf = (path) => (path ? winParts(path)[0] : '');

/**
 * src/path/name: البرنامج. tabs: [{ name, path, text }]. read(path) → نص أو null (سطح المكتب بس). exeDir: مجلد المفسّر.
 * engine: { check(src), usedModules(src), run(src) } (مفسّر الصفحة نفسه).
 * يرجّع [{ name (كما بالبرنامج), text, file (اسم الملف للرسائل) }] أو يرمي Refusal.
 */
export async function collectModules({ src, name, path, tabs = [], read, exeDir, engine }) {
  const modules = new Map(), libs = new Set();
  const queue = [{ src, file: '', dir: dirOf(path) }];

  async function locate(want, spellings, dir) {
    const fromDisk = async (folder, base) => {
      for (const n of spellings) for (const ext of EXTS) {
        const p = `${folder ? folder + '\\' : ''}${base(n)}.${ext}`;
        const open = tabs.find((t) => t.dirty && samePath(t.path, p)); // تغييرات ما انحفظت: اللي شايفه المستخدم
        if (open) return { text: open.text, key: p.toLowerCase(), file: open.name, dir: dirOf(p) };
        const text = read ? await read(p) : null;
        if (text != null) return { text, key: p.toLowerCase(), file: winParts(p)[1], dir: dirOf(p) };
      }
      return null;
    };
    const inPacks = (root) => fromDisk(root, (n) => `${PACK_DIR}\\${n}\\${n}`);
    if (read && dir) {
      const own = await fromDisk(dir, (n) => n);
      if (own) return own;
      const packed = await inPacks(dir);
      if (packed) return packed;
      const [root, last] = winParts(winParts(dir)[0]); // الملف جوّا «…/حزم/اسم»: تبعيته أخته بـ«…/حزم»
      if (fold(last) === fold(PACK_DIR)) { const sibling = await inPacks(root); if (sibling) return sibling; }
    } else {
      // بلا مجلد (المتصفح، أو برنامج لسا ما انحفظ): الألسنة المفتوحة باسمها
      const hits = tabs.filter((t) => EXTS.includes(extOf(t.name)) && strip(stem(t.name)) === want);
      if (hits.length > 1) throw new Refusal(`هناك أكثر من لسان باسم «${spellings[0]}»، ولا يُعرف أيّها تقصد. أغلق الزائد وصدّر من جديد.`);
      if (hits[0]) return { text: hits[0].text, key: 'tab:' + hits[0].name, file: hits[0].name, dir: '' };
    }
    return exeDir && read ? inPacks(exeDir) : null;
  }

  while (queue.length) {
    const item = queue.shift();
    const errors = engine.check(item.src).diags.filter((d) => d.severity !== 'warning');
    if (errors.length) {
      throw new Refusal(`في ${item.file ? `الملف «${item.file}»` : 'برنامجك'} خطأ في السطر ${errors[0].line}: ${errors[0].message}\nأصلحه وصدّر من جديد.`);
    }
    refuseCode(item.src, item.file);
    for (const used of engine.usedModules(item.src)) {
      const want = strip(used);
      const natives = ['mod.files', 'mod.math', 'mod.bits', 'mod.memory', 'mod.danger'].map((id) => fold(W(id)));
      if (natives.includes(fold(want))) continue; // وحدة جاهزة جوّا المحرك (والملفات انرفضت فوق)
      if (fold(want) === fold(CANVAS_LIB)) continue; // جوّا محرك الصفحة المنشورة نفسه
      const found = await locate(want, [...new Set([used, want])], item.dir);
      const before = modules.get(want);
      if (found) {
        if (before && before.key !== found.key) throw new Refusal(`هناك ملفان مختلفان باسم «${used}» (${before.file} و${found.file}). غيّر اسم أحدهما وصدّر من جديد.`);
        if (libs.has(want)) throw new Refusal(`«${used}» ملف ومكتبة جاهزة معًا. غيّر اسم الملف وصدّر من جديد.`);
        if (before) continue;
        if (new TextEncoder().encode(found.text).length > MAX_MODULE) throw new Refusal(`الملف «${found.file}» أكبر من 48 ألف بايت، وهذا حدّ الملف المستورد في الصفحة. قسّمه إلى ملفين.`);
        modules.set(want, { name: used, text: found.text, file: found.file, key: found.key });
        queue.push({ src: found.text, file: found.file, dir: found.dir });
        continue;
      }
      if (DISK_LIBS.some((n) => fold(n) === fold(want))) throw new Refusal(`«${used}» تتعامل مع ملفات الجهاز، وهذا لا يعمل في صفحة ويب.`);
      const codes = engine.run(`${W('kw.use')} ${used}\n`).diags.map((d) => d.code);
      if (codes.includes('X023')) throw new Refusal(`«${used}» من مكتبات بايثون، وبايثون لا يعمل داخل صفحة ويب.`);
      if (codes.includes('X017')) {
        throw new Refusal(read
          ? `الملف «${used}» الذي يستخدمه برنامجك غير موجود. ضعه بجانب برنامجك (واحفظ البرنامج في المجلد نفسه) وصدّر من جديد.`
          : `الملف «${used}» الذي يستخدمه برنامجك غير موجود. في المتصفح يجب أن يكون مفتوحًا في لسان: افتحه وصدّر من جديد.`);
      }
      if (before) throw new Refusal(`«${used}» ملف ومكتبة جاهزة معًا. غيّر اسم الملف وصدّر من جديد.`);
      libs.add(want);
    }
  }
  return [...modules.values()].map(({ name: n, text, file }) => ({ name: n, text, file }));
}
