"""Shared helpers of the page-09 acceptance scripts (`mem_*.py`), written BEFORE the code, from `قرارات/09-الذاكرة-والتحكم.md`
and `قائمة-القبول-29-نوفمبر.md` section 5 (and 3.2).

On top of `acc_common.py` (which sits on `a1/a1_common.py`) it adds what page 09 needs and the table runner of acc_common lacks:
  * extra command-line flags per case (`--ذاكرة 8م`, `--تقرير`, `--vm-report`, `--محاكاة`), extra environment, files created next to the
    program (a big file for the read-file pre-check, a module for the export rule), a working directory;
  * alternatives per expected line (a tuple), for the few places where the page leaves the representation open (`بت أ عند ن` as 1 or صح);
  * `any_of`: the program must stop with ONE of several diagnostic codes (where the page says «X002» for one phrase and «X029» for another
    and a value can fall under both); `anycode`: some diagnostic must show, whatever its code (the page says «خطأ» without a number);
  * a crash check on every run (rc, panic text): an error is always a CLEAN stop (spec: «تعذّر ... مش انهيار»).
Expected values are written by hand from the page or computed by Python, never copied from a lang0 binary.

Exit codes as everywhere: 0 pass, 1 failure, 2 the harness cannot run.
"""

import argparse
import os
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import acc_common as A  # noqa: E402

C = A.C
main_guard = A.main_guard

ERR_RE = re.compile(r"خطأ \[([A-Z]\d{3})\]")

# the eight width names of the page: unsigned «ط», signed «ص»
WIDTHS = [(f"{'ط' if not s else 'ص'}{b}", b, s) for s in (False, True) for b in (8, 16, 32, 64)]


def wrap(v, bits, signed):
    """two's complement wrap of an unbounded integer"""
    m = v & ((1 << bits) - 1)
    if signed and m >> (bits - 1):
        m -= 1 << bits
    return m


def rng(bits, signed):
    return (-(1 << (bits - 1)), (1 << (bits - 1)) - 1) if signed else (0, (1 << bits) - 1)


def fits(v, bits, signed):
    lo, hi = rng(bits, signed)
    return lo <= v <= hi


def lit(i):
    return C.lit_int(i)


def engine_flags(e):
    if e == "interp":
        return C.split_flags("A1_INTERP_FLAGS", "--interp")
    if e == "vm":
        return C.split_flags("A1_VM_FLAGS", "--vm")
    raise C.HarnessError(f"engine {e} cannot take extra flags here")


def mcase(name, src, want=None, *, stops=False, contains=(), absent=(), any_of=(), anycode=False, flags=(), files=None, env=None,
          stdin="", engines=None, check=None, rc=None, group="", skip=(), refusal=False):
    """One program. `want`: a list of lines (an item may be a tuple of accepted spellings) or None.
    stops=True: the program ends EARLY on a diagnostic; `want` is the output printed before it (exit code: see `rc`).
    rc: None (not checked), "stop" (non-zero, as every Nahj error is), or 0.
    engines: restrict to these engines (default every engine asked for on the command line; `py` only where named).
    check: callable(case, result) -> None | reason, for what the table cannot say. group: a name used by --skip."""
    alts = False
    if isinstance(want, (list, tuple)):
        alts = any(isinstance(x, (tuple, list)) for x in want)
        if not alts:
            want = "\n".join(want) + "\n" if want else ""
    return dict(name=name, src=src, want=want, alts=alts, stops=stops, contains=tuple(contains), absent=tuple(absent), any_of=tuple(any_of),
                anycode=anycode, flags=tuple(flags), files=files or {}, env=env or {}, stdin=stdin, engines=engines, check=check, rc=rc,
                group=group, skip=tuple(skip), refusal=refusal)


def crash(r):
    if r.rc is not None and (r.rc < 0 or r.rc >= 100):
        return f"CRASH rc={r.rc}"
    text = (r.err or "") + (r.out or "")
    for bad in ("panicked at", "stack overflow", "RUST_BACKTRACE", "X000"):
        if bad in text:
            return f"internal failure text {bad!r}: {text[:300]!r}"
    return None


def judge(c, r):
    """None when the run satisfies the case, else a short reason."""
    if r.timeout:
        return "TIMEOUT"
    why = crash(r)
    if why:
        return why
    text = (r.out or "") + (r.err or "")
    bad = [k for k in c["absent"] if k in r.codes or k in (r.err or "") or k in (r.out or "")]
    if bad:
        return f"unwanted diagnostic {bad}: {text.strip()[:300]!r}"
    if not c["stops"] and not c["refusal"] and c["rc"] != "stop" and r.rc != 0:
        return f"failed: {r.brief()}"
    if c["alts"]:
        got = lines(r)
        want = c["want"]
        if len(got) != len(want):
            return f"line count {len(got)} != {len(want)}: got {got[:12]!r}"
        for i, (g, w) in enumerate(zip(got, want)):
            if not (g in w if isinstance(w, (tuple, list)) else g == w):
                return f"line {i + 1}: got {g!r}, want {w!r}"
    elif c["want"] is not None and r.out != c["want"]:
        return f"stdout differs: got {r.out[:400]!r} want {c['want'][:400]!r}"
    for s in c["contains"]:
        if s not in text:
            return f"missing {s!r} in the output/diagnostics: {text[:300]!r}"
    if c["any_of"] and not any(k in text for k in c["any_of"]):
        return f"none of {list(c['any_of'])} in: {text[:300]!r}"
    if c["anycode"] and not ERR_RE.search(text):
        return f"no diagnostic at all (the page says it is an error): {text[:300]!r}"
    if c["rc"] == "stop" and r.rc in (0, None):
        return f"exit code {r.rc}, but the program had to stop with an error"
    if c["rc"] == 0 and r.rc != 0:
        return f"exit code {r.rc}, want 0: {text[:300]!r}"
    if c["check"]:
        return c["check"](c, r)
    return None


_LOCK = threading.Lock()


def prepare(c):
    with _LOCK:
        for name, content in c["files"].items():
            p = C.WORK / name
            if p.exists() and not callable(content):
                continue
            if callable(content):
                if p.exists():
                    continue  # a generated file (callable) is made once per run
                content = content()
            if isinstance(content, str):
                content = content.encode("utf-8")
            p.write_bytes(content)


def run_case(e, c):
    prepare(c)
    if e == "py":
        return C.run_one("py", c["src"], c["stdin"])
    exe = str(C.find_bin())
    f = C._write_src(c["src"])
    args = [exe, *engine_flags(e), *c["flags"], str(f)]
    # a program may write files; a fresh scratch folder per case would hide the shared ones, so the shared WORK folder is used
    env = dict(os.environ)
    env.update(c["env"])
    t0 = time.perf_counter()
    try:
        p = subprocess.run(args, input=c["stdin"].encode("utf-8"), capture_output=True, timeout=120, cwd=str(C.WORK), env=env)
    except subprocess.TimeoutExpired:
        return C.Result(e, rc=None, timeout=True, ms=(time.perf_counter() - t0) * 1000)
    err = C._norm(p.stderr)
    return C.Result(e, rc=p.returncode, out=C._norm(p.stdout), err=err, ms=(time.perf_counter() - t0) * 1000, codes=C.codes_of(err))


def run_cases(engines, cases, F, title="", skip_groups=()):
    for e in engines:
        todo = []
        for c in cases:
            if c["group"] in skip_groups:
                continue
            if c["engines"] is not None and e not in c["engines"]:
                continue
            if c["engines"] is None and e == "py":
                continue  # the generated-Python engine only runs the cases that name it
            if e in c["skip"]:
                print(f"  note: [{e}] SKIPPED on purpose: {c['name']}")
                continue
            todo.append(c)
        if not todo:
            continue
        with ThreadPoolExecutor(max_workers=C.jobs()) as ex:
            res = list(ex.map(lambda c: run_case(e, c), todo))
        for c, r in zip(todo, res):
            why = judge(c, r)
            F.check(why is None, f"[{e}] {title}{c['name']}", why or "")


def wellformed(cases):
    names = set()
    for c in cases:
        assert c["name"] not in names, f"duplicate case name {c['name']}"
        names.add(c["name"])
        assert c["src"].endswith("\n"), c["name"]
        assert c["want"] is not None or c["stops"] or c["contains"] or c["any_of"] or c["check"] or c["anycode"] or c["rc"] is not None, \
            f"{c['name']}: nothing is asserted"
        if isinstance(c["want"], str):
            assert c["want"] == "" or c["want"].endswith("\n"), c["name"]
        if c["alts"]:
            assert all(isinstance(x, (str, tuple, list)) for x in c["want"]), c["name"]


def standard_main(describe, build_cases, self_check_extra=None, default_engines="interp,vm", extra_args=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default=default_engines)
    ap.add_argument("--self-check", action="store_true")
    ap.add_argument("--skip", default="", help="comma-separated feature groups to skip (a cut feature: page 09, «القص إذا ضاق الوقت»)")
    if extra_args:
        extra_args(ap)
    a = ap.parse_args()
    skip = tuple(x for x in a.skip.split(",") if x)
    cases = build_cases()
    if a.self_check:
        wellformed(cases)
        if self_check_extra:
            self_check_extra(cases)
        print(f"self-check ok ({len(cases)} cases)")
        return 0
    engines = C.parse_engines(a.engines)
    C.require_engines(engines)
    F = C.Failures()
    run_cases(engines, cases, F, skip_groups=skip)
    n = sum(1 for c in cases if c["group"] not in skip)
    return F.report(f"{describe} ({','.join(engines)}, {n} cases{', skipped ' + a.skip if skip else ''})")


def lines(r):
    return r.out.split("\n")[:-1] if r.out.endswith("\n") else r.out.split("\n")


def stops_with(name, src, before, code, **kw):
    """A program that prints `before` (list of lines) and then stops on the diagnostic `code`."""
    return mcase(name, src, before, stops=True, contains=(code,), rc="stop", **kw)
