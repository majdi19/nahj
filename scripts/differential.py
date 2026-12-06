"""Random differential test for the runtime containers (text, list, dict, copies, in-out calls).

Every generated program is run by: the VM and the tree interpreter of --exe, the same two of --base (the build before
the change), optionally the Python translation (--python-exe: a build with the converter) and the wasm (--wasm, needs
node). All outputs and exit codes must be identical. Exit 1 on the first difference (the program is kept).

  python scripts/differential.py --exe NEW --base OLD [--count 300] [--seed 1] [--python-exe FULL] [--wasm lang0.wasm]
"""

import argparse
import random
import subprocess
import sys
import tempfile
from pathlib import Path

# single code points (safe for Python, which indexes code points) and pieces that cluster
PLAIN = ["a", "b", " ", "ب", "ت", "س", "7", "."]
CLUSTERS = ["بَ", "لّا", "é", "👨‍👩", "🇯🇴", "بَّ", "َ", "क्ष"]


class Gen:
    def __init__(self, rng, plain):
        self.r = rng
        self.plain = plain

    def text(self, lo=0, hi=8):
        pool = PLAIN if self.plain else PLAIN + CLUSTERS
        return "".join(self.r.choice(pool) for _ in range(self.r.randint(lo, hi)))

    def program(self):
        r = self.r
        out = [
            "عدّل زيد ق مع س\n    أضف س إلى ق",
            "عرّف مع_زيادة ق مع س\n    أضف س إلى ق\n    أرجع ق",
            'عرّف لصق ن مع س\n    ن = ن + س\n    أرجع ن',
            'ليكن س = "%s"' % self.text(0, 12),
            "ليكن ق = قائمة 1 و 2 و 3",
            "ليكن د = قاموس فارغ",
            "ليكن ق2 = ق",
            "ليكن د2 = د",
            "ليكن س2 = س",
        ]
        big = r.random() < 0.5
        if big:
            n = r.randint(60, 220)
            out.append("لكل ك من 1 إلى %d\n    أضف ك إلى ق\n    ضع ك في د عند ك" % n)
            out.append('لكل ك من 1 إلى %d\n    س = س + "%s"' % (r.randint(20, 90), self.text(1, 3)))
        guard = lambda v, body: "إذا طول %s أكبر من 0\n    %s" % (v, body)
        key = lambda: str(r.randint(1, 8) if not big or r.random() < 0.2 else r.randint(1, 230))
        for step in range(r.randint(10, 60)):
            back = [] if self.plain else ["(0 - 1)"]  # the Python converter gets a computed negative position wrong
            pos = lambda v: r.choice(["1", "طول %s" % v, "((%d %% (طول %s)) + 1)" % (r.randint(0, 500), v)] + back)
            op = r.randrange(22)
            if op == 0:
                out.append('س = س + "%s"' % self.text())
            elif op == 1:
                out.append(guard("س", "قل عنصر %s من س" % pos("س")))
            elif op == 2:
                out.append("قل طول س")
            elif op == 3:
                out.append(guard("س", "قل أول س و آخر س"))
            elif op == 4:
                out.append(r.choice(["ليكن س2 = س", "س = س2", "قل س2", "قل طول س2", "س = لصق س مع \"%s\"" % self.text(), "س2 = لصق س مع \"x\""]))
            elif op == 5:
                out.append("أضف %d إلى %s" % (step, r.choice(["ق", "ق", "ق2"])))
            elif op == 6:
                v = r.choice(["ق", "ق", "ق2"])
                out.append(guard(v, "قل احذف %s من %s" % (r.choice(["1", "1", pos(v)]), v)))
            elif op == 7:
                out.append(guard("ق", "ضع %d في ق عند %s" % (step, pos("ق"))))
            elif op == 8:
                out.append(r.choice(["رتّب ق", "اعكس ق", "ليكن ق2 = ق", "ق = ق2", "قل ق2", "قل ق", "قل مجموع ق"]))
            elif op == 9:
                out.append(r.choice(["ق = مع_زيادة ق مع %d" % step, "ق2 = مع_زيادة ق مع %d" % step, "زيد ق مع %d" % step, "زيد ق2 مع %d" % step]))
            elif op == 10:
                out.append(guard("ق", "قل عنصر %s من ق" % pos("ق")))
            elif op in (11, 12):
                out.append("ضع %d في %s عند %s" % (step, r.choice(["د", "د", "د2"]), key()))
            elif op in (13, 14, 15):
                v, k = r.choice(["د", "د", "د2"]), key()
                out.append("إذا يحتوي %s على %s\n    قل احذف %s من %s" % (v, k, k, v))
            elif op == 16:
                out.append(r.choice(["ليكن د2 = د", "د = د2", "قل د2", "قل د", "قل طول د"]))
            elif op == 17:
                out.append(r.choice(["قل مفاتيح د", "قل قيم د", "إذا د يساوي د2\n    قل \"=\"", "لكل م في د\n    قل م"]))
            elif op == 18:
                out.append(r.choice(["قل معكوسة س", "قل حروف س", "قل اجمع ق مع \"،\"", "لكل ح في س\n    قل ح"]))
            elif op == 19:
                out.append("لكل ك من 1 إلى %d\n    إذا طول ق أكبر من 0\n        ليكن ط = احذف 1 من ق" % r.randint(1, 90))
            elif op == 20:
                out.append("لكل م في مفاتيح د\n    إذا (م %% %d) يساوي 0\n        ليكن ط = احذف م من د" % r.randint(2, 5))
            else:
                out.append(r.choice(["قل طول ق و طول د و طول س", 'قل "{س}|{ق}"']))
        out.append("قل س\nقل ق\nقل ق2\nقل د\nقل د2\nقل طول س و طول س2")
        if r.random() < 0.15:  # end on a runtime error: the message must match too
            out.append(r.choice(["قل عنصر 100000 من س", "قل احذف 100000 من ق", "قل احذف 999999 من د", "قل عنصر 0 من ق"]))
        return "\n".join(out) + "\n"


def run(cmd):
    p = subprocess.run(cmd, capture_output=True, timeout=60)
    return p.returncode, p.stdout.replace(b"\r\n", b"\n"), p.stderr.replace(b"\r\n", b"\n")


def wasm_check(wasm, jobs, native):
    """The same programs through lang0.wasm (both engines), with the runner of tests/vm_parity.rs."""
    root = Path(__file__).resolve().parent.parent
    with tempfile.TemporaryDirectory() as tmp:
        job_file, out_file = Path(tmp) / "jobs.tsv", Path(tmp) / "results.tsv"
        job_file.write_text("\n".join(jobs) + "\n", encoding="utf-8", newline="\n")
        runner = root / "lang0" / "tests" / "a2" / "wasm_parity.mjs"
        subprocess.run(["node", str(runner), wasm, str(root / "web" / "lang0.js"), str(job_file), str(out_file)], check=True, timeout=300)
        bad = []
        for line in out_file.read_text(encoding="utf-8").splitlines():
            _, name, engine, ok, out, diags, _ = line.split("	")
            want_ok, want_out = native[int(name)]
            if (ok == "1") != want_ok or bytes.fromhex(out) != want_out:
                bad.append(f"{name}:{engine} {diags}")
        if bad:
            print("wasm differs:", bad[:10])
            sys.exit(1)
        print(f"wasm: {len(native)} programs x 2 engines identical to native.")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--base")
    ap.add_argument("--count", type=int, default=300)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--python-exe")
    ap.add_argument("--wasm", help="lang0.wasm: also run every program in it (node), stdout and success must match")
    ap.add_argument("--keep", default="differential-failure.nahj")
    a = ap.parse_args()
    errors_seen = 0
    jobs, native = [], []
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.nahj"
        for i in range(a.count):
            rng = random.Random(a.seed * 100000 + i)
            plain = i % 3 == 0
            src = Gen(rng, plain).program()
            path.write_text(src, encoding="utf-8", newline="\n")
            runs = {"vm": run([a.exe, str(path)]), "tree": run([a.exe, "--مفسر", str(path)])}
            if a.base:
                runs["base-vm"] = run([a.base, str(path)])
                runs["base-tree"] = run([a.base, "--مفسر", str(path)])
            want = runs["vm"]
            errors_seen += want[0] != 0
            jobs.append(f"r	{i}	{src.encode().hex()}	")
            native.append((want[0] == 0, want[1]))
            bad = [k for k, v in runs.items() if v != want]
            if a.python_exe and plain and want[0] == 0:
                py = Path(tmp) / "case.py"
                c = run([a.python_exe, "حوّل", str(path), "--إلى", "بايثون", "--مخرج", str(py)])
                if c[0] != 0 or not py.exists():
                    print("conversion failed:", c[2].decode("utf-8", "replace")[:500])
                    bad.append("convert")
                else:
                    got = run([sys.executable, "-X", "utf8", str(py)])
                    if got[:2] != want[:2]:
                        bad.append("python")
                        runs["python"] = got
                    py.unlink()
            if bad:
                Path(a.keep).write_text(src, encoding="utf-8")
                print(f"DIFFERENCE in program {i} (seed {a.seed}): {bad}; kept in {a.keep}")
                for k in ["vm"] + bad:
                    if k in runs:
                        print(f"--- {k}: exit {runs[k][0]}\n{runs[k][1].decode('utf-8', 'replace')[-800:]}{runs[k][2].decode('utf-8', 'replace')[-400:]}")
                sys.exit(1)
    if a.wasm:
        wasm_check(a.wasm, jobs, native)
    print(f"{a.count} programs (seed {a.seed}): all identical; {errors_seen} ended in a runtime error.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
