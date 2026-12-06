#!/usr/bin/env python3
"""يولّد «جداول_نصوص.nahj» من «../جداول_العناقيد.txt»: أربعة جداول نطاقات بخانات ثابتة العرض.

كل نطاق 12 خانة ست عشرية صغيرة (بداية 6 ثم نهاية 6)، فالبحث الثنائي بيقرا النص مباشرة بلا تحليل وبلا متغير رئيسي.
  python ولّد_جداول_نصوص.py          بيكتب الملف
  python ولّد_جداول_نصوص.py --فحص    بيتأكد إنه محدّث
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SOURCE = os.path.join(HERE, "..", "جداول_العناقيد.txt")
TARGET = os.path.join(HERE, "جداول_نصوص.nahj")
NAMES = [("EXT", "جدول_تمديد", "حروف مدمجة وعلامات (تمديد العنقود)"),
         ("PRE", "جدول_سابقة", "رموز تلتصق بما بعدها"),
         ("PICT", "جدول_صور", "رموز الصور (إيموجي)"),
         ("CTRL", "جدول_تحكم", "رموز تحكم وتنسيق"),
         ("CONS", "جدول_ساكنة", "حروف ساكنة هندية (InCB=Consonant)")]


def ranges(text):
    out = []
    for part in text.split(","):
        lo, _, hi = part.partition("-")
        out.append((int(lo, 16), int(hi or lo, 16)))
    merged = []
    for lo, hi in sorted(out):  # the binary search needs them sorted and apart
        if merged and lo <= merged[-1][1] + 0:
            merged[-1] = (merged[-1][0], max(merged[-1][1], hi))
        else:
            merged.append((lo, hi))
    return merged


# InCB=Consonant (Unicode 15.1) للكتابات الهندية: بتدخل بقاعدة GB9c (حرف ساكن + رابط ... × حرف ساكن). الرابط (فيراما): U+094D 09CD 0ACD 0B4D 0C4D 0D4D
INDIC_CONSONANTS = [(0x915, 0x939), (0x958, 0x95F), (0x978, 0x97F), (0x995, 0x9A8), (0x9AA, 0x9B0), (0x9B2, 0x9B2), (0x9B6, 0x9B9),
                    (0x9DC, 0x9DD), (0x9DF, 0x9DF), (0x9F0, 0x9F1), (0xA95, 0xAA8), (0xAAA, 0xAB0), (0xAB2, 0xAB3), (0xAB5, 0xAB9),
                    (0xAF9, 0xAF9), (0xB15, 0xB28), (0xB2A, 0xB30), (0xB32, 0xB33), (0xB35, 0xB39), (0xB5C, 0xB5D), (0xB5F, 0xB5F),
                    (0xB71, 0xB71), (0xC15, 0xC28), (0xC2A, 0xC39), (0xC58, 0xC5A), (0xD15, 0xD3A)]


def build():
    tables = {"CONS": INDIC_CONSONANTS}
    with open(SOURCE, encoding="utf-8") as f:
        for line in f.read().splitlines():
            if line.strip():
                name, body = line.split(" ")
                tables[name] = ranges(body)
    out = ["-- ملف مولّد بـ«ولّد_جداول_نصوص.py» من «جداول_العناقيد.txt». لا تعدّله بإيدك.",
           "-- كل نطاق 12 خانة ست عشرية: بداية (6) ونهاية (6)، مرتّبة تصاعديًا. «خام_ثابت» بيرجع نص الجدول.", ""]
    for key, fn, doc in NAMES:
        body = "".join("%06x%06x" % r for r in tables[key])
        out += ["-- %s (%d نطاق)" % (doc, len(tables[key])), "عرّف " + fn, '    أرجع خام_ثابت "' + body + '"', ""]
    return "\n".join(out)


def main(argv):
    text = build()
    if "--فحص" in argv:
        current = open(TARGET, encoding="utf-8").read() if os.path.exists(TARGET) else ""
        print("محدّث" if current == text else "مش محدّث")
        return 0 if current == text else 1
    with open(TARGET, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print("جداول_نصوص.nahj:", len(text), "حرف")
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
