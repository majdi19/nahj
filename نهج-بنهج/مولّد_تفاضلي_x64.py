"""Small, deterministic Nahj programs for the x64 conformance check."""

from dataclasses import dataclass
import json


@dataclass(frozen=True)
class Program:
    source: str
    runtime_error: str | None = None


def program(*lines, runtime_error=None):
    return Program("\n".join(lines) + "\n", runtime_error)


def integer_expr(rng, depth):
    if depth == 0 or rng.randrange(3) == 0:
        return str(rng.randint(-150, 150))
    left = integer_expr(rng, depth - 1)
    right = integer_expr(rng, depth - 1)
    return f"({left} {rng.choice(('+', '-', '*'))} {right})"


def arithmetic(rng, variant):
    mode = variant % 5
    a, b = rng.randint(-500, 500), rng.randint(1, 20)
    if mode == 0:
        return program(f"ليكن عددان = {integer_expr(rng, 3)}", f"اطبع (عددان - {b}) و ({a} * عددان)")
    if mode == 1:
        big = rng.choice((2**63 - 1, 2**63 + 1, 2**80)) + a
        return program(f"ليكن كبير = {big}", f"اطبع (كبير + {b}) و (كبير * {b}) و (0 - كبير)")
    if mode == 2:
        divisor = rng.choice((-b, b))
        return program(f"ليكن مقام = {divisor}", f"اطبع ({a} // مقام) و ({a} % مقام)")
    if mode == 3:
        fraction = f"{a}.{rng.randint(1, 99)}"
        return program(f"اطبع ({fraction} + {b}) و ({a} / {b}) و ({fraction} / {b})")
    op = rng.choice(("/", "//", "%"))
    return program(f"اطبع {b}", f"اطبع ({a} {op} 0)", runtime_error="X003")


def literal(value):
    return json.dumps(value, ensure_ascii=False)


def strings(rng, variant):
    parts = rng.choices(("نهج", "بَ", "أ", "é", "e\u0301", "🙂", " ", "\n", '"', "\\"), k=rng.randrange(7))
    word = literal("".join(parts))
    mode = variant % 4
    if mode == 0:
        return program(f"ليكن عبارة = {word}", "اطبع عدد عبارة و حروف عبارة")
    if mode == 1:
        cut = rng.randrange(len(parts) + 1)
        prefix = literal("".join(parts[:cut]))
        suffix = literal("".join(parts[cut:]) if rng.randrange(2) else "خ")
        return program(f"اطبع (يبدأ {word} مع {prefix}) و (ينتهي {word} مع {suffix})")
    if mode == 2:
        separator = literal(rng.choice(("أ", " ", "\n")))
        return program(f"اطبع (قسّم {word} عند {separator})", f"اطبع (({word} + \"نهج\") * {rng.randrange(4)})")
    if parts:
        return program(f"ليكن عبارة = {word}", "اطبع (أول عبارة) و (عنصر (عدد عبارة) من عبارة)")
    return program('اطبع عنصر 1 من ""', runtime_error="X005")


def list_literal(items):
    return "قائمة " + " و ".join(map(str, items)) if items else "قائمة فارغة"


def lists(rng, variant):
    items = [rng.randint(-20, 20) for _ in range(rng.randint(1, 5))]
    a = rng.randint(1, 30)
    start = f"ليكن مجموعة = {list_literal(items)}"
    mode = variant % 4
    if mode == 0:
        return program(start, f"أضف {a} إلى مجموعة", f"ضع {a + 1} في مجموعة عند (عدد مجموعة)",
                       "اطبع (عنصر (عدد مجموعة) من مجموعة) و (مجموع مجموعة) و عدد مجموعة")
    if mode == 1:
        return program(start, "ليكن نسخة = قائمة مجموعة و (قائمة فارغة)", f"أضف {a} إلى مجموعة",
                       "اطبع نسخة و مجموعة")
    if mode == 2:
        return program(start, "ليكن نسخة = مجموعة", "رتّب مجموعة", "احذف 1 من نسخة",
                       "اطبع مجموعة و نسخة")
    index = rng.choice((0, len(items) + 1, -len(items) - 1))
    return program(start, "اطبع عدد مجموعة", f"اطبع عنصر ({index}) من مجموعة", runtime_error="X005")


def dictionaries(rng, variant):
    first, second = rng.sample(("أ", "باب", "لون", "مَاء", "نهج"), 2)
    a, b, c = (rng.randint(1, 60) for _ in range(3))
    mode = variant % 4
    if mode == 0:
        return program(f'ليكن سجل = قاموس "{first}" هو {a} و "{second}" هو {b}',
                       f'اطبع (قيمة "{first}" من سجل) و مفاتيح سجل و قيم سجل')
    start = "ليكن سجل = قاموس فارغ"
    insert = f'ضع {a} في سجل عند "{first}"'
    if mode == 1:
        return program(start, insert, f"ضع {b} في سجل عند {c}", f'ضع {c} في سجل عند "{first}"',
                       f'اطبع سجل و ("{second}" ضمن سجل)')
    if mode == 2:
        return program(start, insert, "ليكن نسخة = سجل", f'ضع {b} في سجل عند "{second}"', "اطبع نسخة و سجل")
    return program(start, insert, "اطبع عدد سجل", f'اطبع قيمة "{second}" من سجل', runtime_error="X006")


def functions(rng, variant):
    a, b, c = (rng.randint(1, 30) for _ in range(3))
    mode = variant % 3
    if mode == 0:
        return program(f"عرّف امزج س مع ك = {a}", "    إذا س > ك فأرجع س - ك", "    أرجع ك + س",
                       f"اطبع (امزج {b}) و (امزج {c} مع {b})")
    if mode == 1:
        return program("عرّف غلاف س", f"    ليكن محلي = {a}", "    عرّف داخلية ك",
                       "        أرجع س + ك + محلي", f"    محلي += {b}", f"    أرجع داخلية {c}",
                       f"اطبع غلاف {b}")
    return program("عدّل زيادة س مع قدر", "    س += قدر", "    أرجع س", f"ليكن رصيد = {a}",
                   f"اطبع (زيادة رصيد مع {b}) و رصيد")


def loops(rng, variant):
    mode = variant % 4
    a, b = rng.randrange(7), rng.randrange(7)
    if mode == 0:
        return program("ليكن حصيلة = 0", f"لكل رقم من {a} إلى {b}", "    حصيلة += رقم", "اطبع حصيلة")
    if mode == 1:
        items = [rng.randint(1, 20) for _ in range(1 + a)]
        return program(f"ليكن مخزون = {list_literal(items)}", f"طالما (عدد مخزون) > {b}",
                       "    احذف 1 من مخزون", "اطبع مخزون")
    if mode == 2:
        return program("ليكن حصيلة = 0", f"كرر {a} مرات", f"    حصيلة += {b}", "اطبع حصيلة")
    return program("ليكن حصيلة = 0", f"لكل رقم في (قائمة {a} و {b})", "    حصيلة += رقم", "اطبع حصيلة")


def conditions(rng, variant):
    a, b = rng.randint(0, 9), rng.randint(0, 9)
    if variant % 2 == 0:
        return program(f"ليكن قراءة = {a}", f"إذا (قراءة > {b}) و (قراءة != 9)", '    اطبع "أكبر"',
                       f"وإلا إذا قراءة == {b}", '    اطبع "يساوي"', "وإلا", '    اطبع "غير ذلك"')
    return program(f"حسب {a}", f"    حالة {b}", '        اطبع "أولى"', f"    حالة {(b + 1) % 10}",
                   '        اطبع "ثانية"', "    وإلا", '        اطبع "أخرى"')


def objects(rng, variant):
    a, b = rng.randint(1, 50), rng.randint(1, 20)
    name = rng.choice(("صغير", "وسط", "كبير"))
    declare = "نوع صندوق له رصيد و اسم"
    measure = ("    عرّف حاصل", f"        أرجع رصيد الصندوق * {b}")
    create = f'ليكن علبة = صندوق له رصيد {a} و اسم "{name}"'
    if variant % 2 == 0:
        return program(declare, *measure, create, "اطبع اسم علبة و حاصل علبة")
    return program(declare, *measure, "    عدّل زيادة مع قدر", "        رصيد الصندوق = رصيد الصندوق + قدر",
                   create, f"زيادة علبة مع {b}", "اطبع (حاصل علبة) و رصيد علبة")


def results(rng, variant):
    a, b = rng.randint(1, 40), rng.randint(1, 40)
    mode = variant % 3
    message = literal(rng.choice(("جرّب ثانية", "ناقص", "تعذّر الحساب")))
    if mode == 0:
        return program("عرّف افحص وارد", "    ليكن جواب = حاول وارد", f"    أرجع نجاح (جواب + {b})",
                       f"اطبع (افحص (نجاح {a})) و (افحص (فشل {message}))")
    if mode == 1:
        return program(f"ليكن وارد = فشل {message}", f"اطبع (وارد عند الفشل {a}) و (حاول (نجاح {b}))")
    return program(f"اطبع {a}", f"اطبع حاول (فشل {message})", runtime_error="X012")


GENERATORS = {
    "حسابات": arithmetic,
    "نصوص": strings,
    "قوائم": lists,
    "قواميس": dictionaries,
    "دوال": functions,
    "حلقات": loops,
    "شروط": conditions,
    "كائنات": objects,
    "نتيجة": results,
}


class قوالب:
    """The original corpus, with the same round-robin order and seeded variants."""

    kinds = tuple(GENERATORS)

    @classmethod
    def generate(cls, rng, offset):
        variant, index = divmod(offset, len(cls.kinds))
        return GENERATORS[cls.kinds[index]](rng, variant)
