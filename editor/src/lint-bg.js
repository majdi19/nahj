// قطعة «الفحص بالخلفية»: فحص ملف كبير على الخيط الرئيسي كان يوقّف الكتابة. الملف الصغير بينفحص فورًا زي قبل، والكبير
// بيروح لعامل (check-worker.js). النتيجة بتنعرض بس إذا نص المحرر لسا هو نفسه اللي انفحص: ما في تشخيص قديم بمكان غلط.
// طلب واحد على العامل بكل مرة، ومن اللي مستنّيين بكل محرر الأحدث بس. إذا العامل ما اشتغل بنرجع للفحص المباشر.
export const BIG_DOC = 20000; // محارف
const GIVE_UP_MS = 20000;

export function createLinter({ checkSync, off = false, url = './check-worker.js' }) {
  let worker = null, busy = null, timer = 0, nextId = 0, broken = off || typeof Worker === 'undefined';
  const latest = new WeakMap(); // محرر → رقم آخر طلب
  const waiting = new Map(); // محرر → طلب مستنّي دوره
  const live = (job) => latest.get(job.view) === job.id && job.view.state.doc === job.doc;
  const direct = (job) => job.done(checkSync(job.doc.toString()));

  function settle(diags) {
    clearTimeout(timer);
    const job = busy; busy = null;
    if (job && diags && live(job)) job.done(diags);
    pump();
  }
  /** العامل خرب: نسكّره. always = ما بينحمّل أصلًا، فكل الفحوصات الجاية مباشرة */
  function drop(always) {
    clearTimeout(timer);
    worker?.terminate(); worker = null;
    if (always) broken = true;
    const job = busy; busy = null;
    return job;
  }
  function spawn() {
    worker = new Worker(url);
    worker.onmessage = (e) => {
      if (!busy || e.data.id !== busy.id) return;
      if (e.data.error === undefined) { settle(e.data.diags); return; }
      const job = drop(false);
      if (live(job)) direct(job);
      pump();
    };
    worker.onerror = (e) => {
      e.preventDefault?.();
      const job = drop(true);
      if (job && live(job)) direct(job);
      pump();
    };
  }
  function pump() {
    if (busy) return;
    for (const [view, job] of waiting) {
      waiting.delete(view);
      if (!live(job)) continue;
      if (broken) { direct(job); continue; }
      busy = job;
      try {
        if (!worker) spawn();
        worker.postMessage({ id: job.id, src: job.doc.toString() });
        // فحص ما بيرجع أبدًا: ما بنعيده على الخيط الرئيسي (بيعلّق الواجهة)، بنسكّر العامل بس
        timer = setTimeout(() => { drop(false); pump(); }, GIVE_UP_MS);
      } catch { drop(true); direct(job); continue; }
      return;
    }
  }
  return {
    /** done(diags) فورًا للملف الصغير، وبعدين للكبير (أو ولا مرة إذا النص تغيّر قبل النتيجة: الفحص الأحدث بيجيبها) */
    check(view, done) {
      const id = ++nextId;
      latest.set(view, id);
      waiting.delete(view);
      const job = { id, view, doc: view.state.doc, done };
      if (broken || job.doc.length <= BIG_DOC) { direct(job); return; }
      waiting.set(view, job);
      pump();
    },
    /** أي نتيجة لسا بالطريق لهالمحرر ما بتنعرض */
    cancel(view) { latest.set(view, ++nextId); waiting.delete(view); },
  };
}
