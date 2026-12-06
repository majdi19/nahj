#!/usr/bin/env python3
"""يبني «مترجم.nahj» من مصادره (ولا مرة بيتعدّل بالإيد):

  1. المحلّل اللفظي والنحوي من «مفسر.nahj» نفسه (من أوله لحد قسم المترجم للأوامر)
  2. دوال الأسماء من «مفسر.nahj» (جدول الجاهزة، شكل «ال»، السالب)
  3. «مكتبة_التشغيل.py» (مع «جداول_العناقيد.txt») كنص نهج جوّا دالة
  4. «توليد.nahj»
  5. سطر المدخل

  python ابنِ.py          يكتب مترجم.nahj
  python ابنِ.py --فحص    يفشل إذا الملف المكتوب مش مطابق للمصادر
"""
import os
import sys

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))
ENTRY = "قل ترجم " + m.ENTRY_INPUT


def part(lines, start, end):
    """الأسطر من سطر البداية (ضمنًا) لسطر النهاية (بلا). كل علامة لازم تطلع مرة وحدة."""
    def find(prefix):
        hits = [i for i, line in enumerate(lines) if line.startswith(prefix)]
        if len(hits) != 1:
            raise SystemExit("العلامة «%s» طلعت %d مرة بمفسر.nahj" % (prefix, len(hits)))
        return hits[0]

    a = 0 if start is None else find(start)
    return "\n".join(lines[a:find(end)]).rstrip() + "\n"


def runtime():
    text = m.read(os.path.join(HERE, "مكتبة_التشغيل.py"))
    for line in m.read(os.path.join(HERE, "جداول_العناقيد.txt")).splitlines():
        name, ranges = line.split(" ", 1)
        mark = '"@' + name + '@"'
        if text.count(mark) != 1:
            raise SystemExit("العلامة %s ناقصة بمكتبة التشغيل" % mark)
        text = text.replace(mark, '"' + ranges + '"')
    return text


def build(parser_source=None, codegen=None, library=None):
    if parser_source is None:
        parser_source = m.read(os.path.join(HERE, "مفسر.nahj"))
    if codegen is None:
        codegen = m.read(os.path.join(HERE, "توليد.nahj"))
    if library is None:
        library = runtime()
    lines = parser_source.split("\n")
    pieces = [
        "-- ملف مولّد بـ«ابنِ.py». لا تعدّله: عدّل «مفسر.nahj» أو «توليد.nahj» أو «مكتبة_التشغيل.py».\n",
        part(lines, None, "-- ===================== المترجم: من الشجرة لأوامر"),
        part(lines, "-- مدخل الدالة الجاهزة", "-- أخطاء الأسماء والإسناد"),
        "-- ===================== مكتبة التشغيل (بايثون) =====================\n"
        "عرّف مكتبة_التشغيل\n    أرجع " + m.host.literal(library) + "\n",
        codegen.rstrip() + "\n",
        ENTRY + "\n",
    ]
    return "\n".join(pieces)


WASM_COMPILER = os.path.join(HERE, "مترجم_wasm.nahj")


def build_wasm():
    """مترجم wasm: نفس المحلّل، وحل الأسماء مقصوص من «توليد.nahj» (بلا نسخة تانية)، و«توليد_wasm.nahj».

  يشتغل بـ python ابنِ.py --wasm
    """
    parser = m.read(os.path.join(HERE, "مفسر.nahj")).split("\n")
    shared = m.read(os.path.join(HERE, "توليد.nahj")).split("\n")
    pieces = [
        "-- ملف مولّد بـ«ابنِ.py --wasm». لا تعدّله: عدّل «مفسر.nahj» أو «توليد.nahj» أو «توليد_wasm.nahj».\n",
        part(parser, None, "-- ===================== المترجم: من الشجرة لأوامر"),
        part(parser, "-- مدخل الدالة الجاهزة", "-- أخطاء الأسماء والإسناد"),
        # الجداول والأدوات وحل الأسماء
        part(shared, "-- ===== جداول ثابتة", "-- ===== التعابير"),
        part(shared, "عرّف منطقي_أكيد", "-- تعبير لازم يطلع"),
        part(shared, "عرّف هو_المنقول", "-- الوسيط بلا حرف جر لأول"),
        m.read(os.path.join(HERE, "توليد_wasm.nahj")).rstrip() + "\n",
        ENTRY + "\n",
    ]
    return "\n".join(pieces)


RT_FILES = ["أعداد_كبيرة.nahj", "عشرية.nahj", "توزيع_أعداد.nahj", "مدخل_أعداد.nahj"]


def build_rtmode():
    """مترجم «وحدة التشغيل»: مترجم wasm ومعه «توليد_wasm_تشغيل.nahj»، ومدخله «ترجم_تشغيل»."""
    base = build_wasm()
    assert base.endswith(ENTRY + "\n")
    extra = m.read(os.path.join(HERE, "توليد_wasm_تشغيل.nahj")).rstrip()
    return base[: -len(ENTRY) - 1] + extra + "\nقل ترجم_تشغيل " + m.ENTRY_INPUT + "\n"


def main(argv):
    if "--rtmode" in argv:
        # يترجم ملفات التشغيل لـ«تشغيل_أعداد.nw» (بيتحمّل بـ NAHJ_RUNTIME_WASM)
        source = "\n".join(m.read(os.path.join(HERE, "تشغيل-نهج", n)) for n in RT_FILES)
        r = m.host.run_program(m.lang0_program(source, build_rtmode()), 120)
        if r.returncode != 0:
            print(r.stderr.decode("utf-8", "replace")[:1500])
            return 1
        target = os.path.join(HERE, "تشغيل_أعداد.nw")
        m.write_bytes(target, r.stdout)
        print("تشغيل_أعداد.nw: %d بايت" % len(r.stdout))
        return 0
    wasm = "--wasm" in argv
    text = build_wasm() if wasm else build()
    target = WASM_COMPILER if wasm else m.COMPILER
    name = os.path.basename(target)
    if "--فحص" in argv:
        current = m.read(target) if os.path.exists(target) else ""
        if current != text:
            print("%s مش محدّث: شغّل python ابنِ.py%s" % (name, " --wasm" if wasm else ""))
            return 1
        print("%s مطابق لمصادره" % name)
        return 0
    m.write_bytes(target, text.encode("utf-8"))
    print("%s: %d سطر، %d بايت" % (name, text.count("\n"), len(text.encode("utf-8"))))
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
