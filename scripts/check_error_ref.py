"""Runs every example of the reference pages and compares what it prints with the page («الناتج»).

  python scripts/check_error_ref.py [--exe PATH] [--file أخطاء.md] [--vm-only | --tree-only] [--verbose]

Same rules as the Rust test `every_guide_example_runs_and_prints_its_output` (lang0/tests/a1_guide.rs):
  - the page is `lang0/docs/ref/*.md` (only the given file with --file): each `## ` entry has an example (the ```نهج block
    after `- مثال:`) and an output (the block after `- الناتج:`);
  - an entry may also carry a corrected program: the ```نهج block after `- الحل:` and what it prints, the block after
    `- ناتج الحل:` (no block = it prints nothing). Both are run and compared the same way. The Rust test and the editor
    generator read them as "an example" too, but the real `- مثال:` block always comes after them in the entry and wins;
    keep it that way (`الحل` and `ناتج الحل` before `مثال` and `الناتج`).
  - the example is written to `مثال.l0` in a fresh temp folder, run THERE with a private copy of the binary (so the path in the
    diagnostics is `مثال.l0` and the Python component next to the original is not found), `LANG0_SEED=12345`, no stdin;
  - what must equal the block: stdout followed by stderr, line ends normalised, trailing whitespace ignored;
  - both engines: the tree interpreter and `--vm`;
  - examples that need the Python bridge are skipped (as in the test when the feature is off).
The temp folder is never printed in a diagnostic (the run is inside it); if it ever shows up it is replaced by `.`.
Exit code 0 only when every example matches. The engine defaults to $LANG0_EXE, else the master build below.
"""

import re
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "lang0" / "docs" / "ref"
DEFAULT_EXE = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-fuzz-target-master/release/lang0.exe'


def parse(md, file):
    """Entries of one page, the way the Rust test and the editor generator read it, plus the optional corrected program."""
    entries, cur, field, fence = [], None, "", None
    for raw in md.replace("\r\n", "\n").split("\n"):
        if fence is not None:
            if raw.strip() == "```":
                kind, lines = fence
                fence = None
                if cur is not None:
                    cur[kind] = "\n".join(lines)
            else:
                fence[1].append(raw)
            continue
        if raw.startswith("## "):
            if cur is not None:
                entries.append(cur)
            cur = {"file": file, "title": raw[3:].strip(), "code": None, "output": None, "fix": None, "fix_output": None}
            field = ""
            continue
        if raw.startswith("```"):
            kind = {"الناتج": "output", "الحل": "fix", "ناتج الحل": "fix_output"}.get(field, "code")
            fence = (kind, [])
            continue
        if raw.startswith("- ") and ":" in raw[2:]:
            field = raw[2:].split(":", 1)[0].strip()
            if field == "الحل" and cur is not None:
                cur["fix_output"] = ""  # a corrected program without an output block prints nothing
    if cur is not None:
        entries.append(cur)
    return entries


def needs_python(code):
    return 'بايثون "' in code or "مكتبة بايثون" in code


def run(exe_copy, code, vm, workdir, exe_dir):
    (workdir / "مثال.l0").write_text(code + "\n", encoding="utf-8", newline="\n")
    cmd = [str(exe_copy)] + (["--vm"] if vm else []) + ["مثال.l0"]
    env = dict(os.environ, LANG0_SEED="12345")
    p = subprocess.run(cmd, cwd=workdir, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=30)
    text = p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace")
    text = text.replace("\r\n", "\n")
    for d in {str(workdir), str(workdir).replace("\\", "/")}:
        text = text.replace(d, ".")
    # an engine built with packs adds one sentence to the X017 help; the reference shows the core engine's text
    text = re.sub(r" وإن كانت حزمة، فضعها في مجلد «[^»]*»\.", "", text)
    return text


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=os.environ.get("LANG0_EXE", DEFAULT_EXE))
    ap.add_argument("--file", help="only this page of docs/ref (e.g. أخطاء.md)")
    ap.add_argument("--vm-only", action="store_true")
    ap.add_argument("--tree-only", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    a = ap.parse_args()
    if not Path(a.exe).exists():
        sys.exit(f"engine not found: {a.exe}")
    files = [REF / a.file] if a.file else sorted(REF.glob("*.md"))
    entries = []
    for f in files:
        entries += parse(f.read_text(encoding="utf-8"), f.name)
    modes = [False, True]
    if a.vm_only:
        modes = [True]
    if a.tree_only:
        modes = [False]
    work = Path(tempfile.mkdtemp(prefix="check_error_ref_"))
    exe_copy = work / "lang0-guide.exe"
    shutil.copy(a.exe, exe_copy)
    failures, ran, skipped = [], 0, 0
    try:
        for e in entries:
            if e["code"] is None or e["output"] is None:
                failures.append(f"{e['file']} / {e['title']}: the entry lacks an example or an output block")
                continue
            if needs_python(e["code"]):
                skipped += 1
                continue
            cases = [("example", e["code"], e["output"])]
            if e["fix"] is not None:
                cases.append(("fix", e["fix"], e["fix_output"] or ""))
            for what, code, expected in cases:
                for vm in modes:
                    got = run(exe_copy, code, vm, work, exe_copy.parent)
                    ran += 1
                    if got.rstrip() != expected.rstrip():
                        failures.append(
                            f"{e['file']} / {e['title']} ({what}) [{'vm' if vm else 'tree'}]\n"
                            f"--- expected ---\n{expected.rstrip()}\n--- got ---\n{got.rstrip()}"
                        )
                    elif a.verbose:
                        print(f"ok  {e['file']} / {e['title']} ({what}) [{'vm' if vm else 'tree'}]")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print(f"{len(entries)} entries, {ran} runs, {skipped} skipped (Python bridge), {len(failures)} failure(s)")
    if failures:
        print("\n\n".join(failures))
        sys.exit(1)


if __name__ == "__main__":
    main()
