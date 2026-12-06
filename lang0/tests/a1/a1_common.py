"""Shared harness for the stage-A1 acceptance tests (written BEFORE the feature, from decision pages 01 and 02).

The four engines of the criteria, all driven from the outside (no Rust API, so this compiles against any build):

    interp  the tree interpreter           lang0 FILE
    vm      the bytecode VM                lang0 --vm FILE
    wasm    lang0.wasm through node        tests/a1/wasm_runner.mjs (one node process, many programs)
    py      generated Python               lang0 حوّل FILE --إلى بايثون  ->  python -I -X utf8

Environment (all optional):
    LANG0_BIN         the lang0 executable (default: the newest of target/release|debug under lang0/ or CARGO_TARGET_DIR).
                      The `py` engine needs a build with `--features codegen-python`.
    LANG0_WASM        lang0.wasm (default web/lang0.wasm). The wasm must be rebuilt from the branch under test.
    A1_NODE           node executable (default: node on PATH)
    A1_JOBS           concurrent native processes (default 2; this machine is shared, keep it low)
    A1_INTERP_FLAGS   flags for the `interp` engine (default `--interp`: the VM is the default engine)
    A1_VM_FLAGS       flags for the `vm` engine (default `--vm`)
    A1_PY_FLAGS       extra flags for the Python transpiler (default none; try `--صارم`)
    A1_SYNTAX_BIN     an OLD lang0 only used by --self-check to parse the generated programs

Every script exits 0 on success, 1 on a test failure, 2 on a harness problem (missing engine...). A missing engine is
NEVER a silent pass: it is exit 2 with the reason, unless the caller dropped that engine from --engines on purpose.
"""

import atexit
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from decimal import Decimal
from pathlib import Path

sys.set_int_max_str_digits(0)  # the references print integers of ~300,000 digits

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent.parent  # lang0/
REPO = CRATE.parent
WASM_RUNNER = HERE / "wasm_runner.mjs"
WASM_GLUE = REPO / "web" / "lang0.js"

ALL_ENGINES = ["interp", "vm", "wasm", "py"]

# one constant, like the page says: the largest integer is 1,000,000 bits (decision 01). Tests keep clear of the exact edge.
MAX_BITS = 1_000_000
I64_MAX = 2**63 - 1
I64_MIN = -(2**63)

WORK = Path(tempfile.mkdtemp(prefix="a1_"))
atexit.register(lambda: shutil.rmtree(WORK, ignore_errors=True))


class HarnessError(Exception):
    """The test machinery itself cannot run (missing binary, node...). Reported as exit code 2."""


# --------------------------------------------------------------------------------------------- locating things


def find_bin():
    p = os.environ.get("LANG0_BIN")
    if p:
        if not Path(p).is_file():
            raise HarnessError(f"LANG0_BIN={p} does not exist")
        return Path(p)
    exe = "lang0.exe" if os.name == "nt" else "lang0"
    roots = []
    if os.environ.get("CARGO_TARGET_DIR"):
        roots.append(Path(os.environ["CARGO_TARGET_DIR"]))
    roots.append(CRATE / "target")
    found = [r / prof / exe for r in roots for prof in ("release", "debug") if (r / prof / exe).is_file()]
    if not found:
        raise HarnessError("no lang0 binary found: build one or set LANG0_BIN")
    return max(found, key=lambda f: f.stat().st_mtime)


def find_node():
    n = os.environ.get("A1_NODE") or shutil.which("node")
    if not n:
        raise HarnessError("node not found (needed for the wasm engine): put it on PATH or set A1_NODE")
    return n


def find_wasm():
    w = Path(os.environ.get("LANG0_WASM") or REPO / "web" / "lang0.wasm")
    if not w.is_file():
        raise HarnessError(f"lang0.wasm not found at {w}: build it (web/build.sh) or set LANG0_WASM")
    if not WASM_GLUE.is_file():
        raise HarnessError(f"{WASM_GLUE} missing")
    return w


def jobs():
    return max(1, int(os.environ.get("A1_JOBS", "2")))


def split_flags(name, default=""):
    return os.environ.get(name, default).split()


# --------------------------------------------------------------------------------------------- results


class Result:
    """What one engine did with one program."""

    def __init__(self, engine, rc=0, out="", err="", ms=0.0, codes=None, severities=None, timeout=False, refused=False, trap=None):
        self.engine = engine
        self.rc = rc  # process exit code / (0 if wasm ok else 1)
        self.out = out
        self.err = err
        self.ms = ms
        self.codes = codes or []  # diagnostic codes seen (X004, P001...)
        self.severities = severities or []
        self.timeout = timeout
        self.refused = refused  # py engine only: the transpiler declined the program (T0xx), not a failure
        self.trap = trap  # wasm trapped / panicked
        self.diags = []  # structured diagnostics (dicts with severity, code, line, col, message, help, suggestion) when the engine gave them

    @property
    def ok(self):
        return self.rc == 0 and not self.timeout and not self.trap and not self.refused

    @property
    def lines(self):
        return self.out.split("\n")[:-1] if self.out.endswith("\n") else self.out.split("\n")

    def brief(self):
        if self.timeout:
            return f"[{self.engine}] TIMEOUT"
        if self.trap:
            return f"[{self.engine}] TRAP {self.trap}"
        if self.refused:
            return f"[{self.engine}] transpiler refused {self.codes}"
        tail = (self.err or "").strip().splitlines()[:3]
        return f"[{self.engine}] rc={self.rc} codes={self.codes} {' | '.join(tail)}"


_CODE_RE = re.compile(r"(?:خطأ|تنبيه) \[([A-Z]\d{3})\]")


def codes_of(text):
    return _CODE_RE.findall(text or "")


def _norm(b):
    return b.decode("utf-8", "replace").replace("\r\n", "\n")


def _cli(args, stdin, timeout, cwd):
    t0 = time.perf_counter()
    try:
        p = subprocess.run(args, input=stdin.encode("utf-8"), capture_output=True, timeout=timeout, cwd=cwd)
    except subprocess.TimeoutExpired:
        return None, "", "", (time.perf_counter() - t0) * 1000
    return p.returncode, _norm(p.stdout), _norm(p.stderr), (time.perf_counter() - t0) * 1000


_counter = [0]


def _write_src(src):
    _counter[0] += 1
    f = WORK / f"p{_counter[0]}.l0"
    f.write_text(src, encoding="utf-8", newline="\n")
    return f


def _run_one(engine, src, stdin="", timeout=60):
    """interp / vm / py for one program. The working directory is a scratch folder (programs may write files)."""
    exe = str(find_bin())
    f = _write_src(src)
    cwd = str(WORK)
    if engine == "interp":
        args = [exe, *split_flags("A1_INTERP_FLAGS", "--interp"), str(f)]
    elif engine == "vm":
        args = [exe, *split_flags("A1_VM_FLAGS", "--vm"), str(f)]
    elif engine == "py":
        t_args = [exe, "حوّل", str(f), "--إلى", "بايثون", *split_flags("A1_PY_FLAGS")]
        rc, out, err, ms1 = _cli(t_args, "", timeout, cwd)
        if rc is None:
            return Result("py", rc=None, timeout=True, ms=ms1)
        if rc != 0:
            return Result("py", rc=rc, err=err, codes=codes_of(err), refused=True, ms=ms1)
        pyf = f.with_suffix(".py")
        pyf.write_text(out, encoding="utf-8", newline="\n")
        rc, out, err, ms2 = _cli([sys.executable, "-I", "-X", "utf8", str(pyf)], stdin, timeout, cwd)
        if rc is None:
            return Result("py", rc=None, timeout=True, ms=ms1 + ms2)
        return Result("py", rc=rc, out=out, err=err, ms=ms2, codes=codes_of(err))
    else:
        raise ValueError(engine)
    rc, out, err, ms = _cli(args, stdin, timeout, cwd)
    if rc is None:
        return Result(engine, rc=None, timeout=True, ms=ms)
    return Result(engine, rc=rc, out=out, err=err, ms=ms, codes=codes_of(err))


def _run_wasm(srcs, stdins=None, modes=None, timeout=300):
    wasm = find_wasm()
    node = find_node()
    jf = WORK / "wasm_jobs.json"
    of = WORK / "wasm_out.jsonl"
    jobs_ = [{"src": s, "stdin": (stdins[i] if stdins else ""), "mode": (modes[i] if modes else "run")} for i, s in enumerate(srcs)]
    jf.write_text(json.dumps(jobs_), encoding="utf-8")
    try:
        subprocess.run([node, "--max-old-space-size=1536", str(WASM_RUNNER), str(wasm), str(WASM_GLUE), str(jf), str(of)], capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        pass  # partial results are in the file; the first missing one is the program that hung
    recs = {}
    if of.is_file():
        for line in of.read_text(encoding="utf-8").splitlines():
            if line.strip():
                r = json.loads(line)
                recs[r["i"]] = r
    out = []
    for i in range(len(srcs)):
        r = recs.get(i)
        if r is None:
            out.append(Result("wasm", rc=None, timeout=True))
        elif "trap" in r:
            out.append(Result("wasm", rc=1, trap=r["trap"], ms=r["ms"]))
        else:
            res = Result("wasm", rc=0 if r["ok"] else 1, out=r["stdout"].replace("\r\n", "\n"), err=r["diagnostics"], ms=r["ms"], codes=r["codes"], severities=r["severities"])
            res.diags = r.get("diags", [])
            out.append(res)
    return out


def run_many(engine, srcs, stdins=None, timeout=60):
    """Run every program on one engine; returns a list of Result (same order)."""
    if engine == "wasm":
        return _run_wasm(srcs, stdins, timeout=max(120, timeout * 4))
    n = len(srcs)
    with ThreadPoolExecutor(max_workers=jobs()) as ex:
        futs = [ex.submit(_run_one, engine, s, (stdins[i] if stdins else ""), timeout) for i, s in enumerate(srcs)]
        return [f.result() for f in futs]


def run_one(engine, src, stdin="", timeout=60):
    return run_many(engine, [src], [stdin], timeout)[0]


def run_json(engine, src, timeout=60):
    """CLI `--json` run (interp or vm): the program runs as usual; the last stderr line is the JSON report with `diags`."""
    exe = str(find_bin())
    f = _write_src(src)
    flags = split_flags("A1_VM_FLAGS", "--vm") if engine == "vm" else split_flags("A1_INTERP_FLAGS", "--interp")
    rc, out, err, ms = _cli([exe, "--json", *flags, str(f)], "", timeout, str(WORK))
    if rc is None:
        return Result(engine, rc=None, timeout=True, ms=ms)
    res = Result(engine, rc=rc, out=out, err=err, ms=ms, codes=codes_of(err))
    for line in reversed(err.splitlines()):
        if line.startswith("{"):
            try:
                res.diags = json.loads(line).get("diags", [])
            except ValueError:
                pass
            break
    return res


def check_wasm(srcs):
    """wasm `check` (parse only): codes and severities, to look at warnings."""
    return _run_wasm(srcs, modes=["check"] * len(srcs))


def require_engines(engines):
    """Fail early (HarnessError -> exit 2) when an asked-for engine is not available."""
    if any(e in ("interp", "vm", "py") for e in engines):
        find_bin()
    if "wasm" in engines:
        find_wasm()
        find_node()


def parse_engines(arg):
    es = [e.strip() for e in arg.split(",") if e.strip()]
    bad = [e for e in es if e not in ALL_ENGINES]
    if bad:
        raise HarnessError(f"unknown engine(s) {bad}; choose from {ALL_ENGINES}")
    return es


# --------------------------------------------------------------------------------------------- Nahj display of Python values


def show_float(f):
    """How Nahj prints a float: the shortest round-trip digits, never an exponent, `.0` when integral."""
    if f != f:
        return "غير_رقم"
    if f in (float("inf"), float("-inf")):
        return "∞" if f > 0 else "-∞"
    s = format(Decimal(repr(f)), "f")
    if "." not in s:
        s += ".0"
    return s


def lit_float(f):
    """A float literal (exact: the shortest repr, expanded). Negatives come parenthesised."""
    s = show_float(f)
    return f"({s})" if s.startswith("-") else s


def lit_int(i):
    return f"({i})" if i < 0 else str(i)


def show(v, quoted=False):
    if isinstance(v, bool):
        return "صح" if v else "خطأ"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        return show_float(v)
    if isinstance(v, str):
        return '"' + v + '"' if quoted else v
    if isinstance(v, (list, tuple)):
        return "[" + "، ".join(show(x, True) for x in v) + "]"
    if v is None:
        return "فراغ"
    raise TypeError(type(v))


def int_to_float(i):
    """Python's int -> float (correctly rounded); OverflowError when out of range (Nahj: X004)."""
    return float(i)


# --------------------------------------------------------------------------------------------- reporting


class Failures:
    def __init__(self):
        self.items = []
        self.checked = 0

    def check(self, cond, label, detail=""):
        self.checked += 1
        if not cond:
            self.items.append((label, detail))
        return cond

    def report(self, title):
        print(f"{title}: {self.checked - len(self.items)}/{self.checked} checks passed")
        for label, detail in self.items[:40]:
            print(f"  FAIL {label}")
            for ln in str(detail).splitlines()[:12]:
                print(f"       {ln}")
        if len(self.items) > 40:
            print(f"  ... and {len(self.items) - 40} more")
        return 0 if not self.items else 1


def main_guard(fn):
    try:
        rc = fn()
    except HarnessError as e:
        print(f"HARNESS PROBLEM: {e}", file=sys.stderr)
        rc = 2
    sys.exit(rc)


def syntax_check_sources(srcs, allow_codes=("L006", "R001")):
    """--self-check helper: parse programs with an OLD lang0 (`افحص`). Only unexpected diagnostics count (R001 is the old-code
    warning of a lang0 that already has A1: a warning, not a syntax error).
    (The old lexer rejects big literals with L006, which the new one must accept; everything else must parse.)"""
    exe = os.environ.get("A1_SYNTAX_BIN") or os.path.expanduser("~/nahj/lang0.exe")
    if not Path(exe).is_file():
        print(f"(self-check: no old lang0 at {exe}; syntax check skipped)")
        return []
    bad = []
    for i, s in enumerate(srcs):
        if "نزولا" in s or "نزولًا" in s:
            continue  # the new loop word: the old parser cannot read it, nothing to check
        # the old lexer stops at literals over 64 bits (L006) and would hide parse errors: shrink them for the syntax check
        f = _write_src(re.sub(r"[0-9]{19,}", "7", s))
        rc, out, err, _ = _cli([exe, "افحص", str(f)], "", 30, str(WORK))
        cs = codes_of(err)
        unexpected = [c for c in cs if c not in allow_codes]
        if rc is None or unexpected:
            bad.append((i, cs, err.strip().splitlines()[:3]))
    return bad
