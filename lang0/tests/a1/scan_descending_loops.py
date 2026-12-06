#!/usr/bin/env python3
"""Inventory of the places where a range loop DESCENDS today (decision page 02: «قبل القلب: نسجّل كل حلقة نزلت فعلًا»).

Today `لكل س من أ إلى ب` counts down when a > b. After stage A1 it is empty, and descending needs `نزولا`. Every program text in the
repository that relies on the old behaviour must be converted, one by one, BEFORE the switch. This script finds them:

  A  certain      both bounds are written numbers and a > b                 `لكل س من 10 إلى 1`        -> add `نزولا`
  B  very likely  the start is not a written number, the end is a written number <= 1     `لكل س من ن إلى 1`   -> read the code: it
                  descends exactly when ن > 1 (the shape of tests/cases/loop_mutate.l0 and the page's second warning condition)
  D  possible     other loops with a non-literal start, or a non-literal end under a literal start of 1 or more,
                  where the bounds can cross at runtime (needs a human look)
  C  empty input  literal start, variable end (`من 1 إلى ن`): descends today only when ن < start (n = 0 is the classic bug).
                  After the change the loop is simply empty, which is the intent; listed only as a count per file.

Scanned: every text file of the repository (programs in .l0, code fences and inline code in .md, strings in .rs/.js/.mjs/.html/.py/.json),
except the decision pages, the build outputs and this test folder (its fixtures descend on purpose).

Usage:
    scan_descending_loops.py --write     rewrite قرارات/جرد-الحلقات-النازلة.md
    scan_descending_loops.py --check     exit 1 while any A loop (certain) is left without the descending word
    scan_descending_loops.py             print the summary
"""

import argparse
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent.parent  # worktree root
OUT = REPO / "قرارات" / "جرد-الحلقات-النازلة.md"

SKIP_DIRS = {".git", "target", "node_modules", ".worktrees", ".z3-venv", "dist", "__pycache__", ".venv", "gen"}
SKIP_PREFIXES = ("lang0/tests/a1", "قرارات/")
SKIP_FILES = {"lang0/tests/accept30/03-loops.nahj",  # tests empty loops on purpose
              # the lessons show the empty range and its warning on purpose
              }
TEXT_EXT = {".l0", ".nahj", ".md", ".rs", ".js", ".mjs", ".html", ".py", ".json", ".txt", ".inc", ".in", ".out", ".err", ".toml", ".sh"}
PLACEHOLDERS = {"أ", "ب", "A", "B"}
GENERATED = {"editor/src/generated-guide.js"}

LOOP = re.compile(r"لكل\s+(\S+)\s+من\s+(.+?)\s+(?:إلى|الى)\s+(.+)")
DOWN = re.compile("نزول[ً-ْ]*ا|نزول[ً-ْ]*ً")
DIGITS = str.maketrans("٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹", "01234567890123456789")
LITERAL = re.compile(r"^\(?\s*(-?)\s*(\d+(?:\.\d+)?)\s*\)?$")


def cut_end(s):
    """The end bound ends at a string quote, a backtick, an escaped newline, a comment or the end of the line."""
    for stop in ('\\n', '`', '"', "'", "<", " --", " #", "،", ")،", "}"):
        i = s.find(stop)
        if i != -1:
            s = s[:i]
    s = s.strip().rstrip(".،؛:")
    # a trailing closing paren that does not belong to the bound (inline code in prose, f"...")
    while s.endswith(")") and s.count(")") > s.count("("):
        s = s[:-1].rstrip()
    return s


def number(s):
    s = s.translate(DIGITS).strip()
    m = LITERAL.match(s)
    if not m:
        return None
    v = float(m.group(2))
    return -v if m.group(1) else v


def classify(a_text, b_text):
    a, b = number(a_text), number(b_text)
    if a is not None and b is not None:
        return "A" if a > b else None
    if a is None and b is not None:
        return "B" if b <= 1 else "D"
    if a is not None and b is None:
        return "C"
    return "D"


def files():
    for p in sorted(REPO.rglob("*")):
        if not p.is_file() or p.suffix.lower() not in TEXT_EXT:
            continue
        rel = p.relative_to(REPO).as_posix()
        if any(part in SKIP_DIRS for part in p.relative_to(REPO).parts):
            continue
        if rel.startswith(SKIP_PREFIXES) or rel in SKIP_FILES or p.name == OUT.name:
            continue
        if p.stat().st_size > 3_000_000:
            continue
        yield p, rel


def scan():
    found = []  # (cat, rel, line_no, text, a, b, has_down)
    for p, rel in files():
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        if "لكل" not in text:
            continue
        in_fence = False
        for no, line in enumerate(text.splitlines(), 1):
            if p.suffix == ".md" and line.lstrip().startswith("```"):
                in_fence = not in_fence
            if line.lstrip().startswith(("//", "#", "--", "*", "<!--")):
                continue  # a comment, not a program
            for m in LOOP.finditer(line):
                a_text, b_raw = m.group(2).strip(), m.group(3)
                has_down = bool(DOWN.search(a_text)) or bool(DOWN.search(b_raw))
                a_text = DOWN.sub("", a_text).strip()
                b_text = cut_end(DOWN.sub("", b_raw))
                if not a_text or not b_text or " في " in " " + m.group(0).split("إلى")[0]:
                    continue
                if has_down or (a_text in PLACEHOLDERS and b_text in PLACEHOLDERS):
                    continue
                cat = classify(a_text, b_text)
                if cat is None:
                    continue
                # prose placeholders (`لكل الاسم من أ إلى ب`, inline code in markdown outside a fence) are documentation, not programs
                is_code = in_fence or p.suffix != ".md" or line.startswith("    ")
                if not is_code and cat in ("B", "C", "D"):
                    continue
                found.append((cat, rel, no, line.strip(), a_text, b_text))
    return found


def implementation_places():
    """The engine code that implements the descending rule today (for the builder; the page lists these places)."""
    pats = [
        ("المحلل", r"RANGE_FN|مدى_شامل", "lang0/src/parser", ".rs"),
        ("المفسّر", r"b_range_incl|fn exec_loop|range_incl", "lang0/src/stdlib/mod.rs", ".rs"),
        ("الآلة", r"RangeSetup|RangeNext", "lang0/src/vm", ".rs"),
        ("بايثون الناتج", r"RANGE_FN|range\(", "lang0/src/codegen/python", ".rs"),
        ("أردوينو", r"RANGE_FN|مدى_شامل|range", "lang0/src/codegen/arduino.rs", ".rs"),
        ("المدقق", r"fn exec_loop|RangeOrder", "lang0/src/verify", ".rs"),
        ("المنسّق", r"إلى|To\b", "lang0/src/fmt.rs", ".rs"),
    ]
    out = []
    for who, pat, where, ext in pats:
        root = REPO / where
        paths = [root] if root.is_file() else sorted(root.rglob("*" + ext))
        rx = re.compile(pat)
        n = 0
        for p in paths:
            if p.suffix != ext or "tests" in p.name:
                continue
            for no, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
                if rx.search(line) and n < 6:
                    out.append((who, p.relative_to(REPO).as_posix(), no, line.strip()[:110]))
                    n += 1
    return out


CAT_TITLE = {
    "A": "أ) نازلة بالتأكيد (الحدّان رقمان مكتوبان وأ > ب)",
    "B": "ب) نازلة غالبًا (البداية مش رقم مكتوب والنهاية رقم مكتوب ≤ 1)",
    "D": "د) محتمَلة وقت التشغيل (تحتاج نظرة بشرية)",
}


def render(found):
    by = defaultdict(list)
    for f in found:
        by[f[0]].append(f)
    lines = [
        "# جرد الحلقات النازلة",
        "",
        "> مولَّد بـ`lang0/tests/a1/scan_descending_loops.py --write`. ما بنحوّل شي هون؛ هاد جرد للتحويل لاحقًا (قرار 02: «قبل القلب: نسجّل كل حلقة نزلت فعلًا ونحوّلها وحدة وحدة»).",
        "> `python lang0/tests/a1/scan_descending_loops.py --check` بيفشل لحد ما تخلص فئة (أ). الملفات المولَّدة (مثل `editor/src/generated-guide.js`) بتتحدّث من مصدرها.",
        "",
        "## الفئات",
        "- **أ (مؤكدة):** `لكل س من 10 إلى 1`: تحويلها بإضافة `نزولا` (والمنسّق بيكتبها `نزولًا`).",
        "- **ب (غالبًا):** `لكل س من ن إلى 1` بنفس شكل `loop_mutate.l0`: بتنزل لما ن > 1. اقرا الكود وقرّر: `نزولا` إذا المقصود عدّ تنازلي.",
        "- **د (محتملة):** حدود مش أرقام مكتوبة ممكن تتقاطع وقت التشغيل.",
        "- **ج (الإدخال الفاضي):** `من 1 إلى ن` بتنزل اليوم لما ن < 1 فقط (غلط ن = 0 الكلاسيكي)؛ بعد التغيير بتصير فاضية وهاد المقصود، فما بنسجّلها بالتفصيل، بس العدد لكل ملف تحت.",
        "",
        f"المجموع: أ = {len(by['A'])}، ب = {len(by['B'])}، د = {len(by['D'])}، ج = {len(by['C'])}.",
        "",
    ]
    for cat in ("A", "B", "D"):
        rows = by[cat]
        lines += [f"## {CAT_TITLE[cat]}", ""]
        if not rows:
            lines += ["لا شي.", ""]
            continue
        lines += ["| الموقع | السطر | الحدّان |", "|---|---|---|"]
        for _, rel, no, text, a, b in sorted(rows, key=lambda r: (r[1], r[2])):
            gen = " (مولَّد)" if rel in GENERATED else ""
            t = text.replace("|", "\\|")
            if len(t) > 110:
                t = t[:107] + "..."
            lines.append(f"| `{rel}:{no}`{gen} | `{t}` | {a} ← {b} |")
        lines.append("")
    cs = Counter(f[1] for f in by["C"])
    lines += ["## ج) الإدخال الفاضي: العدد لكل ملف", ""]
    if cs:
        lines += ["| الملف | عدد الحلقات |", "|---|---|"] + [f"| `{k}` | {v} |" for k, v in sorted(cs.items())]
    else:
        lines.append("لا شي.")
    lines += ["", "## مواضع التنفيذ (للإحالة، من الكود الحالي)", "", "| الجزء | الموقع | السطر |", "|---|---|---|"]
    for who, rel, no, text in implementation_places():
        lines.append(f"| {who} | `{rel}:{no}` | `{text.replace('|', chr(92) + '|')}` |")
    lines += [
        "",
        "## ما ما بينقرا آليًا",
        "- الحلقات اللي بتنبني من نص (مثلًا نصوص جاهزة بالمحرر بتتجمّع بقطع) وأمثلة المستخدمين المحفوظة: ما بتظهر هون.",
        "- البرامج اللي بتنزل بس بمدخلات معيّنة (فئة ج وبعض د): بتنكشف بتنبيه الكود القديم لما ينفّذ (`warn_cases.py`).",
        "",
    ]
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    found = scan()
    n = Counter(f[0] for f in found)
    print(f"A (certain) {n['A']}, B (likely) {n['B']}, D (possible) {n['D']}, C (empty input only) {n['C']}")
    if a.write:
        OUT.write_text(render(found), encoding="utf-8", newline="\n")
        print(f"wrote {OUT}")
    if a.check:
        left = [f for f in found if f[0] == "A"]
        for f in left[:30]:
            print(f"  still descends: {f[1]}:{f[2]}: {f[3][:90]}")
        if len(left) > 30:
            print(f"  ... and {len(left) - 30} more")
        return 1 if left else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
