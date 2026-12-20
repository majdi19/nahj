#!/usr/bin/env python3
"""Acceptance 5.2 (page 09, «المخازن» and «التحرير»): `استخدم ذاكرة`.

  ليكن م = احجز 256 من "ط8"      a value of type «مخزن»: fixed size, ZEROED, elements of exactly the width, read/write/iterate like a list
  (counted from 1, a negative position counts from the end, out of range = X005 as for a list), a write that does not fit = X027,
  `أضف`/`احذف` on it is a type error (X002), a negative or huge size is X002 (a reservation that fails is X029).
  Value semantics (page 06): copies are logical, `عدّل` copies on its first write, a function result and a buffer inside a list are copies.
  `حرّر م`: م must be a plain name (anything else X014; a non-buffer X002); afterwards reading, writing, the length, iterating and a second
  `حرّر` are X028; copying, printing and comparing stay allowed; the memory is released when the LAST owner goes away: an inner function's
  snapshot and a running iteration keep reading. Generated Python refuses buffers with T006.

Expected values are written by hand. Positions out of range are X005 because the page says «زي القائمة»; type errors are X002 because that
is the code for «the value does not fit the operation» (docs/ref/أخطاء.md). Where the page does not say (the printed form of a buffer, a zero size,
float/text values, mixed-width equality, a freed buffer passed to a function) nothing is tested: see mem_README.md.
Usage: mem_buffers.py [--engines interp,vm,py] [--self-check]   (`py` runs only the T006 case and needs the tools build)
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mem_common as M  # noqa: E402
from mem_common import mcase, lit, rng, WIDTHS  # noqa: E402

HEAD = "استخدم ذاكرة\n"
G = "buffers"


def S(body):
    return HEAD + body


def build_cases():
    cs = []

    # ---- 1. allocation: every width, zeroed, 1-based length, iteration
    for w, b, s in WIDTHS:
        cs.append(mcase(f"احجز 4 من {w}: zeroed, length, iteration", S(f'ليكن م = احجز 4 من "{w}"\nاطبع عدد م\nاطبع طول م\nلكل ع في م\n    اطبع ع\n'),
                        ["4", "4", "0", "0", "0", "0"], group=G))
    cs.append(mcase("the type of a buffer is «مخزن»", S('اطبع نوع_القيمة (احجز 2 من "ط8")\nاطبع نوع_القيمة (قائمة 1)\n'), ["مخزن", "قائمة"], group=G))
    cs.append(mcase("a big zeroed buffer: size, first and last element", S('ليكن م = احجز 1000000 من "ط8"\nاطبع عدد م\nاطبع عنصر 1 من م\nاطبع عنصر 1000000 من م\n'),
                    ["1000000", "0", "0"], group=G))

    # ---- 2. writes and reads at the edges of every width (neighbours untouched)
    lines, want = [], []
    for i, (w, b, s) in enumerate(WIDTHS, 1):
        lo, hi = rng(b, s)
        lines += [f'ليكن م{i} = احجز 4 من "{w}"', f"ضع {lit(hi)} في م{i} عند 1", f"ضع {lit(lo)} في م{i} عند 2", f"ضع {lit(hi - 1)} في م{i} عند 4",
                  f"لكل ع في م{i}", "    اطبع ع"]
        want += [str(hi), str(lo), "0", str(hi - 1)]
    cs.append(mcase("every width keeps its min and max exactly, and the elements next to a write stay as they were", S("\n".join(lines) + "\n"), want, group=G))

    # ---- 3. positions: from 1, nothing from the end (a negative position is X005 below), writes the same way
    cs.append(mcase("positions count from 1; the last is `عدد م` (reads and writes)", S(
        'ليكن م = احجز 3 من "ط16"\nضع 10 في م عند 1\nضع 20 في م عند 2\nضع 30 في م عند 3\n'
        'اطبع عنصر 1 من م\nاطبع عنصر 3 من م\nاطبع عنصر (عدد م) من م\nاطبع عنصر (عدد م - 2) من م\n'
        'ضع 99 في م عند (عدد م)\nضع 77 في م عند (عدد م - 2)\nلكل ع في م\n    اطبع ع\n'), ["10", "30", "30", "10", "77", "20", "99"], group=G))
    for what, stmt in (("read at 0", "اطبع عنصر 0 من م"), ("read at size+1", "اطبع عنصر 4 من م"), ("read at -1 (no counting from the end)", "اطبع عنصر (-1) من م"), ("read at -(size+1)", "اطبع عنصر (-4) من م"),
                       ("read at a position beyond i64", f"اطبع عنصر {2**70} من م"), ("write at 0", "ضع 1 في م عند 0"), ("write at size+1", "ضع 1 في م عند 4"),
                       ("write at -1", "ضع 1 في م عند (-1)"), ("write at -(size+1)", "ضع 1 في م عند (-4)")):
        cs.append(M.stops_with(f"{what} is X005", S(f'ليكن م = احجز 3 من "ط8"\nاطبع "قبل"\n{stmt}\nاطبع "بعد"\n'), ["قبل"], "X005", group=G))

    # ---- 4. a value that does not fit is X027 (one program each: the run stops)
    for w, b, s in WIDTHS:
        lo, hi = rng(b, s)
        for tag, v in (("max+1", hi + 1), ("min-1", lo - 1)):
            cs.append(M.stops_with(f"writing {lit(v)} ({tag}) into a {w} buffer is X027", S(f'ليكن م = احجز 2 من "{w}"\nاطبع "قبل"\nضع {lit(v)} في م عند 2\nاطبع "بعد"\n'),
                                   ["قبل"], "X027", group=G))
    cs.append(M.stops_with("writing a huge number is X027", S(f'ليكن م = احجز 2 من "ط64"\nاطبع "قبل"\nضع {2**200} في م عند 1\n'), ["قبل"], "X027", group=G))
    cs.append(M.stops_with("a failed write is not a catchable failure (page 05)", S(
        'ليكن م = احجز 2 من "ط8"\nعرّف ضع_كبير ب\n    ضع 300 في ب عند 1\n    أرجع نجاح 1\nاطبع "قبل"\nاطبع (ضع_كبير م) عند الفشل 0\nاطبع "بعد"\n'),
        ["قبل"], "X027", group=G))

    # ---- 5. append / remove are type errors
    cs.append(M.stops_with("أضف on a buffer is a type error (X002)", S('ليكن م = احجز 2 من "ط8"\nاطبع "قبل"\nأضف 1 إلى م\nاطبع "بعد"\n'), ["قبل"], "X002", group=G))
    cs.append(M.stops_with("احذف on a buffer is a type error (X002)", S('ليكن م = احجز 2 من "ط8"\nاطبع "قبل"\nاحذف 1 من م\nاطبع "بعد"\n'), ["قبل"], "X002", group=G))

    # ---- 6. value semantics
    cs.append(mcase("a copy is independent (both directions)", S(
        'ليكن أ = احجز 3 من "ط8"\nضع 5 في أ عند 1\nليكن ب = أ\nضع 9 في ب عند 1\nاطبع عنصر 1 من أ\nاطبع عنصر 1 من ب\n'
        'ضع 7 في أ عند 2\nاطبع عنصر 2 من ب\nاطبع عنصر 2 من أ\n'), ["5", "9", "0", "7"], group=G))
    cs.append(mcase("equality is by content", S(
        'ليكن أ = احجز 2 من "ط8"\nليكن ب = احجز 2 من "ط8"\nاطبع أ يساوي ب\nضع 1 في ب عند 1\nاطبع أ يساوي ب\nليكن ج = ب\nاطبع ب يساوي ج\n'),
        ["صح", "خطأ", "صح"], group=G))
    cs.append(mcase("`عدّل` writes the caller's buffer, and the caller's earlier copy is NOT touched (copy on the first write)", S(
        'عدّل املأ م\n    ضع 9 في م عند 1\n    ضع 8 في م عند 2\nليكن أ = احجز 2 من "ط8"\nليكن ب = أ\nاملأ أ\n'
        'اطبع عنصر 1 من أ\nاطبع عنصر 2 من أ\nاطبع عنصر 1 من ب\nاطبع عنصر 2 من ب\n'), ["9", "8", "0", "0"], group=G))
    cs.append(mcase("`عدّل` called twice: the second call writes in place (still one owner)", S(
        'عدّل زد م\n    ضع ((عنصر 1 من م) + 1) في م عند 1\nليكن أ = احجز 1 من "ط8"\nزد أ\nزد أ\nزد أ\nاطبع عنصر 1 من أ\nليكن ب = أ\nزد أ\nاطبع عنصر 1 من أ\nاطبع عنصر 1 من ب\n'),
        ["3", "4", "3"], group=G))
    cs.append(mcase("a plain function reads its argument and cannot change the caller's buffer", S(
        'عرّف أول م\n    أرجع عنصر 1 من م\nليكن أ = احجز 2 من "ط8"\nضع 6 في أ عند 1\nاطبع أول أ\nاطبع عنصر 1 من أ\n'), ["6", "6"], group=G))
    cs.append(mcase("a plain function that writes into its parameter changes only its own copy", S(
        'عرّف غيّر ب\n    ضع 5 في ب عند 1\n    أرجع عنصر 1 من ب\nليكن أ = احجز 2 من "ط8"\nاطبع غيّر أ\nاطبع عنصر 1 من أ\n'), ["5", "0"], group=G))
    cs.append(mcase("a buffer returned by a function is a fresh value each call", S(
        'عرّف ابنِ\n    ليكن م = احجز 2 من "ط16"\n    ضع 513 في م عند 2\n    أرجع م\nليكن أ = ابنِ\nليكن ب = ابنِ\nضع 1 في أ عند 1\n'
        'اطبع عنصر 1 من أ\nاطبع عنصر 2 من أ\nاطبع عنصر 1 من ب\nاطبع عنصر 2 من ب\n'), ["1", "513", "0", "513"], group=G))
    cs.append(mcase("a buffer inside a list is a copy (changing the original later does not show in the list, nor the other way)", S(
        'ليكن أ = احجز 2 من "ط8"\nليكن ق = قائمة أ و أ\nضع 4 في أ عند 1\nاطبع عنصر 1 من (عنصر 1 من ق)\nاطبع عنصر 1 من (عنصر 2 من ق)\n'
        'ليكن ع = عنصر 1 من ق\nضع 6 في ع عند 1\nاطبع عنصر 1 من ع\nاطبع عنصر 1 من (عنصر 1 من ق)\nاطبع عنصر 1 من أ\nاطبع عدد ق\n'), ["0", "0", "6", "0", "4", "2"], group=G))
    cs.append(mcase("a loop over a buffer sees its own copy: writing the buffer inside the loop does not change what the loop reads", S(
        'ليكن م = احجز 3 من "ط8"\nضع 1 في م عند 1\nضع 2 في م عند 2\nضع 3 في م عند 3\nلكل ع في م\n    ضع 9 في م عند 3\n    اطبع ع\nاطبع عنصر 3 من م\n'),
        ["1", "2", "3", "9"], group=G))

    # ---- 7. حرّر: after it, X028 on read / write / length / iteration / a second free
    pre = 'ليكن م = احجز 3 من "ط8"\nضع 5 في م عند 1\nاطبع "قبل"\nحرّر م\n'
    for what, stmt in (("reading an element", "اطبع عنصر 1 من م"), ("writing an element", "ضع 1 في م عند 1"), ("`عدد`", "اطبع عدد م"), ("`طول`", "اطبع طول م"),
                       ("iterating", "لكل ع في م\n    اطبع ع"), ("a second `حرّر`", "حرّر م"), ("reading the last element", "اطبع عنصر (عدد م) من م"),
                       ("an out-of-range read (X028 wins: it is a freed buffer)", "اطبع عنصر 100 من م")):
        cs.append(M.stops_with(f"after `حرّر`: {what} is X028", S(pre + stmt + '\nاطبع "بعد"\n'), ["قبل"], "X028", group=G))
    cs.append(M.stops_with("after `حرّر` inside a function: X028 in the same function", S(
        'عرّف ف\n    ليكن م = احجز 3 من "ط8"\n    حرّر م\n    أرجع عنصر 1 من م\nاطبع "قبل"\nاطبع ف\nاطبع "بعد"\n'), ["قبل"], "X028", group=G))

    def allowed_check(c, r):
        out = M.lines(r)
        marks = ["نسخ", "طباعة", "مساواة", "نهاية"]
        pos = []
        for m in marks:
            if m not in out:
                return f"the line {m!r} is missing: the program stopped early: {out[:12]!r} {r.err[:200]!r}"
            pos.append(out.index(m))
        if pos != sorted(pos) or out[-1] != "نهاية":
            return f"markers out of order: {out!r}"
        return None

    cs.append(mcase("after `حرّر`: copying, printing and comparing are allowed (no X028; the page does not say what they print)", S(
        'ليكن م = احجز 3 من "ط8"\nحرّر م\nليكن ن = م\nاطبع "نسخ"\nاطبع م\nاطبع "طباعة"\nليكن ز = م يساوي م\nليكن ي = م يساوي ن\nاطبع "مساواة"\nاطبع "نهاية"\n'),
        absent=("X028",), rc=0, check=allowed_check, group=G))
    cs.append(mcase("a copy made before `حرّر` stays valid and readable", S(
        'ليكن أ = احجز 2 من "ط8"\nضع 3 في أ عند 1\nليكن ب = أ\nحرّر أ\nاطبع عنصر 1 من ب\nضع 4 في ب عند 2\nاطبع عنصر 2 من ب\nاطبع عدد ب\n'), ["3", "4", "2"], group=G))
    cs.append(mcase("freeing one buffer does not touch another", S(
        'ليكن أ = احجز 2 من "ط8"\nليكن ب = احجز 2 من "ط8"\nضع 8 في ب عند 1\nحرّر أ\nاطبع عنصر 1 من ب\n'), ["8"], group=G))
    cs.append(M.stops_with("`حرّر` takes a plain name: a call expression is X014", S('اطبع "قبل"\nحرّر (احجز 3 من "ط8")\n'), None, "X014", group=G))
    cs.append(M.stops_with("`حرّر` takes a plain name: an element is X014", S('ليكن ق = قائمة (احجز 3 من "ط8")\nحرّر عنصر 1 من ق\n'), None, "X014", group=G))
    cs.append(M.stops_with("`حرّر` takes a plain name: a number is X014", S('حرّر 5\n'), None, "X014", group=G))
    cs.append(M.stops_with("`حرّر` of a name that holds a number is X002", S('ليكن س = 5\nاطبع "قبل"\nحرّر س\n'), ["قبل"], "X002", group=G))
    cs.append(M.stops_with("`حرّر` of a name that holds a list is X002", S('ليكن س = قائمة 1 و 2\nاطبع "قبل"\nحرّر س\n'), ["قبل"], "X002", group=G))
    cs.append(mcase("a snapshot in an inner function keeps reading after `حرّر` of the name that made it", S(
        'عرّف صانع\n    ليكن م = احجز 3 من "ط8"\n    ضع 4 في م عند 1\n    ليكن ق = ن يعطي عنصر ن من م\n    حرّر م\n    أرجع ق\n'
        'ليكن ق = صانع\nاطبع ق 1\nاطبع ق 3\n'), ["4", "0"], group=G))
    cs.append(mcase("a running iteration delays the release: the loop reads every element, afterwards the name is X028", S(
        'ليكن م = احجز 3 من "ط8"\nضع 1 في م عند 1\nضع 2 في م عند 2\nضع 3 في م عند 3\nلكل ع في م\n    إذا ع يساوي 1\n        حرّر م\n    اطبع ع\n'
        'اطبع "بعد الحلقة"\nاطبع عنصر 1 من م\nاطبع "لا يصل"\n'), ["1", "2", "3", "بعد الحلقة"], stops=True, contains=("X028",), rc="stop", group=G))

    # ---- 8. sizes
    for what, expr in (("-1", "(-1)"), ("-1000000", "(-1000000)"), ("a size beyond i64", str(10**30)), ("a negative size beyond i64", f"({-10**30})")):
        cs.append(M.stops_with(f"احجز {what} is X002", S(f'اطبع "قبل"\nليكن م = احجز {expr} من "ط8"\nاطبع "بعد"\n'), ["قبل"], "X002", group=G))
    for what, n, w in (("2**62 bytes", 2**62, "ط8"), ("2**63-1 elements of ط64", 2**63 - 1, "ط64"), ("2**62 elements of ص32", 2**62, "ص32")):
        cs.append(mcase(f"احجز {what}: stops cleanly with X002 (too big) or X029 (the reservation failed), never a crash", S(
            f'اطبع "قبل"\nليكن م = احجز {n} من "{w}"\nاطبع "بعد"\n'), ["قبل"], stops=True, any_of=("X002", "X029"), rc="stop", group=G))
    cs.append(mcase("احجز with a width name that does not exist is an error (the page gives no code)", S('اطبع "قبل"\nليكن م = احجز 3 من "ط7"\nاطبع "بعد"\n'),
                    stops=True, anycode=True, rc="stop", absent=("X001", "X017"), group=G))

    # ---- 8b. the name `حرّر` bound by the program itself is an ordinary value (both engines alike)
    cs.append(mcase("a parameter named حرّر is the program's own function", S("عرّف ف حرّر\n    أرجع حرّر 5\nاطبع ف (س يعطي س * 2)\n"), ["10"], group=G))
    cs.append(mcase("a local named حرّر is the program's own function", S("عرّف ف\n    ليكن حرّر = (س يعطي س * 3)\n    أرجع حرّر 5\nاطبع ف\n"), ["15"], group=G))
    cs.append(mcase("`استخدم ذاكرة` inside a function still binds the real حرّر", 'عرّف ف\n    استخدم ذاكرة\n    ليكن م = احجز 4 من "ط8"\n    حرّر م\n    أرجع "تم"\nاطبع ف\n', ["تم"], group=G))

    # ---- 9. generated Python refuses buffers (T006)
    def t006(c, r):
        if not r.refused:
            return f"generated Python accepted a program with a buffer: {r.brief()}"
        if "T006" not in (r.err or ""):
            return f"refused, but not with T006: {(r.err or '')[:300]!r}"
        return None

    cs.append(mcase("generated Python refuses a buffer with T006", S('ليكن م = احجز 4 من "ط8"\nاطبع عدد م\n'), check=t006, refusal=True, engines=("py",), group=G))
    return cs


def self_check(cases):
    assert len(cases) >= 70, len(cases)
    names = [c["name"] for c in cases]
    assert any("X028" in c["contains"] for c in cases) and any("X029" in c["any_of"] for c in cases)
    # every width has a basic case and a pair of X027 cases
    for w, _, _ in WIDTHS:
        assert any(n.startswith(f"احجز 4 من {w}") for n in names), w
        assert sum(1 for n in names if f"into a {w} buffer is X027" in n) == 2, w
    # the oracle for the edge program: the numbers are the true limits
    for w, b, s in WIDTHS:
        lo, hi = rng(b, s)
        assert hi - lo == 2**b - 1 and (hi + 1 > hi) and (lo - 1 < lo)
    # every case that expects a stop names its code
    for c in cases:
        if c["stops"]:
            assert c["contains"] or c["any_of"] or c["anycode"], c["name"]
    # `عدّل` twice: 1 -> 2 -> 3, the copy made at 3 keeps 3 while the buffer goes to 4
    assert (1 + 1) + 1 == 3


if __name__ == "__main__":
    M.main_guard(lambda: M.standard_main("المخازن والتحرير (5.2)", build_cases, self_check))
