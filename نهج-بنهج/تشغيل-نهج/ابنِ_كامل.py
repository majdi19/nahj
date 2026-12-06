#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""يبني وحدة التشغيل الكاملة بنهج (أعداد + نصوص + قوائم + قواميس + طباعة) لـ«تشغيل_كامل.nw».

مترجم «وضع وحدة التشغيل» = مترجم wasm + «توليد_wasm_تشغيل.nahj» (من ملف جلسة الأعداد، بلا تعديل) مع إضافة أسطر لجدول_الخام
وجدول_التصدير (بتتولّد هون وبتنلزق بالنص، فما في نسخة تانية من الملف). ما بنغيّر ابنِ.py.
  python ابنِ_كامل.py
"""
import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
sys.stdout.reconfigure(encoding="utf-8")
build = importlib.import_module("ابنِ")
m = build.m

FILES = ["أعداد_كبيرة.nahj", "عشرية.nahj", "توزيع_أعداد.nahj", "مدخل_أعداد.nahj",
         "جداول_نصوص.nahj", "نصوص.nahj", "قوائم.nahj", "قواميس.nahj", "أخطاء_وطباعة.nahj", "توزيع_قيم.nahj", "توزيع_متعدد.nahj", "توزيع_حاويات.nahj"]
TARGET = os.path.join(HERE, "تشغيل_كامل.nw")

RAW = """خام_انسخ:raw_copy خام_نص:raw_text خام_بايتات_النص:raw_utf8 خام_هل_نص:raw_is_text خام_ثابت:raw_const خام_فشل:raw_fail







خام_هل_منطقي:raw_is_bool خام_قيمة_منطقي:raw_bool_val خام_هل_فراغ:raw_is_nil خام_هل_نتيجة:raw_is_result خام_نتيجة_نجاح:raw_res_ok
خام_نتيجة_قيمة:raw_res_val خام_عدم:raw_is_null خام_اطبع_سطر:raw_say_line""".split()

EXPORTS = """eq:توزيع_يساوي ne:توزيع_لا_يساوي lt:توزيع_أقل le:توزيع_أقل_أو_يساوي gt:توزيع_أكبر ge:توزيع_أكبر_أو_يساوي in:توزيع_ضمن
ceq:شرط_يساوي cne:شرط_لا_يساوي clt:شرط_أقل cle:شرط_أقل_أو_يساوي cgt:شرط_أكبر cge:شرط_أكبر_أو_يساوي cin:شرط_ضمن b:شرط_منطقي bool:توزيع_منطقي
s:توزيع_شارك own:توزيع_ملك key:توزيع_مفتاح lpush:توزيع_ادفع dpush:توزيع_ادفع_قاموس each:توزيع_كل alen:توزيع_طول_كل aget:توزيع_عنصر_كل
len:توزيع_طول item:توزيع_عنصر value:توزيع_قيمة text:توزيع_نص contains:توزيع_يحتوي replace:توزيع_استبدل chars:توزيع_أحرف keys:توزيع_مفاتيح
values:توزيع_قيم split:توزيع_قسم lines:توزيع_أسطر trim:توزيع_قص starts:توزيع_يبدأ ends:توزيع_ينتهي join:توزيع_ضم reversed:توزيع_معكوسة
sorted:توزيع_مرتبة sum:توزيع_مجموع avg:توزيع_متوسط max:توزيع_أكبر_قيمة min:توزيع_أصغر_قيمة first:توزيع_أول last:توزيع_آخر
typename:توزيع_نوع chr:توزيع_حرف append:توزيع_أضف remove:توزيع_احذف put:توزيع_ضع sortin:توزيع_رتب revin:توزيع_اعكس
fail_depth:توزيع_موت unset:توزيع_موت is_list:توزيع_هل_قائمة""".split()
for n in range(0, 17):
    EXPORTS += ["lst_%d:دخل_lst_%d" % (n, n), "say_%d:دخل_say_%d" % (n, n), "cat_%d:دخل_cat_%d" % (n, n), "die_%d:دخل_die_%d" % (n, n)]
    if n % 2 == 0:
        EXPORTS.append("dct_%d:دخل_dct_%d" % (n, n))


def patched_rt_generator():
    text = m.read(os.path.join(ROOT, "توليد_wasm_تشغيل.nahj"))
    tail = "خام_ضرب_غيره:raw_js_mul\""
    assert tail in text
    text = text.replace(tail, "خام_ضرب_غيره:raw_js_mul " + " ".join(RAW) + "\"", 1)
    marker = '"neg:دخل_سالب"'
    assert marker in text
    text = text.replace(marker, marker + " و " + " و ".join('"%s"' % e for e in EXPORTS), 1)
    # the number pieces export «add» and «mul»; the full runtime takes lists first
    for old, new in (('"add:دخل_جمع"', '"add:توزيع_جمع_كل"'), ('"mul:دخل_ضرب"', '"mul:توزيع_ضرب_كل"')):
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text.rstrip()


def main():
    base = build.build_wasm()
    assert base.endswith(build.ENTRY + "\n")
    compiler = base[: -len(build.ENTRY) - 1] + patched_rt_generator() + "\nقل ترجم_تشغيل " + m.ENTRY_INPUT + "\n"
    source = "\n".join(m.read(os.path.join(HERE, n)) for n in FILES)
    r = m.host.run_program(m.lang0_program(source, compiler), 300)
    if r.returncode != 0:
        print(r.stderr.decode("utf-8", "replace")[:3000])
        return 1
    m.write_bytes(TARGET, r.stdout)
    print("تشغيل_كامل.nw: %d بايت" % len(r.stdout))
    return 0


if __name__ == "__main__":
    sys.exit(main())
