// تلميح الملف الفاضي (قطعة بتنشال، انظر قرارات/قطع.md): الملف الجديد كان صفحة بيضا ما بتقول شو تعمل. هلأ بيظهر سطر خافت بيروح أول ما تكتب حرف،
// وبيقول شو تكتب وبأي مفتاح تشغّل. ما في إعداد: للشيل شيل الاستدعاء من EXTS بـmain.js (أو افتح الصفحة بـ?hint=off).
import { placeholder } from '@codemirror/view';

/** lessonOf(): رقم الدرس بالتبويب الحالي أو 0. بالدرس التلميح ما بيقترح كود (كان «اطبع "مرحبا"» بيعارض مطلوب الدرس 1) */
const make = (lessonOf) => () => {
  const d = document.createElement('span');
  d.className = 'empty-hint';
  const n = lessonOf?.() || 0;
  const touch = matchMedia('(pointer: coarse)').matches; // على اللمس ما في Ctrl+Enter: الزر
  const k = document.createElement('kbd');
  k.dir = 'ltr'; k.textContent = 'Ctrl+Enter';
  if (n) {
    d.append(`اكتب هنا ما يطلبه الدرس ${n} تحت «المطلوب»، ثم `, ...(touch ? ['اضغط زر التشغيل ليُفحص.'] : ['اضغط ', k, ' ليُفحص.']));
    return d;
  }
  if (touch) { d.append('اكتب برنامجك هنا. جرّب: اطبع "مرحبا"، ثم اضغط زر التشغيل.'); return d; }
  d.append('اكتب برنامجك هنا. جرّب: اطبع "مرحبا"، ثم اضغط ', k, ' لتشغّله.');
  return d;
};

/** إضافة كودميرور: فاضية إذا off */
export const emptyHintExtension = (off = false, lessonOf = null) => (off ? [] : [placeholder(make(lessonOf))]);
