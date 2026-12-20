#!/usr/bin/env python3
"""فحص إضافي (مش رقم نجاح): برامج عشوائية بتضغط على نسخ القوائم والقواميس، وهو أخطر جزء بالمترجم.

أسماء كتير بتتشارك نفس القيمة (إسناد، وسطاء دوال بتقرا أو بتغيّر أو بترجّع، تخزين جوّا قائمة أو قاموس،
حلقة على قائمة بتتغيّر، تغيير جوّا تعبير) وبعدين بتنطبع كلها. بتنحسب كل البرامج، واللي المحرك بيوقف فيها بخطأ
بتتقارن متل غيرها (stdout ورمز الخروج).

وأكتر من نص الجمل بتضغط على «الاستعارة» (إسناد متغير لمتغير بلا علامة): أسماء «قارئة» بتمسك قيم التانيين
وبتنقرا، جوّا حلقات فيها «توقف» و«تابع» وشروط، والمصدر بيتغيّر قبل القراءة أو بعدها أو بنفس السطر.
وبينعدّ كم إسناد طلع بلا علامة وكم بعلامة.

  python فحص_نسخ_عشوائي.py [العدد=300] [البذرة=11]
"""
import os
import random
import re
import sys
import tempfile

import مشترك as m

NAMES = ["أ", "ب", "ج", "د"]
# بتمسك قيم غيرها وبتنقرا، ونادرًا بتتغيّر (حتى يكون في استعارات آمنة وأخرى مرفوضة)
READERS = ["ر1", "ر2", "ر3"]
BORROWED = re.compile(r"^\s+(?:g\d+|v\d+_\d+) = (?:g\d+|v\d+_\d+)$", re.M)
MARKED = re.compile(r"^\s+(?:g\d+|v\d+_\d+) = _s\((?:g\d+|v\d+_\d+)\)$", re.M)

FUNCTIONS = """\
عرّف طوله ق
    أرجع عدد ق
عرّف يغيّر ق
    أضف 7 إلى ق
    قل "جوّا" و ق
عرّف يرجّع ق
    أرجع ق
عرّف يلفّ ق
    أرجع قائمة ق و 1
عرّف يمرّر ق
    يغيّر ق
    أرجع طوله ق
عرّف يمسك ق
    ليكن مسكة = ق
    أضف 8 إلى مسكة
    قل مسكة و ق
    أرجع مسكة
عرّف أول_ثم_غيّر ق
    إذا (عدد ق) أكبر من 0
        ليكن عنصرها = عنصر 1 من ق
        إذا (نوع_القيمة عنصرها) == "قائمة"
            أضف 6 إلى عنصرها
            قل عنصرها
    أرجع ق
عرّف مثنى ق مع غ
    أضف (طوله غ) إلى ق
    أضف 5 إلى غ
    قل ق و غ
    أرجع غ
عرّف بافتراضي ق مع غ = ق
    أضف 4 إلى غ
    قل ق و غ
    أرجع غ
عرّف يعدّي ق
    أرجع يرجّع ق
عرّف يقرا ق
    ليكن مسكة = ق
    أرجع عدد مسكة
عرّف يلحق ق
    ليكن قبلها = قائمة فارغة
    لكل ك من 1 إلى 3
        قبلها = ق
        إذا (عدد ق) أصغر من 12
            أضف ك إلى ق
        إذا ك == 2
            قل قبلها
    ليكن بعدها = ق
    إذا (عدد ق) أصغر من 12
        أضف 9 إلى ق
    أرجع قائمة بعدها و ق
"""


class Program:
    def __init__(self, rnd):
        self.rnd = rnd
        self.counter = 0

    def name(self):
        return self.rnd.choice(NAMES)

    def value(self):
        a = self.name()
        return self.rnd.choice([
            str(self.rnd.randrange(10)), a, a, a,
            "(عنصر 1 من %s)" % a, "(قائمة %s و %s)" % (a, self.name()), "(معكوسة %s)" % a,
            "(يرجّع %s)" % a, "(يلفّ %s)" % a, "(%s + %s)" % (a, self.name()), "(%s * 2)" % a,
            "(يعدّي %s)" % a, "(أول %s)" % a, "(آخر %s)" % a, "(قيمة \"م\" من ق)", "(قيم ق)",
        ])

    def alias_statement(self, depth):
        r = self.rnd
        a, b, x, y = self.name(), self.name(), r.choice(READERS), r.choice(READERS)
        small = "(عدد %s) أصغر من 25" % a
        some = "(عدد %s) أكبر من 0" % a
        simple = [
            ["%s = %s" % (x, a)],
            ["%s = %s" % (x, a)],
            ["%s = %s" % (x, y)],
            ["%s = %s" % (a, x)],
            ["قل %s" % x],
            ["قل %s" % x],
            ["قل (عدد %s) و %s" % (x, y)],
            ["إذا %s" % small, "    أضف %d إلى %s" % (r.randrange(10), a)],
            ["إذا %s" % small, "    أضف %d إلى %s" % (r.randrange(10), a)],
            ["إذا %s" % small, "    أضف %s إلى %s" % (x, a)],
            ["إذا %s" % some, "    قل %s و (احذف (عدد %s) من %s) و %s" % (x, a, a, x)],
            ["إذا %s" % some, "    إذا (احذف 1 من %s) == 0 أو (عدد %s) أكبر من 1" % (a, x), "        قل %s" % x],
            ["قل (يقرا %s) و (يقرا %s)" % (a, x)],
            ["قل (يلحق %s)" % a],
            ["%s = يرجّع %s" % (x, a)],
        ]
        if r.random() < 0.02:
            return ["إذا (عدد %s) أصغر من 20" % x, "    أضف 1 إلى %s" % x]
        if depth >= 3 or r.random() < 0.55:
            return r.choice(simple)

        def inner(low=1, high=4):
            lines = []
            for _ in range(r.randrange(low, high)):
                lines += self.statement(depth + 1) if r.random() < 0.2 else self.alias_statement(depth + 1)
            return lines

        def indent(lines):
            return ["    " + line for line in lines]

        self.counter += 1
        k = "ك%d" % self.counter
        kind = r.randrange(6)
        if kind <= 2:
            body = []
            for _ in range(r.randrange(2, 6)):
                if r.random() < 0.2:
                    body += ["إذا %s == %d" % (k, r.randrange(1, 4)), "    %s" % r.choice(["تابع", "توقف"])]
                body += inner(1, 2)
            if kind == 2:
                # العدّاد بيزيد أول الجسم، فـ«تابع» ما بتعلّق الحلقة
                return ["ليكن %s = 0" % k, "طالما %s أصغر من %d" % (k, r.randrange(2, 4)),
                        "    %s = %s + 1" % (k, k)] + indent(body)
            return ["لكل %s من 1 إلى %d" % (k, r.randrange(2, 5))] + indent(body)
        if kind == 3:
            return ["كرر %d مرات" % r.randrange(2, 4), "    ليكن %s = %s" % (x, a)] + indent(inner()) + ["    قل %s" % x]
        if kind == 4:
            return ["إذا (عدد %s) %% 2 == 0" % a] + indent(inner()) + ["وإلا"] + indent(inner())
        return (["إذا صح", "    ليكن %s = %s" % (x, a), "    إذا %s" % small, "        أضف 4 إلى %s" % a]
                + indent(inner()) + ["    إذا (عدد %s) %% 3 == 0" % b, "        قل %s" % x])

    def statement(self, depth):
        r = self.rnd
        a, b = self.name(), self.name()
        guard = "إذا (عدد %s) أكبر من 0 و (عدد %s) أصغر من 40" % (a, a)
        simple = [
            ["%s = %s" % (a, self.value())],
            ["%s = %s" % (a, self.value())],
            ["إذا (عدد %s) أصغر من 12" % a, "    أضف %s إلى %s" % (self.value(), a)],
            [guard, "    ضع %s في %s عند 1" % (self.value(), a)],
            [guard, "    ضع %s في %s عند (عدد %s)" % (self.value(), a, a)],
            [guard, "    أضف (احذف 1 من %s) إلى %s" % (a, b)],
            [guard, "    قل %s و (احذف (عدد %s) من %s) و %s" % (a, a, a, a)],
            [guard, "    %s = قائمة %s و (احذف 1 من %s) و %s" % (b, a, a, a)],
            ["ضع %s في ق عند \"م\"" % self.value()],
            ["%s = قيمة \"م\" من ق" % a],
            ["قل (طوله %s)" % a],
            ["يغيّر %s" % a],
            ["%s = يرجّع %s" % (a, b)],
            ["%s = يلفّ %s" % (a, b)],
            ["قل (يمرّر %s)" % a],
            ["%s = يمسك %s" % (a, b)],
            ["%s = أول_ثم_غيّر %s" % (a, b)],
            ["%s = مثنى %s مع %s" % (self.name(), a, b)],
            ["%s = بافتراضي %s" % (a, b)],
            ["%s = بافتراضي %s مع %s" % (self.name(), a, b)],
            ["اعكس %s" % a],
            ["قل %s و %s و ق" % (a, b)],
        ]
        if depth < 2:
            kind = r.randrange(10)
            inner = ["    " + line for s in range(r.randrange(1, 4)) for line in self.statement(depth + 1)]
            if kind == 0:
                x = "ع%d%d" % (depth, r.randrange(100))
                return ["لكل %s في %s" % (x, a), "    إذا (عدد %s) أصغر من 10" % a, "        أضف 3 إلى %s" % a,
                        "    قل %s" % x] + inner
            if kind == 1:
                x = "ص%d%d" % (depth, r.randrange(100))
                return ["لكل %s في %s" % (x, a), "    إذا (نوع_القيمة %s) == \"قائمة\"" % x,
                        "        إذا (عدد %s) أصغر من 8" % x, "            أضف 2 إلى %s" % x,
                        "            قل %s و %s" % (x, a)] + inner
            if kind == 2:
                return ["إذا صح", "    ليكن %s = %s" % (a, b), "    إذا (عدد %s) أصغر من 12" % a,
                        "        أضف 9 إلى %s" % a] + inner + ["    قل %s و %s" % (a, b)]
        return r.choice(simple)

    def build(self):
        body = ["ليكن %s = قائمة (قائمة %d) و %d" % (n, i, i) for i, n in enumerate(NAMES)]
        body.append("ليكن ق = قاموس \"م\" هو (قائمة 0)")
        body += ["ليكن %s = %s" % (x, self.name()) for x in READERS]
        first = len(body)
        for _ in range(self.rnd.randrange(8, 22)):
            body += self.statement(0) if self.rnd.random() < 0.4 else self.alias_statement(0)
            if self.rnd.random() < 0.25:
                body.append("قل أ و ب و ج و د و ق")
        body.append("قل أ و ب و ج و د و ق و ر1 و ر2 و ر3")
        if self.rnd.random() < 0.5:
            return FUNCTIONS + "عرّف رئيسية\n" + "\n".join("    " + line for line in body) + "\nرئيسية\n"
        # متغير رئيسي بتقراه دالة ما بيستعير
        if self.rnd.random() < 0.3:
            x = self.rnd.choice(READERS + NAMES)
            for _ in range(3):
                spots = [i for i in range(first, len(body))
                         if body[i][:1] != " " and not body[i].startswith(("وإلا", "طالما"))]
                body.insert(self.rnd.choice(spots), "هاتها")
            return FUNCTIONS + "عرّف هاتها\n    قل %s\n" % x + "\n".join(body) + "\nهاتها\n"
        return FUNCTIONS + "\n".join(body) + "\n"


def main(argv):
    count = int(argv[1]) if len(argv) > 1 else 300
    seed = int(argv[2]) if len(argv) > 2 else 11
    rnd = random.Random(seed)
    bad, codes = [], {0: 0}
    borrowed = marked = 0
    with tempfile.TemporaryDirectory() as tmp:
        compiled = m.bootstrap(tmp)[0][1]
        path = os.path.join(tmp, "برنامج.nahj")
        done = 0
        while done < count:
            source = Program(rnd).build()
            m.write_bytes(path, source.encode("utf-8"))
            try:
                want = m.run_nahj_file(path, timeout=10)
            except Exception:
                continue
            if len(want[1]) > 200000:
                continue
            done += 1
            codes[want[0]] = codes.get(want[0], 0) + 1
            rc, code = m.compile_with(compiled, path)
            if rc == 0:
                text = code.decode("utf-8").split("compiled program")[-1]
                borrowed += len(BORROWED.findall(text))
                marked += len(MARKED.findall(text))
            got = m.run_code(code, timeout=60) if rc == 0 else (None, b"compile failed")
            if got != want:
                bad.append((source, want, got))
    print("نسخ عشوائي (بذرة %d): %d/%d مطابقة، رموز خروج المحرك %s" % (seed, count - len(bad), count, codes))
    print("  إسناد متغير لمتغير: %d بلا علامة (استعارة)، %d بعلامة" % (borrowed, marked))
    for source, want, got in bad[:2]:
        print(source)
        print("المطلوب", want[0], want[1][-600:].decode("utf-8", "replace"))
        print("الطالع", got[0], got[1][-600:].decode("utf-8", "replace"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
