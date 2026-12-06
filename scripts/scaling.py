"""Scaling test for runtime speed: every program below must grow (close to) linearly with n.

Each case runs at n and at 4n (best of REPEAT, process start-up subtracted). Linear work gives a ratio near 4,
quadratic near 16; a case fails above LIMIT. Run:
  python scripts/scaling.py [--exe PATH] [--engine vm|tree|both] [--only a,b] [--n N]
"""

import argparse
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "lang0" / "target")
EXE = TARGET / "release" / ("lang0.exe" if os.name == "nt" else "lang0")
LIMIT = 8.0
REPEAT = 3
# a multiple of the text index stride, so both sizes walk the same share of a block for the last position
N = 25600

# name -> program; {n} is the size. Every program prints one short line.
CASES = {
    # text: position, length, ends
    "text_item_arabic": 'ليكن س = "ابجد" * ({n} // 4)\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا عنصر ك من س يساوي "ا"\n        م = م + 1\nقل م\n',
    "text_item_ascii": 'ليكن س = "abcd" * ({n} // 4)\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا عنصر ك من س يساوي "a"\n        م = م + 1\nقل م\n',
    "text_item_marks": 'ليكن س = "بَبِ" * ({n} // 2)\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا عنصر ك من س يساوي "بَ"\n        م = م + 1\nقل م\n',
    "text_len_loop": 'ليكن س = "ابجد" * ({n} // 4)\nليكن م = 0\nلكل ك من 1 إلى {n}\n    م = م + طول س\nقل م\n',
    "text_while_len": 'ليكن س = "ابجد" * ({n} // 4)\nليكن ك = 1\nطالما ك لا يزيد عن طول س\n    ليكن ح = عنصر ك من س\n    ك = ك + 1\nقل ك\n',
    "text_reverse_loop": 'ليكن س = "ابجد" * ({n} // 4)\nليكن م = 0\nلكل ك من {n} نزولا إلى 1\n    إذا عنصر ك من س يساوي "ا"\n        م = م + 1\nقل م\n',
    "text_negative": 'ليكن س = "ابجد" * ({n} // 4)\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا عنصر (0 - ك) من س يساوي "ا"\n        م = م + 1\nقل م\n',
    "text_last": 'ليكن س = "ابجد" * ({n} // 4)\nلكل ك من 1 إلى {n}\n    ليكن ح = آخر س\nقل طول س\n',
    "text_build_len": 'ليكن س = ""\nليكن م = 0\nلكل ك من 1 إلى {n}\n    س = س + "ب"\n    م = م + طول س\nقل م\n',
    "text_build_read": 'ليكن س = ""\nلكل ك من 1 إلى {n}\n    س = س + "ب"\n    ليكن ح = عنصر ك من س\nقل طول س\n',
    "text_in_list": 'ليكن ق = قائمة "ابجد" * ({n} // 4)\nلكل ك من 1 إلى {n}\n    ليكن ح = عنصر ك من (عنصر 1 من ق)\nقل {n}\n',
    "text_param": 'عرّف حرف س مع ك\n    أرجع عنصر ك من س\nليكن س = "ابجد" * ({n} // 4)\nلكل ك من 1 إلى {n}\n    ليكن ح = حرف س مع ك\nقل {n}\n',
    # list: removal, reading, writing
    "list_remove_front": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\nليكن م = 0\nطالما طول ق أكبر من 0\n    م = م + احذف 1 من ق\nقل م\n',
    "list_queue": 'ليكن ق = قائمة 1 و 2 و 3\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\n    أضف ك إلى ق\n    ليكن ح = احذف 1 من ق\nقل طول ق\n',
    "list_remove_back": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\nطالما طول ق أكبر من 0\n    ليكن ح = احذف (طول ق) من ق\nقل طول ق\n',
    "list_read_write": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\nلكل ك من 1 إلى {n}\n    ضع ((عنصر ك من ق) + 1) في ق عند ك\nقل مجموع ق\n',
    "list_param_read": 'عرّف خذ ق مع ك\n    أرجع عنصر ك من ق\nليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\nليكن م = 0\nلكل ك من 1 إلى {n}\n    م = م + خذ ق مع ك\nقل م\n',
    # dict
    "dict_remove_front": 'ليكن د = قاموس فارغ\nلكل ك من 1 إلى {n}\n    ضع ك في د عند ك\nلكل ك من 1 إلى {n}\n    ليكن ح = احذف ك من د\nقل طول د\n',
    "dict_remove_back": 'ليكن د = قاموس فارغ\nلكل ك من 1 إلى {n}\n    ضع ك في د عند ك\nلكل ك من {n} نزولا إلى 1\n    ليكن ح = احذف ك من د\nقل طول د\n',
    "dict_churn": 'ليكن د = قاموس فارغ\nلكل ك من 1 إلى {n}\n    ضع ك في د عند ك\n    إذا ك أكبر من 1000\n        ليكن ح = احذف (ك - 1000) من د\nقل طول د\n',
    "dict_count": 'ليكن د = قاموس فارغ\nلكل ك من 1 إلى {n}\n    ضع 1 في د عند ك\nلكل ك من 1 إلى {n}\n    ضع ((قيمة ك من د) + 1) في د عند ك\nقل طول د\n',
    # join and building
    "join": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف "ب" إلى ق\nقل طول (اجمع ق مع "، ")\n',
    "text_concat": 'ليكن س = ""\nلكل ك من 1 إلى {n}\n    س = س + "ab"\nقل طول س\n',
    # struct field and in-out function (the container sits inside something else)
    "field_queue": 'نوع طابور له عناصر\n    عدّل ادفع مع س\n        أضف س إلى عناصر الطابور\n    عدّل اسحب\n        أرجع احذف 1 من عناصر الطابور\nليكن ط = طابور له عناصر قائمة فارغة\nلكل ك من 1 إلى {n}\n    ادفع ط مع ك\nلكل ك من 1 إلى {n}\n    ليكن ح = اسحب ط\nقل طول (عناصر ط)\n',
    "inout_append": 'عدّل زيد ق مع س\n    أضف س إلى ق\nليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    زيد ق مع ك\nقل طول ق\n',
    # A3: the value is copied although nobody will look at the old one again
    'append_plus': 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    ق = ق + (قائمة ك)\nقل طول ق\n',
    'append_returned': 'عرّف زد ق مع س\n    أضف س إلى ق\n    أرجع ق\nليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    ق = زد ق مع ك\nقل طول ق\n',
    'append_returned_local': 'عرّف زد ق مع س\n    أضف س إلى ق\n    أرجع ق\nعرّف ابن ن\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى ن\n        ق = زد ق مع ك\n    أرجع طول ق\nقل ابن {n}\n',
    'append_via_alias': 'عرّف ابن ن\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى ن\n        ليكن ب = ق\n        أضف ك إلى ب\n        ق = ب\n    أرجع طول ق\nقل ابن {n}\n',
    'text_returned': 'عرّف لصق ن مع س\n    ن = ن + س\n    أرجع ن\nليكن ن = ""\nلكل ك من 1 إلى {n}\n    ن = لصق ن مع "ب"\nقل طول ن\n',
    'dict_returned': 'عرّف سجل د مع ك\n    ضع ك في د عند ك\n    أرجع د\nليكن د = قاموس فارغ\nلكل ك من 1 إلى {n}\n    د = سجل د مع ك\nقل طول د\n',
    # the hidden membership index of a list (A2): a search walked the whole list every time
    'member_repeat': 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ك إلى ق\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا (ك * 2) ضمن ق\n        م = م + 1\nقل م\n',
    'member_growing': 'ليكن ق = قائمة فارغة\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا ك ضمن ق\n        م = م + 1\n    وإلا\n        أضف ك إلى ق\nقل طول ق\n',
    'member_texts': 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى {n}\n    أضف ("س" + (نص ك)) إلى ق\nليكن م = 0\nلكل ك من 1 إلى {n}\n    إذا ("س" + (نص (ك * 2))) ضمن ق\n        م = م + 1\nقل م\n',
    # a slot of a block that was left still held the list: every later append copied it
    'held_by_block': 'عرّف ف ن\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى ن\n        أضف ك إلى ق\n    لكل ك من 1 إلى ن\n        إذا ك > 0\n            ليكن م = ق\n            ليكن ط = طول م\n        أضف ك إلى ق\n    أرجع طول ق\nقل ف {n}\n',
    'held_by_round': 'عرّف ف ن\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى ن\n        أضف ك إلى ق\n    لكل ك من 1 إلى ن\n        أضف ك إلى ق\n        ليكن م = ق\n    أرجع طول ق\nقل ف {n}\n',
    'held_by_iterator': 'عرّف ف ن\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى ن\n        أضف ك إلى ق\n    لكل ك من 1 إلى ن\n        أضف ك إلى ق\n        لكل س في ق\n            توقف\n    أرجع طول ق\nقل ف {n}\n',
}


def run(exe, args, path):
    best = None
    out = None
    for _ in range(REPEAT):
        t0 = time.perf_counter()
        p = subprocess.run([str(exe), *args, str(path)], capture_output=True, timeout=300)
        t = time.perf_counter() - t0
        if p.returncode != 0:
            raise RuntimeError((p.stdout + p.stderr).decode("utf-8", "replace")[:600])
        out = p.stdout.decode("utf-8", "replace").strip()
        best = t if best is None else min(best, t)
        if t > 5:
            break
    return best, out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=str(EXE))
    ap.add_argument("--engine", default="vm", choices=["vm", "tree", "both"])
    ap.add_argument("--only", default="")
    ap.add_argument("--n", type=int, default=N)
    a = ap.parse_args()
    engines = {"vm": [[]], "tree": [["--مفسر"]], "both": [[], ["--مفسر"]]}[a.engine]
    only = [x for x in a.only.split(",") if x]
    failed = []
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "case.nahj"
        path.write_text('قل "x"\n', encoding="utf-8")
        for args in engines:
            engine = "tree" if args else "vm"
            base, _ = run(a.exe, args, path)
            print(f"[{engine}] startup {base * 1000:.0f} ms, n={a.n}")
            for name, src in CASES.items():
                if only and name not in only:
                    continue
                times = []
                try:
                    for n in (a.n, 4 * a.n):
                        path.write_text(src.replace("{n}", str(n)), encoding="utf-8")
                        t, out = run(a.exe, args, path)
                        times.append(max(t - base, 0.001))
                except (RuntimeError, subprocess.TimeoutExpired) as e:
                    print(f"{name:<20} ERROR {e}")
                    failed.append(f"{engine}:{name}")
                    continue
                # under 30 ms the ratio is noise (process start-up alone varies that much); a quadratic case takes seconds at 4n
                ratio = times[1] / max(times[0], 0.030)
                bad = ratio > LIMIT
                if bad:
                    failed.append(f"{engine}:{name}")
                print(f"{name:<20}{times[0] * 1000:>10.1f}{times[1] * 1000:>10.1f} ms   x{ratio:5.1f}  {'FAIL' if bad else 'ok'}   {out[:30]}")
    if failed:
        print("superlinear or broken:", ", ".join(failed))
        sys.exit(1)
    print("all linear.")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
