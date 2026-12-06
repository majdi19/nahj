#!/usr/bin/env python3
"""رقم النجاح 5 (ومعه 6): برامج «فخاخ/» الصغيرة، كل وحدة مقارَنة مع المحرك (stdout ورمز الخروج)،
وبرامج «فخاخ/مرفوضة/» (برّا الجزء المعلن) لازم المترجم يطلع برمز 1 عليها.

  python فحص_فخاخ.py [-v] [--على-المحرك]   (الافتراضي: الترجمة بالمترجم المترجَم م2)
"""
import ast
import os
import sys
import tempfile

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))
TRAPS = os.path.join(HERE, "فخاخ")
REJECTED = os.path.join(TRAPS, "مرفوضة")


def nahj_files(directory):
    return sorted(f for f in os.listdir(directory) if f.endswith(".nahj"))


def check(compile_file, verbose=False):
    """compile_file(مسار) ← (رمز، بايتات). بيرجع (الفاشلة، المرفوضة غلط، فشل نحو 3.10، العددين)."""
    failed, accepted, bad310 = [], [], []
    names = nahj_files(TRAPS)
    for name in names:
        path = os.path.join(TRAPS, name)
        want = m.run_nahj_file(path)
        rc, code = compile_file(path)
        if rc != 0:
            failed.append((name, "الترجمة فشلت", want, (rc, b"")))
            continue
        try:
            ast.parse(code.decode("utf-8"), feature_version=(3, 10))
        except SyntaxError as e:
            bad310.append((name, str(e)))
        got = m.run_code(code)
        if got != want:
            failed.append((name, "اختلاف", want, got))
        elif verbose:
            print("نجح", name, "(رمز %d، %d بايت ناتج)" % (want[0], len(want[1])))
    rejected = nahj_files(REJECTED)
    for name in rejected:
        rc, _ = compile_file(os.path.join(REJECTED, name))
        if rc != 1:
            accepted.append((name, rc))
    return failed, accepted, bad310, (len(names), len(rejected))


def report(failed, accepted, bad310, counts):
    for name, why, want, got in failed:
        print("فشل", name, why, "| رمز المطلوب", want[0], "الطالع", got[0])
        a = want[1].decode("utf-8", "replace").split("\n")
        b = got[1].decode("utf-8", "replace").split("\n")
        for i in range(max(len(a), len(b))):
            x = a[i] if i < len(a) else "<ما في>"
            y = b[i] if i < len(b) else "<ما في>"
            if x != y:
                print("     سطر %d: المطلوب %r الطالع %r" % (i + 1, x[:200], y[:200]))
                break
    for name, rc in accepted:
        print("انقبل وما لازم:", name, "(رمز %s)" % rc)
    for name, error in bad310:
        print("مش 3.10:", name, error)
    total, rejected = counts
    print("فخاخ: %d/%d مطابقة للمحرك" % (total - len(failed), total))
    print("برّا الجزء: %d/%d انرفضت برمز 1" % (rejected - len(accepted), rejected))
    print("مش مقبولة بنحو 3.10: %d" % len(bad310))
    return 0 if not (failed or accepted or bad310) else 1


def main(argv):
    verbose = "-v" in argv
    with tempfile.TemporaryDirectory() as tmp:
        if "--على-المحرك" in argv:
            compile_file = lambda path: m.compile_on_lang0(m.read(path))
        else:
            compiled = m.bootstrap(tmp)[0][1]
            compile_file = lambda path: m.compile_with(compiled, path)
        return report(*check(compile_file, verbose))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
