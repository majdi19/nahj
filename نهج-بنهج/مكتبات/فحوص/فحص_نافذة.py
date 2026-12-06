#!/usr/bin/env python3
"""فحص مكتبة «نافذة» على بديل وهمي (بلا ويندوز وبلا أي نافذة).

  python فحص_نافذة.py [--engine lang0.exe] [--x64 نهج_x64.exe] [--out مجلد] [--حدّث]

على جهاز مجدي: timeout 600 python فحص_نافذة.py
"""
import argparse
import glob
import hashlib
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIBS = os.path.dirname(HERE)
ROOT = os.path.dirname(os.path.dirname(LIBS))
SDK = r"C:\Program Files (x86)\Windows Kits\10\Include"
failures = []


def read(*parts):
    with open(os.path.join(*parts), encoding="utf-8-sig") as f:
        return f.read().replace("\r\n", "\n")


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def check(ok, name, detail=""):
    print(("  تمام  " if ok else "  سقط   ") + name + ("" if ok or not detail else ": " + detail))
    if not ok:
        failures.append(name)


def without_use(text):
    """بلا سطر «استخدم نافذة»، و«انتظر م» ← «نف_انتظر م» متل ما بيعمل مترجم x64."""
    text = re.sub(r"(?m)^([ \t]*)انتظر (?=\S)", r"\1نف_انتظر ", text)
    return "\n".join(l for l in text.split("\n") if l.strip() != "استخدم نافذة")


# ===================== فحوص ساكنة =====================

def signatures():
    block = read(LIBS, "واجهات.md").split("<!-- تواقيع:بداية -->")[1].split("<!-- تواقيع:نهاية -->")[0]
    table = {}
    for dll, name, count, _ in re.findall(r"^\| (\w+) \| (\w+) \| (\d+) \| (\w+) \|$", block, re.M):
        table[name] = (dll, int(count))
    return table


def library_calls(lib):
    """كل «خام_ويندوز» بالمكتبة: (dll، الدالة، عدد الوسطاء). «مع» جوّا قوس ما بتنعد."""
    calls = []
    for line in lib.split("\n"):
        code = line.split("--")[0]
        m = re.search(r'خام_ويندوز "(\w+)" مع "(\w+)"', code)
        if not m:
            continue
        depth = count = 0
        for token in re.findall(r"\(|\)|[^\s()]+", code[m.end():]):
            if token == "(":
                depth += 1
            elif token == ")":
                depth -= 1
                if depth < 0:
                    break
            elif token == "مع" and depth == 0:
                count += 1
        calls.append((m.group(1), m.group(2), count))
    return calls


def sdk_headers():
    versions = sorted(glob.glob(os.path.join(SDK, "10.*", "um")))
    if not versions:
        return None
    names = ["WinUser.h", "wingdi.h", "WinBase.h", "fileapi.h", "handleapi.h", "errhandlingapi.h",
             "libloaderapi.h", "synchapi.h", "profileapi.h", "sysinfoapi.h",
             "gdiplusinit.h", "gdiplusflat.h", "commdlg.h", "shellapi.h", "stringapiset.h"]
    text = ""
    for name in names:
        path = os.path.join(versions[-1], name)
        if os.path.exists(path):
            with open(path, encoding="latin-1") as f:
                text += f.read()
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.S)
    return re.sub(r"//[^\n]*", " ", text)


def prototype_arity(headers, name):
    m = re.search(r"(?:\b(?:WINAPI|APIENTRY|WINGDIPAPI)|STDAPI_\(\w+\))\s+%s\s*\(" % name, headers)
    if not m:
        return None
    depth, commas, body = 1, 0, ""
    for ch in headers[m.end():]:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                break
        elif ch == "," and depth == 1:
            commas += 1
        body += ch
    return 0 if body.strip().upper() in ("", "VOID") else commas + 1


# القيم اللي المكتبة معتمدة عليها (العقد §6 و§9)
CONSTANTS = {
    "WM_DESTROY": 2, "WM_SIZE": 5, "WM_PAINT": 15, "WM_CLOSE": 16, "WM_QUIT": 18, "WM_ERASEBKGND": 20,
    "WM_NULL": 0, "WM_KEYDOWN": 256, "WM_CHAR": 258, "WM_MOUSEMOVE": 512, "WM_LBUTTONDOWN": 513,
    "WM_RBUTTONDOWN": 516, "VK_BACK": 8, "VK_TAB": 9, "VK_RETURN": 13, "VK_ESCAPE": 27, "VK_SPACE": 32,
    "VK_LEFT": 37, "VK_UP": 38, "VK_RIGHT": 39, "VK_DOWN": 40, "VK_DELETE": 46, "WS_CAPTION": 0x00C00000,
    "WS_SYSMENU": 0x00080000, "WS_MINIMIZEBOX": 0x00020000, "SW_SHOW": 5, "DC_BRUSH": 18, "DC_PEN": 19,
    "TRANSPARENT": 1, "TA_RIGHT": 2, "ETO_RTLREADING": 0x80, "FW_NORMAL": 400, "DEFAULT_CHARSET": 1,
    "ANTIALIASED_QUALITY": 4, "PM_REMOVE": 1, "PM_NOREMOVE": 0, "GENERIC_WRITE": 0x40000000,
    "CREATE_ALWAYS": 2, "FILE_ATTRIBUTE_NORMAL": 0x80, "CREATE_WAITABLE_TIMER_HIGH_RESOLUTION": 2,
    "SRCCOPY": 0x00CC0020, "UOI_NAME": 2, "DIB_RGB_COLORS": 0,
}


def sdk_defines():
    versions = sorted(glob.glob(os.path.join(SDK, "10.*")))
    found = {}
    if not versions:
        return found
    for folder, name in [("um", "WinUser.h"), ("um", "wingdi.h"), ("um", "winnt.h"), ("um", "WinBase.h"),
                         ("um", "fileapi.h"), ("um", "synchapi.h")]:
        path = os.path.join(versions[-1], folder, name)
        if not os.path.exists(path):
            continue
        with open(path, encoding="latin-1") as f:
            for key, value in re.findall(r"^#define\s+(\w+)[ \t]+([^\n]+)", f.read(), re.M):
                found.setdefault(key, value.split("//")[0].split("/*")[0].strip())
    return found


def define_value(defines, name, depth=0):
    raw = defines.get(name)
    if raw is None or depth > 5:
        return None
    raw = re.sub(r"\(\s*(DWORD|LONG|UINT|WORD)\s*\)", "", raw)
    raw = re.sub(r"\b(0x[0-9A-Fa-f]+|\d+)[uUlL]+\b", r"\1", raw)
    for word in set(re.findall(r"\b[A-Z_][A-Z0-9_]+\b", raw)):
        value = define_value(defines, word, depth + 1)
        if value is None:
            return None
        raw = re.sub(r"\b%s\b" % word, str(value), raw)
    if not re.fullmatch(r"[\s0-9a-fA-FxX()|+\-]+", raw):
        return None
    return eval(raw)


def static_checks():
    lib = read(LIBS, "نافذة.nahj")
    table = signatures()
    calls = library_calls(lib)
    lines_with_call = sum(1 for l in lib.split("\n") if re.search(r"\bخام_ويندوز\b", l.split("--")[0]))
    check(len(calls) == lines_with_call, "كل سطر «خام_ويندوز» انقرا", f"{len(calls)}/{lines_with_call}")
    bad = [c for c in calls if table.get(c[1]) != (c[0], c[2])]
    check(not bad, f"{len(calls)} نداء بالمكتبة مطابق لجدول التواقيع", str(bad))
    unused = set(table) - {c[1] for c in calls}
    check(not unused, "ما في توقيع بالجدول بلا استعمال", str(unused))
    fake = read(LIBS, "بديل-وهمي", "خام_وهمي.nahj")
    listed = re.search(r'عرّف وهمي_تواقيع\n    أرجع "([^"]+)"', fake).group(1).split()
    check({s.split(":")[0]: int(s.split(":")[1]) for s in listed} == {k: v[1] for k, v in table.items()},
          "تواقيع البديل الوهمي = جدول العقد")
    top = [l for l in lib.split("\n") if l and not l[0].isspace() and not l.startswith("--")]
    check(all(l.startswith("عرّف ") for l in top), "المكتبة دوال بس (بلا متغيرات رئيسية)")
    public = {l.split()[1] for l in top if not l.split()[1].startswith("نف_")}
    contract = set(re.search(r"ما بيبدأ اسمها بـ`نف_`\*\*: `([^`]+)`", read(LIBS, "واجهات.md")).group(1).split())
    check(public == contract, "الأسماء العامة = قائمة العقد", str(public ^ contract))
    forbidden = re.findall(r"MessageBeep|\bBeep\b|PlaySound", "\n".join(l.split("--")[0] for l in lib.split("\n")))
    check(not forbidden, "ولا دالة صوت")

    headers = sdk_headers()
    if headers is None:
        print("  تخطّي  ترويسات Windows SDK مش موجودة")
    else:
        wrong = {n: (v[1], prototype_arity(headers, n)) for n, v in table.items() if prototype_arity(headers, n) != v[1]}
        check(not wrong, f"عدد وسطاء {len(table)} دالة = ترويسات SDK", str(wrong))
        defines = sdk_defines()
        wrong = {n: (v, define_value(defines, n)) for n, v in CONSTANTS.items() if define_value(defines, n) != v}
        check(not wrong, f"{len(CONSTANTS)} ثابت = ترويسات SDK", str(wrong))

    colors = os.path.join(LIBS, "مرجع", "ألوان.md")
    if os.path.exists(colors):
        reference = {n.strip(): int(v) for n, v in re.findall(r"^\| ([^|]+) \| \d+ \| \d+ \| \d+ \| (\d+) \|", read(colors), re.M)}
        in_lib = {n: int(v) for n, v in re.findall(r'اسم_ يساوي "([^"]+)"(?: أو اسم_ يساوي "[^"]+")? فأرجع (\d+)', lib)}
        check(reference == in_lib, f"{len(reference)} لون = مرجع/ألوان.md",
              str({n: (reference.get(n), in_lib.get(n)) for n in set(reference) ^ set(in_lib)}))
    else:
        print("  تخطّي  مرجع/ألوان.md مش موجود")

    for example in sorted(glob.glob(os.path.join(LIBS, "أمثلة", "*.nahj"))):
        count = len(read(example).rstrip("\n").split("\n"))
        check(count <= 15, f"المثال {os.path.basename(example)} ≤ 15 سطر", str(count))


# ===================== التشغيل على البديل =====================

def build(test_text):
    return "\n".join(["استخدم خطر", read(LIBS, "بديل-وهمي", "خام_وهمي.nahj"),
                      read(LIBS, "نافذة.nahj"), without_use(test_text), ""])


def run_engine(engine, name, source, out):
    path = os.path.join(out, name + ".nahj")
    write(path, source)
    p = subprocess.run([engine, "--محاكاة", name + ".nahj"], cwd=out, capture_output=True, timeout=120)
    stdout = p.stdout.decode("utf-8", "replace").replace("\r\n", "\n")
    lines = [l for l in stdout.split("\n") if not l.startswith("مسجّل ")]
    while lines and not lines[-1]:
        lines.pop()
    stderr = p.stderr.decode("utf-8", "replace").strip().split("\n")[0]
    return lines, p.returncode, stderr


def collect_bmp(lines, name, out):
    """سطور «ملف_بايتات/ملف_بكسلات» -> ملف BMP حقيقي وبصمة."""
    kept, data, files = [], None, []

    def finish():
        nonlocal data
        if data is not None:
            width = int.from_bytes(data[18:22], "little")
            height = -int.from_bytes(data[22:26], "little", signed=True)
            declared = int.from_bytes(data[2:6], "little")
            target = os.path.join(out, f"{name}-{len(files)}.bmp")
            with open(target, "wb") as f:
                f.write(data)
            files.append(target)
            kept.append(f"بصمة_BMP {width}x{height} بايتات={len(data)} المعلن={declared} "
                        f"sha256={hashlib.sha256(bytes(data)).hexdigest()[:16]}")
            data = None

    for line in lines:
        if line.startswith("ملف_بايتات "):
            if data is None:
                data = bytearray()
            data.extend(int(v) for v in line.split()[1:])
        elif line.startswith("ملف_بكسلات "):
            for v in line.split()[1:]:
                data.extend(int(v).to_bytes(4, "little"))
        elif data is not None and line.startswith("نداء "):
            kept.append(line)
        else:
            finish()
            kept.append(line)
    finish()
    return kept, files


def pixel(path, x, y):
    with open(path, "rb") as f:
        data = f.read()
    width = int.from_bytes(data[18:22], "little")
    offset = 54 + (y * width + x) * 4
    blue, green, red = data[offset:offset + 3]
    return (red, green, blue)


def tests(engine, out, update):
    cases = []
    for path in sorted(glob.glob(os.path.join(HERE, "[0-9][0-9]-*.nahj"))):
        cases.append((os.path.basename(path)[:-5], read(path)))
    for name, example, events in [("مثال-الضغطة", "ضغطة-بتغيّر-اللون", "أحداث-المثال"),
                                  ("مثال-الكرة", "كرة-متحركة", "أحداث-الكرة")]:
        cases.append((name, read(HERE, events + ".nahj") + "\n" + read(LIBS, "أمثلة", example + ".nahj")))
    expected_dir = os.path.join(HERE, "متوقع")
    os.makedirs(expected_dir, exist_ok=True)
    bitmaps = {}
    for name, text in cases:
        lines, code, stderr = run_engine(engine, name, build(text), out)
        lines, files = collect_bmp(lines, name, out)
        bitmaps[name] = files
        result = "\n".join(lines) + f"\n== رمز الخروج {code}\n" + (f"== {stderr}\n" if stderr else "")
        target = os.path.join(expected_dir, name + ".txt")
        if update:
            write(target, result)
        expected = read(target) if os.path.exists(target) else ""
        detail = ""
        if result != expected:
            write(os.path.join(out, name + ".actual.txt"), result)
            a, b = result.split("\n"), expected.split("\n")
            i = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), min(len(a), len(b)))
            detail = f"أول فرق بالسطر {i + 1}: {a[i:i + 1]} / المتوقع {b[i:i + 1]}"
        # خطأ لفظي أو نحوي أو اسم مش معروف معناه الفحص ما اشتغل أصلًا، حتى لو «طابق» المتوقع
        broken = re.search(r"\[(L|P)\d+\]|\[X001\]", stderr)
        if broken:
            detail = stderr
        check(result == expected and not broken and bool(lines), f"{name} ({len(lines)} سطر)", detail)
    # بكسلات من الصورة المحفوظة، مستقلة عن ملف المتوقع
    if bitmaps.get("01-فتح-ورسم"):
        bmp = bitmaps["01-فتح-ورسم"][0]
        for (x, y), color, what in [((2, 3), (255, 0, 0), "زاوية المستطيل"), ((11, 8), (255, 0, 0), "آخر بكسل فيه"),
                                    ((12, 8), (255, 255, 255), "برّا المستطيل"), ((25, 15), (0, 0, 255), "مركز الدائرة"),
                                    ((33, 15), (0, 0, 255), "حافة الدائرة"), ((34, 15), (255, 255, 255), "برّا الدائرة"),
                                    ((0, 29), (0, 128, 0), "أول الخط"), ((39, 20), (255, 255, 255), "نهاية الخط ما بتنرسم")]:
            got = pixel(bmp, x, y)
            check(got == color, f"بكسل {what} ({x}،{y})", f"{got} بدل {color}")
    else:
        check(False, "صورة BMP انحفظت")


def x64_check(compiler, engine, out):
    if not os.path.exists(compiler):
        print("  تخطّي  مترجم x64 مش موجود: " + compiler)
        return
    lib = read(LIBS, "نافذة.nahj")
    stubs = read(HERE, "بدائل-x64.nahj")
    programs = [("x64-منطق", read(HERE, "منطق-x64.nahj"), True)]
    for example in sorted(glob.glob(os.path.join(LIBS, "أمثلة", "*.nahj"))):
        programs.append(("x64-" + os.path.basename(example)[:-5], read(example), False))
    for number, (name, text, run) in enumerate(programs):
        source = "\n".join([stubs, lib, without_use(text), ""])
        write(os.path.join(out, f"x{number}.nahj"), source)
        p = subprocess.run([compiler, f"x{number}.nahj", f"x{number}.exe"], cwd=out, capture_output=True, timeout=300)
        ok = p.returncode == 0 and os.path.exists(os.path.join(out, f"x{number}.exe"))
        check(ok, f"{name}: مترجم x64 قبل المكتبة", p.stderr.decode("utf-8", "replace")[:300])
        if ok and run:
            # البدائل فاضية: برنامج كونسول بلا أي نداء ويندوز للنوافذ
            exe = subprocess.run([os.path.join(out, f"x{number}.exe")], cwd=out, capture_output=True, timeout=30)
            native = exe.stdout.decode("utf-8", "replace").replace("\r\n", "\n").strip()
            lines, code, _ = run_engine(engine, name, source, out)
            check(code == 0 and exe.returncode == 0 and native == "\n".join(lines).strip(),
                  f"{name}: ناتج exe = ناتج المحرك", f"{native[:200]!r} / {lines[:5]}")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--engine", default=os.environ.get("NAHJ_ENGINE") or os.path.join(ROOT, "lang0", "target", "release", "lang0.exe"))
    ap.add_argument("--x64", default=os.path.join(ROOT, "نهج-بنهج", "بذرة_x64", "نهج_x64.exe"))
    ap.add_argument("--out")
    ap.add_argument("--حدّث", dest="update", action="store_true", help="اكتب الناتج الحالي كمتوقع (راجع الفرق بـgit)")
    args = ap.parse_args()
    out = os.path.abspath(args.out) if args.out else tempfile.mkdtemp(prefix="nahj-window-")
    os.makedirs(out, exist_ok=True)
    print("== فحوص ساكنة")
    static_checks()
    if not os.path.exists(args.engine):
        sys.exit("محرك Rust مش موجود: " + args.engine + " (مرّر --engine)")
    print("== البديل الوهمي")
    tests(os.path.abspath(args.engine), out, args.update)
    print("== مترجم x64 (قبول المكتبة)")
    x64_check(os.path.abspath(args.x64), os.path.abspath(args.engine), out)
    print(f"== النتيجة: {'كله تمام' if not failures else str(len(failures)) + ' سقط'} (الملفات: {out})")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
