import assert from 'node:assert/strict';
import test from 'node:test';
import { x64Runner } from '../src/x64-run.js';

const refusal = { unsupported: true, buildLog: 'رفض: خارج الجزء المدعوم في x64: مثال [X031]' };
const source = 'اطبع "نهج"';
const name = 'تجربة.nahj';

function use(options) {
  const events = [];
  let translated = null;
  let interpreted = null;
  let resolveBuild;
  const build = new Promise((resolve) => { resolveBuild = resolve; });
  const engine = {
    isDesktop: true,
    x64Info: async () => ({ exists: true }),
    getLimit: () => 1000,
    startX64(hooks) {
      translated = hooks;
      return { done: build, stop: () => events.push('stop-x64') };
    },
    startRun(hooks) {
      interpreted = hooks;
      events.push('interpreter');
      return {
        done: new Promise((resolve) => { interpreted.resolve = resolve; }),
        answer: (text) => events.push(text),
        stop: () => events.push('stop-interpreter'),
      };
    },
    ...options,
  };
  const run = x64Runner({ engine, libs: ['عملية'], path: null })({
    name, src: source, onOut: (s) => events.push(s), onAsk: () => events.push('ask'),
    onStatus: () => {},
  });
  const next = () => new Promise((resolve) => setImmediate(resolve));
  return { run, events, resolveBuild, next, translated: () => translated, interpreted: () => interpreted };
}

test('one interpreter launch before any native execution, with interactive I/O', async () => {
  const s = use();
  await s.next();
  s.resolveBuild(refusal);
  await s.next();
  const interpreter = s.interpreted();
  assert.equal(interpreter.name, name);
  assert.equal(interpreter.src, source);
  interpreter.onAsk();
  s.run.answer('جواب');
  interpreter.onOut('ناتج');
  interpreter.resolve({ ok: true });
  assert.deepEqual(s.events, ['interpreter', 'ask', 'جواب', 'ناتج']);
  assert.match((await s.run.done).note.title, /بمفسّر نهج/);
});

test('compiler failure retains the compiler message', async () => {
  const s = use();
  s.resolveBuild({ buildLog: 'تعذّر تشغيل المترجم' });
  const r = await s.run.done;
  assert.equal(r.note.code, 'تعذّر تشغيل المترجم');
  assert.equal(s.interpreted(), null);
});

test('a started executable is never replayed', async () => {
  const s = use();
  await s.next();
  s.translated().onBuilt();
  s.resolveBuild({ code: 2, errorLog: 'خطأ وقت التشغيل' });
  const r = await s.run.done;
  assert.equal(r.note.code, 'خطأ وقت التشغيل');
  assert.equal(s.interpreted(), null);
});

test('stop during translation defeats even a subsequent unsupported result', async () => {
  const s = use();
  await s.next();
  s.run.stop();
  s.resolveBuild(refusal);
  assert.equal((await s.run.done).stopped, true);
  assert.deepEqual(s.events, ['stop-x64']);
});

test('stop after switching goes to the interpreter, and its diagnostic survives', async () => {
  const s = use();
  s.resolveBuild(refusal);
  await s.next();
  s.run.stop();
  const diags = [{ code: 'X017', message: 'الوحدة غير موجودة' }];
  s.interpreted().resolve({ ok: false, stopped: true, diags });
  const r = await s.run.done;
  assert.equal(r.stopped, true);
  assert.equal(r.diags, diags);
  assert.equal(r.note.code, refusal.buildLog);
  assert.deepEqual(s.events, ['interpreter', 'stop-interpreter']);
});
