#!/usr/bin/env python3
"""The old-code warning of the range loop (stage A, criterion 4; decision page 02, bullet «الكود القديم»).

Before this change `لكل س من 10 إلى 1` counted DOWN. Now it is empty. The page asks for a WARNING (not an error), under the
line, with a ready correction, in exactly two situations:
  (1) both bounds are written numbers and  a > b                      `لكل س من 10 إلى 1`
  (2) the start is NOT a written number and the end is a written number <= 1       `لكل س من ن إلى 1`  (like loop_mutate.l0)
Everything else (ascending literals, a written descending word, variables on both ends, an end above 1 ...) must stay silent.

How a warning is observed (the page leaves the code and the wording open, so only stable properties are asserted):
  * `lang0 --json FILE`            the last stderr line has `diags`; the program still runs and exits 0
  * wasm `run` and wasm `check`    `diags` of the result (what the editor underlines)
  * `lang0 افحص FILE`              exits 0 (a warning is never a failure)
Asserted: severity "warning"; the line of the loop header; a non-empty code, message and `suggestion` (the correction);
for situation (1) the suggestion mentions the descending word (`نزول`). Nothing about the exact text.

Usage: warn_cases.py [--engines interp,vm,wasm] [--self-check]
"""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

BODY = "    اطبع س\n"

# (name, source, [lines of the loop headers that must carry a warning], suggestion must mention the descending word)
WARN = [
    ("literal a > b", f"لكل س من 10 إلى 1\n{BODY}", [1], True),
    ("literal a > b, adjacent", f"لكل س من 5 إلى 4\n{BODY}", [1], True),
    ("literal a > b inside a function", f"عرّف ف\n    اطبع 0\n    لكل س من 3 إلى 1\n        اطبع س\nف\n", [3], True),
    ("literal a > b with Arabic-Indic digits", f"لكل س من ١٠ إلى ١\n{BODY}", [1], True),
    ("start variable, end 1 (the loop_mutate.l0 shape)", f"ليكن ن = 3\nلكل س من ن إلى 1\n{BODY}", [2], False),
    ("start variable, end 0", f"ليكن ن = 3\nلكل س من ن إلى 0\n{BODY}", [2], False),
    ("start is an expression, end 1", f"ليكن ن = 3\nلكل س من ن - 1 إلى 1\n{BODY}", [2], False),
    ("start is a parameter, end 1, inside a function", "عرّف ف ن\n    لكل س من ن إلى 1\n        اطبع س\nف 2\n", [2], False),
    # «حسم الفجوات» item 2: `-3` is a written number (a minus before a literal), and so are the Arabic-Indic digits
    ("negative literal end, a > b", f"لكل س من 5 إلى -3\n{BODY}", [1], True),
    ("negative literal start and end, a > b", f"لكل س من -1 إلى -3\n{BODY}", [1], True),
    ("negative literal start, positive end, a > b", f"لكل س من 0 إلى -2\n{BODY}", [1], True),
    ("Arabic-Indic negative end", f"لكل س من ٥ إلى -٣\n{BODY}", [1], True),
    ("start variable, negative literal end", f"ليكن ن = 3\nلكل س من ن إلى -3\n{BODY}", [2], False),
    ("start variable, Arabic-Indic end 1", f"ليكن ن = 3\nلكل س من ن إلى ١\n{BODY}", [2], False),
    ("two old-style loops, two warnings", f"لكل س من 9 إلى 7\n{BODY}ليكن ن = 2\nلكل س من ن إلى 1\n{BODY}", [1, 4], None),
]

NO_WARN = [
    ("ascending literals", f"لكل س من 1 إلى 10\n{BODY}"),
    ("ascending negative literals", f"لكل س من -3 إلى 3\n{BODY}"),
    ("negative start, negative end, ascending", f"لكل س من -3 إلى -1\n{BODY}"),
    ("Arabic-Indic ascending", f"لكل س من ١ إلى ١٠\n{BODY}"),
    ("start variable, end 2 written with Arabic-Indic digits", f"ليكن ن = 1\nلكل س من ن إلى ٢\n{BODY}"),
    ("equal literals", f"لكل س من 5 إلى 5\n{BODY}"),
    ("zero start", f"لكل س من 0 إلى 5\n{BODY}"),
    ("descending word, literals", f"لكل س من 10 نزولا إلى 1\n{BODY}"),
    ("descending word with fathatan, literals", f"لكل س من 10 نزولًا إلى 1\n{BODY}"),
    ("descending word, start variable, end 1", f"ليكن ن = 3\nلكل س من ن نزولا إلى 1\n{BODY}"),
    ("variables on both ends", f"ليكن أ = 1\nليكن ب = 3\nلكل س من أ إلى ب\n{BODY}"),
    ("start variable, end above 1", f"ليكن ن = 1\nلكل س من ن إلى 5\n{BODY}"),
    ("start variable, end 2", f"ليكن ن = 1\nلكل س من ن إلى 2\n{BODY}"),
    ("start literal, end variable", f"ليكن ن = 3\nلكل س من 1 إلى ن\n{BODY}"),
    ("start literal above, end variable", f"ليكن ن = 3\nلكل س من 10 إلى ن\n{BODY}"),
    ("start expression, end above 1", f"ليكن ن = 3\nلكل س من ن - 1 إلى 5\n{BODY}"),
    ("the loop text only inside a comment", f"-- لكل س من 10 إلى 1\nاطبع 1\n"),
    ("the loop text only inside a string", 'اطبع "لكل س من 10 إلى 1"\n'),
    ("a for-in loop", "لكل س في قائمة 3 و 2 و 1\n    اطبع س\n"),
    ("a repeat loop", "كرر 3 مرات\n    اطبع 1\n"),
]


def warnings_of(res):
    return [d for d in res.diags if d.get("severity") == "warning"]


def check_result(F, label, res, expect_lines, needs_down, require_ok=True):
    ws = warnings_of(res)
    errs = [d for d in res.diags if d.get("severity") == "error"]
    F.check(not errs and (res.rc == 0 or not require_ok), f"{label}: a warning is not an error", res.brief() + f" errors={[d.get('code') for d in errs]}")
    got = sorted(d.get("line") for d in ws)
    F.check(got == sorted(expect_lines), f"{label}: warning lines", f"expected {sorted(expect_lines)}, got {got} ({[d.get('code') for d in ws]})")
    for d in ws:
        F.check(bool(d.get("code")) and bool(d.get("message")), f"{label}: warning has a code and a message", str(d)[:200])
        F.check(bool(d.get("suggestion")), f"{label}: warning carries a ready correction (suggestion)", str(d)[:200])
        if needs_down:
            F.check("نزول" in (d.get("suggestion") or ""), f"{label}: the correction names the descending word", str(d.get("suggestion"))[:200])


def run(engines, F):
    cases = [(n, s, ls, nd) for n, s, ls, nd in WARN] + [(n, s, [], None) for n, s in NO_WARN]
    for e in engines:
        if e in ("interp", "vm"):
            for n, s, ls, nd in cases:
                res = C.run_json(e, s)
                check_result(F, f"[{e} --json] {n}", res, ls, nd)
        elif e == "wasm":
            runs = C.run_many("wasm", [c[1] for c in cases])
            checks = C.check_wasm([c[1] for c in cases])
            for (n, s, ls, nd), r, c in zip(cases, runs, checks):
                check_result(F, f"[wasm run] {n}", r, ls, nd)
                check_result(F, f"[wasm check] {n}", c, ls, nd, require_ok=False)
        if e in ("interp", "vm"):
            exe = str(C.find_bin())
            for n, s, ls, nd in cases[:len(WARN)]:
                f = C._write_src(s)
                rc, out, err, _ = C._cli([exe, "افحص", str(f)], "", 30, str(C.WORK))
                F.check(rc == 0, f"[{e}] افحص succeeds on code with a warning: {n}", f"rc={rc} {err[:200]}")


def self_check():
    problems = []
    for n, s, ls, nd in WARN:
        lines = s.split("\n")
        for ln in ls:
            if "لكل" not in lines[ln - 1]:
                problems.append(f"{n}: line {ln} is not a loop header: {lines[ln - 1]!r}")
    names = [c[0] for c in WARN] + [c[0] for c in NO_WARN]
    if len(set(names)) != len(names):
        problems.append("duplicate case names")
    bad = C.syntax_check_sources([s for _, s, *_ in WARN] + [s for _, s in NO_WARN])
    problems += [f"syntax: {b}" for b in bad]
    print(f"{len(WARN)} must-warn programs, {len(NO_WARN)} must-stay-silent programs")
    print("self-check", "FAILED " + str(problems) if problems else "ok")
    return 1 if problems else 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm,wasm")
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    if a.self_check:
        return self_check()
    engines = [e for e in C.parse_engines(a.engines) if e != "py"]
    C.require_engines(engines)
    F = C.Failures()
    run(engines, F)
    return F.report(f"old-code warnings ({','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
