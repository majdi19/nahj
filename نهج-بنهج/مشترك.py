#!/usr/bin/env python3
"""أدوات مشتركة لبناء وفحص مترجم نهج بنهج: تشغيل المحرك، تشغيل المترجم (على المحرك أو مترجَمًا)، وتشغيل الناتج."""
import importlib
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
host = importlib.import_module("شغّل")

EXE = host.EXE
COMPILER = os.path.join(HERE, "مترجم.nahj")
# مهلة تشغيل الملف المترجَم (بالثواني). فحص الأخطاء المزروعة بيقصّرها: نسخة معطوبة ممكن تلف بلا نهاية
RUN_TIMEOUT = 120
ENTRY_INPUT = "مدخل_المترجم"


def read(path):
    return host.read(path)


def write_bytes(path, data):
    with open(path, "wb") as f:
        f.write(data)


def run_nahj(program_text, timeout=60):
    """يشغّل برنامج نهج على المحرك: (رمز الخروج، stdout بالبايتات)."""
    r = host.run_program(program_text, timeout)
    return r.returncode, r.stdout


def run_nahj_file(path, timeout=60):
    r = host.run_file(path, timeout)
    return r.returncode, r.stdout


def lang0_program(source, compiler=None):
    """برنامج المترجم على المحرك: دالة المدخل بترجع المصدر كنص، وبعدها المترجم كما هو."""
    if compiler is None:
        compiler = read(COMPILER)
    return "عرّف " + ENTRY_INPUT + "\n    أرجع " + host.literal(source) + "\n" + compiler


def compile_on_lang0(source, compiler=None, timeout=600):
    """المترجم (مكتوب بنهج) على المحرك: (رمز الخروج، نص بايثون بالبايتات)."""
    r = host.run_program(lang0_program(source, compiler), timeout)
    return r.returncode, r.stdout


def run_python(path, args=(), timeout=120):
    r = subprocess.run(
        [sys.executable, "-I", path, *args],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        timeout=timeout,
    )
    return r.returncode, r.stdout, r.stderr


def compile_with(compiled_compiler, source_path, timeout=600):
    """المترجم المترجَم (ملف بايثون) على ملف مصدر: (رمز الخروج، الناتج بالبايتات)."""
    rc, out, _ = run_python(compiled_compiler, [source_path], timeout=timeout)
    return rc, out


def run_code(code, timeout=None):
    """يشغّل نص بايثون (بايتات) من ملف مؤقت: (رمز الخروج، stdout). المهلة بترجع رمز "مهلة"."""
    fd, path = tempfile.mkstemp(suffix=".py", prefix="nahj-out-")
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(code)
        rc, out, _ = run_python(path, timeout=timeout or RUN_TIMEOUT)
        return rc, out
    except subprocess.TimeoutExpired:
        return "مهلة", b""
    finally:
        os.remove(path)


def bootstrap(directory, compiler=None, verbose=False):
    """م1 (على المحرك) ثم م2 (بايثون م1) ثم م3 (بايثون م2)، كلهن على نفس نص المصدر: (المسارات، الأزمنة، البايتات)."""
    source = compiler if compiler is not None else read(COMPILER)
    source_path = os.path.join(directory, "المصدر.nahj")
    write_bytes(source_path, source.encode("utf-8"))
    paths, times, blobs = [], [], []
    for stage in (1, 2, 3):
        t = time.perf_counter()
        if stage == 1:
            rc, out = compile_on_lang0(source, source)
        else:
            rc, out = compile_with(paths[-1], source_path)
        times.append(time.perf_counter() - t)
        if rc != 0:
            raise RuntimeError("المرحلة %d فشلت برمز %d" % (stage, rc))
        path = os.path.join(directory, "م%d.py" % stage)
        write_bytes(path, out)
        paths.append(path)
        blobs.append(out)
        if verbose:
            print("م%d: %d بايت، %.2f ث" % (stage, len(out), times[-1]))
    return paths, times, blobs


def programs_25():
    check = importlib.import_module("فحص_25")
    return [(rel, os.path.join(check.ROOT, rel)) for rel in check.programs()]
