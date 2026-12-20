#!/usr/bin/env python3
"""برامج عشوائية على خلفية wasm بالوضعين (تشغيل JS، وتشغيل بنهج) مقابل محرك Rust: stdout ورمز الخروج.

الأصناف:
  نسخ     مولّد «فحص_نسخ_عشوائي.py» (قوائم بتتشارك وبتتغيّر)
  قواميس  قواميس جوّا قوائم وقوائم جوّا قواميس، وتغيير من كل طريق
  كثير    «قل» ونص باستبدالات وقائمة وقاموس بأكتر من 16 قيمة
  عناقيد  طول وفهرسة وحروف وبحث على نصوص فيها CR وLF وعلامات وإيموجي وهندي وهانغول

  python فحص_wasm_عشوائي.py [العدد_لكل_صنف=60] [البذرة=1] [--صنف اسم] [--وضع js|نهج]
المحرك: NAHJ_EXE. وحدة التشغيل بنهج: NAHJ_FULL_NW (وإلا «بذرة/تشغيل_كامل.nw»).
"""
import importlib
import os
import random
import subprocess
import sys
import tempfile

import مشترك as m
import فحص_wasm_25 as w

HERE = os.path.dirname(os.path.abspath(__file__))
FULL_NW = os.environ.get("NAHJ_FULL_NW") or os.path.join(HERE, "بذرة", "تشغيل_كامل.nw")
FULL_RUNNER = os.path.join(HERE, "تشغيل-نهج", "شغّل_كامل.mjs")
copies = importlib.import_module("فحص_نسخ_عشوائي")


def run_mode(mode, nw_path):
    env = {k: v for k, v in os.environ.items() if k != "NAHJ_RUNTIME_WASM"}
    runner = w.RUNNER
    if mode == "نهج":
        env["NAHJ_RUNTIME_WASM"] = FULL_NW
        runner = FULL_RUNNER
    try:
        r = subprocess.run(["node", runner, nw_path], stdin=subprocess.DEVNULL, capture_output=True, env=env, timeout=40)
    except subprocess.TimeoutExpired:
        return ("مهلة", b""), b""
    return (r.returncode, r.stdout), r.stderr


# ---------------------------------------------------------------- مولّدات


def dicts_program(r):
    def value():
        return r.choice([
            str(r.randrange(9)), "د", "أ", "ب", "(قاموس \"م\" هو %d)" % r.randrange(9), "(قائمة %d و د)" % r.randrange(9),
        ])

    def guard(name, kind, body):
        return ["إذا (نوع_القيمة %s) == \"%s\" و (عدد %s) أصغر من 12" % (name, kind, name)] + ["    " + x for x in body]

    def statement(depth):
        a = r.choice(["أ", "ب"])
        b = r.choice(["أ", "ب"])
        some = "إذا (عدد %s) أكبر من 0" % a
        options = [
            ["إذا (عدد %s) أصغر من 8" % a, "    أضف %s إلى %s" % (value(), a)],
            [some, "    د = عنصر %s من %s" % (r.choice(["1", "(عدد %s)" % a]), a)],
            [some, "    د = أول %s" % a],
            [some, "    د = آخر %s" % a],
            [some, "    د = احذف 1 من %s" % a],
            [some, "    ضع %s في %s عند 1" % (value(), a)],
            [some, "    أضف (عنصر 1 من %s) إلى %s" % (a, b)],
            guard("د", "قاموس", ["ضع %s في د عند \"ك%d\"" % (value(), r.randrange(3))]),
            guard("د", "قاموس", ["ضع %d في د عند \"م\"" % r.randrange(9)]),
            guard("د", "قائمة", ["أضف %d إلى د" % r.randrange(9)]),
            ["ضع %s في ق عند \"ل%d\"" % (value(), r.randrange(3))],
            ["إذا \"ل%d\" ضمن ق" % (i := r.randrange(3)), "    د = قيمة \"ل%d\" من ق" % i],
            ["إذا \"ل%d\" ضمن ق" % (j := r.randrange(3)), "    د = احذف \"ل%d\" من ق" % j],
            ["ق = قاموس \"م\" هو %s و \"ن\" هو د" % a],
            ["ب = قيم ق"],
            ["أ = معكوسة %s" % a],
            ["%s = %s + %s" % (a, b, a), "إذا (عدد %s) أكبر من 6" % a, "    %s = قائمة (قاموس \"م\" هو 0)" % a],
            ["قل أ و ب و د و ق"],
            ["قل %s" % a],
            ["ليكن لقطة = ق", "ضع %s في ق عند \"س\"" % value(), "قل لقطة"],
        ]
        if depth < 1 and r.random() < 0.15:
            inner = []
            for _ in range(r.randrange(1, 4)):
                inner += statement(depth + 1)
            x = "س%d" % r.randrange(1000)
            return (["لكل %s في %s" % (x, a)] + ["    " + line for line in inner]
                    + ["    إذا (نوع_القيمة %s) == \"قاموس\" و (عدد %s) أصغر من 8" % (x, x), "        ضع 7 في %s عند \"ح\"" % x,
                       "    قل %s" % x])
        return r.choice(options)

    body = ["ليكن أ = قائمة (قاموس \"م\" هو 1)", "ليكن ب = قائمة فارغة", "ليكن د = قاموس \"م\" هو 0",
            "ليكن ق = قاموس \"م\" هو 0"]
    for _ in range(r.randrange(8, 25)):
        body += statement(0)
    body.append("قل أ و ب و د و ق")
    return "\n".join(body) + "\n"


def wide_program(r):
    lines = ["ليكن ق = قاموس \"ا\" هو 1", "ليكن ل = قائمة 1 و 2", "ليكن ص = \"نص\""]

    def item(i):
        return r.choice([str(i), "ق", "ل", "ص", "\"ك%d\"" % i, "(قاموس \"م\" هو %d)" % i, "(قائمة %d و ق)" % i, "2.5", "صح"])

    for k in range(r.randrange(2, 5)):
        n = r.choice([1, 15, 16, 17, 18, 23, 40, 105])
        kind = r.choice(["say", "cat", "list", "dict"])
        if kind == "say":
            lines.append("قل " + " و ".join(item(i) for i in range(n)))
        elif kind == "cat":
            lines.append("قل \"" + " ".join("{%s}" % r.choice(["ق", "ل", "ص", "(عدد ل)"]) for _ in range(n)) + "\"")
        elif kind == "list":
            lines.append("ليكن م%d = قائمة %s" % (k, " و ".join(item(i) for i in range(n))))
            lines += ["قل م%d" % k, "ضع 9 في ق عند \"ب%d\"" % k, "أضف %d إلى ل" % k, "قل م%d و ق و ل" % k,
                      "ليكن ع%d = عنصر (عدد م%d) من م%d" % (k, k, k),
                      "إذا (نوع_القيمة ع%d) == \"قاموس\"" % k, "    ضع 5 في ع%d عند \"جديد\"" % k, "قل ع%d و م%d و ق" % (k, k)]
        else:
            lines.append("ليكن ف%d = قاموس %s" % (k, " و ".join("\"م%d\" هو %s" % (i, item(i)) for i in range(n))))
            lines += ["قل ف%d" % k, "ضع 8 في ق عند \"ج%d\"" % k, "أضف %d إلى ل" % k, "قل ف%d و ق و ل" % k, "قل (عدد ف%d)" % k]
    return "\n".join(lines) + "\n"


# CR LF ومسافة، لاتيني وعربي وحركات، ديفاناغاري وبنغالي (GB9c)، ZWJ وإيموجي وأعلام، هانغول، علامة لاتينية
CODEPOINTS = [97, 98, 46, 13, 10, 32, 1575, 1576, 1614, 1617, 2325, 2359, 2352, 2381, 2364, 2453, 2509, 2480, 8205, 8204,
              128104, 128105, 127471, 127476, 127997, 4352, 4449, 4520, 769, 44032, 44033, 233, 65039, 1536]


def graphemes_program(r):
    def text(low, high):
        pool = r.choice([CODEPOINTS, [97, 98, 13, 10], [97, 13, 10, 1575, 1614], [2325, 2381, 2364, 2359, 8205, 8204, 97],
                         CODEPOINTS])
        return [r.choice(pool) for _ in range(r.randrange(low, high))]

    def nahj(codes):
        return " + ".join("(حرف_الرقم %d)" % c for c in codes) if codes else "\"\""

    lines = []
    for k in range(4):
        s, p = "س%d" % k, "ف%d" % k
        codes = text(1, 9)
        start = r.randrange(len(codes))
        part = codes[start:start + r.randrange(1, 3)] if r.random() < 0.8 else text(1, 3)
        lines += [
            "ليكن %s = %s" % (s, nahj(codes)),
            "ليكن %s = %s" % (p, nahj(part)),
            "قل (طول %s) و (عدد %s) و (حروف %s)" % (s, s, s),
            "قل (معكوسة %s)" % s,
            "قل (أول %s) و (آخر %s) و (عنصر 1 من %s) و (عنصر (طول %s) من %s)" % (s, s, s, s, s),
            "لكل ي من 1 إلى طول %s" % s,
            "    قل (عنصر ي من %s)" % s,
            "لكل ح في %s" % s,
            "    قل ح و (طول ح)",
            "قل (قسّم %s عند \"\")" % s,
            "قل (قسّم %s عند %s)" % (s, p),
            "قل (يحتوي %s على %s) و (%s ضمن %s)" % (s, p, p, s),
            "قل (يبدأ %s مع %s) و (ينتهي %s مع %s)" % (s, p, s, p),
            "قل (استبدل %s من %s إلى \"-\")" % (s, p),
            "قل (أسطر %s) و (نظّف %s)" % (s, s),
        ]
    return "\n".join(lines) + "\n"


def copy_program(r):
    return copies.Program(r).build()


KINDS = {"نسخ": copy_program, "قواميس": dicts_program, "كثير": wide_program, "عناقيد": graphemes_program}


def main(argv):
    args = argv[1:]
    only = modes = None
    if "--صنف" in args:
        i = args.index("--صنف")
        only = args[i + 1]
        del args[i:i + 2]
    if "--وضع" in args:
        i = args.index("--وضع")
        modes = [args[i + 1]]
        del args[i:i + 2]
    count = int(args[0]) if args else 60
    seed = int(args[1]) if len(args) > 1 else 1
    modes = modes or ["js", "نهج"]
    compiler = m.read(w.COMPILER)
    failed = 0
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "برنامج.nahj")
        out = os.path.join(tmp, "برنامج.nw")
        for kind, make in KINDS.items():
            if only and kind != only:
                continue
            r = random.Random("%s-%d" % (kind, seed))
            good = {mode: 0 for mode in modes}
            codes = {}
            shown = 0
            done = 0
            while done < count:
                source = make(r)
                m.write_bytes(path, source.encode("utf-8"))
                try:
                    want = m.run_nahj_file(path, timeout=10)
                except subprocess.TimeoutExpired:
                    continue
                if len(want[1]) > 200000:
                    continue
                done += 1
                codes[want[0]] = codes.get(want[0], 0) + 1
                rc, code, err = w.compile_wasm(source, compiler)
                if rc == 0:
                    m.write_bytes(out, code)
                for mode in modes:
                    got, stderr = run_mode(mode, out) if rc == 0 else (("ترجمة", b""), err)
                    if got == want:
                        good[mode] += 1
                    elif shown < 2:
                        shown += 1
                        keep = os.path.join(os.environ.get("NAHJ_KEEP", tmp), "فشل-%s-%d-%d.nahj" % (kind, seed, done))
                        m.write_bytes(keep, source.encode("utf-8"))
                        print("فشل %s بوضع %s (برنامج %d) رمز المطلوب %s الطالع %s | %s" % (
                            kind, mode, done, want[0], got[0], __import__("فحص_25").first_difference(want[1], got[1])))
                        print("   stderr:", stderr.decode("utf-8", "replace").strip()[:200])
            failed += sum(count - g for g in good.values())
            print("%s (بذرة %d): %s من %d، رموز خروج المحرك %s" % (
                kind, seed, "، ".join("%s %d" % kv for kv in good.items()), count, codes), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
