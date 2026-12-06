// الفحص بالخلفية (lint-bg.js) بعامل مزيّف، فالترتيب بإيدنا: نتيجة قديمة ما بتنعرض، الإلغاء، الأحدث بس بيستنى، وخراب العامل.
// تشغيل: node scripts/lint-bg-test.mjs   (بلا متصفح)
let bad = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${!ok && info ? '  ' + info : ''}`); if (!ok) bad++; };

let workers = [];
globalThis.Worker = class {
  constructor(url) { this.url = url; this.sent = []; this.dead = false; workers.push(this); }
  postMessage(m) { this.sent.push(m); }
  terminate() { this.dead = true; }
  /** جواب العامل على آخر طلب (أو على طلب بعينه) */
  reply(diags, m = this.sent.at(-1)) { this.onmessage({ data: { id: m.id, diags } }); }
};
const { createLinter, BIG_DOC } = await import('../src/lint-bg.js');

const doc = (text) => ({ length: text.length, toString: () => text });
const big = (tag) => doc(tag + 'x'.repeat(BIG_DOC));
const view = (d) => ({ state: { doc: d } });
const make = (o = {}) => { workers = []; const direct = []; const linter = createLinter({ checkSync: (src) => { direct.push(src.slice(0, 2)); return ['direct']; }, ...o }); return { linter, direct }; };
const run = (linter, v) => { const got = []; linter.check(v, (d) => got.push(d)); return got; };

{ // ملف صغير: فورًا وبلا عامل
  const { linter, direct } = make();
  const got = run(linter, view(doc('اطبع 1')));
  check('small file is checked at once, no worker', got.length === 1 && direct.length === 1 && workers.length === 0);
}
{ // ملف كبير: بالعامل، والنتيجة بتوصل
  const { linter, direct } = make();
  const v = view(big('a'));
  const got = run(linter, v);
  check('big file goes to the worker', got.length === 0 && direct.length === 0 && workers.length === 1 && workers[0].sent.length === 1);
  workers[0].reply(['one']);
  check('worker result arrives', got.length === 1 && got[0][0] === 'one');
}
{ // النص تغيّر قبل النتيجة: ما بتنعرض
  const { linter } = make();
  const v = view(big('a'));
  const got = run(linter, v);
  v.state = { doc: big('b') };
  workers[0].reply(['old']);
  check('result for a changed document is dropped', got.length === 0);
}
{ // إلغاء (تشغيل البرنامج)
  const { linter } = make();
  const v = view(big('a')), got = run(linter, v);
  linter.cancel(v);
  workers[0].reply(['late']);
  check('cancelled result is dropped', got.length === 0);
}
{ // طلب واحد بالمرة، ومن المستنّيين الأحدث بس
  const { linter } = make();
  const a = view(big('a'));
  const first = run(linter, a);
  a.state = { doc: big('b') };
  const second = run(linter, a);
  a.state = { doc: big('c') };
  const third = run(linter, a);
  check('one request in flight', workers[0].sent.length === 1);
  workers[0].reply(['a']);
  check('only the newest waiting request is sent', workers[0].sent.length === 2 && workers[0].sent[1].src.startsWith('c'), String(workers[0].sent.length));
  workers[0].reply(['c']);
  check('older answers never shown, newest shown', first.length === 0 && second.length === 0 && third.length === 1 && third[0][0] === 'c');
}
{ // محرران (شاشة مقسومة): الاثنين بيوصلهم جوابهم
  const { linter } = make();
  const a = view(big('a')), b = view(big('b'));
  const ga = run(linter, a), gb = run(linter, b);
  workers[0].reply(['A']);
  workers[0].reply(['B']);
  check('two editors each get their own result', ga[0]?.[0] === 'A' && gb[0]?.[0] === 'B');
}
{ // خطأ من الفحص نفسه: فحص مباشر، وعامل جديد للمرة الجاية
  const { linter, direct } = make();
  const a = view(big('a')), got = run(linter, a);
  workers[0].onmessage({ data: { id: workers[0].sent[0].id, error: 'trap' } });
  check('checker error falls back to a direct check', got.length === 1 && got[0][0] === 'direct' && direct.length === 1 && workers[0].dead);
  a.state = { doc: big('b') };
  run(linter, a);
  check('a new worker is started afterwards', workers.length === 2 && workers[1].sent.length === 1);
}
{ // العامل ما بينحمّل: من بعدها كله مباشر
  const { linter } = make();
  const a = view(big('a')), got = run(linter, a);
  workers[0].onerror({});
  a.state = { doc: big('b') };
  const again = run(linter, a);
  check('a worker that cannot load means direct checks from then on', got.length === 1 && again.length === 1 && workers.length === 1);
}
{ // ?lint=main
  const { linter, direct } = make({ off: true });
  const got = run(linter, view(big('a')));
  check('switched off: direct check, no worker', got.length === 1 && direct.length === 1 && workers.length === 0);
}
console.log(bad ? `${bad} FAILED` : 'ALL PASSED');
process.exit(bad ? 1 : 0);
