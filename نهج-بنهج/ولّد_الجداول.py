#!/usr/bin/env python3
"""يقيس من المحرك نفسه أصناف نقاط الترميز لتقسيم العناقيد، ويكتب «جداول_العناقيد.txt».

لكل نقطة c: هل بتلتحم بعد «a» (EXT)، هل «a» بتلتحم بعدها (PRE)، هل بتلتحم بعد «إيموجي + ZWJ» وهي مش EXT (PICT)،
وهل علامة بعدها بتنفصل عنها (CTRL). بيتخطّى مقاطع الحروف الصينية والهانغول المركّبة (قواعدها حسابية).
"""
import os
import sys
import unicodedata

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))


def skip(c):
    return (0x3400 <= c <= 0x4DBF or 0x4E00 <= c <= 0x9FFF or 0xAC00 <= c <= 0xD7A3 or 0xD800 <= c <= 0xF8FF
            or 0x17000 <= c <= 0x18AFF or 0x20000 <= c <= 0x3FFFF or 0xF0000 <= c <= 0x10FFFF)


def candidates():
    for c in range(0x20, 0xE1000):
        if skip(c) or c in (0x22, 0x5C, 0x7B, 0x7D):
            continue
        if unicodedata.category(chr(c)) == "Cn" and not (0x1F000 <= c <= 0x1FFFF or 0xE0000 <= c <= 0xE0FFF):
            continue
        yield c


def counts(texts):
    """عدد العناقيد لكل نص (بالمحرك)، بدفعات صغيرة لأن القائمة الطويلة مرفوضة."""
    out = []
    for i in range(0, len(texts), 900):
        part = texts[i:i + 900]
        program = ["ليكن ق = قائمة"] + ['    "%s"' % t for t in part]
        program += ['ليكن ن = ""', "لكل س في ق", "    ن = ن + (نص (عدد حروف س))", "قل ن"]
        rc, stdout = m.run_nahj("\n".join(program) + "\n")
        got = stdout.decode().strip()
        if rc != 0 or len(got) != len(part):
            raise SystemExit("فشل القياس عند الدفعة %d" % i)
        out.extend(got)
    return out


def ranges(points):
    out = []
    for c in sorted(points):
        if out and c == out[-1][1] + 1:
            out[-1][1] = c
        else:
            out.append([c, c])
    return ",".join("%x" % a if a == b else "%x-%x" % (a, b) for a, b in out)


def main():
    cps = list(candidates())
    after = counts(["a" + chr(c) for c in cps])
    before = counts([chr(c) + "a" for c in cps])
    zwj = counts(["\U0001F469‍" + chr(c) for c in cps])
    ext = [c for c, x in zip(cps, after) if x == "1"]
    pre = [c for c, x in zip(cps, before) if x == "1"]
    pict = [c for c, a, z in zip(cps, after, zwj) if z == "1" and a != "1"]
    rest = [c for c, x in zip(cps, after) if x != "1"]
    marked = counts([chr(c) + "َ" for c in rest])
    ctrl = [c for c, x in zip(rest, marked) if x == "2"]
    path = os.path.join(HERE, "جداول_العناقيد.txt")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        for name, points in (("EXT", ext), ("PRE", pre), ("PICT", pict), ("CTRL", ctrl)):
            f.write(name + " " + ranges(points) + "\n")
    print("نقاط مفحوصة:", len(cps), "| EXT", len(ext), "PRE", len(pre), "PICT", len(pict), "CTRL", len(ctrl))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
