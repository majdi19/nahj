// «شغّل» لبرنامج يستعمل مكتبة ليست في مفسّر المحرر (مثل «نافذة»): بسطح المكتب نترجمه بمترجم x64 المشحون بجانب «مِداد»
// ونشغّل الناتج (src-tauri/src/x64.rs، وفيه اسم ملف المترجم). بالمتصفح والتليفون، أو إن غاب المترجم: رسالة تقول كيف يعمل.
import { SPELLINGS } from './generated-words.js';

// المكتبات الموجودة داخل مترجم x64 وحده. الأولى تفتح نافذة، فلا مهلة لبرنامجها.
const WINDOW_LIB = 'نافذة';
export const X64_LIBS = [WINDOW_LIB, 'عملية', 'عمّال'];

const norm = (w) => w.replace(/[ً-ْـ]/g, '');

/** أسماء مكتبات x64 التي يستوردها البرنامج (سطر استيراد في أول العمود، كما يقبلها المترجم). */
export function x64Libs(src) {
  const use = SPELLINGS('kw.use').map(norm);
  const known = new Map(X64_LIBS.map((n) => [norm(n), n]));
  const found = new Set();
  for (const line of src.replace(/^﻿/, '').split(/\r\n?|\n/)) {
    const m = /^(\S+)[ \t]+(\S+)[ \t]*(?:--.*)?$/.exec(norm(line));
    if (m && use.includes(m[1]) && known.has(m[2])) found.add(known.get(m[2]));
  }
  return [...found];
}

const base = { ok: false, stdout: '', diags: [], ms: 0, timedOut: false, stopped: false, truncated: false, launchError: null, needsInput: false };
const what = (libs) => (libs.length > 1 ? 'المكتبات ' : 'مكتبة ') + libs.map((l) => `«${l}»`).join('، ');

/**
 * يرجّع «مشغّلًا» بشكل engine.startRun، تستعمله ورقة الناتج: { done, answer, stop }.
 * o: { engine, libs, path (ملف البرنامج المحفوظ أو null), runLabel, stopLabel, save() }
 * النتيجة قد تحمل: note { title, help, code, button, act, done } و label (سطر النهاية).
 */
export function x64Runner(o) {
  const { engine, libs } = o;
  return ({ name, src, onOut, onAsk, onStatus }) => {
    let live = null, stopped = false, built = false;
    const done = (async () => {
      const message = (note) => ({ ...base, note, label: 'لم يعمل' });
      if (!engine.isDesktop) {
        return message({
          title: 'هذا البرنامج لا يعمل في المتصفح',
          help: `يستعمل البرنامج ${what(libs)}، وهي تعمل بمترجم x64 على ويندوز فقط. احفظ الملف، ثم افتحه في «مِداد» لسطح مكتب ويندوز واضغط «${o.runLabel}».`,
          button: 'احفظ الملف', act: () => o.save(),
        });
      }
      const info = await engine.x64Info().catch(() => ({ exists: false }));
      if (!info.exists) {
        const stem = name.replace(/\.[^.]+$/, '');
        const command = `nahj-x64.exe "${name}" "${stem}.exe"`;
        return message({
          title: 'مترجم x64 غير موجود',
          help: `يستعمل البرنامج ${what(libs)}، فلا يشغّله مفسّر المحرر، بل مترجم x64. والملف «nahj-x64.exe» غير موجود في مجلد «مِداد». أعد تثبيت «مِداد» ليعود إلى مكانه. وإن كان المترجم في مجلد آخر فاحفظ البرنامج، ثم ترجمه من سطر الأوامر وشغّل الملف الناتج:`,
          code: command, button: 'انسخ الأمر', done: 'نُسخ', act: () => navigator.clipboard.writeText(command),
        });
      }
      if (stopped) return { ...base, stopped: true };
      onStatus('يُترجَم البرنامج بمترجم x64…');
      let kept = '';
      live = engine.startX64({
        src, name, path: o.path,
        limitMs: libs.includes(WINDOW_LIB) ? 0 : engine.getLimit(),
        onOut,
        onBuilt: () => {
          built = true;
          onStatus(libs.includes(WINDOW_LIB)
            ? `يعمل البرنامج في نافذته. أغلق النافذة لإنهائه، فيظهر هنا ما طبعه. زر «${o.stopLabel}» يقطعه فورًا، وقد يضيع ما لم يظهر.`
            : 'يعمل البرنامج بعد ترجمته بمترجم x64.');
        },
        onKept: (dir) => { kept = dir; },
      });
      const r = await live.done;
      if (stopped && !built) return { ...base, stopped: true, ms: r.ms };
      if (r.unsupported && !built) {
        // لم يبدأ أي برنامج مترجم؛ تشغيل المصدر بالمفسّر هنا لا يعيد تنفيذ البرنامج.
        onStatus('لم يدعم مترجم x64 جزءًا من البرنامج. جارٍ التشغيل بمفسّر نهج…');
        live = engine.startRun({ src, name, onOut, onAsk });
        const interpreted = await live.done;
        const note = interpreted.ok
            ? { title: 'شُغّل البرنامج بمفسّر نهج.' }
          : { title: 'انتقل مِداد إلى المفسّر بعد رفض مترجم x64.', code: r.buildLog };
        return { ...interpreted, note };
      }
      if (r.buildLog != null) {
        return { ...base, ms: r.ms, label: 'لم تنجح الترجمة', note: { title: 'تعذّرت ترجمة البرنامج بمترجم x64', code: r.buildLog } };
      }
      // البرنامج المترجم يجمع ما يطبعه ويرسله عند انتهائه، فلا نَعِد بأن ما طُبع قبل القطع ظاهر
      if (r.timedOut) {
        const secs = Math.round(engine.getLimit() / 1000);
        return { ...base, ms: r.ms, label: `توقّف بعد ${secs} ث`, note: { title: `توقّف البرنامج بعد ${secs} ثوانٍ`, help: 'الأرجح أنّ فيه حلقة لا تنتهي. وقد لا يظهر ما طبعه قبل التوقف.' } };
      }
      const failed = !r.stopped && !r.truncated && !r.launchError && r.code !== 0;
      let note = null;
      if (failed) note = { title: 'توقّف البرنامج بخطأ', help: r.errorLog ? '' : `رمز الخروج: ${(r.code ?? 0) >>> 0}`, code: r.errorLog };
      else if (kept) note = { title: 'بقيت ملفات كتبها البرنامج', help: 'البرنامج غير محفوظ في ملف، فبقي ما كتبه في هذا المجلد:', code: kept, calm: true };
      return { ...base, ...r, ok: !failed && !r.stopped && !r.truncated && !r.launchError, note, label: failed ? 'توقّف بخطأ' : null };
    })().catch((e) => ({ ...base, launchError: String(e?.message || e) }));
    return {
      done,
      answer(text) { live?.answer?.(text); },
      stop() { stopped = true; live?.stop(); },
    };
  };
}
