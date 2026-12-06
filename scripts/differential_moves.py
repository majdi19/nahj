"""Random aliasing programs for the last-use moves (A3): values are copied, passed to functions, written back, appended
to, inside loops and branches. A move that was not really the last use shows up as a changed or missing value, so the
VM must print exactly what the tree interpreter and the build before the change print.

  python scripts/differential_moves.py --exe NEW [--base OLD] [--count 1500] [--seed 1] [--wasm lang0.wasm]
"""

import argparse
import random
import sys
import tempfile
from pathlib import Path

from differential import run, wasm_check

# functions whose parameters have the very names of the variables they are given
HELPERS = """عرّف زد2 ا1 مع س
    أضف س إلى ا1
    أرجع ا1
عدّل زيد2 ب1 مع س
    أضف س إلى ب1
عرّف خليط ج1 مع س
    أضف س إلى ج1
    أرجع ج1 + ج1
عرّف زد ق مع س
    أضف س إلى ق
    أرجع ق
عدّل زيد ق مع س
    أضف س إلى ق
عدّل ادمج ق مع ب
    ق = ق + ب
عرّف جمع ق مع ب
    أرجع ق + ب
عرّف اول_شي ق مع ب
    أرجع ق
عدّل اسحب ق
    إذا طول ق أكبر من 0
        أرجع احذف 1 من ق
    أرجع 0
عرّف احتمال ق مع س
    إذا س % 3 يساوي 0
        أرجع ق
    أضف س إلى ق
    أرجع ق
نوع صندوق له عناصر
    عدّل ضيف مع س
        أضف س إلى عناصر الصندوق
    عرّف حجم
        أرجع طول (عناصر الصندوق)
    عرّف مع_واحد مع س
        ليكن نسخة = عناصر الصندوق
        أضف س إلى نسخة
        أرجع نسخة
"""

NAMES = ["ا1", "ب1", "ج1"]


class Gen:
    def __init__(self, rng):
        self.r = rng
        self.step = 0

    def stmt(self, depth, in_loop, in_fn):
        r = self.r
        a, b, c = (r.choice(NAMES) for _ in range(3))
        self.step += 1
        k = self.step
        simple = [
            f"{a} = {b}",
            f"{a} = زد2 {a} مع {k}",
            f"{a} = زد2 {b} مع (طول {a})",
            f"زيد2 {a} مع {k}",
            f"{a} = خليط {b} مع {k}",
            f"{a} = زد {b} مع {k}",
            f"{a} = زد {a} مع {k}",
            f"{a} = زد {a} مع (طول {a})",
            f"{a} = احتمال {b} مع {k}",
            f"زيد {a} مع {k}",
            f"زيد {a} مع (طول {b})",
            f"زيد {a} مع (مجموع {a})",
            f"ادمج {a} مع {b}",
            f"ادمج {a} مع {a}",
            f"{a} = جمع {a} مع {b}",
            f"{a} = جمع {b} مع {b}",
            f"{a} = اول_شي {a} مع {a}",
            f"{a} = اول_شي {b} مع {a}",
            f"{a} = {a} + {b}",
            f"{a} = {a} + (قائمة {k})",
            f"{a} = {b} + (قائمة {k})",
            f"أضف {k} إلى {a}",
            f"أضف (طول {a}) إلى {a}",
            f"قل {a}",
            f"قل اسحب {a}",
            f"قل (طول {a}) و {b}",
            f"إذا طول {a} أكبر من 0\n    ضع {k} في {a} عند 1",
            f"ضيف العلبة مع {a}",
            f"ضيف العلبة مع {k}",
            f"{a} = مع_واحد العلبة مع {k}",
            f"{a} = عناصر العلبة",
            "قل حجم العلبة",
            f"العلبة = صندوق له عناصر {a}",
            f"{a} = طبّق (س يعطي س + 1) على {a}",
            f"{a} = {b} التي أكبر من {r.randint(0, 40)}",
            # a lambda keeps what the list held when it was written
            f"ليكن د{k} = س يعطي س + طول {a}\nأضف {k} إلى {a}\nقل طبّق د{k} على (قائمة 0)\nقل {a}",
            f"ليكن د{k} = س يعطي س + مجموع {a}\n{a} = زد {a} مع {k}\nقل طبّق د{k} على (قائمة 0)",
            # a struct field and a second struct share the list
            f"العلبة2 = العلبة\nضيف العلبة2 مع {k}\nقل عناصر العلبة و عناصر العلبة2",
            f"العلبة = صندوق له عناصر {a}\nأضف {k} إلى {a}\nقل {a} و عناصر العلبة",
            f"{a} = عناصر العلبة\nأضف {k} إلى {a}\nقل عناصر العلبة",
            f"العلبة2 = العلبة\nالعلبة = صندوق له عناصر زد (عناصر العلبة) مع {k}\nقل عناصر العلبة2",
            # a list inside a dictionary
            f"ضع {a} في القاموس عند {r.randint(1, 3)}\nأضف {k} إلى {a}\nقل القاموس",
            f"ضع {a} في القاموس عند 1\n{a} = زد {a} مع {k}\nقل قيمة 1 من القاموس و {a}",
            # the conditional value: only one branch runs, both may be the last use
            f"{a} = زد {b} مع {k} إذا طول {b} أكبر من 2 وإلا {a}",
            f"{a} = {b} إذا طول {a} يساوي 1 وإلا زد {a} مع {k}",
            f"ليكن ط{k} = {a} إذا طول {b} أكبر من 1 وإلا {b}\n{a} = زد {a} مع {k}\nقل ط{k}",
            f"ليكن ط{k} = {a}\n{a} = زد {b} مع {k}\nقل ط{k}",
            f"ليكن ط{k} = {a}\nأضف {k} إلى ط{k}\n{a} = ط{k}",
            f"ليكن ط{k} = {a}\nأضف {k} إلى ط{k}\nقل {a}\nقل ط{k}",
        ]
        if in_fn:
            # a nested function keeps the list it saw when it was defined
            simple.append(f"عرّف ف{k}\n    أرجع {a}\nأضف {k} إلى {a}\nقل ف{k}\nقل {a}")
        else:
            # a top-level list a function reads: it must not be found moved out while the call runs
            simple += [f"{a} = زد {a} مع (انظر)", f"زيد ا1 مع (انظر)", "ا1 = زد ا1 مع (انظر)"]
        if depth >= 2 or r.random() < 0.7:
            return r.choice(simple)
        kind = r.randrange(4)
        inner = lambda loop: "\n".join(self.stmt(depth + 1, loop, in_fn) for _ in range(r.randint(1, 3)))
        indent = lambda text: "\n".join("    " + line for line in text.split("\n"))
        if kind == 0:
            body = f"إذا طول {a} % 2 يساوي {r.randint(0, 1)}\n{indent(inner(in_loop))}"
            if r.random() < 0.5:
                body += f"\nوإلا\n{indent(inner(in_loop))}"
            return body
        if kind == 1:
            return f"لكل ح{k} من 1 إلى {r.randint(0, 3)}\n{indent(inner(True))}"
        if kind == 2:
            return f"لكل ح{k} في {a}\n{indent(inner(True))}\n    توقف"
        jump = r.choice(["توقف", "تابع"])
        return f"لكل ح{k} من 1 إلى 3\n{indent(inner(True))}\n    إذا ح{k} يساوي {r.randint(1, 2)}\n        {jump}\n{indent(inner(True))}"

    def program(self):
        r = self.r
        in_fn = r.random() < 0.6
        init = ["ليكن ا1 = قائمة 1", "ليكن ب1 = قائمة 2 و 3", "ليكن ج1 = قائمة فارغة", "ليكن العلبة = صندوق له عناصر قائمة 5", "ليكن العلبة2 = العلبة", "ليكن القاموس = قاموس فارغ"]
        body = [self.stmt(0, False, in_fn) for _ in range(r.randint(4, 16))]
        # only some variables are looked at afterwards: the others have a real last use
        tail = [f"قل {n}" for n in r.sample(NAMES, r.randint(0, 3))]
        lines = "\n".join(init + body + tail)
        if in_fn:
            lines = "عرّف ابن\n" + "\n".join("    " + x for x in lines.split("\n")) + "\n    أرجع حجم العلبة\nقل ابن"
        # `انظر` reads the outer `ا1` although other functions have a parameter of that name
        look = "" if in_fn else "عرّف انظر\n    أرجع طول ا1\n"
        return HELPERS + look + lines + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--base")
    ap.add_argument("--count", type=int, default=1500)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--wasm")
    ap.add_argument("--keep", default="moves-failure.nahj")
    a = ap.parse_args()
    jobs, native, errors, vm_native = [], [], 0, 0
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.nahj"
        for i in range(a.count):
            src = Gen(random.Random(a.seed * 100000 + i)).program()
            # a list that doubles itself in loops would never end: such a program is skipped by its size, not run
            if src.count("ادمج") + src.count("جمع") > 6:
                continue
            path.write_text(src, encoding="utf-8", newline="\n")
            # Only the tree interpreter runs under a limit (it guards against a program that never stops growing): the VM
            # moves nothing under «--ذاكرة», so a limit there would test nothing.
            want = run([a.exe, "--ذاكرة", "300م", "--مفسر", str(path)])
            if b"X029" in want[2]:
                continue
            runs = {"vm": run([a.exe, str(path)])}
            if a.base:
                runs["base-vm"] = run([a.base, str(path)])
            errors += want[0] != 0
            bad = [k for k, v in runs.items() if v != want]
            if bad:
                Path(a.keep).write_text(src, encoding="utf-8")
                print(f"DIFFERENCE in program {i} (seed {a.seed}): {bad}; kept in {a.keep}")
                runs["tree"] = want
                for k in ["tree"] + bad:
                    print(f"--- {k}: exit {runs[k][0]}\n{runs[k][1].decode('utf-8', 'replace')[-600:]}{runs[k][2].decode('utf-8', 'replace')[-600:]}")
                sys.exit(1)
            jobs.append(f"r\t{len(jobs)}\t{src.encode().hex()}\t")
            native.append((want[0] == 0, want[1]))
    if a.wasm:
        wasm_check(a.wasm, jobs, native)
    print(f"{len(native)} programs (seed {a.seed}): all identical; {errors} ended in a runtime error.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
