"""فحص تفاضلي عشوائي لقيم الدوال و«طبّق» و«التي» و«يعطي»: المحرك مقابل x64 (stdout ورمز الخروج).
python -I فحص_عشوائي_قيم_دوال_x64.py lang0.exe نهج_x64.exe مجلد_عمل [العدد] [أول_بذرة]"""
import os
import random
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")

HEAD = """عرّف زوجي س
    أرجع س % 2 == 0
عرّف مربع س
    أرجع س * س
عرّف هوية س
    أرجع س
عرّف زيد س مع ك = 3
    أرجع س + ك
عرّف كبير_من_صفر س
    أرجع س > 0
"""


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.lists = []
        self.ints = []
        self.funs = []
        self.preds = []
        self.n = 0

    def name(self, base):
        self.n += 1
        return "%s%d" % (base, self.n)

    def atom_int(self, extra=()):
        pool = list(self.ints) + list(extra)
        if pool and self.r.random() < 0.5:
            return self.r.choice(pool)
        return str(self.r.randint(0, 9))

    def expr_int(self, var, depth=0):
        a = self.r.choice([var, var, self.atom_int()])
        c = self.r.random()
        if c < 0.55 or depth > 1:
            return "%s %s %s" % (a, self.r.choice(["+", "-", "*"]), self.atom_int([var]))
        if c < 0.7 and self.lists:
            return "%s + (طول %s)" % (a, self.lst(depth + 1))
        if c < 0.8 and self.funs:
            return "%s + (%s %s)" % (a, self.r.choice(self.funs), var)
        return a

    def fun(self):
        c = self.r.random()
        if c < 0.3:
            v = self.name("و")
            return "(%s يعطي %s)" % (v, self.expr_int(v))
        if c < 0.55:
            return self.r.choice(["مربع", "هوية", "زيد", "(دالة مربع)"])
        if c < 0.9 and self.funs:
            return self.r.choice(self.funs)
        return "هوية"

    def cond(self):
        c = self.r.random()
        op = self.r.choice(["أكبر من", "أصغر من", "لا تقل عن", "لا تزيد عن", "تساوي", "لا تساوي", ">", "<=", "=="])
        if c < 0.5:
            return "%s %s" % (op, self.atom_int())
        if c < 0.6 and self.lists:
            return "ضمن %s" % self.r.choice(self.lists)
        if c < 0.7 and self.preds:
            return self.r.choice(self.preds)
        if c < 0.8:
            return self.r.choice(["زوجي", "ليس زوجي", "كبير_من_صفر"])
        if c < 0.9:
            return "ليس أكبر من %s" % self.atom_int()
        return "%s %s" % (op, self.atom_int())

    def lst(self, depth=0):
        c = self.r.random()
        if depth > 1 or c < 0.35:
            if self.lists and self.r.random() < 0.7:
                return self.r.choice(self.lists)
            return "(قائمة %s)" % " و ".join(str(self.r.randint(0, 20)) for _ in range(self.r.randint(1, 5)))
        if c < 0.65:
            parts = self.cond()
            while self.r.random() < 0.3:
                parts += " %s %s" % (self.r.choice(["و", "أو"]), self.cond())
            return "(%s التي %s)" % (self.lst(depth + 1), parts)
        return "(طبّق %s على %s)" % (self.fun(), self.lst(depth + 1))

    def stmt(self):
        c = self.r.randrange(14)
        if c == 0:
            n = self.name("ق")
            out = "ليكن %s = %s" % (n, self.lst())
            self.lists.append(n)
            return out
        if c == 1:
            n = self.name("ع")
            out = "ليكن %s = %d" % (n, self.r.randint(0, 9))
            self.ints.append(n)
            return out
        if c == 2:
            n = self.name("ف")
            v = self.name("و")
            if self.r.random() < 0.7:
                out = "ليكن %s = %s يعطي %s" % (n, v, self.expr_int(v))
            else:
                out = "ليكن %s = دالة %s" % (n, self.r.choice(["مربع", "هوية", "زيد"]))
            self.funs.append(n)
            return out
        if c == 3:
            n = self.name("ش")
            v = self.name("و")
            out = "ليكن %s = %s يعطي %s %s %s" % (n, v, v, self.r.choice([">", "<", "==", "!="]), self.atom_int())
            self.preds.append(n)
            return out
        if c == 4:
            return "اطبع %s" % self.lst()
        if c == 5 and self.funs:
            return "اطبع %s %s و %s" % (self.r.choice(self.funs), self.atom_int(), self.r.choice(self.funs))
        if c == 6 and self.lists:
            return "أضف %s إلى %s" % (self.atom_int(), self.r.choice(self.lists))
        if c == 7 and self.ints:
            n = self.r.choice(self.ints)
            return "%s = %s + %d" % (n, n, self.r.randint(1, 5))
        if c == 8 and self.lists:
            n = self.name("ق")
            v = self.name("و")
            src = self.r.choice(self.lists)
            out = "ليكن %s = %s يعطي %s\nليكن %s = %s 0\nأضف 99 إلى %s\nاطبع %s و %s و (%s 1)" % (
                v + "د", v, src, n, v + "د", n, n, src, v + "د")
            self.lists.append(n)
            return out
        if c == 9 and self.lists:
            n = self.name("ق")
            src = self.r.choice(self.lists)
            out = "ليكن %s = %s %s\nأضف 7 إلى %s\nاطبع %s و %s" % (n, "هوية", src, src, n, src)
            return out
        if c == 10:
            return "اطبع عدد %s التي %s" % (self.lst(1), self.cond())
        if c == 11:
            return "اطبع طبّق %s على %s" % (self.r.choice(["نص", "مطلق", "صحيح", "نوع_القيمة", "عشري"]), self.lst())
        if c == 12 and self.funs:
            n = self.name("د")
            out = "ليكن %s = قائمة %s و %s\nليكن %sأ = عنصر 2 من %s\nاطبع %s و (%sأ 4) و (طبّق %sأ على %s)" % (
                n, self.fun().strip("()") if False else self.r.choice(self.funs), self.r.choice(self.funs), n, n, n, n, n, self.lst(1))
            return out
        return "اطبع %s" % self.lst()

    def program(self):
        body = [self.stmt() for _ in range(self.r.randint(6, 16))]
        # نفس العبارات جوّا دالة أحيانًا (متغيرات محلية ولقطات)
        if self.r.random() < 0.35:
            saved = (self.lists, self.ints, self.funs, self.preds)
            self.lists, self.ints, self.funs, self.preds = [], [], [], []
            inner = [self.stmt() for _ in range(self.r.randint(4, 10))]
            self.lists, self.ints, self.funs, self.preds = saved
            lines = "\n".join(inner).split("\n")
            body.append("عرّف داخلية من بداية = 0\n" + "\n".join("    " + x for x in lines) + "\n    أرجع 0\nاطبع داخلية من 1")
        return HEAD + "\n".join(body) + "\n"


def main():
    engine, compiler, work = [os.path.abspath(a) for a in sys.argv[1:4]]
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 100
    first = int(sys.argv[5]) if len(sys.argv) > 5 else 1
    os.makedirs(work, exist_ok=True)
    same = errors = refused = bad = 0
    for seed in range(first, first + count):
        path = os.path.join(work, "r%d.nahj" % seed)
        exe = os.path.join(work, "r%d.exe" % seed)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(Gen(seed).program())
        if os.path.exists(exe):
            os.remove(exe)
        a = subprocess.run([engine, path], capture_output=True, timeout=60, stdin=subprocess.DEVNULL)
        c = subprocess.run([compiler, path, exe], capture_output=True, timeout=300, stdin=subprocess.DEVNULL)
        if c.returncode != 0:
            refused += 1
            print("REFUSED", seed, c.stdout.decode("utf-8", "replace").strip()[:200], "| engine", a.returncode)
            continue
        r = subprocess.run([exe], capture_output=True, timeout=60, stdin=subprocess.DEVNULL)
        if (r.stdout, r.returncode) == (a.stdout, a.returncode):
            same += 1
            errors += a.returncode != 0
            os.remove(exe)
            os.remove(path)
        else:
            bad += 1
            print("DIFF", seed, "engine", a.returncode, "x64", r.returncode, r.stderr.decode("utf-8", "replace").strip()[:150])
    print("same %d (of them errors %d), refused %d, different %d, of %d" % (same, errors, refused, bad, count))
    sys.exit(1 if bad else 0)


main()
