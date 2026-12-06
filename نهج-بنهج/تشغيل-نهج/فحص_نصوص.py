#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""فحص قطعة النصوص (نصوص.nahj) مقابل المحرك lang0.

لكل حالة (حالات_نصوص.py): برنامج «أصلي» بيستعمل دوال المحرك الجاهزة (عدد، قسم، استبدل ...)، وبرنامج «قطعة» بيستعمل دوال
«نصوص.nahj» على بدائل الاختبار (بايتات = قوائم أعداد). الاتنين بيتشغّلوا على lang0 ولازم stdout يتطابق حرفيًا.
حالات الفشل (ERROR_CASES): لازم الاتنين يفشلوا برمز خروج غير صفر.

  python فحص_نصوص.py [--عشوائي ن] [--بذرة ب] [-v]
المحرك: NAHJ_EXE أو build/store-release\\release\\lang0.exe. ما في أي عملية غير lang0 (واحدة بالمرة) ومهلة لكل واحدة.
"""
import os
import re
import subprocess
import sys
import tempfile
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import حالات_نصوص as cases_mod  # noqa: E402

EXE = os.environ.get("NAHJ_EXE") or os.path.join(os.environ.get("NAHJ_BUILD_ROOT", "build"), 'store-release/release/lang0.exe')
MARK = "@@@"
TIMEOUT = 180


def read(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as f:
        return f.read()


# ---------------------------------------------------------------- نصوص نهج حرفية
def nlit(s):
    """نص نهج حرفي: الحروف الآمنة مباشرة، والباقي (تحكم، علامات، فراغات خاصة) عبر حرف_الرقم."""
    if s == "":
        return '""'
    parts, cur = [], []

    def flush():
        if cur:
            parts.append('"' + "".join(cur) + '"')
            cur.clear()

    for c in s:
        if c in '\\"{}':
            cur.append("\\" + c)
        elif c == "\n":
            cur.append("\\n")
        elif c == "\t":
            cur.append("\\t")
        elif ord(c) < 128 and c.isprintable():
            cur.append(c)
        elif ord(c) >= 128 and unicodedata.category(c)[0] in "LNSP" and unicodedata.category(c) != "Sk":
            cur.append(c)
        elif ord(c) >= 128 and c in "\U0001f3fb\U0001f3fc\U0001f3fd\U0001f3fe\U0001f3ff":
            flush()
            parts.append("(حرف_الرقم %d)" % ord(c))
        else:
            flush()
            parts.append("(حرف_الرقم %d)" % ord(c))
    flush()
    return parts[0] if len(parts) == 1 else "(" + " + ".join(parts) + ")"


def blit(s):
    """بايتات UTF-8 كقائمة أعداد نهج."""
    b = s.encode("utf-8")
    return "(قائمة فارغة)" if not b else "(قائمة " + " و ".join(map(str, b)) + ")"


def llit(items):
    return "(قائمة فارغة)" if not items else "(قائمة " + " و ".join(items) + ")"


# ---------------------------------------------------------------- بناء البرامج
CONSTANT = re.compile(r'خام_ثابت "([^"]*)"')


def constants_dict():
    """قاموس نص الثابت ← بايتاته (بعبارات قصيرة: المحلّل بيرفض التعبير الطويل جدًا)."""
    seen = {}
    for name in ("جداول_نصوص.nahj", "نصوص.nahj"):
        for lit in CONSTANT.findall(read(name)):
            seen[lit] = lit.encode("utf-8")
    lines = ["ليكن ثوابت_معرّبة = قاموس فارغ"]
    for i, (k, v) in enumerate(seen.items()):
        lines.append("ليكن بايتات_%d = قائمة فارغة" % i)
        for at in range(0, len(v), 100):
            lines.append("بايتات_%d = بايتات_%d + (قائمة %s)" % (i, i, " و ".join(map(str, v[at:at + 100]))))
        lines.append('ضع بايتات_%d في ثوابت_معرّبة عند "%s"' % (i, k))
    return "\n".join(lines) + "\n"


DRIVER = """
عرّف نهج_من_بايتات ب
    ليكن ن = عدد ب
    ليكن ناتج = ""
    ليكن م = 0
    طالما م < ن
        ناتج = ناتج + (حرف_الرقم (رمز_عند ب مع م))
        م = م + طول_الرمز (خام_بايت ب مع م)
    أرجع ناتج

عرّف قائمة_نهج ق
    ليكن ن = قائمة فارغة
    لكل ب في ق
        أضف (نهج_من_بايتات ب) إلى ن
    أرجع ن

عرّف اختبار_صحيح ب
    ليكن ت = نص_نظّف_رقم ب
    إذا نص_نمط_صحيح ت
        ليكن ق = نص_قيمة_صغيرة ت
        أرجع "نجاح " + (نص ق)
    أرجع "فشل \\"«" + (نهج_من_بايتات ب) + "» ليس عددًا صحيحًا\\""
"""


def native_stmt(op, a):
    t = [nlit(x) if isinstance(x, str) else None for x in a]
    if op == "len": e = "عدد " + t[0]
    elif op == "item": e = "عنصر %d من %s" % (a[0], t[1])
    elif op == "first": e = "أول " + t[0]
    elif op == "last": e = "آخر " + t[0]
    elif op == "chars": e = "حروف " + t[0]
    elif op == "split": e = "قسم %s عند %s" % (t[0], t[1])
    elif op == "replace": e = "استبدل %s من %s إلى %s" % (t[0], t[1], t[2])
    elif op == "contains": e = "يحتوي %s على %s" % (t[0], t[1])
    elif op == "starts": e = "يبدأ %s مع %s" % (t[0], t[1])
    elif op == "ends": e = "ينتهي %s مع %s" % (t[0], t[1])
    elif op == "trim": e = "نظف " + t[0]
    elif op == "lines": e = "أسطر " + t[0]
    elif op == "reversed": e = "معكوسة " + t[0]
    elif op == "join": e = "اجمع %s مع %s" % (llit([nlit(x) for x in a[0]]), nlit(a[1]))
    elif op == "chr": e = "حرف_الرقم %d" % a[0]
    elif op == "cat": e = "%s + %s" % (t[0], t[1])
    elif op == "toint": e = "صحيح " + t[0]
    elif op == "cmp":
        return ["قل (%s < %s)" % (t[0], t[1]), "قل (%s == %s)" % (t[0], t[1]), "قل (%s > %s)" % (t[0], t[1])]
    else:
        raise ValueError(op)
    return ["قل (%s)" % e]


def piece_stmt(op, a):
    b = [blit(x) if isinstance(x, str) else None for x in a]
    if op == "len": e = "نص_طول " + b[0]
    elif op == "item": e = "نهج_من_بايتات (نص_عنصر %d مع %s)" % (a[0], b[1])
    elif op == "first": e = "نهج_من_بايتات (نص_أول %s)" % b[0]
    elif op == "last": e = "نهج_من_بايتات (نص_آخر %s)" % b[0]
    elif op == "chars": e = "قائمة_نهج (نص_أحرف %s)" % b[0]
    elif op == "split": e = "قائمة_نهج (نص_قسم %s مع %s)" % (b[0], b[1])
    elif op == "replace": e = "نهج_من_بايتات (نص_استبدل %s مع %s مع %s)" % (b[0], b[1], b[2])
    elif op == "contains": e = "نص_يحتوي %s مع %s" % (b[0], b[1])
    elif op == "starts": e = "نص_يبدأ %s مع %s" % (b[0], b[1])
    elif op == "ends": e = "نص_ينتهي %s مع %s" % (b[0], b[1])
    elif op == "trim": e = "نهج_من_بايتات (نص_قص %s)" % b[0]
    elif op == "lines": e = "قائمة_نهج (نص_أسطر %s)" % b[0]
    elif op == "reversed": e = "نهج_من_بايتات (نص_عكس %s)" % b[0]
    elif op == "join": e = "نهج_من_بايتات (نص_ضم %s مع %s)" % (llit([blit(x) for x in a[0]]), b[1])
    elif op == "chr": e = "نهج_من_بايتات (نص_حرف %d)" % a[0]
    elif op == "cat": e = "نهج_من_بايتات (نص_لصق %s مع %s)" % (b[0], b[1])
    elif op == "toint": e = "اختبار_صحيح " + b[0]
    elif op == "cmp":
        return ["قل ((نص_قارن %s مع %s) < 0)" % (b[0], b[1]), "قل (نص_يساوي %s مع %s)" % (b[0], b[1]), "قل ((نص_قارن %s مع %s) > 0)" % (b[0], b[1])]
    else:
        raise ValueError(op)
    return ["قل (%s)" % e]


def native_program(batch):
    lines = []
    for op, a in batch:
        lines += native_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


_CORE = None


def piece_program(batch):
    global _CORE
    if _CORE is None:
        _CORE = "\n".join([constants_dict(), read("بدائل_الاختبار.nahj"), read("جداول_نصوص.nahj"), read("نصوص.nahj"), DRIVER])
    lines = [_CORE]
    for op, a in batch:
        lines += piece_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


def run_nahj(program):
    fd, path = tempfile.mkstemp(suffix=".nahj", prefix="nahj-nusus-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(program)
        try:
            r = subprocess.run([EXE, path], capture_output=True, timeout=TIMEOUT, stdin=subprocess.DEVNULL)
            return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")
        except subprocess.TimeoutExpired:
            return -999, "", "timeout"
    finally:
        os.remove(path)


def check_batch(batch, verbose):
    """(نجح، فشل، تفاصيل) لدفعة حالات صحيحة (بلا أخطاء متوقعة)."""
    rc1, out1, err1 = run_nahj(native_program(batch))
    if rc1 != 0:
        return None  # المحرك نفسه رفض: العزل بالحالة الواحدة
    rc2, out2, err2 = run_nahj(piece_program(batch))
    if rc2 == 0 and out1 == out2:
        return len(batch), 0, []
    if rc2 != 0 and len(batch) > 1:
        return None
    a = out1.split(MARK + "\n")
    b = out2.split(MARK + "\n")
    bad = []
    for i, case in enumerate(batch):
        if i >= len(b) or a[i] != b[i]:
            bad.append((case, a[i] if i < len(a) else "?", b[i] if i < len(b) else "?" + err2[:300]))
    if not bad:
        bad.append((batch[0], "rc=%d" % rc2, err2[:400]))
    return len(batch) - len(bad), len(bad), bad


def main(argv):
    verbose = "-v" in argv
    n = int(argv[argv.index("--عشوائي") + 1]) if "--عشوائي" in argv else 400
    seed = int(argv[argv.index("--بذرة") + 1]) if "--بذرة" in argv else 1
    allcases = cases_mod.directed() + cases_mod.random_cases(seed, n)
    ok = bad = 0
    details = []
    size = 40
    singles = []
    for i in range(0, len(allcases), size):
        batch = allcases[i:i + size]
        r = check_batch(batch, verbose)
        if r is None:
            singles += batch
            continue
        ok += r[0]
        bad += r[1]
        details += r[2]
    for case in singles:
        r = check_batch([case], verbose)
        if r is None:
            rc1 = run_nahj(native_program([case]))[0]
            rc2 = run_nahj(piece_program([case]))[0]
            if rc1 != 0 and rc2 != 0:
                ok += 1  # الاتنين فشلوا (المحرك رفض والقطعة كمان): بنحسبها حالة خطأ متوافقة
            else:
                bad += 1
                details.append((case, "المحرك rc=%d" % rc1, "القطعة rc=%d" % rc2))
        else:
            ok += r[0]
            bad += r[1]
            details += r[2]
    total_errors = 0
    err_ok = 0
    for case in cases_mod.ERROR_CASES:
        total_errors += 1
        rc1, o1, _ = run_nahj(native_program([case]))
        rc2, o2, _ = run_nahj(piece_program([case]))
        if rc1 != 0 and rc2 != 0 and o1 == o2:
            err_ok += 1
        else:
            details.append((case, "المحرك rc=%d out=%r" % (rc1, o1), "القطعة rc=%d out=%r" % (rc2, o2)))
    for case, want, got in details[:int(os.environ.get('NUSUS_SHOW', 20))]:
        print("اختلاف:", case, "\n  المحرك:", repr(want)[:300], "\n  القطعة:", repr(got)[:300])
    print("حالات صحيحة: %d/%d" % (ok, ok + bad))
    print("حالات الخطأ المتوافق: %d/%d" % (err_ok, total_errors))
    print("المجموع: %d/%d" % (ok + err_ok, ok + bad + total_errors))
    return 0 if bad == 0 and err_ok == total_errors else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
