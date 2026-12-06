"""تغيير كلمات اللغة بأمر واحد. الجدول: lang0/كلمات.txt (عدّله بالمفكرة، وبعدها:)

    python scripts/كلمات.py افحص            ثواني، ما بيغيّر إشي: تصادم، كلمات مرافقة ناقصة، شو رح ينتقل
    python scripts/كلمات.py طبّق            بشجرة عمل مؤقتة: نقل البرامج، بناء، كل الفحوص، برهان قبل/بعد، تقرير
        --جدول ملف.txt     جدول ثاني بدل lang0/كلمات.txt (للتجربة، بلا ما ينلمس الجدول)
        --احفظ             إذا كله نجح: النتيجة كوميت على فرع words/... (ما بيندمج لحاله). بلاها: تجربة، وبتنشال كلها
        --بلا-محرر         بلا فحوص المحرر
        --تقرير ملف.md     وين ينكتب التقرير

طبّق: أي فشل بيشيل الشجرة المؤقتة، وما بيلمس الشجرة الأصلية ولا master أبدًا.
"""

import collections
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TABLE = "lang0/كلمات.txt"
LOW = {"creationflags": 0x4000} if os.name == "nt" else {}  # BELOW_NORMAL_PRIORITY_CLASS
sys.stdout.reconfigure(encoding="utf-8")


def norm(w):
    return re.sub("[ً-ْـ]", "", w)


def fold(w):
    return norm(w).translate(str.maketrans("أإآىة", "ااايه"))


class Row:
    def __init__(self, line):
        c = [x.strip() for x in line.split("|")] + [""] * 7
        self.id, self.word = c[0], c[1]
        self.accepted, self.old, self.forms = c[2].split(), c[3].split(), c[4].split()
        self.start = [tuple(w.split("=")) if "=" in w else (w, c[1]) for w in c[5].split()]
        self.prose = c[6].split()
        self.columns = len(line.split("|"))

    @property
    def family(self):
        return self.id.split(".")[0]

    def spellings(self):
        return [self.word, *self.forms, *self.accepted, *self.old]


def read_table(text):
    return [Row(l) for l in text.lstrip("﻿").splitlines() if l.strip() and not l.strip().startswith("#")]


def git(*args, cwd=ROOT, check=True):
    p = subprocess.run(["git", "-c", "core.quotepath=off", *args], cwd=cwd, capture_output=True)
    if check and p.returncode:
        raise SystemExit(f"git {' '.join(args)}: {p.stderr.decode('utf8', 'replace')}")
    return p.stdout.decode("utf8", "replace")


def tracked(cwd=ROOT):
    return [f for f in git("ls-files", "-z", cwd=cwd).split("\0") if f]


def programs(files):
    return [f for f in files if f.endswith((".nahj", ".نهج", ".noon", ".l0", ".نون"))]


def documents(files):
    return [f for f in files if f.endswith(".md") and (f.startswith(("lang0/docs/", "lang0/SYNTAX.md", "editor/lessons/", "editor/guide-extra/")))]


def code_words(text):
    """Arabic words of a program outside strings and comments (a string keeps the code of its {...})."""
    def keep(m):
        s = m.group(0)
        return " " if not s.startswith('"') else " ".join(re.findall(r"\{([^{}]*)\}", s))
    text = re.sub(r'"(?:\\.|[^"\\\n])*"|--[^\n]*|#[^\n]*', keep, text)
    return re.findall("[ء-يً-ْ_][ء-يً-ْ_0-9]*", text)


def pylib_names():
    """The Arabic names of the Python libraries: (every name, the module names) -> file."""
    names, mods = {}, {}
    for f in sorted((ROOT / "lang0/pylib").glob("*.txt")):
        for l in f.read_text(encoding="utf8").splitlines():
            m = re.match(r"(وحدة|دالة|ثابت|نوع)\s+(\S+)\s*=", l)
            if m:
                names.setdefault(fold(m[2]), f.name)
                if m[1] == "وحدة":
                    mods.setdefault(fold(m[2]), f.name)
    return names, mods


# ------------------------------------------------------------------------------------------------ افحص

def check(old_text, new_text):
    """(errors, warnings, changed rows)"""
    errors, warnings = [], []
    old = {r.id: r for r in read_table(old_text)}
    rows = read_table(new_text)
    new = {}
    for r in rows:
        if r.id in new:
            errors.append(f"المعرّف {r.id} مكتوب مرتين")
        new[r.id] = r
        if not r.word or " " in r.word or r.columns < 2 or r.columns > 7:
            errors.append(f"{r.id}: خانة «الكلمة» لازم فيها كلمة وحدة، والخانات من 2 لـ7")
        for w in r.spellings() + [x for p in r.start for x in p]:
            if not re.fullmatch("[ء-غف-ي_][ء-غف-ي_0-9]*", norm(w)):
                errors.append(f"{r.id}: «{w}» فيها حروف مش عربية أو ببدا برقم")
    for i in old.keys() - new.keys():
        errors.append(f"المعرّف {i} انشال: المعرّفات ما بتنشال")
    for i in new.keys() - old.keys():
        errors.append(f"المعرّف {i} جديد: كلمة جديدة بدها كود، مش سطر بالجدول بس")
    changed = [r for r in rows if r.id in old and (r.spellings(), r.start) != (old[r.id].spellings(), old[r.id].start)]
    if errors:
        return errors, warnings, changed

    # every spelling of the new table: spelling (normalized, folded) -> ids
    norms, folds = collections.defaultdict(set), collections.defaultdict(set)
    for r in rows:
        for w in r.spellings() + [s for s, _ in r.start]:
            norms[norm(w)].add(r.id)
            folds[fold(w)].add(r.id)
    old_spell = {i: {norm(w) for w in r.spellings() + [s for s, _ in r.start]} for i, r in old.items()}
    pylib, pymods = pylib_names()
    files = tracked()
    used = collections.defaultdict(set)
    for f in programs(files):
        for w in code_words((ROOT / f).read_text(encoding="utf8", errors="replace")):
            used[fold(w)].add(f)

    for r in changed:
        o = old[r.id]
        if r.family in ("ctx", "type", "variant", "hint") and r.word != o.word:
            errors.append(f"{r.id}: تغيير «{o.word}» مش مدعوم بهالأمر (بدّه كود): الكلمة القديمة ما بتضل مقبولة")
            continue
        fresh = [w for w in r.spellings() + [s for s, _ in r.start] if norm(w) not in old_spell[r.id]]
        for w in fresh:
            clash = {i for i in norms[norm(w)] | folds[fold(w)] if i != r.id and not shared(i, r.id)}
            # a reserved word beats every name, so it may not be any name; a built-in name may share a spelling across libraries
            for i in sorted(clash):
                kinds = {i.split(".")[0], r.family}
                if "kw" not in kinds and kinds & {"type", "hint", "cmp", "ctx", "variant"}:
                    warnings.append(f"{r.id}: «{w}» موجودة كمان بـ{i}")
                else:
                    errors.append(f"{r.id}: «{w}» هي {i} («{new[i].word}»)")
            if r.family == "kw" and fold(w) in pylib:
                errors.append(f"{r.id}: «{w}» اسم بمكتبة بايثون العربية ({pylib[fold(w)]})")
            elif fold(w) in pylib:
                warnings.append(f"{r.id}: «{w}» اسم كمان بمكتبة ({pylib[fold(w)]})؛ اللي بيستورد المكتبة بياخد اسمها")
            # (a word that a shared row had already is no new meaning: the programs that use it keep theirs)
            if used.get(fold(w)) and not any(shared(i, r.id) and norm(w) in old_spell[i] for i in old_spell if i != r.id):
                fs = sorted(used[fold(w)])
                errors.append(f"{r.id}: «{w}» مستعملة كاسم بـ{len(fs)} ملف: {'، '.join(fs[:4])}")
            if r.family == "kw" and norm(w)[0] in "وف" and any(norm(w)[1:] in {norm(x) for x in q.spellings()} for q in rows if q.family == "kw" and q.id != r.id and len(norm(w)) > 2):
                errors.append(f"{r.id}: «{w}» بتنقرا «{norm(w)[0]}» و«{norm(w)[1:]}»: ملتبسة")
        # a native module that a Python library shares its name with (رياضيات): the two must keep one name
        if r.family == "mod" and r.word != o.word and fold(o.word) in pymods and pymods.get(fold(r.word)) != pymods[fold(o.word)]:
            errors.append(f"{r.id}: «{o.word}» كمان اسم المكتبة بـlang0/pylib/{pymods[fold(o.word)]}. زيد «{r.word}» هناك أول (سطر وحدة)")
        if r.word != o.word:
            # (a reserved word: the row of its function is never read as a name, so it needs no old spelling)
            if r.id not in ("fn.say", "fn.print") and norm(o.word) not in {norm(x) for x in r.spellings()}:
                errors.append(f"{r.id}: الكلمة القديمة «{o.word}» لازم تضل بخانة «مقبولة كمان» أو «قديمة»، وإلا برامج الناس بتوقف")
            # companions: ask by name, never invent them
            for w in o.forms:
                if w in r.forms:
                    errors.append(f"{r.id}: «{w}» صيغة مطابقة لـ«{o.word}». شو المطابقة لـ«{r.word}»؟ اكتبها بخانة «مطابقة»، أو انقل «{w}» لخانة «قديمة» إذا ما في")
            kept = [s for s, _ in o.start]
            if o.start and not any(s not in kept for s, _ in r.start):
                errors.append(f"{r.id}: {' '.join(kept)} بأول السطر. شو المرافقات لـ«{r.word}» (مثل و{r.word} ف{r.word})؟ زيدها بأول الخانة، وخلّي القديمة بعدها (القديمة=«{r.word}»)")
        lost = old_spell[r.id] - {norm(w) for w in r.spellings() + [s for s, _ in r.start]}
        for w in sorted(lost - {norm(o.word)}):
            warnings.append(f"{r.id}: «{w}» ما عادت مقبولة")
    for r in changed:
        for q in rows:
            if q.id != r.id and twin(q.id, r.id) and norm(q.word) != norm(r.word):
                errors.append(f"{r.id} و{q.id} نفس الكلمة: لازم يتغيّروا مع بعض")
    # a moved word that is a fused form elsewhere (فأرجع of أرجع): by name
    for r in changed:
        o = old[r.id]
        if r.family == "kw" and r.word != o.word:
            for q in rows:
                if q.id != r.id and q.family in ("kw", "hint") and q.word == old[q.id].word and norm(o.word) in (norm(q.word)[1:],) and norm(q.word)[0] in "وف":
                    warnings.append(f"{q.id}: «{q.word}» مبنية من «{o.word}» وضلّت زي ما هي")
    return errors, warnings, changed


# rows that have one word on purpose (the same list as build.rs, `may_share`)
SHARED = [{"kw.say", "fn.say"}, {"kw.say", "fn.print"}, {"kw.await", "lib.arduino.wait"}, {"kw.list", "type.list"}, {"kw.dict", "type.dict"}, {"kw.false", "type.error"}, {"lib.files.read", "lib.arduino.read"}]
# of those: rows that must change together
TWINS = SHARED[:1] + SHARED[2:3]


def twin(a, b):
    return {a, b} in TWINS


def shared(a, b):
    return {a, b} in SHARED or {a, b} == {"fn.say", "fn.print"}


def report_check(old_text, new_text):
    errors, warnings, changed = check(old_text, new_text)
    old = {r.id: r for r in read_table(old_text)}
    if not changed and not errors:
        print("الجدول سليم، وما في ولا كلمة تغيّرت.")
        return True, changed
    for r in changed:
        o = old[r.id]
        print(f"{r.id}: «{o.word}» ← «{r.word}»" if o.word != r.word else f"{r.id}: تغيّرت صيغ «{r.word}»")
        n = [f for f in programs(tracked()) if any(norm(w) == norm(o.word) for w in code_words((ROOT / f).read_text(encoding="utf8", errors="replace")))]
        if o.word != r.word:
            print(f"   بـ{len(n)} برنامج من برامج المستودع")
    for w in warnings:
        print("تنبيه:", w)
    for e in errors:
        print("خطأ:", e)
    print("ما بينفع: صلّح الأخطاء بالجدول." if errors else "الجدول سليم. الخطوة الجاية: python scripts/كلمات.py طبّق")
    return not errors, changed


# ------------------------------------------------------------------------------------------------ مترجم x64

X64 = "نهج-بنهج"


def x64_sources(tree):
    """The programs that are the x64 (and wasm) compiler itself. Their string literals are the words the compiler knows inside
    (frozen in كلمات_x64_الأساس.txt; the new table reaches it through the generated كلمات_x64.nahj), so the mover leaves them
    in those words, which stay accepted. Moved, the old seed could not build them."""
    fixed = ["مترجم.nahj", "مترجم_wasm.nahj", "توليد.nahj", "توليد_wasm.nahj", "توليد_wasm_تشغيل.nahj"]
    for line in (tree / X64 / "قائمة_التجميع_x64.txt").read_text(encoding="utf-8").splitlines():
        if not line.startswith("#"):
            fixed += [f.strip() for f in line.split("|") if f.strip().endswith(".nahj")]
    return {f"{X64}/{f}" for f in fixed}


def x64(tree, logs, log):
    """Rebuilds the x64 seed from the new table (the generator is part of ابنِ_x64.ps1) and checks it. Windows only."""
    ps = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
    here, out = tree / X64, logs / "x64"
    seed = here / "بذرة_x64" / "نهج_x64.exe"
    must([*ps, str(here / "ابنِ_x64.ps1"), "-Out", str(out), "-UpdateSeed"], tree, log, "بذرة x64 ما انبنت", timeout=1800)
    must([*ps, str(here / "ولّد_كلمات_x64.ps1"), "-Check"], tree, log, "ملف كلمات x64 المولّد مش مطابق للجدول")
    must([*ps, str(here / "فحص_x64.ps1"), "-Compiler", str(seed), "-Out", str(out / "checks")], tree, log, "فحص x64 ما نجح", timeout=1800)
    must([*ps, str(here / "فحص_مستقل_x64.ps1"), "-Compiler", str(seed), "-Out", str(out / "checks")], tree, log, "فحص x64 المستقل ما نجح", timeout=900)


# ------------------------------------------------------------------------------------------------ طبّق

class Fail(Exception):
    pass


def jobs():
    if os.name != "nt":
        return "3"
    p = subprocess.run(["powershell", "-NoProfile", "-c", "[int]((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1KB)"], capture_output=True, text=True)
    return "3" if p.stdout.strip().isdigit() and int(p.stdout) >= 8192 else "2"


def run(cmd, cwd, log, timeout=900, env=None):
    with open(log, "ab") as f:
        f.write(f"\n$ {' '.join(map(str, cmd))}\n".encode())
        f.flush()
        try:
            p = subprocess.run(cmd, cwd=cwd, stdout=f, stderr=subprocess.STDOUT, timeout=timeout, env={**os.environ, "PYTHONUTF8": "1", "CARGO_BUILD_JOBS": jobs(), **(env or {})}, **LOW)
            return p.returncode
        except subprocess.TimeoutExpired:
            return "timeout"


def must(cmd, cwd, log, what, **kw):
    if run(cmd, cwd, log, **kw) != 0:
        raise Fail(f"{what} (السجل: {log})")


def execute(exe, f, engine):
    stem = f.with_suffix(".in")
    data = stem.read_bytes() if stem.exists() else b"5\n3\n7\n2\n1\n" * 3
    try:
        p = subprocess.run([str(exe), "--vm" if engine == "vm" else "--interp", f.name], cwd=f.parent, input=data, capture_output=True, timeout=15, **LOW)
    except subprocess.TimeoutExpired:
        return ("timeout", b"", [])
    # an error message shows the source line, so it may say the new word: its codes must be the same
    return (p.returncode, p.stdout, re.findall(r"\[([A-Z]\d{3})\]", p.stderr.decode("utf8", "replace")))


def convert(exe, f, what, tmp):
    """The tools on a program: is it accepted, and which error codes (their output shows the program's own words)."""
    if what == "ard":  # writes a folder beside the program
        d = Path(tmp) / "ard"
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        f = Path(shutil.copy(f, d / f.name))
    args = {"py": ["convert", f.name, "--to", "python"], "fmt": ["fmt", f.name, "--check"], "ard": ["arduino", f.name]}[what]
    try:
        p = subprocess.run([str(exe), *args], cwd=f.parent, capture_output=True, timeout=15, **LOW)
    except subprocess.TimeoutExpired:
        return ("timeout", b"", [])
    return (p.returncode, b"", re.findall(r"\[([A-Z]\d{3})\]", p.stderr.decode("utf8", "replace")))


def outputs(exe, base, files, tmp):
    out = {(f, e): execute(exe, base / f, e) for f in files for e in ("interp", "vm")}
    out.update({(f, e): convert(exe, base / f, e, tmp) for f in files for e in ("py", "fmt", "ard")})
    return out


def whole_word(text, pairs):
    """Whole-word replacement (test sources and guide headings): a list of (old, new), longest first."""
    n = 0
    for a, b in sorted(pairs, key=lambda p: -len(p[0])):
        text, k = re.subn(f"(?<![ء-يً-ْ_0-9]){re.escape(a)}(?![ء-يً-ْ_0-9])", b, text)
        n += k
    return text, n


def edit(p, f):
    t = p.read_bytes().decode("utf8")
    u = f(t)
    if u != t:
        p.write_bytes(u.encode("utf8"))
    return u != t


def apply(old_text, new_text, changed, keep, editor, report_path):
    t0 = time.time()
    old = {r.id: r for r in read_table(old_text)}
    stamp = time.strftime("%m%d-%H%M%S")
    tree = ROOT.parent / f"words-{stamp}" if ROOT.parent.name == ".worktrees" else ROOT / ".worktrees" / f"words-{stamp}"
    logs = Path(os.environ.get("NAHJ_WORDS_LOGS") or Path(os.environ.get("TEMP", "/tmp")) / f"nahj-words-{stamp}")
    logs.mkdir(parents=True, exist_ok=True)
    log = logs / "log.txt"
    branch = f"words/{stamp}"
    lines = [f"# تقرير تغيير الكلمات ({time.strftime('%Y-%m-%d %H:%M')})", ""]
    lines += [f"- `{r.id}`: «{old[r.id].word}» ← «{r.word}»" + (f"، مقبولة: {' '.join(r.accepted + r.old)}" if r.accepted + r.old else "") for r in changed]
    say = lambda s: (print(f"[{int(time.time() - t0)} ث] {s}", flush=True), lines.append(f"- {s}"))
    ok, committed = False, False
    git("worktree", "add", "-b", branch, str(tree), "HEAD")
    try:
        files = tracked(tree)
        progs = programs(files)
        crate = tree / "lang0"
        rel = crate / "target" / "release"
        ext = ".exe" if os.name == "nt" else ""
        lines += ["", "## الخطوات"]
        # 1. the old build: the mover (it knows the old table) and the old outputs
        must(["cargo", "build", "--release", "--features", "tools,words", "--bin", "lang0", "--bin", "lang0-words"], crate, log, "البناء القديم ما نجح")
        shutil.copy(rel / f"lang0{ext}", logs / f"old{ext}")
        shutil.copy(rel / f"lang0-words{ext}", logs / f"words{ext}")
        before = outputs(logs / f"old{ext}", tree, progs, logs)
        again = outputs(logs / f"old{ext}", tree, progs, logs)
        noisy = {k for k in before if before[k] != again[k]}
        say(f"ناتج قبل: {len(before)} تشغيل ({len(progs)} برنامج × محركين، وبايثون ومنسّق وأردوينو)، {len(noisy)} ناتجهم بيتغيّر لحاله (عشوائي أو وقت) وما بينقارنوا")
        # 2. the table, then the files
        (tree / TABLE).write_bytes(new_text.encode("utf8"))
        docs = documents(files)
        olds = logs / "old-programs"
        for f in progs:  # the programs as they were (with their folders), for the second proof
            for g in files:
                if os.path.dirname(g) == os.path.dirname(f) and not (olds / g).exists():
                    (olds / g).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy(tree / g, olds / g)
        moved, notes, skipped = [], [], []
        kept = x64_sources(tree)
        lst = [f for f in progs if f not in kept] + docs
        for i in range(0, len(lst), 60):
            p = subprocess.run([str(logs / f"words{ext}"), str(tree / TABLE), *lst[i:i + 60]], cwd=tree, capture_output=True, **LOW)
            out = p.stdout.decode("utf8", "replace")
            if p.returncode:
                raise Fail("الناقل رفض: " + out + p.stderr.decode("utf8", "replace"))
            for l in out.splitlines():
                (moved if l.startswith("MOVED") else notes if l.startswith("NOTE") else skipped if l.startswith("SKIP") else []).append(l.split(" ", 1)[1])
        say(f"النقل: {len(moved)} ملف تغيّر من {len(lst)}، {len(skipped)} ما انلمس لأنه ما بيتحلّل (حالات خطأ مقصودة)")
        # 3. sources that hold programs as text: whole words. Guide and lessons: where the word is code. The rest is for reading
        # (not a word that a Python library or another row has too: the text does not say which one it is; the old spelling is accepted)
        pairs, now, lib_names = [], {norm(w) for q in read_table(new_text) for w in (q.word,) if q.family in ("kw", "fn", "lib", "mod")}, pylib_names()[0]
        for r in changed:
            o = old[r.id]
            if o.word == r.word or norm(o.word) in now or (r.family != "kw" and fold(o.word) in lib_names):
                continue
            pairs.append((o.word, r.word))
            if norm(o.word) != o.word:
                pairs.append((norm(o.word), norm(r.word)))
        for r in changed:
            o = old[r.id]
            kept = {s for s, _ in o.start}
            pairs += [(s, x[0]) for s, to in o.start if to == o.word and (x := [a for a, b in r.start if a not in kept and b == r.word and a[0] == s[0]])]
            pairs += [(a, b) for a, b in zip(o.forms, r.forms) if a != b]
        pairs = sorted(set(pairs))
        tests = [f for f in files if re.match(r"lang0/tests/.*\.(rs|py|inc|json)$|lang0/src/.*\.rs$|editor/scripts/.*e2e\.mjs$|editor/scripts/verify\.mjs$|editor/lessons/independent\.json$", f) and not f.endswith(("words_guard.rs", "words_guard.txt", "rename.rs", "old_words.rs"))]
        touched, review = [], []
        for f in tests:
            p = tree / f
            if f.startswith("lang0/src/") and not f.endswith("tests.rs"):  # only the tests inside
                def inner(t):
                    i = t.find("#[cfg(test)]\nmod ")
                    return t if i < 0 else t[:i] + whole_word(t[i:], pairs)[0]
                changed_file = edit(p, inner)
            else:
                changed_file = edit(p, lambda t: whole_word(t, pairs)[0])
            if changed_file:
                touched.append(f)
        for f in docs:
            def heads(t):
                # headings, syntax lines, the expected messages of a lesson, words quoted «like this», and error messages shown as an output
                t = "\n".join(whole_word(l, pairs)[0] if re.match(r"#|- الصيغة:|← ", l) else re.sub("«[^«»]*»", lambda m: whole_word(m[0], pairs)[0], l) for l in t.split("\n"))
                return re.sub(r"(?ms)^```[^\n]*\n.*?^```", lambda m: whole_word(m[0], pairs)[0] if re.search(r"(خطأ|تنبيه) \[[A-Z]\d{3}\]", m[0]) else m[0], t)
            if edit(tree / f, heads):
                touched.append(f)
        for f in files:
            if f.endswith((".md", ".js", ".html")) and not f.startswith(("قرارات/", "editor/dist")) and (tree / f).exists():
                for i, l in enumerate((tree / f).read_text(encoding="utf8", errors="replace").splitlines(), 1):
                    if whole_word(l, pairs)[1]:
                        review.append(f"{f}:{i}: {l.strip()[:120]}")
        say(f"مصادر الفحوص وعناوين الدليل: {len(touched)} ملف")
        # 4. generated files
        must([sys.executable, str(crate / "tests/a1/builtin_table.py"), "--write-keys"], crate, log, "قائمة أسماء الفحوص ما انكتبت")
        for g in ("editors/vscode/scripts/gen-grammar.js",):
            if (tree / g).exists():  # the VS Code highlighting
                must(["node", str(tree / g)], tree, log, "توليد التلوين ما نجح")
        # 5. the proof: every program moved, and every program as it was, on the new build
        must(["cargo", "build", "--release", "--features", "tools", "--bin", "lang0"], crate, log, "البناء الجديد ما نجح")
        new_exe = Path(shutil.copy(rel / f"lang0{ext}", logs / f"new{ext}"))
        for what, base in (("بعد النقل", tree), ("الملفات القديمة بلا نقل", olds)):
            after = outputs(new_exe, base, progs, logs)
            diff = sorted({f"{k[0]} ({k[1]})" for k in before if k not in noisy and before[k] != after[k]})
            if diff:
                raise Fail(f"{what}: {len(diff)} تشغيل ناتجه تغيّر: " + "، ".join(diff[:10]))
            say(f"{what}: {len(after) - len(noisy)} تشغيل، صفر فرق")
        if os.name == "nt":
            x64(tree, logs, log)
            say("مترجم x64: البذرة انبنت من الجدول الجديد (نقطة ثابتة)، وفحص_x64 وفحص_مستقل_x64 نجحوا على البرامج بعد النقل")
        # 6. everything
        if editor:
            shutil.copytree(ROOT / "editor/node_modules", tree / "editor/node_modules", dirs_exist_ok=True)
        rc = run(["bash", str(tree / "scripts/local/check-all.sh"), str(logs).replace("\\", "/"), str(logs).replace("\\", "/"), *([] if editor else ["noeditor"])], tree, logs / "check-all.txt", timeout=5400, env={"A1_SYNTAX_BIN": str(new_exe)})
        text = (logs / "check-all.txt").read_text(encoding="utf8", errors="replace")
        bad = [l for l in text.splitlines() if re.search(r"\brc (?!0\b)\S+|\b[1-9]\d* failed|\bfail [1-9]|FAILED|^FAIL|OVER|^error|\bfail\b.*budget", l)]
        bad += [l for l in text.splitlines() if (m := re.match(r"\[(\w+)\] (\d+)/(\d+)", l)) and m[2] != m[3]]
        want = ["wasm rc 0", "wasm-tools rc 0", "core build rc 0", "core run rc 0", "full build rc 0", "full run rc 0", "budgets rc 0", "run30 rc 0", "run30 py rc 0"]
        want += [f"== {s} rc 0" for s in ("verify", "beginner-e2e", "e2e", "console-e2e", "stop-ask-e2e", "hover-division-e2e", "lessons-e2e")] if editor else []
        have = text.splitlines()
        bad += [f"ناقص: {w}" for w in want if not any(l.startswith(w) for l in have)]
        bad += [f"ناقص: [{e}]" for e in ("interp", "vm", "wasm", "py") if not any(re.match(rf"\[{e}\] [1-9]\d*/\d+", l) for l in have)]
        bad += ["ناقص: عدد الاختبارات"] if len([l for l in have if re.match(r"\d+ groups [1-9]\d* passed", l)]) < 2 else []
        if rc != 0 or "END" not in text or bad:
            raise Fail(f"الفحوص (rc {rc}):\n" + "\n".join(bad[:20]) + f"\nالسجل: {logs / 'check-all.txt'}")
        for l in text.splitlines():
            if re.search(r"\d+ passed|pass \d+|wasm|^\[\w+\] \d+/", l):
                say(l.strip()[:150])
        ok = True
        lines += ["", f"## ما انلمس بالشك ({len(notes)})", *[f"- {n}" for n in notes], "", f"## راجعها: أسطر فيها الكلمة القديمة ككلام ({len(review)})", *[f"- {r}" for r in review[:200]]]
        if keep:
            git("add", "-A", ".", cwd=tree)
            git("commit", "-qm", "Words: " + "; ".join(f"{r.id}" for r in changed), cwd=tree)
            committed = True
            say(f"كوميت على الفرع {branch} (ما اندمج)")
    except Fail as e:
        lines += ["", "## فشل", str(e)]
        print("فشل:", e)
    finally:
        git("worktree", "remove", "--force", str(tree), check=False)
        if tree.exists():
            shutil.rmtree(tree, ignore_errors=True)
            git("worktree", "prune", check=False)
        if not committed:
            git("branch", "-D", branch, check=False)
    lines += ["", f"النتيجة: {'نجح' if ok else 'فشل، وما تغيّر إشي'}، {int(time.time() - t0)} ثانية. السجلات: `{logs}`"]
    report = Path(report_path) if report_path else logs / "تقرير.md"
    report.write_text("\n".join(lines) + "\n", encoding="utf8")
    print(lines[-1], "\nالتقرير:", report)
    return ok


def main():
    a = sys.argv[1:]

    def opt(name):
        if name in a:
            i = a.index(name)
            v = a[i + 1]
            del a[i:i + 2]
            return v

    def flag(name):
        if name in a:
            a.remove(name)
            return True

    table, report = opt("--جدول"), opt("--تقرير")
    keep, no_editor = flag("--احفظ"), flag("--بلا-محرر")
    if len(a) != 1 or a[0] not in ("افحص", "طبّق", "طبق"):
        print(__doc__)
        return 2
    old_text = git("show", f"HEAD:{TABLE}")
    new_text = (Path(table) if table else ROOT / TABLE).read_text(encoding="utf8").replace("\r\n", "\n")
    good, changed = report_check(old_text, new_text)
    if a[0] == "افحص" or not good or not changed:
        return 0 if good else 1
    dirty = [l for l in git("status", "--porcelain", "-uno").splitlines() if TABLE not in l]
    if dirty:
        print("تنبيه: في تعديلات مش محفوظة بجت، والأمر بيشتغل على آخر كوميت بس:", "، ".join(dirty[:5]))
    return 0 if apply(old_text, new_text, changed, keep, not no_editor, report) else 1


if __name__ == "__main__":
    sys.exit(main())
