#!/usr/bin/env python3
"""Acceptance 5.4 (page 09, «المتحكم (أردوينو)»): widths, static buffers, counters, `خطر` registers and `--حجم` on the Arduino output.

Needs the TOOLS build of lang0 (`lang0 أردوينو` must exist); with the light build the harness stops with exit 2 (a missing tool is never a pass).
Nothing here needs an Arduino toolchain or a board («ولا لوح حقيقي»): the generated `src/main.cpp` is READ (patterns that follow from the page, written
loosely on purpose), and the host run of the same program is the simulator («مجرّب بالمحاكي»). A real build happens only where `pio` exists (then `--حجم`).

Feature groups, in the CUT ORDER of the page («ط64/ص64 بأردوينو ← مخازن أردوينو ← عدّاد والمسجّلات ← --حجم»), so one flag skips a cut feature:
  --skip w64        `ص64` is Long and `ط64` is an A error (the first thing cut)
  --skip buffers    static-array buffers and what is refused (copy, pass, return, `حرّر`, recursive function, non-constant size)
  --skip counters   `عدّاد "مللي"` / `عدّاد "مايكرو"` (the simulation is the sum of `انتظر`)
  --skip registers  `استخدم خطر`: `اقرأ_عنوان` / `اكتب_عنوان`, `volatile`, plain-host error, `--محاكاة` log, names not exported from a module
  --skip size       `أردوينو --حجم`
(counters and registers are one cut item on the page but are separate flags here). What stays when time is short: the Int/Long mapping of
`ط8 ط16 ص8 ص16 ص32` (Int) and `ط32` (Long), the guarded shift, and `استخدم بتات` on the board: group `base`.

Not tested (the page does not say; mem_README.md): the exact helper names, `عدّاد "مايكرو"` in simulation as milliseconds*1000, an unknown counter name, the
log's line format and whether a read returns the last written value, `عدّاد` with a non-string, a size given as `4 * 4`.
Usage: mem_arduino.py [--engines interp,vm] [--skip w64,buffers,counters,registers,size] [--only GROUP[,GROUP]] [--self-check]
"""

import os
import re
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mem_common as M  # noqa: E402
from mem_common import mcase  # noqa: E402

C = M.C
A_CODE = re.compile(r"خطأ \[A\d{3}\]")
ADDR = 4660  # 0x1234
ADDR2 = 4664  # 0x1238


def gen(src, extra=(), files=None):
    """`lang0 أردوينو FILE --لوحة esp32 [extra]` in the scratch folder; (rc, stdout, stderr, text of src/main.cpp or None)"""
    for name, content in (files or {}).items():
        (C.WORK / name).write_text(content, encoding="utf-8", newline="\n")
    f = C._write_src(src)
    rc, out, err, _ = C._cli([str(C.find_bin()), "أردوينو", str(f), "--لوحة", "esp32", *extra], "", 120, str(C.WORK))
    cpp = C.WORK / f"أردوينو-{f.stem}-esp32" / "src" / "main.cpp"
    return rc, out, err, (cpp.read_text(encoding="utf-8") if cpp.is_file() else None)


def hexs(n):
    return f"{n:x}"


def mentions(text, n):
    """the address n written in decimal or hexadecimal (the page does not fix the format of addresses)"""
    return bool(re.search(rf"(?<![0-9A-Za-z]){n}(?![0-9])", text) or re.search(rf"(?<![0-9A-Za-z])(0[xX])?0*{hexs(n)}(?![0-9A-Za-z])", text, re.I))


# ------------------------------------------------------------------------------------------------ generation checks (each returns None or a reason)


def ok_gen(src, *want_patterns, forbid=(), **kw):
    def run():
        rc, out, err, cpp = gen(src, **kw)
        if rc != 0 or cpp is None:
            return f"generation failed rc={rc}: {(out + err)[:300]!r}"
        for p in want_patterns:
            if not re.search(p, cpp):
                return f"main.cpp lacks /{p}/:\n{cpp[:700]}"
        for p in forbid:
            if re.search(p, cpp):
                return f"main.cpp has /{p}/ but must not:\n{cpp[:700]}"
        return None
    return run


def control_ok(control):
    """the ALLOWED form of the same feature must generate: otherwise «refused» would pass for a program that is refused only because the feature is not built"""
    rc, out, err, cpp = gen(control)
    if rc != 0 or cpp is None:
        return f"the allowed form (control) does not generate: {(out + err)[:300]!r}"
    return None


def refused_gen(src, control, **kw):
    """an `A` error: a diagnostic `خطأ [A###]`, a non-zero exit code, no project written; the control program (allowed form) must generate"""
    def run():
        why = control_ok(control)
        if why:
            return why
        rc, out, err, cpp = gen(src, **kw)
        text = out + err
        if rc == 0:
            return f"accepted, but the page says it is an A error: {text[:300]!r}"
        if not A_CODE.search(text):
            return f"refused, but without an `A` code: {text[:300]!r}"
        if cpp is not None:
            return "refused, but a project was written all the same"
        return None
    return run


def any_error_gen(src, control, **kw):
    def run():
        why = control_ok(control)
        if why:
            return why
        rc, out, err, cpp = gen(src, **kw)
        text = out + err
        if rc == 0 or not M.ERR_RE.search(text):
            return f"accepted or no diagnostic: rc={rc} {text[:300]!r}"
        if cpp is not None:
            return "refused, but a project was written all the same"
        return None
    return run


def header_comment(src):
    def run():
        rc, out, err, cpp = gen(src)
        if rc != 0 or cpp is None:
            return f"generation failed: {(out + err)[:200]!r}"
        head = []
        for ln in cpp.splitlines():
            if ln.startswith("//"):
                head.append(ln)
            else:
                break
        if len(head) < 2 or "بت" not in "\n".join(head):
            return f"the first lines are not a comment about the width difference (unbounded vs fixed): {head!r}"
        return None
    return run


def size_check():
    """`--حجم`: with the tools it prints RAM and Flash; without them it SAYS they are missing and invents no number"""
    have = shutil.which("pio") or shutil.which("platformio") or shutil.which("arduino-cli")

    def run():
        rc, out, err, cpp = gen("اطبع 1\n", extra=("--حجم",))
        text = out + err
        if have:
            if not (re.search(r"RAM", text, re.I) and re.search(r"flash", text, re.I)) or len(re.findall(r"\d+", text)) < 2:
                return f"tools exist, but the report has no RAM / Flash numbers: {text[:400]!r}"
            return None
        if "أدوات البناء (PlatformIO) غير متاحة" not in text:
            return f"no tools here and no message saying they are missing: {text[:400]!r}"
        text2 = re.sub(r"أردوينو-\S+", "", text)
        if re.search(r"(RAM|Flash|رام|فلاش)[^\n]{0,24}\d", text2, re.I) or re.search(r"\d+\s*(بايت|bytes?|KB|kB|ك\.ب|%)", text2, re.I):
            return f"a size was printed although the tools are missing (no invented numbers): {text2[:400]!r}"
        return None
    return run


# ------------------------------------------------------------------------------------------------ host-run (the simulator) cases


def host(name, src, want=None, group="base", **kw):
    return dict(kind="host", name=name, group=group, case=mcase(name, src, want, group=group, **kw))


def gen_case(name, group, fn):
    return dict(kind="gen", name=name, group=group, fn=fn)


H0 = "استخدم بتات\n"
CTRL_W = H0 + 'ليكن ك = لف 5 إلى "ط32"\nاطبع ك\n'  # the allowed form for the width rules
CTRL_B = 'استخدم ذاكرة\nليكن م = احجز 4 من "ط8"\nضع 1 في م عند 1\nاطبع عنصر 1 من م\n'  # the allowed form for the buffer rules
CTRL_R = 'استخدم خطر\nليكن ق = اقرأ_عنوان 4660 مع "ط32"\nاطبع ق\n'  # the allowed form for the register rules
MODULE = "استخدم خطر\nعرّف قراءة_خام ع\n    أرجع اقرأ_عنوان ع مع \"ط32\"\n"
MODULE_FILES = {"سجلاتي.nahj": MODULE, "سجلاتي.l0": MODULE}


def counters_check(c, r):
    """0, 100, 350 as whole lines, in this order, among the simulator's own lines"""
    ln = M.lines(r)
    for want in ("0", "100", "350"):
        if want not in ln:
            return f"the line {want!r} is missing (the counter is the sum of `انتظر`): {ln[:20]!r}"
    if not (ln.index("0") < ln.index("100") < ln.index("350")):
        return f"counter lines out of order: {ln[:20]!r}"
    return None


def micro_check(c, r):
    nums = [int(x) for x in M.lines(r) if re.fullmatch(r"\d+", x)]
    if len(nums) < 2:
        return f"fewer than two integer lines: {M.lines(r)[:12]!r}"
    if nums != sorted(nums):
        return f"the micro counter went backwards: {nums}"
    return None


def log_check(c, r):
    text = (r.out or "") + (r.err or "")
    ln = text.splitlines()
    a = [x for x in ln if mentions(x, ADDR)]
    b = [x for x in ln if mentions(x, ADDR2)]
    if len(a) < 2:
        return f"expected a log line for the write and one for the read of the first register, got {a!r} in {ln[:20]!r}"
    if len(b) < 1:
        return f"no log line for the second register: {ln[:20]!r}"
    if "وسط" not in M.lines(r):
        return f"the program's own output is missing: {M.lines(r)!r}"
    return None


def wrap_flag():
    gen("اطبع 1\n")
    ini = list(C.WORK.glob("أردوينو-*-esp32/platformio.ini"))
    return None if ini and "-fwrapv" in max(ini, key=lambda p: p.stat().st_mtime).read_text(encoding="utf-8") else "no -fwrapv in platformio.ini"


def build_cases():
    cs = []
    H = "استخدم بتات\n"

    # ---- base: Int / Long mapping, the guarded shift, `استخدم بتات` allowed, the comment at the top
    for w in ("ط8", "ط16", "ص8", "ص16", "ص32"):
        cs.append(gen_case(f"{w} is Int (int32_t): no int64_t in the output", "base",
                           ok_gen(H + f'ليكن ك = لف 300 إلى "{w}"\nاطبع ك\n', r"int32_t", forbid=(r"int64_t",))))
    cs.append(gen_case("ط32 is Long (int64_t)", "base", ok_gen(H + 'ليكن ك = لف 5 إلى "ط32"\nاطبع ك\n', r"int64_t")))
    cs.append(gen_case("ضيّق to ط32 is Long too", "base", ok_gen(H + 'ليكن ك = ضيّق 5 إلى "ط32"\nاطبع ك\n', r"int64_t")))
    cs.append(gen_case("ط8..ص32 wrap on the board: the widths of the wrap are exact (a cast or a mask: the number appears)", "base",
                       ok_gen(H + 'ليكن ك = لف 300 إلى "ط8"\nاطبع ك\n', r"(uint8_t|0[xX][fF]{2}\b|\b255\b|&\s*0xFF)")))
    for name, expr, op in (("left", "أزح_يسار أ مع ن", "<<"), ("right", "أزح_يمين أ مع ن", ">>")):
        cs.append(gen_case(f"the {name} shift is a guarded function (a count >= the width is defined)", "base",
                           ok_gen(H + f"ليكن أ = 1\nليكن ن = اقرأ من 4\nاطبع {expr}\n", re.escape(op), r"[<>]=?\s*(8|16|32|64)\b")))
    cs.append(gen_case("`استخدم بتات` is allowed and the bit operations are generated", "base",
                       ok_gen(H + "اطبع بت_و 12 مع 10\nاطبع بت_أو 12 مع 10\nاطبع بت_فرق 12 مع 10\nاطبع بت_عكس 5\nاطبع بت 5 عند 2\nاطبع عدد_البتات 255\n", r"&", r"\|", r"\^", r"~")))
    cs.append(gen_case("the top-of-file comment says the width differs from unbounded numbers", "base", header_comment(H + 'اطبع لف 300 إلى "ط8"\n')))

    cs.append(gen_case("signed arithmetic wraps on the board (-fwrapv in platformio.ini)", "base", wrap_flag))
    cs.append(gen_case("`صحيح` of an integer keeps its width (no cut to 32 bits)", "base",
                       ok_gen(H + 'ليكن ك = لف 5 إلى "ط32"\nليكن ر = صحيح ك\nاطبع ر\n', r"int64_t", forbid=(r"\(\(int32_t\)",))))
    cs.append(gen_case("a function without parameters called as a statement", "base", ok_gen('عرّف نبضة\n    شغّل 2\nنبضة\n', r"(?m)^\s+\w+\(\);")))

    # ---- w64
    cs.append(gen_case("ط64 is an A error (wrap)", "w64", refused_gen(H + 'ليكن ك = لف 5 إلى "ط64"\nاطبع ك\n', CTRL_W)))
    cs.append(gen_case("ط64 is an A error (narrow)", "w64", refused_gen(H + 'ليكن ك = ضيّق 5 إلى "ط64"\nاطبع ك\n', CTRL_W)))
    cs.append(gen_case("ص64 is Long (int64_t)", "w64", ok_gen(H + 'ليكن ك = لف 5 إلى "ص64"\nاطبع ك\n', r"int64_t")))
    cs.append(gen_case("a ص64 buffer is an int64_t array", "w64", ok_gen("استخدم ذاكرة\nليكن م = احجز 4 من \"ص64\"\nضع 5 في م عند 1\nاطبع عنصر 1 من م\n", r"int64_t\s+\w+\s*\[\s*4\s*\]")))
    cs.append(gen_case("a ط64 buffer is an A error", "w64", refused_gen("استخدم ذاكرة\nليكن م = احجز 4 من \"ط64\"\nاطبع عدد م\n", CTRL_B)))

    # ---- buffers
    B = "استخدم ذاكرة\n"
    for w, ct in (("ط8", "uint8_t"), ("ط16", "uint16_t"), ("ط32", "uint32_t"), ("ص8", "int8_t"), ("ص16", "int16_t"), ("ص32", "int32_t")):
        cs.append(gen_case(f"a {w} buffer of 16 is a static {ct} array, zeroed, no heap", "buffers", ok_gen(
            B + f'ليكن م = احجز 16 من "{w}"\nضع 5 في م عند 3\nاطبع عنصر 3 من م\n', rf"{ct}\s+\w+\s*\[\s*16\s*\]", r"(=\s*\{\s*0?\s*\}|memset\s*\(|\{\s*0\s*\})",
            forbid=(r"\bmalloc\b", r"\bnew\b", r"std::vector", r"\bcalloc\b"))))
    cs.append(gen_case("reading and writing a buffer is checked against its size (a message and a stop on a bad position)", "buffers", ok_gen(
        B + 'ليكن م = احجز 16 من "ط8"\nليكن ن = اقرأ من 4\nضع 5 في م عند ن\nاطبع عنصر ن من م\n', r"[<>]=?\s*16\b|\b16\s*[<>]=?", r"Serial")))
    cs.append(gen_case("a buffer is allowed inside a non-recursive function", "buffers", ok_gen(
        B + 'عرّف ف\n    ليكن م = احجز 4 من "ط8"\n    ضع 1 في م عند 1\n    أرجع عنصر 1 من م\nاطبع ف\n', r"uint8_t\s+\w+\s*\[\s*4\s*\]")))
    for name, src in (
            ("copying a buffer", B + 'ليكن م = احجز 4 من "ط8"\nليكن ب = م\nاطبع عدد ب\n'),
            ("passing a buffer to a function", B + 'عرّف ف ب\n    أرجع عنصر 1 من ب\nليكن م = احجز 4 من "ط8"\nاطبع ف م\n'),
            ("returning a buffer from a function", B + 'عرّف ف\n    ليكن م = احجز 4 من "ط8"\n    أرجع م\nليكن ب = ف\nاطبع عدد ب\n'),
            ("`حرّر`", B + 'ليكن م = احجز 4 من "ط8"\nحرّر م\n'),
            ("a buffer defined in a recursive function", B + 'عرّف نزل ن\n    ليكن م = احجز 4 من "ط8"\n    إذا ن يساوي 0\n        أرجع 0\n    أرجع نزل (ن - 1)\nاطبع نزل 3\n'),
            ("a size that is not a constant", B + 'ليكن م = احجز (اقرأ من 4) من "ط8"\nاطبع عدد م\n'),
            ("a negative position (the page: an A error on the board)", B + 'ليكن م = احجز 4 من "ط8"\nاطبع عنصر (-1) من م\n')):
        cs.append(gen_case(f"{name} is an A error", "buffers", refused_gen(src, CTRL_B)))

    cs.append(gen_case("two buffers of one name in nested blocks is an A error (one name = one array)", "buffers", refused_gen(
        B + 'ليكن م = احجز 4 من "ط8"\nضع 9 في م عند 1\nإذا صح\n    ليكن م = احجز 4 من "ط8"\n    اطبع عنصر 1 من م\n', CTRL_B)))
    cs.append(gen_case("the same buffer name in two functions is fine (two arrays)", "buffers", ok_gen(
        B + 'عرّف ف\n    ليكن م = احجز 4 من "ط8"\n    أرجع عنصر 1 من م\nعرّف ك\n    ليكن م = احجز 8 من "ط8"\n    أرجع عنصر 1 من م\nاطبع ف\nاطبع ك\n',
        r"\[\s*4\s*\]", r"\[\s*8\s*\]")))
    cs.append(gen_case("writing a constant buffer is an A error", "buffers", refused_gen(B + 'ثابت م = احجز 4 من "ط8"\nضع 1 في م عند 1\n', CTRL_B)))
    cs.append(gen_case("reading a constant buffer is fine", "buffers", ok_gen(B + 'ثابت م = احجز 4 من "ط8"\nاطبع عنصر 1 من م\n', r"uint8_t\s+\w+\s*\[\s*4\s*\]")))

    # ---- counters
    cs.append(host("the simulated `عدّاد \"مللي\"` is the sum of `انتظر`", 'ليكن أ = عدّاد "مللي"\nانتظر 100\nليكن ب = عدّاد "مللي"\nانتظر 250\nليكن ج = عدّاد "مللي"\nاطبع أ\nاطبع ب\nاطبع ج\n',
                   None, group="counters", rc=0, check=counters_check))
    cs.append(host("`عدّاد \"مايكرو\"` runs in simulation and never goes backwards",
                   'ليكن أ = عدّاد "مايكرو"\nانتظر 5\nليكن ب = عدّاد "مايكرو"\nانتظر 5\nليكن ج = عدّاد "مايكرو"\nاطبع أ\nاطبع ب\nاطبع ج\n', None, group="counters", rc=0, check=micro_check))
    cs.append(gen_case("the board counter is millis() / micros()", "counters", ok_gen(
        'ليكن أ = عدّاد "مللي"\nليكن ب = عدّاد "مايكرو"\nاطبع أ\nاطبع ب\n', r"\bmillis\s*\(\s*\)", r"\bmicros\s*\(\s*\)")))

    # ---- registers (`خطر`)
    R = "استخدم خطر\n"
    cs.append(gen_case("with `استخدم خطر` a register read is generated as volatile", "registers", ok_gen(
        R + f'ليكن ق = اقرأ_عنوان {ADDR} مع "ط32"\nاطبع ق\n', r"\bvolatile\b")))
    cs.append(gen_case("with `استخدم خطر` a register write is generated as volatile", "registers", ok_gen(
        R + f'اكتب_عنوان 255 في {ADDR} مع "ط32"\n', r"\bvolatile\b")))
    cs.append(gen_case("the address shows in the output (decimal or hexadecimal)", "registers", lambda: (lambda r: None if r[0] == 0 and r[3] and mentions(r[3], ADDR)
                       else f"address {ADDR} not found in main.cpp: {r[:3]}")(gen(R + f'اكتب_عنوان 255 في {ADDR} مع "ط32"\n'))))
    cs.append(gen_case("without `استخدم خطر` a register READ is an error", "registers", any_error_gen(f'ليكن ق = اقرأ_عنوان {ADDR} مع "ط32"\nاطبع ق\n', CTRL_R)))
    cs.append(gen_case("without `استخدم خطر` a register WRITE is an error", "registers", any_error_gen(f'اكتب_عنوان 255 في {ADDR} مع "ط32"\n', CTRL_R)))
    cs.append(gen_case("`استخدم خطر` together with the other two is allowed on the board", "registers", ok_gen("استخدم بتات\nاستخدم ذاكرة\nاستخدم خطر\nاطبع 1\n", r"setup")))
    cs.append(host("on the host (no board) a register access is a clear error, and the program stops there",
                   R + f'اطبع "قبل"\nليكن ق = اقرأ_عنوان {ADDR} مع "ط32"\nاطبع "بعد"\n', ["قبل"], group="registers", stops=True, anycode=True, rc="stop", absent=("X001", "X017")))
    cs.append(host("the host write of a register is the same error", R + f'اطبع "قبل"\nاكتب_عنوان 7 في {ADDR} مع "ط32"\nاطبع "بعد"\n', ["قبل"], group="registers",
                   stops=True, anycode=True, rc="stop", absent=("X001", "X017")))
    cs.append(host("`--محاكاة`: a fake register space prints every access",
                   R + f'اكتب_عنوان 255 في {ADDR} مع "ط32"\nاطبع "وسط"\nليكن ق = اقرأ_عنوان {ADDR} مع "ط32"\nاكتب_عنوان 7 في {ADDR2} مع "ط32"\n', None,
                   group="registers", flags=("--محاكاة",), rc=0, check=log_check))
    cs.append(host("`--محاكاة` does not lift the rule: no `استخدم خطر`, still an error and nothing is logged",
                   f'اطبع "قبل"\nليكن ع = {ADDR}\nليكن ق = اقرأ_عنوان ع مع "ط32"\nاطبع "بعد"\n', None, group="registers", flags=("--محاكاة",), stops=True, anycode=True, rc="stop", absent=("X001", "X017"),
                   check=lambda c, r: None if "بعد" not in M.lines(r) and "قبل" in M.lines(r) else f"wrong output {M.lines(r)!r}"))
    cs.append(host("a module's `خطر` names work inside the module (its own function reads a register)",
                   f'استخدم سجلاتي\nاطبع "قبل"\nليكن ق = قراءة_خام {ADDR}\nاطبع "بعد"\n', None, group="registers", flags=("--محاكاة",), files=MODULE_FILES, rc=0,
                   check=lambda c, r: None if mentions(r.out + r.err, ADDR) and "بعد" in M.lines(r) else f"no log of the module's read: {(r.out + r.err)[:300]!r}"))
    cs.append(host("...but the `خطر` names are NOT exported: the importing file still needs its own `استخدم خطر`",
                   f'استخدم سجلاتي\nاطبع "قبل"\nليكن ع = {ADDR}\nاطبع اقرأ_عنوان ع مع "ط32"\nاطبع "بعد"\n', None, group="registers", flags=("--محاكاة",), files=MODULE_FILES,
                   stops=True, anycode=True, rc="stop", absent=("X001", "X017"),
                   check=lambda c, r: None if "قبل" in M.lines(r) and "بعد" not in M.lines(r) and not mentions(r.out + r.err, ADDR) else
                   f"the name leaked from the module (or it stopped too early): {(r.out + r.err)[:300]!r}"))

    cs.append(host("a write without `في` is an error, not a read", R + 'اطبع "قبل"\nاكتب_عنوان 255 مع "ط32"\nاطبع "بعد"\n', ["قبل"], group="registers", flags=("--محاكاة",),
                   stops=True, anycode=True, rc="stop"))
    cs.append(host("a read with `في` is an error, not a write", R + 'اطبع "قبل"\nاطبع اقرأ_عنوان 5 في 100 مع "ط8"\nاطبع "بعد"\n', ["قبل"], group="registers", flags=("--محاكاة",),
                   stops=True, anycode=True, rc="stop"))
    cs.append(gen_case("on the board a read with `في` is an A error", "registers", refused_gen(R + 'ليكن ق = اقرأ_عنوان 5 في 100 مع "ط8"\nاطبع ق\n', CTRL_R)))
    alias = "استخدم خطر\nليكن س5 = اقرأ_عنوان\n"
    cs.append(host("a `خطر` name under another name is not exported either", f'استخدم مستعار\nاطبع "قبل"\nاطبع س5 {ADDR} مع "ط32"\nاطبع "بعد"\n', ["قبل"], group="registers",
                   flags=("--محاكاة",), files={"مستعار.nahj": alias, "مستعار.l0": alias}, stops=True, anycode=True, rc="stop"))

    # ---- size
    cs.append(gen_case("`--حجم` prints RAM and Flash from the build tool, or says the tools are missing (no invented numbers)", "size", size_check()))
    return cs


def run_item(it, engines):
    if it["kind"] == "gen":
        return [("", it["fn"]())]
    out = []
    for e in engines:
        c = it["case"]
        r = M.run_case(e, c)
        out.append((f"[{e}] ", M.judge(c, r)))
    return out


def self_check(items):
    assert len(items) >= 45, len(items)
    groups = {it["group"] for it in items}
    assert groups == {"base", "w64", "buffers", "counters", "registers", "size"}, groups
    names = [it["name"] for it in items]
    assert len(set(names)) == len(names)
    assert mentions("0x1234", ADDR) and mentions("المنفذ 4660", ADDR) and not mentions("46601", ADDR) and mentions("@1234", ADDR) and not mentions("0x12340", ADDR) and not mentions("a1234", ADDR)
    assert mentions("addr=0x1238", ADDR2) and not mentions("0x12380", ADDR2)
    assert A_CODE.search("خطأ [A001]: x") and not A_CODE.search("خطأ [X001]")
    # the host cases are well formed mcases
    M.wellformed([it["case"] for it in items if it["kind"] == "host"])
    # the counter arithmetic of the host case: 100 + 250
    assert 100 + 250 == 350


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm")
    ap.add_argument("--skip", default="")
    ap.add_argument("--only", default="", help="run only these groups (base, w64, buffers, counters, registers, size)")
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    skip = {x for x in a.skip.split(",") if x}
    items = build_cases()
    bad = skip - {"w64", "buffers", "counters", "registers", "size"}
    if bad:
        raise C.HarnessError(f"unknown group(s) {sorted(bad)}")
    if a.self_check:
        self_check(items)
        print(f"self-check ok ({len(items)} cases)")
        return 0
    engines = C.parse_engines(a.engines)
    if any(e not in ("interp", "vm") for e in engines):
        raise C.HarnessError("the host run of an Arduino program is the interpreter or the VM")
    C.require_engines(engines)
    probe = gen("اطبع 1\n")
    if "هذه الأداة غير متاحة" in probe[2] + probe[1]:
        raise C.HarnessError("lang0 أردوينو is not in this build: use the tools build (set LANG0_BIN, e.g. lang0-full)")
    only = {x for x in a.only.split(",") if x}
    todo = [it for it in items if it["group"] not in skip and (not only or it["group"] in only)]
    for it in items:
        if it["group"] in skip:
            print(f"  note: group {it['group']} SKIPPED on purpose (cut feature): {it['name']}")
    F = C.Failures()
    with ThreadPoolExecutor(max_workers=C.jobs()) as ex:
        res = list(ex.map(lambda it: run_item(it, engines), todo))
    for it, rs in zip(todo, res):
        for tag, why in rs:
            F.check(why is None, f"{tag}{it['name']}", why or "")
    return F.report(f"Arduino ({','.join(engines)}, {len(todo)} cases{', skipped ' + a.skip if skip else ''})")


if __name__ == "__main__":
    M.main_guard(main)
