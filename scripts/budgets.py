"""Size and speed budgets for «نهج». Fails (exit 1) if anything regresses past its budget.
# str_concat budget is temporary (O(n^2) Rc<str> concat, fix planned); lower to ~300 after the string rope fix.

Measures the small CORE (default features): release binary size, core WASM size (raw + gzip), startup time of
an empty program, and the four VM benchmarks in spikes/bench. The optional TOOLS (cargo feature `tools`: Python
transpiler, Arduino, verifier, formatter) are measured too, each with its own generous budget:
full binary (binary_full_kb) and the lazily loaded lang0-tools.wasm (tools_wasm_kb / tools_wasm_gzip_kb). Budgets live in scripts/budgets.json.

«انشر» (published pages) is measured as well: the `--features packs,lawha` wasm that every published page carries (publish_wasm_kb) and
the size of one whole page (publish_page_kb), assembled by the editor's built exporter for a one-line program
(editor/scripts/page-size.mjs). So this script now needs the editor's JavaScript build: `node` on PATH and editor/node_modules
(`npm install` in editor/). It runs `node scripts/build.mjs` there (rewrites editor/dist); no Tauri build is needed.
A missing publish measurement fails the run, it is never skipped.

Timings (startup_ms, vm_*_ms): one warmup run that is not timed, then the MEDIAN of STARTUP_RUNS / VM_RUNS runs. A median
over its budget is measured once more (warmup included) and the second median is the verdict; the first one is printed.

Run:  python scripts/budgets.py            (builds release + wasm + editor/dist first)
      python scripts/budgets.py --no-build (measure existing artifacts)
"""

import gzip
import shutil
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import wasm_flags

ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT / "lang0"
TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or CRATE / "target")
EXT = ".exe" if os.name == "nt" else ""
EXE = TARGET / "release" / f"lang0{EXT}"
EXE_FULL = TARGET / "release" / f"lang0-full{EXT}"   # copy of the `--features tools` build, made by build()
WASM = TARGET / "wasm32-unknown-unknown" / "release" / "lang0.wasm"
WASM_CORE = TARGET / "wasm32-unknown-unknown" / "release" / "lang0-core.wasm"     # copies made by build()
WASM_TOOLS = TARGET / "wasm32-unknown-unknown" / "release" / "lang0-tools.wasm"
WASM_PUBLISH = TARGET / "wasm32-unknown-unknown" / "release" / "lang0-publish.wasm"
EDITOR = ROOT / "editor"
BENCH = CRATE / "tests" / "fixtures" / "benchmarks"
BUDGETS = json.loads((ROOT / "scripts" / "budgets.json").read_text(encoding="utf-8"))
ENV = dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "3"))
STARTUP_RUNS = 21
VM_RUNS = 5


def cargo(*args, env=ENV):
    subprocess.run(["cargo", *args], cwd=CRATE, check=True, env=env, timeout=900)


def wasm(*features, opt=None):
    # opt: extra rustc opt-level for the final crate only (the tools module is built with "z": speed does not matter there)
    cargo("rustc", "--release", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", *features,
          "--", *(["-C", f"opt-level={opt}"] if opt else []), "-C", "link-arg=-zstack-size=16777216",
          env=dict(ENV, CARGO_ENCODED_RUSTFLAGS=wasm_flags.flags()))   # no local paths inside the wasm


def build():
    cargo("build", "--release", "--features", "tools")          # full native build (tools)
    shutil.copyfile(EXE, EXE_FULL)
    cargo("build", "--release")                                  # core native build (the one the budgets judge)
    wasm(opt="z")   # web/build.sh: with the VM inside, "s" is over the gzip budget
    shutil.copyfile(WASM, WASM_CORE)
    wasm("--features", "packs,lawha", opt="z")                          # the engine inside a published page (web/build.sh)
    shutil.copyfile(WASM, WASM_PUBLISH)
    wasm("--features", "wasm-tools", opt="z")
    shutil.copyfile(WASM, WASM_TOOLS)
    editor_dist()


def editor_dist():
    if not (EDITOR / "node_modules" / "esbuild").is_dir():
        sys.exit("budgets.py needs editor/node_modules to measure the published page: run `npm install` in editor/")
    subprocess.run(["node", "scripts/build.mjs"], cwd=EDITOR, check=True, env=ENV, timeout=300, stdout=subprocess.DEVNULL)


def page_bytes():
    out = subprocess.run(["node", "scripts/page-size.mjs", str(WASM_PUBLISH)], cwd=EDITOR, check=True,
                         capture_output=True, text=True, encoding="utf-8", timeout=120)
    return int(out.stdout.split()[-1])


def run_ms(args, repeat):
    times = []
    for _ in range(repeat):
        t0 = time.perf_counter()
        subprocess.run(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True, timeout=120)
        times.append((time.perf_counter() - t0) * 1000)
    return times


def median_ms(key, args, repeat):
    """Warmup + median of `repeat` runs; one more round only when that median is over the budget of `key`."""
    def one_round():
        run_ms(args, 1)  # warmup, not timed
        return statistics.median(run_ms(args, repeat))

    value = one_round()
    limit = BUDGETS.get(key)
    if limit is not None and value > limit:
        print(f"{key}: median {value:.1f} over the budget {limit}, measuring once more")
        value = one_round()
    return value


def main():
    if "--no-build" not in sys.argv:
        build()
    results = {}
    results["binary_kb"] = EXE.stat().st_size / 1024
    if EXE_FULL.exists():
        results["binary_full_kb"] = EXE_FULL.stat().st_size / 1024
    raw = (WASM_CORE if WASM_CORE.exists() else WASM).read_bytes()
    results["wasm_kb"] = len(raw) / 1024
    results["wasm_gzip_kb"] = len(gzip.compress(raw, 9)) / 1024
    if WASM_TOOLS.exists():
        traw = WASM_TOOLS.read_bytes()
        results["tools_wasm_kb"] = len(traw) / 1024
        results["tools_wasm_gzip_kb"] = len(gzip.compress(traw, 9)) / 1024
    if not WASM_PUBLISH.exists() or not (EDITOR / "dist" / "publish.js").exists():
        sys.exit(f"published page not measured: missing {WASM_PUBLISH} or editor/dist (run without --no-build)")
    results["publish_wasm_kb"] = WASM_PUBLISH.stat().st_size / 1024
    results["publish_page_kb"] = page_bytes() / 1024
    with tempfile.TemporaryDirectory() as tmp:
        empty = Path(tmp) / "empty.l0"
        empty.write_text('قل "x"\n', encoding="utf-8")
        results["startup_ms"] = median_ms("startup_ms", [str(EXE), str(empty)], STARTUP_RUNS)
    for name in ("fib", "loop_sum", "list_build", "str_concat"):
        key = f"vm_{name}_ms"
        results[key] = median_ms(key, [str(EXE), "--vm", str(BENCH / f"{name}.l0")], VM_RUNS)

    failed = []
    print(f"{'المقياس':<22}{'القيمة':>12}{'الحد':>12}")
    for key, value in results.items():
        limit = BUDGETS.get(key)
        mark = "✓"
        if limit is not None and value > limit:
            mark = "✗"
            failed.append(key)
        print(f"{key:<22}{value:>12.1f}{(limit if limit is not None else float('nan')):>12.1f}  {mark}")
    if failed:
        print("تجاوز الحد: " + "، ".join(failed))
        sys.exit(1)
    print("كل الحدود تمام.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        try:
            s.reconfigure(encoding="utf-8")
        except Exception:
            pass
    main()
