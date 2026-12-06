#!/usr/bin/env python3
"""رقم النجاح 4: أخطاء مقصودة بمولّد الكود أو بمكتبة التشغيل (على نسخ بالذاكرة، الملفات ما بتتغيّر)،
والفحوص (الـ25 والفخاخ) لازم تمسكها كلها. كل نسخة معطوبة بتترجم على المحرك.

  python فحص_أخطاء_مزروعة.py [رقم...]
"""
import importlib
import os
import sys
import time

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))
build = importlib.import_module("ابنِ")
traps = importlib.import_module("فحص_فخاخ")

# (الوصف، الملف: توليد أو مكتبة، النص الأصلي، البديل)
BUGS = [
    ("القيمة الممسوكة ما بتنعلّم مشتركة (نسخ القوائم)", "توليد",
     'إذا (عنصر 1 من حلّ) == "var" فأرجع "_s(" + (عنصر 2 من حلّ) + ")"',
     'إذا (عنصر 1 من حلّ) == "var" فأرجع (عنصر 2 من حلّ)'),
    ("«<=» بتتولّد «<»", "توليد", "<=:_le ", "<=:_lt "),
    ("متغير الكتلة بياخد نفس اسم الرئيسي (نطاق الكتل)", "توليد",
     "            إذا عمق > 0\n                اسم_بايثون", "            إذا عمق > 100\n                اسم_بايثون"),
    ("تغيير جوّا تعبير بلا حماية للقراءة", "توليد",
     "ضع صح في مجموعة عند اسم_بايثون", "ليكن بلا_عمل = 0"),
    ("وسيط الدالة اللي بيتغيّر ما بينحسب ممسوك", "توليد",
     'أو (يحتوي كود على ("_own(" + وسيط + ")"))', ""),
    ("الموقع 0 مقبول", "مكتبة", "if i != 0 and 0 <= k < n:", "if -1 <= k < n:"),
    ("«//» العشرية متل بايثون مش متل المحرك", "مكتبة", "return _floor(x / y)", "return x // y"),
    ("المنطقي بيساوي الصحيح", "مكتبة",
     "        return a == b\n    return False\n", "        return a == b\n    return a == b\n"),
    ("حد التكرار 2000 بدل 1999", "مكتبة", "if _d >= 1999:", "if _d >= 2000:"),
    ("طباعة العشري الصغير بصيغة بايثون", "مكتبة", 'if "e" not in r:', "if True:"),
    ("_own ما بينسخ", "مكتبة", "return _L(x) if x.s else x", "return x"),
    ("التقريب لأقرب زوجي", "مكتبة", "if a - r >= 0.5:", "if a - r > 0.5 or (a - r == 0.5 and r % 2):"),
    # من هون: تحليل الاستعارة
    ("استعارة: المتغير الحي بينحسب ميت", "توليد",
     "            إذا مستعير ضمن (قيمة أصل_ من تعارض) فأرجع خطأ",
     "            إذا مستعير ضمن (قيمة أصل_ من تعارض) فأرجع صح"),
    ("استعارة: رجوع الحلقة منسي", "توليد",
     "ليكن عند_الرأس = عنصر 1 من داخلي", "ليكن عند_الرأس = قاموس فارغ"),
    ("استعارة: القراءة بنفس السطر منسية", "توليد",
     "            حيّة = ضمّ حيّة مع (عنصر 1 من أسماء_)\n            لكل هدف في عنصر 2 من أسماء_\n"
     "                أضف (قائمة هدف و حيّة) إلى سجلات\n",
     "            لكل هدف في عنصر 2 من أسماء_\n                أضف (قائمة هدف و حيّة) إلى سجلات\n"
     "            حيّة = ضمّ حيّة مع (عنصر 1 من أسماء_)\n"),
    ("استعارة: «تابع» متل الخروج من الحلقة", "توليد", "            حيّة = عند_تابع", "            حيّة = عند_توقف"),
    ("استعارة: بعد «توقف» ما في إشي حي", "توليد", "            حيّة = عند_توقف", "            حيّة = قاموس فارغ"),
    ("استعارة: المستعير اللي بيتغيّر مقبول", "توليد", "إذا مستعير ضمن تعارض أو ", "إذا "),
    ("استعارة: سلسلة الاستعارة مش متبوعة", "توليد", "                أضف أبعد إلى باقي", "                ليكن شبح = 0"),
    ("استعارة: رئيسي بتقراه دالة بيستعير", "توليد",
     'إذا مستعير == "" أو مستعير ضمن ممنوعة فتابع', 'إذا مستعير == "" فتابع'),
]


def mutate(text, old, new):
    if text.count(old) != 1:
        raise SystemExit("نص الخطأ المزروع طلع %d مرة: %r" % (text.count(old), old))
    return text.replace(old, new)


def mutant(bug):
    _, where, old, new = bug
    codegen = m.read(os.path.join(HERE, "توليد.nahj"))
    library = build.runtime()
    if where == "توليد":
        codegen = mutate(codegen, old, new)
    else:
        library = mutate(library, old, new)
    return build.build(codegen=codegen, library=library)


def caught_by_25(compile_file, expected):
    failures = 0
    for rel, path in m.programs_25():
        rc, code = compile_file(path)
        if rc != 0 or m.run_code(code) != expected[path]:
            failures += 1
    return failures


def main(argv):
    wanted = [int(a) for a in argv[1:]] or range(1, len(BUGS) + 1)
    m.RUN_TIMEOUT = 8
    expected = {path: m.run_nahj_file(path) for _, path in m.programs_25()}
    caught = 0
    for number in wanted:
        bug = BUGS[number - 1]
        compiler = mutant(bug)
        t = time.perf_counter()
        cache = {}

        def compile_file(path):
            if path not in cache:
                cache[path] = m.compile_on_lang0(m.read(path), compiler)
            return cache[path]

        by25 = caught_by_25(compile_file, expected)
        failed, accepted, _, _ = traps.check(compile_file)
        found = by25 + len(failed) + len(accepted)
        caught += found > 0
        print("%2d %s %-55s الـ25: %2d فشل | الفخاخ: %2d فشل (%s) | %.0f ث" % (
            number, "انمسك" if found else "ما انمسك", bug[0], by25, len(failed),
            "، ".join(name[:2] for name, *_ in failed[:6]), time.perf_counter() - t), flush=True)
    print("النتيجة: %d/%d انمسكت" % (caught, len(wanted)))
    return 0 if caught == len(wanted) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
