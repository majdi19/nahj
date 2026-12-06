#!/usr/bin/env python3
"""Acceptance 1.4: `اسأل` and leading zeros (decision page 03, «القرار ٢٩ نوفمبر»).

The rule: the answer line becomes a number if the whole line is a number, EXCEPT that a line whose integer part starts with a superfluous
zero stays TEXT (a phone number `0791234567` must not become 791234567). `0`, `0.5` and `3.10` stay numbers. Same rule after the sign
(`-007`), with Arabic-Indic digits, and `00.5` is text. Everything else about the conversion is unchanged (`+5`, surrounding spaces,
Arabic-Indic digits and `٫`, `5.`, `.5`, big integers, `1e3` is text, an empty line is the empty text).

`classify()` below is that rule written independently of the interpreter; every expected line is computed from it with Python.
For each answer the program prints the value and then `س + 1` (numbers: fails on a text) or `طول س` (text: fails on a number), so the type
is proved without `نوع_القيمة` (the Python transpiler does not support it). Padded and blank text answers go through `نظّف س`
(whether the text keeps its padding is not in the page).
Usage: ask_zeros.py [--engines interp,vm,wasm,py] [--self-check]
"""

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acc_common import case, standard_main, main_guard  # noqa: E402
import acc_common as A  # noqa: E402

C = A.C
DIG = {ord(a): str(i) for i, a in enumerate("٠١٢٣٤٥٦٧٨٩")}
DIG[ord("٫")] = "."
_NUM = re.compile(r"([+-]?)(\d*)(?:\.(\d*))?")


def classify(line):
    """-> ('int'|'float', value) or ('text', None)."""
    t = line.strip().translate(DIG)
    m = _NUM.fullmatch(t)
    if not m or not any(ch.isdigit() for ch in t):
        return ("text", None)
    sign, ip, fp = m.group(1), m.group(2), m.group(3)
    if len(ip) > 1 and ip.startswith("0"):  # the superfluous zero (also after the sign, also Arabic-Indic: translated above)
        return ("text", None)
    if fp is None:
        return ("int", int(t))
    return ("float", float(t))


def program():
    return 'ليكن س = اسأل ""\nاطبع س\n{third}\n'


def expected(line, by_type_only=False):
    kind, v = classify(line)
    if kind == "text":
        if by_type_only:
            return [line.strip()]
        return [line, str(len(line))]
    show = C.show_float if kind == "float" else str
    third = C.show_float(v + 1) if kind == "float" else str(v + 1)
    return [show(v), third]


def build_cases():
    cs = []

    def ask(label, line, by_type_only=False):
        kind, _ = classify(line)
        third = "اطبع س + 1" if kind != "text" else "اطبع طول س"
        src = program().replace("{third}", third)
        if by_type_only:
            src = 'ليكن س = اسأل ""\nاطبع نظّف س\n'
        want = expected(line, by_type_only)
        cs.append(case(f"{label}: {line[:30]!r}{'...' if len(line) > 30 else ''} -> {kind}", src, want, stdin=line + "\n"))

    # ---- the page's own examples
    for line in ["0", "0.5", "3.10"]:
        ask("page: stays a number", line)
    for line in ["007", "079", "0791234567", "00.5", "-007"]:
        ask("page: stays text", line)
    # ---- the signs
    for line in ["+5", "-5", "-0", "+0", "-0.5", "+0.5", "-0.0"]:
        ask("sign: number", line)
    for line in ["+007", "-00", "-00.5", "+00.5", "-0123", "+0123"]:
        ask("sign: text (zero after the sign)", line)
    # ---- zeros
    for line in ["00", "000", "0000", "01", "0123456789", "0.50", "0.05", "00.50", "000.5", "0.0", "10", "100", "1.0", "1.50", "20.05", "101"]:
        ask("zeros", line)
    # ---- decimals shapes that exist today and do not change
    for line in [".5", "5.", "-.5", "5.5"]:
        ask("shape unchanged", line)
    # ---- Arabic-Indic digits (and the Arabic decimal separator)
    for line in ["٠", "٣", "١٢٣", "٠٫٥", "٣٫١٠", "-٣", "+٥"]:
        ask("Arabic-Indic: number", line)
    for line in ["٠٧", "٠٠", "٠٧٩١٢٣٤٥٦٧", "٠٠٫٥", "-٠٧", "٠١٢٣"]:
        ask("Arabic-Indic: text", line)
    ask("mixed digits, zero first: text", "٠7")
    ask("mixed digits, number", "١2")
    # ---- spaces
    for line in ["  5  ", " 0.5 ", " -3 ", "\t7\t"]:
        ask("padded: number", line)
    for line in [" 007 ", "  079  ", "\t0791234567\t"]:
        ask("padded: type only", line, by_type_only=True)
    for line in ["", " ", "   "]:
        ask("empty or blank: type only", line, by_type_only=True)
    ask("empty line: the empty text", "")
    # ---- text that is not a number stays text, untouched
    for line in ["abc", "مرحبا", "5 5", "-", "+", ".", "1e3", "0x10", "1,5", "--5", "5-", "٥ ٥", "3.5.5", "0-0", "٠x"]:
        ask("not a number", line)
    # ---- big digit strings
    big = "1" + "234567890" * 40  # 361 digits
    ask("big: a number of 361 digits", big)
    ask("big: negative", "-" + big)
    ask("big: 23 digits", "12345678901234567890123")
    ask("big: just over i64", str(2**63))
    ask("big: just under i64", str(2**63 - 1))
    ask("big: -2^63", str(-(2**63)))
    ask("big: -2^63 - 1", str(-(2**63) - 1))
    ask("big: 5000 digits", "7" + "0123456789" * 499 + "012")
    ask("big: zero first, 31 digits: text", "0123456789012345678901234567890")
    ask("big: 100 zeros then 1: text", "0" * 100 + "1")
    ask("big: 5000 zeros: text", "0" * 5000)
    ask("big: a long decimal", "3." + "14159265358979" * 3)
    ask("big: a long fraction after a zero is a number", "0." + "1" * 40)
    ask("big: negative, zero first: text", "-0" + "9" * 200)
    ask("big: Arabic-Indic digits, 300 digits", "٧" + "".join("٠١٢٣٤٥٦٧٨٩"[(i * 7 + 3) % 10] for i in range(1, 300)) + "٩")
    ask("big: Arabic-Indic, zero first: text", "٠" + "٣" * 200)

    # ---- several answers in one program, each decided on its own
    cs.append(case(
        "three answers in a row",
        'ليكن أ = اسأل ""\nليكن ب = اسأل ""\nليكن ج = اسأل ""\nاطبع أ و ب و ج\nاطبع طول أ و ب + 1 و ج * 2\n',
        ["0791234567 40 2.5", "10 41 5.0"],
        stdin="0791234567\n40\n2.5\n"))
    cs.append(case(
        "an answer used as text keeps its zeros all the way",
        'ليكن ت = اسأل "رقمك؟ "\nاطبع "اتصل على {ت}"\nاطبع طول ت\n',
        ["رقمك؟ اتصل على 0791234567", "10"], stdin="0791234567\n"))
    cs.append(case(
        "an answer that is a number can be used in arithmetic, a text one is not changed",
        'ليكن ع = اسأل ""\nليكن ر = اسأل ""\nاطبع ع * 2\nاطبع ر\n',
        ["14", "007"], stdin="7\n007\n"))
    cs.append(case(
        "a text answer is a text (compares with the text)",
        'ليكن س = اسأل ""\nاطبع س يساوي "007"\n',
        ["صح"], stdin="007\n"))
    cs.append(case(
        "a number answer compares with the number",
        'ليكن س = اسأل ""\nاطبع س يساوي 7\n',
        ["صح"], stdin="7\n"))
    # ---- the explicit conversions are unchanged: the user can still ask for the number
    cs.append(case(
        "explicit conversion صحيح of a zero-first text still gives the number",
        'ليكن س = اسأل ""\nاطبع طول س\nاطبع (صحيح س) عند الفشل 0\n',
        ["3", "7"], stdin="007\n"))
    cs.append(case(
        "explicit conversion عشري of 00.5 still gives 0.5",
        'ليكن س = اسأل ""\nاطبع طول س\nاطبع (عشري س) عند الفشل 0\n',
        ["4", "0.5"], stdin="00.5\n"))
    cs.append(case(
        "the prompt and the number answer",
        'ليكن س = اسأل "كم؟ "\nاطبع س + 1\n',
        ["كم؟ 11"], stdin="10\n"))
    return cs


def self_check(cases):
    assert classify("0") == ("int", 0) and classify("0.5") == ("float", 0.5) and classify("3.10") == ("float", 3.1)
    for t in ["007", "-007", "00.5", "٠٧", "+007", "0791234567", "0" * 50]:
        assert classify(t)[0] == "text", t
    for t in ["+5", "٣", " 5 ", "٠٫٥", ".5", "5.", "-0"]:
        assert classify(t)[0] != "text", t
    for t in ["", "1e3", "5 5", "-", "0x10", "."]:
        assert classify(t)[0] == "text", t
    assert expected("3.10") == ["3.1", "4.1"]
    assert expected("-0") == ["0", "1"]
    assert expected("007") == ["007", "3"]
    assert expected("٣") == ["3", "4"]
    assert len(cases) > 100


if __name__ == "__main__":
    main_guard(lambda: standard_main("`اسأل` والأصفار البادئة (1.4)", build_cases, self_check))
