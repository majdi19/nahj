"""Random recursive functions for the memoisation of pure explosive recursion (A5, `--تذكر`). Pure ones (the flag keeps their
results), impure ones (a print, a changing global, a call of another function, a list argument), integer and float
arguments, text keys, deep calls near the recursion limit. The output and the exit code with the flag must be those
without it; the VM with the flag, the VM without, and the tree interpreter with the flag are compared.

  python scripts/differential_memo.py --exe NEW [--count 600] [--seed 1] [--keep FILE]
"""

import argparse
import random
import sys
import tempfile
from pathlib import Path

from differential import run


class Gen:
    def __init__(self, rng):
        self.r = rng

    def term(self, n, depth):
        r = self.r
        a = r.randint(1, 3)
        return r.choice(["{f} ({n} - %d)" % a, "{f} ({n} - %d) + 0" % a])

    def program(self):
        r = self.r
        out = []
        kind = r.choice(["pure", "pure", "pure", "print", "global", "other", "list", "floaty", "text", "twoarg", "deep"])
        modulus = r.choice([1000003, 97, 1000000007])
        base = r.randint(1, 3)
        cut = r.randint(2, 3)
        if kind == "global":
            out.append("ليكن ع = 0")
        if kind == "other":
            out.append("عرّف زد ن\n    أرجع ن + 1")
        sites = r.randint(2, 3)
        steps = [r.randint(1, 3) for _ in range(sites)]
        calls = " + ".join("(ف (ن - %d))" % s for s in steps)
        if kind == "twoarg":
            calls = " + ".join("(ف (ن - %d) مع (ك + %d))" % (s, i) for i, s in enumerate(steps))
        if kind == "other":
            calls = "(ف (زد (ن - 3))) + (ف (ن - 2))"
        head = {"twoarg": "عرّف ف ن مع ك", "list": "عرّف ف ن مع ق"}.get(kind, "عرّف ف ن")
        body = []
        if kind == "print":
            body.append('    قل "نداء" و ن')
        body.append("    إذا ن أصغر من %d" % cut)
        body.append("        أرجع %s" % (("ن + ع" if kind == "global" else "ن * 1.5") if kind in ("global", "floaty") else "ن + %d" % base))
        if kind == "list":
            calls = " + ".join("(ف (ن - %d) مع ق)" % s for s in steps) + " + (طول ق)"
        if kind == "text":
            head = "عرّف ف ن مع س"
            calls = " + ".join("(ف (ن - %d) مع (س + \"ب\"))" % s for s in steps)
            body[-1] = "        أرجع طول س"
        if kind == "deep":
            head = "عرّف ف ن مع ك"
            body = ["    إذا ن يساوي 0", "        أرجع 0", "    إذا ك يساوي 1", "        أرجع ف (ن - 1) مع 0"]
            calls = "1 + (ف (ن - 1) مع 1)"
        body.append("    أرجع (%s) %% %d" % (calls, modulus) if kind not in ("floaty", "deep") else "    أرجع %s" % calls)
        out.append(head + "\n" + "\n".join(body))
        out.append("عرّف ح ن\n    إذا ن يساوي 0\n        أرجع %s\n    أرجع ح (ن - 1)" % self.call(kind, "1500", "0"))
        for _ in range(r.randint(2, 6)):
            n = r.randint(0, 14) if kind != "deep" else r.choice([5, 300, 1500, 1990])
            if kind == "floaty" and r.random() < 0.5:
                n = "%d.0" % n
            out.append("قل %s" % self.call(kind, str(n), r.choice(["0", "1", "2"])))
        if kind == "deep":
            out.append("قل ح %d" % r.choice([50, 400, 600]))
        if kind == "global":
            out.append("ع = %d\nقل %s" % (r.randint(1, 9), self.call(kind, "8", "0")))
        return "\n".join(out) + "\n"

    def call(self, kind, n, k):
        if kind in ("twoarg", "deep"):
            return "ف %s مع %s" % (n, k)
        if kind == "list":
            return "ف %s مع (قائمة 1 و 2 و 3)" % n
        if kind == "text":
            return 'ف %s مع "ا"' % n
        return "ف %s" % n


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--count", type=int, default=600)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--keep", default="memo-failure.nahj")
    a = ap.parse_args()
    errors = 0
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.nahj"
        for i in range(a.count):
            src = Gen(random.Random(a.seed * 100000 + i)).program()
            path.write_text(src, encoding="utf-8", newline="\n")
            runs = {
                "plain": run([a.exe, str(path)]),
                "memo": run([a.exe, "--تذكر", str(path)]),
                "memo-tree": run([a.exe, "--تذكر", "--مفسر", str(path)]),
                "memo-limit": run([a.exe, "--تذكر", "--ذاكرة", "300م", str(path)]),
            }
            want = runs["plain"]
            errors += want[0] != 0
            bad = [k for k, v in runs.items() if v[:2] != want[:2] and k != "memo-limit"]
            if runs["memo-limit"][1] != want[1]:
                bad.append("memo-limit")
            if bad:
                Path(a.keep).write_text(src, encoding="utf-8")
                print(f"DIFFERENCE in program {i} (seed {a.seed}): {bad}; kept in {a.keep}")
                for k in ["plain"] + bad:
                    print(f"--- {k}: exit {runs[k][0]}\n{runs[k][1].decode('utf-8', 'replace')[-500:]}{runs[k][2].decode('utf-8', 'replace')[-300:]}")
                sys.exit(1)
    print(f"{a.count} programs (seed {a.seed}): the flag changes nothing; {errors} ended in a runtime error.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
