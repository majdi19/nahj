"""Runs the 30 acceptance programs: python run30.py [engines]   (interp,vm,wasm,py). Env: LANG0_BIN (exe) as in tests/a1/a1_common.py."""
import os, subprocess, sys
from pathlib import Path
H = Path(__file__).resolve().parent
sys.path.insert(0, str(H.parent / "a1"))
import a1_common as C
engines = (sys.argv[1] if len(sys.argv) > 1 else "interp,vm").split(",")
exe = os.environ.get("LANG0_BIN") or str(H.parent.parent / "target/release/lang0.exe")
# generated Python stops with Python's own error for a Nahj code; a program of page 09 is refused with T006
PY_ERR = {"X003": "ZeroDivisionError", "X005": "IndexError", "X006": "KeyError", "X021": "AssertionError"}
bad = 0
for e in engines:
    n = ok = 0
    for f in sorted(H.glob("[0-9][0-9]-*.nahj")):
        rd = lambda s: f.with_suffix(s).read_text(encoding="utf8") if f.with_suffix(s).exists() else ""
        want, code, inp = rd(".out"), rd(".code").strip(), rd(".in")
        if e in ("wasm", "py") and f.name.startswith("16-"):
            print(f"[{e}] note: SKIPPED {f.name}: no module files on this engine (X017/T006)")
            continue
        n += 1
        if e in ("interp", "vm"):
            env = {**os.environ, "LANG0_VM": "1" if e == "vm" else "0"}
            p = subprocess.run([exe, "--vm" if e == "vm" else "--interp", f.name], cwd=H, input=inp.encode(), capture_output=True, timeout=30, env=env)
            out, err = p.stdout.decode("utf8", "replace").replace("\r\n", "\n"), p.stderr.decode("utf8", "replace")
            rc = p.returncode
            fine = out == want and (code in err and rc != 0 if code else rc == 0)
        else:
            r = C.run_many(e, [f.read_text(encoding="utf8")], [inp])[0]
            out, err = r.out or "", (r.err or "") + " ".join(r.codes)
            if e == "py" and f.name[:2] >= "25":
                fine = r.refused and "T006" in r.codes
            else:
                fine = out == want and (not r.refused and r.rc != 0 and (PY_ERR.get(code, code) if e == "py" else code) in err if code else r.ok)
        ok += fine
        if not fine:
            bad += 1
            print(f"[{e}] {f.name}: want code {code or '-'}\n   got  {out[-300:]!r}\n   want {want[-300:]!r}\n   err  {err[-400:]!r}")
    print(f"[{e}] {ok}/{n}")
sys.exit(bool(bad))
