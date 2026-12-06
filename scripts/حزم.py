"""فحص الحزم وفهرسها (قرارات/حزم-مواصفة.md).

  python scripts/حزم.py فهرس
  python scripts/حزم.py افحص --نهج <مسار lang0> [اسم_حزمة ...]
"""
import argparse
import gzip
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "حزم"
INDEX = ROOT / "فهرس.txt"
MAX_BYTES = 48 * 1024
MAX_GZIP = 12 * 1024
FIELDS = ["اسم", "نسخة", "لغة", "صلاحيات", "تعتمد", "رخصة", "مصدر_البيانات"]
NONE = "لا"
BUILTIN = {"رياضيات", "ملفات", "بتات", "ذاكرة", "خطر"}
# نص يدل على صلاحية (فحص نصّي، مش عزل)
USES = {
    "ملفات": [r"\bاقرأ\b", r"\bاكتب\b", r"\bألحق\b", r"\bموجود\b", r"استخدم\s+ملفات"],
    "برامج": [r"استخدم\s+نظام"],
    "شبكة": [r"استخدم\s+شبكة"],
    "بايثون": [r"\bبايثون\b", r"\bنادِ\b", r"استخدم\s+خطر"],
}


def packs():
    return sorted(p.name for p in ROOT.iterdir() if p.is_dir())


def source(name):
    return ROOT / name / f"{name}.nahj"


def manifest(name):
    out = {}
    for line in (ROOT / name / "بيان.txt").read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            key, _, value = line.partition("=")
            out[key.strip()] = value.strip()
    return out


def listed(value):
    return [] if value in ("", NONE) else [v for v in re.split(r"[،,\s]+", value) if v]


def closure(name):
    seen = []

    def walk(n):
        if n in seen:
            return
        seen.append(n)
        for dep in listed(manifest(n).get("تعتمد", NONE)):
            walk(dep)

    walk(name)
    return seen


def entry(name):
    data = source(name).read_bytes().replace(b"\r\n", b"\n")
    return f"{name}\t{manifest(name).get('نسخة', '?')}\t{len(data)}\t{hashlib.sha256(data).hexdigest()}"


def build_index():
    text = "# مولَّد: python scripts/حزم.py فهرس\n# اسم\tنسخة\tبايت\tsha256\n"
    return text + "".join(entry(n) + "\n" for n in packs())


def code_only(text):
    text = re.sub(r'"(\\.|[^"\\])*"', '""', text)
    return re.sub(r"(--|#).*", "", text)


def run(cmd, cwd, env=None, timeout=240):
    return subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True, encoding="utf-8", timeout=timeout)


def check(name, nahj):
    problems = []
    meta = manifest(name)
    problems += [f"البيان ناقص «{f}»" for f in FIELDS if not meta.get(f)]
    if meta.get("اسم") != name:
        problems.append("اسم البيان غير اسم المجلد")
    if name in BUILTIN:
        problems.append("الاسم مطابق لمكتبة مبنية")
    data = source(name).read_bytes().replace(b"\r\n", b"\n")
    packed = len(gzip.compress(data, 9, mtime=0))
    if len(data) > MAX_BYTES:
        problems.append(f"الحجم {len(data)} > {MAX_BYTES}")
    if packed > MAX_GZIP:
        problems.append(f"المضغوط {packed} > {MAX_GZIP}")
    if entry(name) not in INDEX.read_text(encoding="utf-8").splitlines():
        problems.append("الفهرس قديم: شغّل «فهرس»")
    code = code_only(data.decode("utf-8"))
    for perm, patterns in USES.items():
        if perm not in listed(meta.get("صلاحيات", NONE)) and any(re.search(p, code) for p in patterns):
            problems.append(f"بيستعمل «{perm}» بدون تصريح")
    tests = 0
    # مجلد مؤقت فيه الحزمة وتبعياتها بس: هاد كمان فحص «الشيل» (ما في ولا حزمة تانية موجودة)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for dep in closure(name):
            shutil.copy(source(dep), tmp / f"{dep}.nahj")
        example = ROOT / name / "مثال.nahj"
        shutil.copy(example, tmp / "مثال.nahj")
        got = run([nahj, "مثال.nahj"], tmp)
        want = (ROOT / name / "مثال.out").read_text(encoding="utf-8")
        if got.returncode != 0 or got.stdout.replace("\r\n", "\n") != want.replace("\r\n", "\n"):
            problems.append("ناتج المثال غير مثال.out")
        env = dict(os.environ, NAHJ=nahj, PACKS=str(tmp), PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
        for test in sorted((ROOT / name / "فحص").glob("*.py")):
            tests += 1
            got = run([sys.executable, str(test)], tmp, env)
            if got.returncode != 0:
                tail = "\n".join((got.stdout + got.stderr).splitlines()[-15:])
                problems.append(f"سقط {test.name}:\n{tail}")
    if tests == 0:
        problems.append("ما في فحوص")
    print(f"{'نجح' if not problems else 'سقط'}  {name}  {len(data)} بايت ({packed} مضغوط)، {tests} ملف فحص")
    for p in problems:
        print("   -", p)
    return not problems


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("command", choices=["فهرس", "افحص"])
    ap.add_argument("names", nargs="*")
    ap.add_argument("--نهج", dest="nahj")
    args = ap.parse_args()
    if args.command == "فهرس":
        INDEX.write_text(build_index(), encoding="utf-8", newline="\n")
        print(build_index(), end="")
        return 0
    if not args.nahj:
        ap.error("لازم --نهج")
    nahj = str(Path(args.nahj).resolve())
    results = [check(n, nahj) for n in (args.names or packs())]
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main())
