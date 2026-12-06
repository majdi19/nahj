"""Random programs for the hidden membership index of lists (A2): a long list of mixed values, searched many times, changed,
searched again, copied. The index must never change an answer, so:

  * each program checks every search against a walk written in the language (a line `فرق` is printed on a difference),
  * the VM and the tree interpreter of --exe, and the same two of --base (the build before the change, no index), under
    no limit and under --ذاكرة, must print exactly the same.

  python scripts/differential_index.py --exe NEW [--base OLD] [--count 1500] [--seed 1] [--keep FILE]
"""

import argparse
import random
import sys
import tempfile
from pathlib import Path

from differential import run

HELPERS = """عرّف يدوي ق مع س
    لكل ع في ق
        إذا ع يساوي س
            أرجع صح
    أرجع خطأ
عرّف تحقق ق مع س
    إذا (س ضمن ق) يساوي (يدوي ق مع س)
        ليكن ح = 0
    وإلا
        قل "فرق" و س
عرّف سخّن ق
    لكل ك من 1 إلى 30
        ليكن ح = (7 ضمن ق)
عدّل ضيف ق مع س
    أضف س إلى ق
"""

# values written in the program: numbers that are equal across int/float, huge ones, texts with marks, booleans, nested
POOL = [
    "0", "1", "2", "7", "(0 - 1)", "60", "61", "1.0", "2.0", "7.0", "7.5", "0.0", "-0.0", "(0 - 0.0)", "0.5", "(0 - 2.5)",
    "9007199254740992", "9007199254740993", "9007199254740992.0", "(1000000000000.0 * 1000000000000.0)",
    "100000000000000000000", "100000000000000000001", "(0 - 100000000000000000000)",
    '"ا"', '"ب"', '"بَ"', '"é"', '"لّا"', '""', '"a"', '"A"', '"7"', '"1.0"', '("ب" * 3)', '"👨‍👩"', '"🇯🇴"',
    "صح", "خطأ", "(قائمة 1 و 2)", "(قائمة 2 و 1)", "(قائمة فارغة)", '(قاموس "أ" هو 1)', "(قاموس فارغ)",
]
NUMS = [x for x in POOL if x[0] in "0123456789(-" and "قائمة" not in x and "قاموس" not in x and '"' not in x]


class Gen:
    def __init__(self, rng):
        self.r = rng

    def val(self, pure_numbers=False):
        return self.r.choice(NUMS if pure_numbers else POOL)

    def program(self):
        r = self.r
        pure = r.random() < 0.35  # a list of numbers only is the case the index handles best
        out = [HELPERS.rstrip("\n"), "ليكن ق = قائمة فارغة"]
        n = r.randint(33, 130)
        out.append("لكل ك من 1 إلى %d\n    أضف ك إلى ق" % n)
        for _ in range(r.randint(0, 12)):
            out.append("أضف %s إلى ق" % self.val(pure))
        copies = 0
        for step in range(r.randint(8, 60)):
            op = r.randrange(16)
            if op <= 5:
                out.append("تحقق ق مع %s" % self.val())
            elif op == 6:
                out.append("سخّن ق")
            elif op == 7:
                out.append("أضف %s إلى ق" % self.val(pure))
            elif op == 8:
                out.append("إذا طول ق أكبر من 3\n    ضع %s في ق عند ((%d %% (طول ق)) + 1)" % (self.val(pure), r.randint(0, 500)))
            elif op == 9:
                out.append("إذا طول ق أكبر من 3\n    ليكن ح = احذف ((%d %% (طول ق)) + 1) من ق" % r.randint(0, 500))
            elif op == 10:
                out.append("إذا طول ق أكبر من 3\n    ليكن ح = احذف 1 من ق")
            elif op == 11:
                out.append("اعكس ق")
            elif op == 12 and pure:
                out.append("رتّب ق")
            elif op == 13:
                copies += 1
                out.append("ليكن ن%d = ق" % copies)
                out.append("أضف %s إلى ن%d" % (self.val(pure), copies))
                out.append("تحقق ن%d مع %s" % (copies, self.val()))
                out.append("تحقق ق مع %s" % self.val())
            elif op == 14:
                out.append("ضيف ق مع %s" % self.val(pure))
            else:
                out.append("لكل ك من 1 إلى %d\n    أضف %s إلى ق\n    تحقق ق مع %s" % (r.randint(1, 6), self.val(pure), self.val()))
        out.append('قل "تم"')
        return "\n".join(out) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--base")
    ap.add_argument("--count", type=int, default=1500)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--keep", default="index-failure.nahj")
    a = ap.parse_args()
    errors = 0
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.nahj"
        for i in range(a.count):
            src = Gen(random.Random(a.seed * 100000 + i)).program()
            path.write_text(src, encoding="utf-8", newline="\n")
            runs = {"vm": run([a.exe, str(path)]), "tree": run([a.exe, "--مفسر", str(path)]), "limit": run([a.exe, "--ذاكرة", "300م", str(path)])}
            if a.base:
                runs["base-vm"] = run([a.base, str(path)])
                runs["base-tree"] = run([a.base, "--مفسر", str(path)])
            want = runs["vm"]
            errors += want[0] != 0
            bad = [k for k, v in runs.items() if v != want]
            if "فرق".encode() in want[1]:
                bad.append("self-check")
            if bad:
                Path(a.keep).write_text(src, encoding="utf-8")
                print(f"DIFFERENCE in program {i} (seed {a.seed}): {bad}; kept in {a.keep}")
                for k in ["vm"] + [b for b in bad if b in runs]:
                    print(f"--- {k}: exit {runs[k][0]}\n{runs[k][1].decode('utf-8', 'replace')[-600:]}{runs[k][2].decode('utf-8', 'replace')[-400:]}")
                sys.exit(1)
    print(f"{a.count} programs (seed {a.seed}): all identical, every search matched the walk; {errors} ended in a runtime error.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
