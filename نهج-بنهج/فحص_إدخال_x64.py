#!/usr/bin/env python3
"""«اسأل» و«اسأل_عدد»: exe مقابل المحرك بنفس stdin (أنبوب): stdout بايت بايت ورمز الخروج.
  python فحص_إدخال_x64.py مترجم.exe lang0.exe [من إلى]     (بلا مدى: حالات «قياس_x64/إدخال» وBOM)"""
import glob, os, random, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
sys.stdout.reconfigure(encoding="utf-8")
COMPILER, ENGINE = sys.argv[1], sys.argv[2]
OUT = tempfile.mkdtemp(prefix="nahj-x64-input-")

def run(src, data, name, expected=None):
    exe = os.path.join(OUT, name + ".exe")
    c = subprocess.run([COMPILER, src, exe], capture_output=True, timeout=300)
    if c.returncode:
        return "refused", (c.stderr + c.stdout).decode("utf-8", "replace")[:200]
    e = subprocess.run([ENGINE, src], input=data, capture_output=True, timeout=60)
    x = subprocess.run([exe], input=data, capture_output=True, timeout=60)
    if expected is not None and (x.returncode, x.stdout) != (0, expected):
        return "DIFF", "expected rc 0 and %r, got rc %d and %r" % (expected, x.returncode, x.stdout)
    if (e.returncode, e.stdout) == (x.returncode, x.stdout):
        return "match rc=%d" % e.returncode, ""
    if x.returncode == 70 and e.stdout.startswith(x.stdout):
        return "stop70", x.stderr.decode("utf-8", "replace")[:150]
    at = next((i for i, (a, b) in enumerate(zip(e.stdout, x.stdout)) if a != b), min(len(e.stdout), len(x.stdout)))
    return "DIFF", "rc %d/%d at %d engine=%r x64=%r %s" % (e.returncode, x.returncode, at, e.stdout[max(0, at - 60):at + 60], x.stdout[max(0, at - 60):at + 60], x.stderr.decode("utf-8", "replace")[:150])

def number(r):
    d = "0123456789" if r.random() < 0.6 else r.choice(["٠١٢٣٤٥٦٧٨٩", "۰۱۲۳۴۵۶۷۸۹"])
    digits = lambda n: "".join(r.choice(d) for _ in range(n))
    s = r.choice(["", "", "-", "+", "−"]) + r.choice(["", "", "0", "00"]) + digits(r.choice([0, 1, 2, 3, 10, 18, 19, 20, 40]))
    if r.random() < 0.45:
        s += r.choice([".", ".", "٫"]) + digits(r.choice([0, 1, 2, 5, 17, 30]))
    return s

def line(r):
    k = r.random()
    if k < 0.65:
        s = number(r)
    elif k < 0.8:
        s = number(r) + r.choice(["x", "-", ".", " 1", "e3", ","]) + r.choice(["", number(r)])
    else:
        s = "".join(r.choice(["ا", "ب", " ", "x", "7", "،", ".", "-"]) for _ in range(r.randint(0, 12)))
    pad = ["", "", "", " ", "  ", "\t", "\u00a0", "\u3000", "\u2003"]
    return r.choice(pad) + s + r.choice(pad) + r.choice(["\n", "\n", "\r\n"])

counts = {}
def note(name, kind, detail):
    counts[kind] = counts.get(kind, 0) + 1
    if not kind.startswith("match"):
        print(name, kind, detail)

def conversion(r, seed):
    """برنامج «صحيح/عشري» من نصوص عشوائية: حرفية بالمصدر، ومن «اسأل»."""
    texts = [line(r).rstrip("\r\n").replace("\t", " ") for _ in range(30)]
    body = "ليكن أشكال = قائمة " + " و ".join('"%s"' % t for t in texts) + "\n"
    body += "لكل س في أشكال\n    ليكن ص = صحيح س\n    ليكن ع = عشري س\n    اطبع ص و ع و (نوع_القيمة ص) و (ص == ع) و (ع == (عشري س))\n"
    body += 'لكل ي من 1 إلى 10\n    ليكن ج = اسأل "؟ "\n    اطبع (صحيح ج) و (عشري ج)\n'
    body += 'لكل س في أشكال\n    اطبع (صحيح س عند الفشل (-1)) و (عشري س عند الفشل س)\n    اطبع (صحيح س عند الفشل 0) + (عشري س عند الفشل 0.5)\n'
    src = os.path.join(OUT, "t%d.nahj" % seed)
    open(src, "w", encoding="utf-8", newline="\n").write(body)
    return src, "".join(line(r) for _ in range(10)).encode()

if len(sys.argv) > 5 and sys.argv[5] == "تحويل":
    for seed in range(int(sys.argv[3]), int(sys.argv[4])):
        src, data = conversion(random.Random(seed), seed)
        note("convert %d" % seed, *run(src, data, "t%d" % seed))
elif len(sys.argv) > 4:
    for seed in range(int(sys.argv[3]), int(sys.argv[4])):
        r = random.Random(seed)
        n = r.randint(8, 20)
        fn = r.choice(["اسأل", "اسأل", "اسأل", "اسأل_عدد"])
        body = "لكل ي من 1 إلى %d\n    ليكن ج = %s \"س{ي}: \"\n    اطبع \"«{ج}»\" و (نوع_القيمة ج)\n" % (n, fn)
        if fn == "اسأل_عدد":
            body += "    اطبع ج + 1 و ج * ج\n"
        src = os.path.join(OUT, "r%d.nahj" % seed)
        open(src, "w", encoding="utf-8", newline="\n").write(body)
        data = "".join(line(r) for _ in range(r.randint(n - 3, n * 3))).encode()
        if r.random() < 0.3:
            data = data.rstrip(b"\r\n")
        note("seed %d" % seed, *run(src, data, "r%d" % seed))
else:
    for src in sorted(glob.glob(os.path.join(HERE, "قياس_x64", "إدخال", "*.nahj"))):
        name = os.path.basename(src)[:-5]
        kind, detail = run(src, open(src[:-5] + ".in", "rb").read(), name)
        print(name, kind, detail)
        counts[kind] = counts.get(kind, 0) + 1

    src = os.path.join(OUT, "bom.nahj")
    with open(src, "w", encoding="utf-8", newline="\n") as program:
        program.write('ليكن الجواب = اسأل "بدك تكمل؟ "\n'
                      'طالما الجواب يساوي "نعم"\n'
                      '    اطبع "كمان مرة"\n'
                      '    الجواب = اسأل "بدك تكمل؟ "\n'
                      'اطبع "خلصنا"\n')
    again = "بدك تكمل؟ كمان مرة\n"
    done = "بدك تكمل؟ خلصنا\n"
    for name, data, expected in [
        ("bom-start", "\ufeffنعم\r\nنعم\r\nلا\r\n", again * 2 + done),
        ("bom-later", "نعم\r\n\ufeffنعم\r\nلا\r\n", again + done),
        ("bom-double", "\ufeff\ufeffنعم\r\nنعم\r\nلا\r\n", done),
    ]:
        note(name, *run(src, data.encode("utf-8"), name, expected.encode("utf-8")))
print(counts)
sys.exit(1 if any(not k.startswith("match") for k in counts) else 0)
