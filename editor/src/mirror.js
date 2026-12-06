// نسخة ثانية من الشغل بـIndexedDB. كروم بيأخّر كتابة localStorage على القرص وبيحدّ عدد مرّاتها، فقتل المتصفح (أو انقطاع
// الكهربا) كان يضيّع كل اللي انكتب بعد آخر دفعة، ولو كان المحرر «حفظه». IndexedDB بينكتب فورًا. عند الفتح: المفتاح اللي
// نسخته هون أحدث من ختمه بـlocalStorage بيرجع. إذا localStorage انمسح (ما في ختم) ما بنرجّع إشي.
const KEYS = ['tabs', 'backups', 'lessons'];
let db = null;

const done = (req) => new Promise((res) => { req.onsuccess = () => res(req.result); req.onerror = () => res(null); });
// الفتح نفسه بيبلّش من index.html (window.__nahjDb) قبل تحميل main.js؛ هون بنستنّاه بس
function open() {
  return new Promise((res) => {
    setTimeout(() => res(null), 1000); // متصفح معلّق: المحرر بيفتح بدونها
    (window.__nahjDb || Promise.resolve(null)).then(res);
  });
}

/** لازم تخلص قبل أي قراءة من التخزين */
export async function restoreMirror() {
  try {
    db = await open();
    if (!db) return;
    for (const k of KEYS) {
      const rec = await done(db.transaction('m').objectStore('m').get(k));
      const at = Number(localStorage.getItem('nahj.at.' + k));
      if (!rec || !at || !(rec.at > at)) continue;
      localStorage.setItem('nahj.' + k, rec.v);
      localStorage.setItem('nahj.at.' + k, String(rec.at));
    }
  } catch { /* التخزين مسكّر أو مليان: بنكمّل باللي موجود */ }
}

/** بعد كل كتابة ناجحة بـlocalStorage */
export function mirrorSet(k, v) {
  if (!KEYS.includes(k)) return;
  const at = Date.now();
  try {
    localStorage.setItem('nahj.at.' + k, String(at));
    db?.transaction('m', 'readwrite', { durability: 'strict' }).objectStore('m').put({ v, at }, k);
  } catch { /* النسخة الأساسية انكتبت */ }
}
