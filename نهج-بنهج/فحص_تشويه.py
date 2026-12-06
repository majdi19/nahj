#!/usr/bin/env python3
"""المرحلة الثانية، بند ب: برامج مشوّهة آليًا، محلّل المحرك («افحص»، بلا تشغيل) مقابل المحلّل المشترك.

لكل برنامج مشوّه ثلاث أحكام (قبول/رفض):
  المحرك      «nahj افحص ملف»: محلّل المحرك بس (check_source = parser::parse، بلا فحص أنواع ولا تشغيل)
  المحلّل     المحلّل المشترك لحاله (لفظ، علّم_السالب، حلّل_برنامج من «مفسر.nahj»)، مترجَم لبايثون بالمترجم
  المترجم     المترجم كله (م2): المحلّل المشترك + فحوص الجزء المعلن

  python فحص_تشويه.py البذرة [بذرة...] [--عدد 1000] [--سجل مجلد]
  python فحص_تشويه.py --من-سجل ملف.jsonl[,ملف...] [--أمثلة 3]      مثال مصغّر آليًا لكل نوع فرق

الأرقام: «المحرك رفض والمحلّل قبل» و«المحرك قبل والمحلّل رفض»، ونفسهم للمترجم، مجمّعة برمز خطأ المحرك.
البرامج المشوّهة بتنكتب بمجلد مؤقت (أو بمجلد «--سجل» اللي بتحدده، برّا المستودع). كل تشغيل إله مهلة، وما في ولا برنامج بينشغّل.
"""
import collections
import importlib
import json
import os
import random
import re
import subprocess
import sys
import tempfile
import time

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
build = importlib.import_module("ابنِ")

TIMEOUT = 20
DRIVER = """\
عرّف تحليل مصدر
    ليكن رموز = لفظ مصدر
    ليكن جاهزة_ = جدول_الجاهزة
    ليكن معروفة = أسماء_معروفة رموز مع جاهزة_
    رموز = علّم_السالب رموز مع معروفة
    ليكن جمل = حلّل_برنامج رموز
    أرجع "تمام"
قل تحليل مدخل_المترجم
"""

# كلمات المحرك (lang0/كلمات.txt) وعلامات: منها التبديل والإدخال
WORDS = """ليكن لتكن وليكن فليكن ثابت عرّف عدّل أرجع إذا وإلا طالما كرر مرات مرة لكل في من إلى نزولًا مع على عند عن توقف تابع
نوع له إما أو و ليس حسب حالة استخدم صح خطأ غلط قل اطبع حاول نجاح فشل قائمة قاموس يعطي ضمن التي لا يساوي تساوي يقل يزيد فأرجع
فتوقف فتابع فقل انتظر غير_آمن أكبر أصغر هو فارغة فارغ شيء الفشل الحلقة يشترط يضمن ينقص النتيجة كل لحظة ثم بعد زد انقص
وإذا فإذا إلا دالة متغير طابق تعداد اختبر عام أي منطقي فراغ نتيجة خيار بعض لا_شيء طول عدد صحيح عشري نص مجموع متوسط مطلق
تقريب أول آخر عنصر مرتبة معكوسة يحتوي طبّق اجمع أضف احذف رتّب اعكس ضع قيمة مفاتيح قيم قسّم أسطر نظّف استبدل حروف يبدأ ينتهي
اسأل اسأل_عدد نجح نوع_القيمة جذر ملفات رياضيات اكتب اقرأ متى كان اجعل س ص ن مجموعه الشي""".split()
PUNCT = ["(", ")", "[", "]", "{", "}", "+", "-", "*", "/", "//", "%", "^", "=", "==", "!=", "<", ">", "<=", ">=", "+=", "-=",
         "*=", "/=", ",", "،", ":", ";", "؛", ".", "#", "--", "\"", "\\", "≠", "≤", "≥", "×", "÷", "٪", "?", "؟", "!", "$", "'",
         "@", "&", "|", "~", "`", "’", "“", "«", "»", "…", "–", "·", "_", "۔", "0", "1", "42", "3.5", "٧", "0x1F", "1_000",
         "1.", ".5", "1e5", "007", "{{", "}}", "\\n", "\\q", "\"\"", "\"{س}\"", "\"{\"", "\"}\""]
CHARS = list("()[]{}\"'\\.,;:،؛؟?!$@&|~`#-+*/%^=<>_ \t") + ["ً", "ّ", "َ", "ـ", "‏", "‌", " ", " ", "۔", "٫",
                                                             "٬", "١", "x", "A", "é", "…", "«", "×", "’"]

TOKEN = re.compile(
    r'"(?:\\.|[^"\\\n])*"?|--[^\n]*|#[^\n]*|[ \t]+|\n|[0-9٠-٩]+(?:[._٫٬][0-9٠-٩]+)*'
    r'|==|!=|<=|>=|\+=|-=|\*=|/=|//|[^\s"()\[\]{}+\-*/%^=!<>,،:;؛.#≠≤≥×÷٪\\؟?۔]+|.', re.S)


def tokens(text):
    return TOKEN.findall(text)


def solid(toks):
    return [i for i, t in enumerate(toks) if not t.isspace()]


def mutate_once(text, rnd, vocabulary):
    """تشويه واحد."""
    kind = rnd.randrange(20)
    toks = tokens(text)
    lines = text.split("\n")
    where = solid(toks)
    if not where or len(lines) < 2:
        return text + rnd.choice(vocabulary)
    i = rnd.choice(where)
    row = rnd.randrange(len(lines))
    if kind == 0:
        del toks[i]
    elif kind == 1:
        toks.insert(i, toks[i] + rnd.choice([" ", ""]))
    elif kind == 2:
        j = rnd.choice(where)
        toks[i], toks[j] = toks[j], toks[i]
    elif kind == 3:
        toks[i] = rnd.choice(vocabulary)
    elif kind == 4:
        toks.insert(i, rnd.choice(vocabulary) + rnd.choice([" ", " ", ""]))
    elif kind == 5:
        toks.insert(i + 1, rnd.choice(["", " "]) + rnd.choice(vocabulary))
    elif kind == 6:
        del lines[row]
        return "\n".join(lines)
    elif kind == 7:
        lines.insert(row, lines[row])
        return "\n".join(lines)
    elif kind == 8:
        other = rnd.randrange(len(lines))
        lines[row], lines[other] = lines[other], lines[row]
        return "\n".join(lines)
    elif kind == 9:
        change = rnd.choice(["  ", " ", "    ", "\t", "-1", "-4", "-all"])
        body = lines[row]
        if change == "-1":
            lines[row] = body[1:] if body[:1] in (" ", "\t") else body
        elif change == "-4":
            lines[row] = body[4:] if body.startswith("    ") else body.lstrip()
        elif change == "-all":
            lines[row] = body.lstrip()
        else:
            lines[row] = change + body
        return "\n".join(lines)
    elif kind == 10:
        toks.insert(i + rnd.randrange(2), rnd.choice("()()()[]{}"))
    elif kind == 11:
        strings = [k for k, t in enumerate(toks) if t.startswith('"')]
        if not strings:
            toks.insert(i, ' "' + rnd.choice(["", "{", "}", "{ }", "{س}", "{1 2}", "{{", "\\", "\\q", "{(1}", "أ{ن + 1}ب"]) + '"')
        else:
            k = rnd.choice(strings)
            s = toks[k]
            choice = rnd.randrange(4)
            if choice == 0:
                toks[k] = s[:-1]
            elif choice == 1:
                toks[k] = s[1:]
            else:
                at = rnd.randrange(1, max(2, len(s)))
                toks[k] = s[:at] + rnd.choice(["{", "}", "{ }", "{ س }", "{1 2}", "{{", "}}", "\\", "\\q", "\"", "{\"أ\"}",
                                               "{(1)", "{ن +}", "{قل 1}", "ّ"]) + s[at:]
    elif kind == 12:
        at = rnd.randrange(len(text) + 1)
        return text[:at] + rnd.choice(CHARS) + text[at:]
    elif kind == 13:
        at = rnd.randrange(len(text))
        return text[:at] + text[at + 1:]
    elif kind == 14:
        other = min(row + 1, len(lines) - 1)
        if other != row:
            lines[row:other + 1] = [lines[row] + rnd.choice([" ", "", " . ", " ، ", "؛ "]) + lines[other].lstrip()]
        return "\n".join(lines)
    elif kind == 15:
        spaces = [k for k, t in enumerate(toks) if t and t.strip(" \t") == "" and k > 0 and toks[k - 1] != "\n"]
        if spaces:
            k = rnd.choice(spaces)
            toks[k] = rnd.choice(["", "\n", "\n    ", "  "])
        else:
            toks.insert(i, " ")
    elif kind == 16:
        # سطر من برنامج تاني بنفس الإزاحة أو أعمق
        indent = len(lines[row]) - len(lines[row].lstrip(" "))
        extra = rnd.choice(vocabulary) + " " + rnd.choice(vocabulary) + rnd.choice(["", " " + rnd.choice(vocabulary)])
        lines.insert(row, " " * rnd.choice([indent, indent + 4, max(0, indent - 4), 0]) + extra)
        return "\n".join(lines)
    elif kind == 17:
        return text[: rnd.randrange(len(text))] + rnd.choice(["", "\n"])
    elif kind == 18:
        k = rnd.choice(where)
        toks.insert(k, rnd.choice([". ", "؛ ", "؟", ":", " : ", ".", " , ", " ، ", " و ", " هو "]))
    else:
        j = rnd.choice(where)
        a, b = sorted((i, j))
        del toks[a:min(b, a + rnd.randrange(1, 8)) + 1]
    return "".join(toks)


def mutant(corpus, vocabulary, seed, index):
    rnd = random.Random("%s/%d" % (seed, index))
    name, text = rnd.choice(corpus)
    # من حين لتاني قطعة صغيرة من البرنامج: التشويه بيضل مبيّن
    if rnd.random() < 0.3:
        lines = text.split("\n")
        starts = [k for k, line in enumerate(lines) if line[:1] not in (" ", "\t", "")]
        if starts:
            a = rnd.choice(starts)
            text = "\n".join(lines[a:a + rnd.randrange(3, 15)]) + "\n"
    for _ in range(rnd.choice([1, 1, 1, 2, 2, 3])):
        text = mutate_once(text, rnd, vocabulary)
    text = text.replace("\r", "")
    return name, text


class Judges:
    def __init__(self, directory):
        self.directory = directory
        self.path = os.path.join(directory, "مشوّه.nahj")
        paths = m.bootstrap(directory)[0]
        self.compiler = paths[1]
        lines = m.read(os.path.join(HERE, "مفسر.nahj")).split("\n")
        source = (build.part(lines, None, "-- ===================== المترجم: من الشجرة لأوامر")
                  + build.part(lines, "-- مدخل الدالة الجاهزة", "-- أخطاء الأسماء والإسناد") + DRIVER)
        driver_path = os.path.join(directory, "السائق.nahj")
        m.write_bytes(driver_path, source.encode("utf-8"))
        rc, code = m.compile_with(self.compiler, driver_path)
        if rc != 0:
            raise SystemExit("سائق المحلّل ما انترجم")
        self.parser = os.path.join(directory, "المحلّل.py")
        m.write_bytes(self.parser, code)

    def write(self, text):
        m.write_bytes(self.path, text.encode("utf-8"))

    def engine(self):
        """(قبل؟، رمز الخطأ، رسالته)."""
        try:
            r = subprocess.run([m.EXE, "افحص", self.path], capture_output=True, timeout=TIMEOUT, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return None, "مهلة", ""
        if r.returncode == 0:
            return True, "", ""
        err = r.stderr.decode("utf-8", "replace")
        hit = re.search(r"\b([A-Z][0-9]{3})\b", err)
        message = next((line.strip() for line in err.split("\n") if line.strip()), "")
        if r.returncode != 1 or not hit:
            return None, "رمز خروج %d" % r.returncode, message[:200]
        return False, hit.group(1), message[:200]

    def python(self, program):
        """(قبل؟، نوع الاستثناء عند الرفض)."""
        try:
            rc, _, err = m.run_python(program, [self.path], timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            return None, "مهلة"
        if rc == 0:
            return True, ""
        if rc != 1:
            return None, "رمز خروج %d" % rc
        text = err.decode("utf-8", "replace")
        kind = text.split(":")[1].strip() if text.startswith("error:") else text.strip().split("\n")[-1][:80]
        return False, kind

    def judge(self, text):
        self.write(text)
        engine = self.engine()
        parser = self.python(self.parser)
        compiler = self.python(self.compiler)
        return engine, parser, compiler


def classify(engine, other):
    """"" = متفقين."""
    if engine[0] is None or other[0] is None:
        return "عطل"
    if engine[0] == other[0]:
        return ""
    return "المحرك رفض والتاني قبل" if other[0] else "المحرك قبل والتاني رفض"


def corpus_of(directory, seed, generated):
    """البرامج الصحيحة: الـ25، الفخاخ، وبرامج «مولّد.py»."""
    items = [(rel, m.read(path)) for rel, path in m.programs_25()]
    traps = os.path.join(HERE, "فخاخ")
    items += [(name, m.read(os.path.join(traps, name))) for name in sorted(os.listdir(traps)) if name.endswith(".nahj")]
    out = os.path.join(directory, "مولّدة-%s" % seed)
    subprocess.run([sys.executable, os.path.join(HERE, "مولّد.py"), m.EXE, out, str(generated), str(seed)],
                   check=True, timeout=900, stdout=subprocess.DEVNULL)
    items += [(name, m.read(os.path.join(out, name))) for name in sorted(os.listdir(out)) if name.endswith(".nahj")]
    return items


def vocabulary_of(corpus):
    seen = set()
    for _, text in corpus[:40]:
        seen.update(t for t in tokens(text) if not t.isspace() and not t.startswith(("-", "#")))
    return sorted(seen) + WORDS * 4 + PUNCT * 4


def shrink(judges, text, key):
    """يصغّر البرنامج (أسطر، بعدين رموز، بعدين محارف) طالما الحكم «key» نفسه."""
    budget = [900]

    def same(candidate):
        if budget[0] <= 0:
            return False
        budget[0] -= 1
        return key(candidate)

    def reduce(pieces):
        size = max(1, len(pieces) // 2)
        while size >= 1:
            i = 0
            while i < len(pieces):
                candidate = pieces[:i] + pieces[i + size:]
                if candidate and same("".join(candidate)):
                    pieces = candidate
                else:
                    i += size
            size //= 2
        return "".join(pieces)

    text = reduce(text.splitlines(keepends=True))
    text = reduce(tokens(text))
    if len(text) < 120:
        text = reduce(list(text))
    return text


def compiler_reason(text):
    """سبب رفض المترجم: بيتشغّل على المحرك، ورسالة «أوقف» بتطلع بنص خطأ المفتاح الناقص."""
    r = m.host.run_program(m.lang0_program(text), 120)
    if r.returncode == 0:
        return "(انقبل على المحرك)"
    found = re.search(r'لا يوجد مفتاح "(.*?)" في القاموس', r.stderr.decode("utf-8", "replace"), re.S)
    return found.group(1) if found else r.stderr.decode("utf-8", "replace").strip().split("\n")[0][:120]


def minimize_rows(judges, files, per_group):
    """مثال مصغّر آليًا لكل نوع فرق (من ملفات سجل سابقة)، مع التكرار بين الأمثلة."""
    rows = []
    for name in files:
        with open(name, encoding="utf-8") as f:
            rows += [json.loads(line) for line in f if line.strip()]
    groups = collections.defaultdict(list)
    for row in rows:
        groups[(row["مين"], row["فرق"], row["رمز"])].append(row)
    for key in sorted(groups):
        print("==== %s | %s | %s: %d" % (key[0], key[1], key[2] or "-", len(groups[key])), flush=True)
        judge = judges.parser if key[0] == "المحلّل" else judges.compiler
        shown = set()
        for row in sorted(groups[key], key=lambda r: len(r["برنامج"]))[:per_group]:
            def still(candidate, judge=judge, key=key):
                judges.write(candidate)
                engine = judges.engine()
                if engine[1] != key[2]:
                    return False
                return classify(engine, judges.python(judge)) == key[1]

            small = shrink(judges, row["برنامج"], still)
            if small in shown:
                continue
            shown.add(small)
            print("  %r" % small)
            judges.write(small)
            engine = judges.engine()
            if engine[0] is False:
                print("    المحرك: %s" % engine[2])
            if key[0] == "المترجم" and key[1].startswith("المحرك قبل"):
                print("    المترجم: %s" % compiler_reason(small))
            sys.stdout.flush()


def main(argv):
    args = argv[1:]
    options = {"--عدد": "1000", "--سجل": "", "--مولّد": "150", "--من-سجل": "", "--أمثلة": "3"}
    for flag in list(options):
        if flag in args:
            i = args.index(flag)
            options[flag] = args[i + 1]
            del args[i:i + 2]
    seeds = args or ["501"]
    count = int(options["--عدد"])
    ok = True
    with tempfile.TemporaryDirectory() as tmp:
        judges = Judges(tmp)
        if options["--من-سجل"]:
            minimize_rows(judges, options["--من-سجل"].split(","), int(options["--أمثلة"]))
            return 0
        for seed in seeds:
            t0 = time.perf_counter()
            corpus = corpus_of(tmp, seed, int(options["--مولّد"]))
            usable = []
            for name, text in corpus:
                judges.write(text)
                if judges.engine()[0] is True:
                    usable.append((name, text))
            vocabulary = vocabulary_of(usable)
            rows, groups, totals, seen = [], collections.defaultdict(list), collections.Counter(), set()
            index = 0
            while len(seen) < count:
                name, text = mutant(usable, vocabulary, seed, index)
                index += 1
                if text in seen:
                    continue
                seen.add(text)
                engine, parser, compiler = judges.judge(text)
                totals["المحرك قبل" if engine[0] else "المحرك رفض"] += 1
                for who, other in (("المحلّل", parser), ("المترجم", compiler)):
                    kind = classify(engine, other)
                    if kind:
                        totals["%s: %s" % (who, kind)] += 1
                        row = {"بذرة": seed, "رقم": index - 1, "من": name, "مين": who, "فرق": kind, "رمز": engine[1],
                               "رسالة": engine[2], "استثناء": other[1], "برنامج": text}
                        rows.append(row)
                        groups[(who, kind, engine[1])].append(row)
            print("بذرة %s: %d برنامج مشوّه من %d صحيح، %.0f ث" % (seed, len(seen), len(usable), time.perf_counter() - t0))
            for key in sorted(totals):
                print("  %-28s %d" % (key, totals[key]))
            for key in sorted(groups):
                print("    %s | %s | %s: %d" % (key[0], key[1], key[2] or "-", len(groups[key])))
            sys.stdout.flush()
            if options["--سجل"]:
                os.makedirs(options["--سجل"], exist_ok=True)
                with open(os.path.join(options["--سجل"], "فروق-%s.jsonl" % seed), "w", encoding="utf-8", newline="\n") as f:
                    for row in rows:
                        f.write(json.dumps(row, ensure_ascii=False) + "\n")
            ok = ok and not any(r["مين"] == "المحلّل" and r["فرق"].startswith("المحرك رفض") for r in rows)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
