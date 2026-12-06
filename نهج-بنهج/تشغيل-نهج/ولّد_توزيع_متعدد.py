#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""يولّد «توزيع_متعدد.nahj»: الدوال اللي عدد وسائطها بيتغيّر (lst_N، dct_2N، say_N، cat_N، die_N) لحد 16 وسيط."""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
N = 16
out = ["-- ملف مولّد بـ«ولّد_توزيع_متعدد.py». لا تعدّله بإيدك.",
       "-- الدوال اللي عدد وسائطها بيتغيّر: lst_N dct_2N say_N cat_N die_N، لحد %d وسيط." % N, ""]
for n in range(0, N + 1):
    ps = ["م%d" % i for i in range(1, n + 1)]
    out.append("عرّف دخل_lst_%d%s" % (n, (" " + " مع ".join(ps)) if n else ""))
    if n == 0:
        out.append("    أرجع قائمة_جديدة")
    else:
        prev = "دخل_lst_%d%s" % (n - 1, (" " + " مع ".join(ps[:-1])) if n > 1 else "")
        out.append("    أرجع قائمة_أضف (%s) مع م%d" % (prev, n))
    out.append("")
for n in range(0, N + 1, 2):
    k = n // 2
    ps = []
    for i in range(1, k + 1):
        ps += ["ك%d" % i, "ق%d" % i]
    out.append("عرّف دخل_dct_%d%s" % (n, (" " + " مع ".join(ps)) if n else ""))
    if n == 0:
        out.append("    أرجع قاموس_جديد")
    else:
        prev = "دخل_dct_%d%s" % (n - 2, (" " + " مع ".join(ps[:-2])) if n > 2 else "")
        out.append("    أرجع قاموس_ضع (%s) مع ك%d مع ق%d" % (prev, k, k))
    out.append("")
for n in range(0, N + 1):
    ps = ["م%d" % i for i in range(1, n + 1)]
    sig = (" " + " مع ".join(ps)) if n else ""
    items = ("قائمة " + " و ".join(ps)) if n else "قائمة فارغة"
    out += ["عرّف دخل_say_%d%s" % (n, sig), "    أرجع طباعة_سطر (%s)" % items, "",
            "عرّف دخل_cat_%d%s" % (n, sig), "    أرجع طباعة_لصق (%s)" % items, "",
            "عرّف دخل_die_%d%s" % (n, sig), "    أرجع توزيع_موت", ""]
with open(os.path.join(HERE, "توزيع_متعدد.nahj"), "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(out))
print("توزيع_متعدد.nahj")
