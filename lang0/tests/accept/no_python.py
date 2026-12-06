#!/usr/bin/env python3
"""Acceptance 4: `lang0.exe` and the editor work with NO Python around, and neither links a Python DLL.

  4.1  every `tests/cases` golden case that does not use the Python bridge passes with `lang0.exe` run from an environment where no Python is
       reachable: PATH without any folder that holds a Python (and without the Windows Store stubs), PYTHONHOME / PYTHONPATH / PYTHONSTARTUP /
       VIRTUAL_ENV ... removed, and the executable COPIED ALONE into an empty folder (so a sidecar DLL cannot save it). 100% of the cases.
  4.2  the import tables (normal and delay-load) of `lang0.exe` and of the editor contain no `python*.dll` (pure-Python PE parser below).
       The bridge is a separate optional component; without it, using the bridge ends with a clear Arabic diagnostic that carries an error
       code, a small exit code, no panic text and no crash.
Everything is checked from outside; nothing here needs a cargo build, only the executables.

Environment: LANG0_BIN (lang0.exe, as the other scripts), NAHJ_EDITOR_BIN (the editor executable; default: `midad.exe` beside lang0.exe,
then the editor build folders under the repository). A missing editor is exit code 2 (never a silent pass) for the `editor-imports` check.
Usage: no_python.py [--check all|cases|imports|bridge|editor-imports|env] [--self-check] [--exe PATH] [--editor PATH]
"""

import argparse
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import acc_common as A  # noqa: E402
from acc_common import main_guard  # noqa: E402

C = A.C
CRATE = A.CRATE
CASES_DIRS = [CRATE / "tests" / "cases", CRATE / "tests" / "cases" / "nahw"]

PY_ENV_VARS = ("PYTHONHOME", "PYTHONPATH", "PYTHONSTARTUP", "PYTHONUSERBASE", "PYTHONEXECUTABLE", "PYTHONPLATLIBDIR", "PYTHONNOUSERSITE",
               "PYTHON_BASIC_REPL", "VIRTUAL_ENV", "CONDA_PREFIX", "CONDA_DEFAULT_ENV", "PYENV_ROOT", "PYENV_VERSION", "PYTHONUTF8", "PYTHONIOENCODING")
PY_NAME = re.compile(r"^(python[\w.\-]*|pythonw[\w.\-]*|py|pyw)\.(exe|dll|bat|cmd)$", re.I)
PY_DLL = re.compile(r"^python[\w.\-]*\.dll$", re.I)


# --------------------------------------------------------------------------------------------- the environment with no Python
def folder_has_python(d):
    try:
        for n in os.listdir(d):
            if PY_NAME.match(n):
                return True
    except OSError:
        pass
    return False


def clean_env(base=None):
    """-> (env, removed_path_entries). PATH keeps the system folders; every folder that holds a Python (or looks like one) is dropped."""
    env = dict(base if base is not None else os.environ)
    for k in list(env):
        if k.upper() in PY_ENV_VARS or k.upper().startswith("PYTHON"):
            del env[k]
    kept, removed = [], []
    for d in env.get("PATH", env.get("Path", "")).split(os.pathsep):
        if not d:
            continue
        low = d.lower()
        if "python" in low or "windowsapps" in low or "conda" in low or "pyenv" in low or folder_has_python(d):
            removed.append(d)
        else:
            kept.append(d)
    for k in [k for k in env if k.upper() == "PATH"]:
        del env[k]
    env["PATH"] = os.pathsep.join(kept)
    return env, removed


def python_reachable(env):
    """Is any python/py executable (or a python DLL) found through this environment's PATH?"""
    for d in env.get("PATH", "").split(os.pathsep):
        if d and folder_has_python(d):
            return d
    return None


def alone(exe, tmp):
    """Copy the executable alone into an empty folder: nothing sits beside it."""
    d = Path(tmp) / "alone"
    d.mkdir(parents=True, exist_ok=True)
    dst = d / Path(exe).name
    shutil.copy2(exe, dst)
    return dst


# --------------------------------------------------------------------------------------------- PE import tables (pure Python)
def pe_imports(path):
    """-> {'imports': [dll names], 'delay': [dll names], 'bound': [...]} of a PE32/PE32+ file. Names are returned as written."""
    data = Path(path).read_bytes()
    if data[:2] != b"MZ":
        raise ValueError("not a PE file (no MZ)")
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError("not a PE file (no PE signature)")
    nsec, = struct.unpack_from("<H", data, pe + 6)
    opt_size, = struct.unpack_from("<H", data, pe + 20)
    opt = pe + 24
    magic, = struct.unpack_from("<H", data, opt)
    if magic == 0x10B:
        dd = opt + 96
    elif magic == 0x20B:
        dd = opt + 112
    else:
        raise ValueError(f"unknown optional header magic {magic:#x}")
    ndd, = struct.unpack_from("<I", data, dd - 4)
    secs = []
    sec0 = opt + opt_size
    for i in range(nsec):
        o = sec0 + 40 * i
        vsize, va, rsize, raw = struct.unpack_from("<IIII", data, o + 8)
        secs.append((va, max(vsize, rsize), raw, rsize))

    def rva(r):
        for va, size, raw, rsize in secs:
            if va <= r < va + max(size, 1):
                off = raw + (r - va)
                if off < len(data):
                    return off
        return None

    def cstr(r):
        o = rva(r)
        if o is None:
            return None
        e = data.index(b"\0", o)
        return data[o:e].decode("latin-1")

    def dir_entry(i):
        if i >= ndd:
            return 0, 0
        return struct.unpack_from("<II", data, dd + 8 * i)

    out = {"imports": [], "delay": []}
    r, size = dir_entry(1)  # import directory
    o = rva(r) if r else None
    while o is not None:
        oft, ts, fwd, name, ft = struct.unpack_from("<IIIII", data, o)
        if name == 0 and ft == 0:
            break
        n = cstr(name)
        if n:
            out["imports"].append(n)
        o += 20
    r, size = dir_entry(13)  # delay-load import directory
    o = rva(r) if r else None
    while o is not None:
        attrs, name = struct.unpack_from("<II", data, o)
        if attrs == 0 and name == 0:
            break
        if not attrs & 1:  # old style: absolute addresses; cannot be resolved without the image base
            base = struct.unpack_from("<Q", data, opt + 24)[0] if magic == 0x20B else struct.unpack_from("<I", data, opt + 28)[0]
            name -= base
        n = cstr(name)
        if n:
            out["delay"].append(n)
        o += 32
    return out


def python_dlls(path):
    t = pe_imports(path)
    return [n for n in t["imports"] + t["delay"] if PY_DLL.match(n)], t


# --------------------------------------------------------------------------------------------- locating the files
def lang0_exe(arg):
    if arg:
        return Path(arg)
    return C.find_bin()


def editor_exe(arg, exe):
    cands = []
    if arg:
        cands.append(Path(arg))
    if os.environ.get("NAHJ_EDITOR_BIN"):
        cands.append(Path(os.environ["NAHJ_EDITOR_BIN"]))
    cands.append(Path(exe).parent / "midad.exe")
    repo = CRATE.parent
    for sub in ("editor/src-tauri/target/release", "editor/target/release", "app/src-tauri/target/release", "app/target/release"):
        cands.append(repo / sub / "midad.exe")
    for c in cands:
        if c.is_file():
            return c
    raise C.HarnessError("the editor executable was not found: set NAHJ_EDITOR_BIN or pass --editor (tried: " + ", ".join(str(c) for c in cands[:4]) + " ...)")


# --------------------------------------------------------------------------------------------- 4.1 the golden cases
def uses_bridge(src):
    return 'بايثون "' in src or "مكتبة بايثون" in src


def golden_cases():
    cases = []
    for d in CASES_DIRS:
        for p in sorted(d.glob("*.l0")):
            src = p.read_text(encoding="utf-8")
            cases.append(dict(name=f"{d.name}/{p.stem}" if d.name != "cases" else p.stem, path=p, src=src,
                              inp=p.with_suffix(".in").read_text(encoding="utf-8") if p.with_suffix(".in").exists() else "",
                              out=p.with_suffix(".out").read_text(encoding="utf-8").replace("\r\n", "\n") if p.with_suffix(".out").exists() else None,
                              err=[l.strip() for l in p.with_suffix(".err").read_text(encoding="utf-8").splitlines() if l.strip()] if p.with_suffix(".err").exists() else None,
                              bridge=uses_bridge(src)))
    return cases


def run_cases(F, exe, tmp):
    env, removed = clean_env()
    F.check(python_reachable(env) is None, "the cleaned environment reaches no Python", f"still reachable through {python_reachable(env)}")
    print(f"  environment: {len(removed)} PATH folder(s) dropped, Python variables removed")
    me = alone(exe, tmp)
    work = Path(tmp) / "work"
    work.mkdir(exist_ok=True)
    try:
        v = subprocess.run([str(me), "--version"], capture_output=True, timeout=60, cwd=str(work), env=env)
        F.check(v.returncode == 0 and v.stdout.strip() != b"", "the executable, alone in an empty folder with no Python reachable, starts (--version)",
                f"rc={v.returncode:#x} (a missing DLL shows as 0xc0000135 with no output) stdout={v.stdout[:80]!r} stderr={v.stderr[:200]!r}")
    except subprocess.TimeoutExpired:
        F.check(False, "the executable starts (--version)", "TIMEOUT")
    cases = [c for c in golden_cases() if not c["bridge"]]
    assert cases, "no golden cases found"
    for d in CASES_DIRS:  # user modules imported by a case («استخدم أدوات») sit beside it
        for m in d.glob("*.nahj"):
            shutil.copy2(m, work / m.name)
    for c in cases:
        f = work / (c["name"].replace("/", "_") + ".l0")
        f.write_text(c["src"], encoding="utf-8", newline="\n")
        try:
            p = subprocess.run([str(me), str(f)], input=c["inp"].encode("utf-8"), capture_output=True, timeout=60, cwd=str(work), env=env)
        except subprocess.TimeoutExpired:
            F.check(False, f"case {c['name']}", "TIMEOUT")
            continue
        out, err = C._norm(p.stdout), C._norm(p.stderr)
        why = None
        if c["out"] is not None and out != c["out"]:
            why = f"rc={p.returncode & 0xFFFFFFFF:#x}: stdout differs: got {out[:200]!r} want {c['out'][:200]!r}"
        elif c["err"] is None and p.returncode != 0:
            why = f"unexpected failure rc={p.returncode}: {err[:300]}"
        elif c["err"] is not None:
            if p.returncode == 0:
                why = "expected an error but it ran successfully"
            else:
                codes = set(C.codes_of(err))
                missing = [k for k in c["err"] if k not in codes]
                if missing:
                    why = f"missing error codes {missing}, got {sorted(codes)}"
        if why is None and "python" in (err or "").lower() and p.returncode != 0 and c["err"] is None:
            why = f"mentions Python: {err[:200]}"
        F.check(why is None, f"case {c['name']}", why or "")
    print(f"  {len(cases)} non-bridge cases run ({len([c for c in golden_cases() if c['bridge']])} bridge cases left out)")


# --------------------------------------------------------------------------------------------- 4.2 import tables
def check_imports(F, label, path):
    try:
        bad, t = python_dlls(path)
    except Exception as e:  # noqa: BLE001
        F.check(False, f"{label}: import table readable", f"{path}: {e}")
        return
    F.check(len(t["imports"]) > 0, f"{label}: the parser found imports (sanity: it reads the table)", f"{path}: {t}")
    F.check(not bad, f"{label}: no python*.dll in the import tables", f"{path} imports {bad}; all: {t}")
    # a clean Windows has no Visual C++ runtime (the universal CRT, api-ms-win-crt-*, is part of Windows 10 and later)
    runtime = ("vcruntime", "msvcp")
    need = [n for k in ("imports", "delay") for n in t[k] if n.lower().startswith(runtime)]
    F.check(not need, f"{label}: no Visual C++ runtime DLL in the import tables", f"{path} imports {need}")


# --------------------------------------------------------------------------------------------- 4.2 the bridge without the component
BRIDGE_PROGRAMS = [
    ("low-level import", 'اطبع "قبل"\nليكن م = بايثون "math"\nاطبع م\nاطبع "بعد"\n'),
    ("a Python-only Arabic library", 'اطبع "قبل"\nاستخدم نامباي\nاطبع "بعد"\n'),
]
CRASH_MARKERS = ("panicked", "RUST_BACKTRACE", "thread 'main'", "stack overflow", "Traceback", "DLL", "dll was not found", "0xc0000")


def check_bridge(F, exe, tmp):
    env, _ = clean_env()
    me = alone(exe, tmp)
    work = Path(tmp) / "work"
    work.mkdir(exist_ok=True)
    for name, src in BRIDGE_PROGRAMS:
        f = work / f"bridge_{abs(hash(name)) % 10000}.l0"
        f.write_text(src, encoding="utf-8", newline="\n")
        try:
            p = subprocess.run([str(me), str(f)], capture_output=True, timeout=60, cwd=str(work), env=env)
        except subprocess.TimeoutExpired:
            F.check(False, f"bridge without the component: {name}", "TIMEOUT")
            continue
        out, err = C._norm(p.stdout), C._norm(p.stderr)
        text = out + err
        # the program may stop with a coded diagnostic, or (low-level form) return a `فشل` value that it prints
        coded = bool(C.codes_of(err))
        failure_value = p.returncode == 0 and "فشل" in out
        arabic = bool(re.search(r"[\u0600-\u06FF]{3,}", err if coded else out)) and "بايثون" in text
        no_crash = 0 <= p.returncode <= 255 and not any(m in text for m in CRASH_MARKERS)
        F.check(no_crash, f"bridge without the component: {name}: no crash, small exit code", f"rc={p.returncode} {text[:300]!r}")
        F.check(coded or failure_value, f"bridge without the component: {name}: a coded diagnostic (or a printed فشل)", f"rc={p.returncode} {text[:300]!r}")
        F.check(arabic, f"bridge without the component: {name}: the message is Arabic and says بايثون", f"{text[:300]!r}")
        F.check(out.startswith("قبل\n"), f"bridge without the component: {name}: the program ran up to the bridge use", f"out={out[:100]!r}")
        F.check(not (coded and "بعد" in out), f"bridge without the component: {name}: it did not go on after the error", f"out={out[:100]!r}")


# --------------------------------------------------------------------------------------------- self-check and main
def self_check():
    # the PE parser on a real file that is certainly there: this interpreter's own executable imports the python DLL on Windows builds
    exe = Path(sys.executable)
    if exe.suffix.lower() == ".exe":
        t = pe_imports(exe)
        assert t["imports"], t
        assert any(n.lower() == "kernel32.dll" for n in t["imports"]), t
    # a synthetic PE with a python import and a delay-load one
    blob = synthetic_pe(["KERNEL32.dll", "python314.dll"], ["python3.dll"])
    tmp = Path(tempfile.mkdtemp(prefix="nopy_"))
    try:
        (tmp / "x.exe").write_bytes(blob)
        bad, t = python_dlls(tmp / "x.exe")
        assert sorted(bad) == ["python3.dll", "python314.dll"], (bad, t)
        (tmp / "y.exe").write_bytes(synthetic_pe(["KERNEL32.dll", "ntdll.dll"], []))
        bad, t = python_dlls(tmp / "y.exe")
        assert bad == [] and t["imports"] == ["KERNEL32.dll", "ntdll.dll"], (bad, t)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    env, removed = clean_env({"PATH": os.pathsep.join([r"C:\Windows\system32", sys.exec_prefix, r"%USERPROFILE%\AppData\Local\Microsoft\WindowsApps"]), "PYTHONHOME": "x", "PYTHONPATH": "y"})
    assert "PYTHONHOME" not in env and "PYTHONPATH" not in env and r"C:\Windows\system32" in env["PATH"] and sys.exec_prefix not in env["PATH"], env
    assert PY_DLL.match("python314.dll") and PY_DLL.match("PYTHON3.DLL") and not PY_DLL.match("kernel32.dll") and not PY_DLL.match("pythonista.exe")
    assert uses_bridge('ليكن م = بايثون "math"') and not uses_bridge("اطبع 1")
    assert len([c for c in golden_cases() if not c["bridge"]]) >= 40
    print("self-check ok")
    return 0


def synthetic_pe(imports, delay):
    """A minimal PE32+ with one section that holds an import table and a delay-load table."""
    def align(n, a):
        return (n + a - 1) // a * a

    sec_va, sec_raw = 0x1000, 0x400
    body = bytearray()

    def add_str(s):
        off = len(body)
        body.extend(s.encode("latin-1") + b"\0")
        return sec_va + off

    names = [add_str(n) for n in imports]
    dnames = [add_str(n) for n in delay]
    while len(body) % 4:
        body.append(0)
    imp_off = len(body)
    for n in names:
        body.extend(struct.pack("<IIIII", 0, 0, 0, n, 0))
    body.extend(b"\0" * 20)
    dly_off = len(body)
    for n in dnames:
        body.extend(struct.pack("<II", 1, n) + b"\0" * 24)
    body.extend(b"\0" * 32)
    raw_size = align(len(body), 0x200)
    body.extend(b"\0" * (raw_size - len(body)))
    opt_size = 112 + 16 * 8
    hdr = bytearray(sec_raw)
    hdr[0:2] = b"MZ"
    struct.pack_into("<I", hdr, 0x3C, 0x80)
    hdr[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", hdr, 0x84, 0x8664, 1, 0, 0, 0, opt_size, 0x22)
    o = 0x84 + 20
    struct.pack_into("<H", hdr, o, 0x20B)
    struct.pack_into("<I", hdr, o + 108, 16)
    dd = o + 112
    struct.pack_into("<II", hdr, dd + 8 * 1, sec_va + imp_off, 20 * (len(names) + 1))
    struct.pack_into("<II", hdr, dd + 8 * 13, sec_va + dly_off if delay else 0, 32 * (len(dnames) + 1) if delay else 0)
    s = o + opt_size
    hdr[s:s + 8] = b".idata\0\0"
    struct.pack_into("<IIII", hdr, s + 8, len(body), sec_va, raw_size, sec_raw)
    return bytes(hdr) + bytes(body)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", default="all", choices=["all", "cases", "imports", "bridge", "editor-imports", "env"])
    ap.add_argument("--self-check", action="store_true")
    ap.add_argument("--exe")
    ap.add_argument("--editor")
    a = ap.parse_args()
    if a.self_check:
        return self_check()
    exe = lang0_exe(a.exe)
    F = C.Failures()
    tmp = tempfile.mkdtemp(prefix="nopy_")
    try:
        want = a.check
        if want in ("all", "env"):
            env, removed = clean_env()
            F.check(python_reachable(env) is None, "the cleaned environment reaches no Python", f"through {python_reachable(env)}")
            F.check(not any(k.upper().startswith("PYTHON") for k in env), "no PYTHON* variable is left", str([k for k in env if k.upper().startswith('PYTHON')]))
        if want in ("all", "cases"):
            run_cases(F, exe, tmp)
        if want in ("all", "imports"):
            check_imports(F, "lang0.exe", exe)
        if want in ("all", "editor-imports"):
            check_imports(F, "the editor", editor_exe(a.editor, exe))
        if want in ("all", "bridge"):
            check_bridge(F, exe, tmp)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    return F.report(f"no Python (4) ({exe.name})")


if __name__ == "__main__":
    main_guard(main)
