"""Measures `lang0 اختبر` on the planted cases (lang0/tests/contract_cases, written before the tool by someone else).

    python scripts/contract_cases.py EXE [a] [b] [--seeds N]      (N seeds: how much of it is luck)
Broken: found or not, the size of the printed line against the author's smallest, time, and whether the printed line really
breaks when it is run. Ok: any ✗ is a false alarm. Everything runs twice: the output must be the same.
"""
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

CASES = Path(__file__).resolve().parent.parent / "lang0" / "tests" / "contract_cases"
EXE = sys.argv[1]
ARGS = sys.argv[2:]
SEEDS = int(ARGS.pop(ARGS.index("--seeds") + 1)) if "--seeds" in ARGS else 0
SETS = [a for a in ARGS if not a.startswith("--")] or ["a"]


def run(*args):
    t = time.perf_counter()
    p = subprocess.run([EXE, *map(str, args)], capture_output=True, encoding="utf-8", timeout=60)
    return p.returncode, p.stdout, p.stderr, time.perf_counter() - t


TOKEN = re.compile(r'"((?:\\.|[^"\\])*)"|(-?\d+(?:\.\d+)?)|(صح)|(خطأ|غلط)|(قائمة)|([()،])|(\S+?)(?=[\s()،"]|$)')


def line_size(line):
    """The size (the measure of the spec) of the arguments in a printed line."""
    words = line.split(" ", 2)
    rest = words[2] if len(words) > 2 else ""
    total, stack = 0.0, []  # stack: True for a list
    for m in TOKEN.finditer(rest):
        s, n, true, false, lst, par, _ = m.groups()
        in_list = bool(stack) and stack[-1]
        if s is not None:
            total += len(re.sub(r"\\(.)", r"\1", s)) + in_list
        elif n is not None:
            v = float(n)
            total += abs(v) + (0.5 if v < 0 else 0) + in_list
        elif true:
            total += 1 + in_list
        elif false:
            total += in_list
        elif lst:
            # the opening parenthesis before it was pushed as plain: it is a list, and itself an element of an outer one
            stack[-1] = True
            total += len(stack) > 1 and stack[-2]
        elif par == "(":
            # a parenthesised negative number keeps the place it is in
            stack.append(in_list and not rest[m.end():].lstrip().startswith("قائمة"))
        elif par == ")":
            stack.pop()
    return total


if SEEDS:
    for which in SETS:
        for kind in ("broken", "ok"):
            wrong, worst, bigger = {}, 0, {}
            for f in sorted((CASES / which / kind).glob("*.nahj")):
                src = f.read_text(encoding="utf-8")
                for s in range(1, SEEDS + 1):
                    _, out, _, secs = run("اختبر", f, "--بذرة", s)
                    m = re.search(r"✗ «([^»]*)» انكسرت:\n    (.*)\n", out)
                    if bool(m) != (kind == "broken"):
                        wrong[f.name] = wrong.get(f.name, 0) + 1
                    if kind == "broken":
                        worst = max(worst, secs)
                        if m and line_size(m[2]) > float(re.search(r"# حجم:\s*(\S+)", src)[1]):
                            bigger[f.name] = bigger.get(f.name, 0) + 1
            print(f"[{which}] {kind}, {SEEDS} seeds: wrong {wrong or 0}, bigger than expected {bigger or 0}, slowest {worst:.2f} s")
    sys.exit()

bad = False
for which in SETS:
    found, small, slow, notes, shown = 0, 0, 0, [], []
    files = sorted((CASES / which / "broken").glob("*.nahj"))
    for f in files:
        src = f.read_text(encoding="utf-8")
        name = re.search(r"# الدالة:\s*(\S+)", src)[1]
        want = float(re.search(r"# حجم:\s*(\S+)", src)[1])
        code, out, err, secs = run("اختبر", f)
        again = run("اختبر", f)[1]
        if out != again:
            notes.append(f"{f.name}: two runs differ")
        slow += secs >= 2
        m = re.search(r"✗ «([^»]*)» انكسرت:\n    (.*)\n", out)
        others = [x for x in re.findall(r"✗ «([^»]*)»", out) if x != name]
        if others:
            notes.append(f"{f.name}: also flags {others}")
        if not m:
            notes.append(f"{f.name}: NOT FOUND: {out.strip()[:300]} {err.strip()[:200]}")
            continue
        found += 1
        size = line_size(m[2])
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "x.nahj"
            p.write_text(src.rstrip() + "\n" + m[2] + "\n", encoding="utf-8")
            code2, _, err2, _ = run(p)
        if code2 == 0 or "X0" not in err2:
            notes.append(f"{f.name}: the printed line does not break: {m[2]} {err2[:200]}")
        small += size <= want
        if size > want:
            notes.append(f"{f.name}: size {size} > {want}: {m[2]}")
        shown.append((secs, f.name))
    print(f"[{which}] broken: {found}/{len(files)} found, {small} as small as expected or smaller, {slow} over 2 s, slowest {max(shown)}")
    bad |= found < len(files) or slow > 0

    alarms, clean, other, n = 0, 0, [], 0
    for f in sorted((CASES / which / "ok").glob("*.nahj")):
        names = re.findall(r"# الدالة:\s*(\S+)", f.read_text(encoding="utf-8"))
        n += len(names)
        t = time.perf_counter()
        _, out, err, secs = run("اختبر", f)
        again = run("اختبر", f)[1]
        if out != again:
            notes.append(f"ok/{f.name}: two runs differ")
        for line in out.splitlines():
            if line.startswith("✗"):
                alarms += 1
                notes.append(f"ok/{f.name}: FALSE ALARM {line} {out[out.index(line):][:300]}")
            elif line.startswith("✓"):
                clean += 1
            elif line.startswith(("؟", "-")):
                other.append(f"ok/{f.name}: {line}")
            elif line.startswith("    "):
                notes.append(f"ok/{f.name}: note: {line.strip()}")
        notes.append(f"ok/{f.name}: {len(names)} functions in {secs:.1f} s")
    print(f"[{which}] ok: {n} functions, {alarms} false alarms, {clean} clean, {len(other)} not decided")
    bad |= alarms > 0
    for x in notes + other:
        print("   ", x)
sys.exit(1 if bad else 0)
