"""Shared harness for the acceptance tests of 29 November (written BEFORE the code, from `قرارات/قائمة-القبول-29-نوفمبر.md`).

It sits on top of `tests/a1/a1_common.py` (the four engines: interp, vm, wasm, py; the same environment variables: LANG0_BIN,
LANG0_WASM, A1_NODE, A1_JOBS, A1_INTERP_FLAGS, A1_VM_FLAGS, A1_PY_FLAGS) and adds a table runner: a case is a program, the stdout
that the SPEC says it must print, and optionally a rule about how it may end. Expected values are written by hand from the spec or
computed by Python in the scripts, never copied from a lang0 binary.

Exit codes as in a1: 0 pass, 1 a real failure, 2 the harness cannot run (missing binary/node/wasm).
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent.parent
sys.path.insert(0, str(CRATE / "tests" / "a1"))
import a1_common as C  # noqa: E402,F401

Failures = C.Failures
HarnessError = C.HarnessError
main_guard = C.main_guard


def case(name, src, want=None, *, stdin="", stops=False, absent_codes=(), contains=(), skip=()):
    """One program.
    want         exact stdout (a list of lines is joined with newlines and a final newline); None = not checked
    stops        True: the program ends EARLY on a failure; `want` is then the output printed BEFORE it (nothing after). The exit code
                 is deliberately NOT checked (the spec does not say), only that the message shows up (`contains`)
    absent_codes diagnostic codes that must not appear (e.g. X012, X008)
    contains     substrings that must appear in stdout+stderr (the failure message)
    skip         engines to skip, loudly (never silently)"""
    if isinstance(want, (list, tuple)):
        want = "\n".join(want) + "\n"
    return dict(name=name, src=src, want=want, stdin=stdin, stops=stops, absent=tuple(absent_codes), contains=tuple(contains), skip=tuple(skip))


def judge(c, r):
    """None when the run satisfies the case, else a short reason."""
    if r.timeout:
        return "TIMEOUT"
    if r.trap and not c["stops"]:
        return f"TRAP {r.trap}"
    if r.refused:
        return f"the transpiler refused the program {r.codes}: {r.err.strip()[:200]}"
    bad = [k for k in c["absent"] if k in r.codes or k in (r.err or "")]
    if bad:
        return f"unwanted diagnostic {bad}: {(r.err or '').strip()[:300]}"
    if not c["stops"] and not r.ok:
        return f"failed: {r.brief()}"
    if c["want"] is not None and r.out != c["want"]:
        return f"stdout differs:\n  got  {r.out[:400]!r}\n  want {c['want'][:400]!r}"
    text = (r.out or "") + (r.err or "")
    for s in c["contains"]:
        if s not in text:
            return f"missing {s!r} in the output/diagnostics: {text[:300]!r}"
    return None


def run_cases(engines, cases, F, title=""):
    """Run every case on every engine. A failed case is one line per engine."""
    for e in engines:
        todo = []
        for c in cases:
            if e in c["skip"]:
                print(f"  note: [{e}] SKIPPED on purpose: {c['name']}")
            else:
                todo.append(c)
        if not todo:
            continue
        res = C.run_many(e, [c["src"] for c in todo], [c["stdin"] for c in todo])
        for c, r in zip(todo, res):
            why = judge(c, r)
            F.check(why is None, f"[{e}] {title}{c['name']}", why or "")


def check_wellformed(cases):
    names = set()
    for c in cases:
        assert c["name"] not in names, f"duplicate case name {c['name']}"
        names.add(c["name"])
        assert c["src"].endswith("\n"), c["name"]
        assert c["want"] is not None or c["stops"] or c["contains"], f"{c['name']}: nothing is asserted"
        if c["want"] is not None:
            assert c["want"] == "" or c["want"].endswith("\n"), c["name"]


def standard_main(describe, build_cases, self_check_extra=None, default_engines="interp,vm,wasm,py"):
    """argparse + run for the scripts that are just a case table."""
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default=default_engines)
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    cases = build_cases()
    if a.self_check:
        check_wellformed(cases)
        if self_check_extra:
            self_check_extra(cases)
        print(f"self-check ok ({len(cases)} cases)")
        return 0
    engines = C.parse_engines(a.engines)
    C.require_engines(engines)
    F = Failures()
    run_cases(engines, cases, F)
    return F.report(f"{describe} ({','.join(engines)}, {len(cases)} cases)")
