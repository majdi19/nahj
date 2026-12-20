"""Typed syntax trees for the Nahj conformance corpus."""

from dataclasses import dataclass, field, replace
import re

from مولّد_تفاضلي_x64 import literal


@dataclass(frozen=True)
class Type:
    name: str
    item: Type | None = None
    fields: tuple = ()


INT = Type("عدد")
DEC = Type("عشري")
TEXT = Type("نص")
BOOL = Type("منطقي")
INTS = Type("قائمة", INT)
TEXTS = Type("قائمة", TEXT)
# Dictionaries have text keys and integer values. Results carry an integer on success.
DICT = Type("قاموس", INT)
RESULT = Type("نتيجة", INT)
LISTS = {INT: INTS, TEXT: TEXTS}
VALUE_TYPES = {
    INT: "حسابات", DEC: "حسابات", TEXT: "نصوص", BOOL: "شروط",
    INTS: "قوائم", TEXTS: "قوائم", DICT: "قواميس", RESULT: "نتيجة",
}
DICT_ANCHOR = literal("أصل")


@dataclass(frozen=True)
class Expr:
    kind: Type
    syntax: str
    args: tuple = ()

    def render(self):
        return self.syntax.format(*(arg.render() for arg in self.args)) if self.args else self.syntax


@dataclass(frozen=True)
class Choices:
    kind: Type
    literals: tuple[str, ...]


def numbers(*values):
    return tuple(f"({value})" if value < 0 else str(value) for value in values)


NONZERO = Choices(INT, numbers(-5, -3, -2, -1, 1, 2, 3, 7))
NONZERO_DEC = Choices(DEC, numbers(-1.5, -0.5, 0.5, 1.5, 2.0, 3.5))
FACTOR = Choices(INT, numbers(-3, -1, 0, 1, 2, 3, 5))
COUNT = Choices(INT, numbers(0, 1, 2, 3, 4))
INDEX = Choices(INT, numbers(1))  # positions count from 1; nothing is counted from the end
WORDS = Choices(TEXT, tuple(map(literal, ("نون", "أ", "بَ", "é", "🙂", " نهج ", "أ\nب", "أ ب"))))
SEPARATOR = Choices(TEXT, tuple(map(literal, (" ", "\n", "أ", "🙂"))))
REPLACEMENT = Choices(TEXT, tuple(map(literal, ("", "ن", "أ"))))
SCALAR = Choices(TEXT, tuple(map(literal, ("أ", "ن", "é", "🙂", "z"))))
CODEPOINT = Choices(INT, numbers(65, 233, 1606, 128578))
ANCHOR = Choices(TEXT, (DICT_ANCHOR,))
OTHER_KEY = Choices(TEXT, tuple(map(literal, ("أول", "ثان", "لون"))))


@dataclass(frozen=True)
class Feature:
    category: str
    syntax: str
    operands: tuple[Type | Choices, ...]
    result: Type

    def apply(self, *args):
        return Expr(self.result, f"({self.syntax})", args)


# Lists generated here stay nonempty, and dictionaries keep their anchor key.
# Restricted operands give partial operations a valid argument by construction.
FEATURES = (
    *(Feature("حسابات", "{} " + op + " {}", (kind, kind), kind)
      for kind in (INT, DEC) for op in ("+", "-")),
    Feature("حسابات", "{} * {}", (INT, FACTOR), INT),
    Feature("حسابات", "{} * {}", (DEC, FACTOR), DEC),
    Feature("حسابات", "{} + {}", (DEC, INT), DEC),
    Feature("حسابات", "{} - {}", (INT, DEC), DEC),
    Feature("حسابات", "{} / {}", (INT, NONZERO), DEC),
    Feature("حسابات", "{} / {}", (DEC, NONZERO_DEC), DEC),
    Feature("حسابات", "{} // {}", (INT, NONZERO), INT),
    Feature("حسابات", "{} % {}", (INT, NONZERO), INT),
    Feature("حسابات", "مطلق {}", (INT,), INT),
    Feature("حسابات", "عشري {}", (INT,), DEC),
    *(Feature("شروط", "{} " + op + " {}", (kind, kind), BOOL)
      for kind in VALUE_TYPES for op in ("==", "!=")),
    *(Feature("شروط", "{} " + op + " {}", (kind, kind), BOOL)
      for kind in (INT, DEC, TEXT) for op in ("<", ">", "<=", ">=")),
    Feature("شروط", "{} و {}", (BOOL, BOOL), BOOL),
    Feature("شروط", "{} أو {}", (BOOL, BOOL), BOOL),
    Feature("شروط", "ليس {}", (BOOL,), BOOL),
    Feature("نصوص", "{} + {}", (TEXT, WORDS), TEXT),
    Feature("نصوص", "{} * {}", (WORDS, COUNT), TEXT),
    *(Feature("نصوص", "نص {}", (kind,), TEXT) for kind in (INT, DEC, BOOL)),
    Feature("نصوص", "طول {}", (TEXT,), INT),
    Feature("نصوص", "نظّف {}", (TEXT,), TEXT),
    Feature("نصوص", "استبدل {} من {} إلى {}", (TEXT, SEPARATOR, REPLACEMENT), TEXT),
    Feature("نصوص", "يبدأ {} مع {}", (TEXT, TEXT), BOOL),
    Feature("نصوص", "ينتهي {} مع {}", (TEXT, TEXT), BOOL),
    Feature("نصوص", "يحتوي {} على {}", (TEXT, TEXT), BOOL),
    Feature("نصوص", "عنصر {} من {}", (INDEX, WORDS), TEXT),
    Feature("نصوص", "أول {}", (WORDS,), TEXT),
    Feature("نصوص", "آخر {}", (WORDS,), TEXT),
    Feature("نصوص", "رقم_الحرف {}", (SCALAR,), INT),
    Feature("نصوص", "حرف_الرقم {}", (CODEPOINT,), TEXT),
    Feature("نصوص", "حروف {}", (WORDS,), TEXTS),
    Feature("نصوص", "أسطر {}", (WORDS,), TEXTS),
    Feature("نصوص", "قسّم {} عند {}", (TEXT, SEPARATOR), TEXTS),
    Feature("قوائم", "اجمع {} مع {}", (TEXTS, SEPARATOR), TEXT),
    *(Feature("قوائم", "قائمة " + " و ".join(("{}",) * size), (kind.item,) * size, kind)
      for kind in LISTS.values() for size in (1, 2, 3)),
    *(Feature("قوائم", syntax, operands, result)
      for kind in LISTS.values()
      for syntax, operands, result in (
          ("عدد {}", (kind,), INT),
          ("أول {}", (kind,), kind.item),
          ("آخر {}", (kind,), kind.item),
          ("عنصر {} من {}", (INDEX, kind), kind.item),
          ("مرتبة {}", (kind,), kind),
          ("معكوسة {}", (kind,), kind),
          ("{} ضمن {}", (kind.item, kind), BOOL),
          ("يحتوي {} على {}", (kind, kind.item), BOOL),
      )),
    Feature("قوائم", "مجموع {}", (INTS,), INT),
    Feature("قوائم", "متوسط {}", (INTS,), DEC),
    Feature("قوائم", "أكبر {}", (INTS,), INT),
    Feature("قوائم", "أصغر {}", (INTS,), INT),
    Feature("قواميس", "قاموس {} هو {}", (ANCHOR, INT), DICT),
    Feature("قواميس", "قاموس {} هو {} و {} هو {}", (OTHER_KEY, INT, ANCHOR, INT), DICT),
    Feature("قواميس", "قيمة {} من {}", (ANCHOR, DICT), INT),
    Feature("قواميس", "عدد {}", (DICT,), INT),
    Feature("قواميس", "مفاتيح {}", (DICT,), TEXTS),
    Feature("قواميس", "قيم {}", (DICT,), INTS),
    Feature("قواميس", "{} ضمن {}", (TEXT, DICT), BOOL),
    Feature("قواميس", "يحتوي {} على {}", (DICT, TEXT), BOOL),
    Feature("نتيجة", "نجاح {}", (INT,), RESULT),
    Feature("نتيجة", "فشل {}", (TEXT,), RESULT),
    Feature("نتيجة", "{} عند الفشل {}", (RESULT, INT), INT),
    Feature("نتيجة", "نجح {}", (RESULT,), BOOL),
)


@dataclass(frozen=True)
class Statement:
    syntax: str
    args: tuple[Expr, ...] = ()
    body: tuple[Statement, ...] = ()
    following: tuple[Statement, ...] = ()

    @property
    def size(self):
        return 1 + sum(stmt.size for stmt in (*self.body, *self.following))

    def lines(self, indent=""):
        yield indent + self.syntax.format(*(arg.render() for arg in self.args))
        for stmt in self.body:
            yield from stmt.lines(indent + "    ")
        for stmt in self.following:
            yield from stmt.lines(indent)


@dataclass(frozen=True)
class TreeProgram:
    body: tuple[Statement, ...]
    runtime_error: str | None = None

    @property
    def source(self):
        return "".join(line + "\n" for stmt in self.body for line in stmt.lines())


@dataclass(frozen=True)
class Binding:
    name: str
    kind: Type
    writable: bool = True

    @property
    def reference(self):
        return Expr(self.kind, self.name)


@dataclass
class Scope:
    bindings: list[Binding] = field(default_factory=list)
    features: list[Feature] = field(default_factory=list)
    objects: list[Type] = field(default_factory=list)

    def child(self, *, readonly=False):
        # Each loop iteration and call starts with fresh locals. Keep writes to
        # those locals so repeated execution cannot grow outer values unchecked.
        inherited = [replace(var, writable=False) for var in self.bindings] if readonly else self.bindings.copy()
        return Scope(inherited, self.features.copy(), self.objects.copy())


def constructor(kind):
    fields = " و ".join(name + " {}" for name, _ in kind.fields)
    return Feature("كائنات", f"{kind.name} له {fields}", tuple(t for _, t in kind.fields), kind)


def constant(kind):
    atoms = {INT: "0", DEC: "0.0", TEXT: '""', BOOL: "خطأ", INTS: "(قائمة 0)",
             TEXTS: '(قائمة "")', DICT: f"(قاموس {DICT_ANCHOR} هو 0)", RESULT: "(نجاح 0)"}
    if kind.fields:
        return constructor(kind).apply(*(constant(t) for _, t in kind.fields))
    return Expr(kind, atoms[kind])


def call_feature(name, operands, result, category="دوال"):
    syntax = name + (" {}" + " مع {}" * (len(operands) - 1) if operands else "")
    return Feature(category, syntax, operands, result)


class Composer:
    def __init__(self, rng, category):
        self.rng = rng
        self.category = category
        self.names = 0

    def name(self, prefix):
        self.names += 1
        return f"{prefix}_{self.names}"

    def binding(self, kind, prefix="قيمة_", *, writable=True):
        return Binding(self.name(prefix), kind, writable)

    def choose(self, options, category):
        weights = [5 if category(option) == self.category else 1 for option in options]
        return self.rng.choices(options, weights)[0]

    def value_type(self, scope):
        return self.choose((*VALUE_TYPES, *scope.objects), lambda kind: VALUE_TYPES.get(kind, "كائنات"))

    def atom(self, kind):
        if kind == INT:
            value = self.rng.randint(-20, 35)
            if self.rng.randrange(9) == 0:
                value += self.rng.choice((-1, 1)) * self.rng.choice((2**53, 2**63, 2**80))
            return Expr(kind, numbers(value)[0])
        if kind == DEC:
            return Expr(kind, numbers(self.rng.randint(-70, 80) / 10)[0])
        if kind == TEXT:
            return Expr(kind, self.rng.choice((*WORDS.literals, '""', '"قال \\"نهج\\""', '"é🙂"')))
        if kind == BOOL:
            return Expr(kind, self.rng.choice(("صح", "خطأ")))
        if kind in LISTS.values():
            items = " و ".join(self.atom(kind.item).render() for _ in range(self.rng.randint(1, 3)))
            return Expr(kind, f"(قائمة {items})")
        if kind == DICT:
            return Expr(kind, f"(قاموس {DICT_ANCHOR} هو {self.atom(INT).render()})")
        if kind == RESULT:
            return Expr(kind, f"(نجاح {self.atom(INT).render()})")
        value = constructor(kind).apply(*(self.atom(t) for _, t in kind.fields))
        return Expr(kind, value.render())

    def expression(self, kind, scope, depth=3):
        if isinstance(kind, Choices):
            return Expr(kind.kind, self.rng.choice(kind.literals))
        if depth and self.rng.randrange(4) != 0:
            options = [feature for feature in (*FEATURES, *scope.features) if feature.result == kind]
            if options:
                return self.apply(self.choose(options, lambda feature: feature.category), scope, depth)
        variables = [var for var in scope.bindings if var.kind == kind]
        return self.rng.choice(variables).reference if variables and self.rng.randrange(3) else self.atom(kind)

    def apply(self, feature, scope, depth=3):
        return feature.apply(*(self.expression(kind, scope, depth - 1) for kind in feature.operands))

    def declaration(self, scope, kind, *, fixed=False, value=None):
        var = self.binding(kind, "ثابتة" if fixed else "بيان", writable=not fixed)
        value = value if value is not None else self.expression(kind, scope)
        scope.bindings.append(var)
        return Statement(f"{'ثابت' if fixed else 'ليكن'} {var.name} = {{}}", (value,))

    def printing(self, scope):
        values = tuple(self.expression(self.value_type(scope), scope) for _ in range(self.rng.randint(1, 3)))
        return Statement("اطبع " + " و ".join(("{}",) * len(values)), values)

    def block(self, scope, budget, depth):
        body = []
        while budget:
            statements = self.statement(scope, budget, depth)
            body.extend(statements)
            budget -= sum(stmt.size for stmt in statements)
        return tuple(body)

    def statement(self, scope, budget, depth):
        options = [
            ("", 1, 0, lambda: (self.declaration(scope, self.value_type(scope), fixed=self.rng.randrange(3) == 0),)),
            ("", 1, 0, lambda: (self.printing(scope),)),
            ("شروط", 2, 1, lambda: self.conditional(scope, budget, depth)),
            ("شروط", 5, 2, lambda: self.match(scope, budget, depth)),
            ("حلقات", 2, 1, lambda: self.loop(scope, budget, depth)),
            ("حلقات", 3, 1, lambda: self.while_loop(scope, budget, depth)),
            ("دوال", 3, 1, lambda: self.function(scope, budget, depth)),
            ("دوال", 4, 1, lambda: self.inout(scope, budget, depth)),
            ("دوال", 5, 2, lambda: self.recursion(scope, budget, depth)),
            ("نتيجة", 4, 1, lambda: self.result_function(scope, budget, depth)),
        ]
        writable = [var for var in scope.bindings if var.writable]
        if writable:
            options.append(("", 1, 0, lambda: self.assignment(scope, writable)))
        for category, types in (("قوائم", tuple(LISTS.values())), ("قواميس", (DICT,))):
            targets = [var for var in writable if var.kind in types]
            options.append((category, 1 if targets else 2, 0,
                            lambda targets=targets, types=types: self.collection_edit(scope, targets, types, budget, depth)))
        if depth == 3:
            options.append(("كائنات", 5, 2, lambda: self.object_type(scope, budget, depth)))
        available = [option for option in options if option[1] <= budget and option[2] <= depth]
        return self.choose(available, lambda option: option[0])[3]()

    def assignment(self, scope, variables):
        var = self.choose(variables, lambda var: VALUE_TYPES.get(var.kind, "كائنات"))
        return (Statement(f"{var.name} = {{}}", (self.expression(var.kind, scope),)),)

    def collection_edit(self, scope, targets, types, budget, depth):
        declarations = ()
        if not targets:
            declarations = (self.declaration(scope, self.rng.choice(types)),)
            targets = scope.bindings[-1:]
        var = self.rng.choice(targets)
        actions = ["put"] if var.kind == DICT else ["put", "add", "sort"]
        if depth and budget - len(declarations) >= 2:
            actions.append("delete")
        action = self.rng.choice(actions)
        key_type = OTHER_KEY if var.kind == DICT else INDEX
        key = self.expression(key_type, scope)
        if action == "delete":
            guard = Expr(BOOL, f"{{}} ضمن {var.name}", (key,)) if var.kind == DICT else Expr(BOOL, f"(عدد {var.name}) > 1")
            return (*declarations, Statement("إذا {}", (guard,), (Statement(f"احذف {{}} من {var.name}", (key,)),)))
        value = self.expression(var.kind.item, scope)
        if action == "sort":
            edit = Statement(f"{self.rng.choice(('رتّب', 'اعكس'))} {var.name}")
        elif action == "add":
            edit = Statement(f"أضف {{}} إلى {var.name}", (value,))
        else:
            edit = Statement(f"ضع {{}} في {var.name} عند {{}}", (value, key))
        return (*declarations, edit)

    def conditional(self, scope, budget, depth):
        arms = self.rng.randint(1, min(3, budget // 2))
        branches = []
        for index in range(arms):
            is_else = index == arms - 1 and index > 0 and (arms == 3 or self.rng.randrange(2))
            header = "وإلا" if is_else else ("إذا {}" if index == 0 else "وإلا إذا {}")
            args = () if is_else else (self.expression(BOOL, scope),)
            size = self.rng.randint(1, budget - 1 - 2 * (arms - index - 1))
            branches.append(Statement(header, args, self.block(scope.child(), size, depth - 1)))
            budget -= 1 + size
        return (replace(branches[0], following=tuple(branches[1:])),)

    def match(self, scope, budget, depth):
        kind = self.rng.choice((INT, TEXT, BOOL, RESULT))
        subject = self.expression(kind, scope)
        case_scope = scope.child()
        if kind == RESULT:
            var = self.binding(INT, "محمول", writable=False)
            case_scope.bindings.append(var)
            header, args = f"حالة نجاح {var.name}", ()
        else:
            pattern = self.expression(COUNT, scope) if kind == INT else self.atom(kind)
            header, args = "حالة {}", (pattern,)
        first = self.rng.randint(1, budget - 4)
        second = self.rng.randint(1, budget - 3 - first)
        arms = (Statement(header, args, self.block(case_scope, first, depth - 2)),
                Statement("وإلا", body=self.block(scope.child(), second, depth - 2)))
        return (Statement("حسب {}", (subject,), arms),)

    def loop(self, scope, budget, depth):
        body_scope = scope.child(readonly=True)
        mode = self.rng.choice(("repeat", "list", "range"))
        if mode == "repeat":
            header, args = "كرر {} مرات", (self.expression(COUNT, scope),)
        elif mode == "list":
            kind = self.rng.choice(tuple(LISTS.values()))
            var = self.binding(kind.item, "عنصر_")
            body_scope.bindings.append(var)
            header, args = f"لكل {var.name} في {{}}", (self.expression(kind, scope),)
        else:
            var = self.binding(INT, "دورة")
            body_scope.bindings.append(var)
            direction = self.rng.choice(("", " نزولًا"))
            header = f"لكل {var.name} من {{}}{direction} إلى {{}}"
            args = (self.expression(COUNT, scope), self.expression(COUNT, scope))
        size = self.rng.randint(1, budget - 1)
        return (Statement(header, args, self.block(body_scope, size, depth - 1)),)

    def while_loop(self, scope, budget, depth):
        counter = self.name("عداد")
        initial = Statement(f"ليكن {counter} = 0")
        child = scope.child(readonly=True)
        child.bindings.append(Binding(counter, INT, writable=False))
        step = Statement(f"{counter} += 1")
        body = (step, *self.block(child, self.rng.randint(0, budget - 3), depth - 1))
        return initial, Statement(f"طالما {counter} < {{}}", (self.expression(COUNT, scope),), body)

    def function(self, scope, budget, depth):
        name = self.name("احسب")
        result = self.value_type(scope)
        params = [self.binding(self.value_type(scope), "وسيط") for _ in range(self.rng.randrange(4))]
        child = scope.child(readonly=True)
        child.bindings.extend(params)
        body = self.block(child, self.rng.randint(0, budget - 3), depth - 1)
        body += (Statement("أرجع {}", (self.expression(result, child),)),)
        header = f"عرّف {name}" + (" " + " مع ".join(var.name for var in params) if params else "")
        feature = call_feature(name, tuple(var.kind for var in params), result)
        call = self.apply(feature, scope)
        scope.features.append(feature)
        if len(params) == 1 and params[0].kind in LISTS and result in LISTS:
            scope.features.append(Feature("قوائم", f"طبّق {name} على {{}}", (LISTS[params[0].kind],), LISTS[result]))
        return Statement(header, body=body), Statement("اطبع {}", (call,))

    def inout(self, scope, budget, depth):
        name = self.name("غيّر")
        kind = self.value_type(scope)
        param = self.binding(kind, "وسيط")
        child = scope.child(readonly=True)
        child.bindings.append(param)
        update = Statement(f"{param.name} = {{}}", (self.expression(kind, child),))
        # The declaration, call and write-back are visible in the same enclosing block.
        declaration = self.declaration(scope, kind)
        target = scope.bindings[-1]
        call = call_feature(name, (kind,), kind).apply(target.reference)
        body = (update, Statement("أرجع {}", (param.reference,)))
        if budget < 5:
            return (Statement(f"عدّل {name} {param.name}", body=(update,)),
                    declaration, Statement(f"{name} {target.name}"))
        return (Statement(f"عدّل {name} {param.name}", body=body), declaration,
                Statement("اطبع {} و {}", (call, target.reference)))

    def recursion(self, scope, budget, depth):
        name = self.name("ارجع_")
        param = self.binding(INT, "باقي", writable=False)
        child = scope.child(readonly=True)
        child.bindings.append(param)
        base = Statement(f"إذا {param.name} <= 0", body=(Statement("أرجع {}", (self.expression(INT, child),)),))
        feature = call_feature(name, (COUNT,), INT)
        smaller = Expr(INT, "({} - 1)", (param.reference,))
        recursive = Expr(INT, "({} + {})", (feature.apply(smaller), self.expression(INT, child, 2)))
        scope.features.append(feature)
        return (Statement(f"عرّف {name} {param.name}", body=(base, Statement("أرجع {}", (recursive,)))),
                Statement("اطبع {}", (self.apply(feature, scope),)))

    def result_function(self, scope, budget, depth):
        name = self.name("افحص")
        param = self.binding(RESULT, "وارد", writable=False)
        child = scope.child(readonly=True)
        child.bindings.append(param)
        unwrap = Expr(INT, "(حاول {})", (param.reference,))
        body = (self.declaration(child, INT, value=unwrap),)
        body += self.block(child, self.rng.randint(0, budget - 4), depth - 1)
        result = Expr(RESULT, "(نجاح {})", (self.expression(INT, child, 2),))
        body += (Statement("أرجع {}", (result,)),)
        feature = call_feature(name, (RESULT,), RESULT, "نتيجة")
        success = Expr(RESULT, "(نجاح {})", (self.expression(INT, scope, 1),))
        failure = Expr(RESULT, "(فشل {})", (self.expression(TEXT, scope, 1),))
        scope.features.append(feature)
        return (Statement(f"عرّف {name} {param.name}", body=body),
                Statement("اطبع {} و {}", (feature.apply(success), feature.apply(failure))))

    def object_type(self, scope, budget, depth):
        kind = Type(self.name("سجل"), fields=(("رصيد", INT), ("عنوان", TEXT)))
        build = constructor(kind)
        fields = [Feature("كائنات", f"{name} {{}}", (kind,), t) for name, t in kind.fields]
        method = self.name("صف")
        receiver = Binding("ال" + kind.name, kind, writable=False)
        child = scope.child(readonly=True)
        child.bindings.append(receiver)
        child.features.extend(fields)
        body = self.block(child, self.rng.randint(0, budget - 5), depth - 2)
        get = self.rng.choice(fields)
        value = self.expression(get.result, child) if self.rng.randrange(2) else get.apply(receiver.reference)
        declaration = self.declaration(scope, kind, value=self.apply(build, scope))
        var = scope.bindings[-1]
        call = call_feature(method, (kind,), get.result, "كائنات")
        scope.objects.append(kind)
        scope.features.extend((build, *fields, call))
        definition = Statement(f"نوع {kind.name} له رصيد و عنوان", body=(
            Statement(f"عرّف {method}", body=(*body, Statement("أرجع {}", (value,)))),
        ))
        return definition, declaration, Statement("اطبع {} و {}", (call.apply(var.reference), var.reference))

    def fault(self, scope):
        if self.rng.randrange(2):
            op = self.rng.choice(("/", "//", "%"))
            value = self.expression(INT, scope, 2)
            return Statement(f"اطبع ({{}} {op} 0)", (value,)), "X003"
        value = self.expression(self.rng.choice((INTS, TEXTS, TEXT)), scope, 2)
        return Statement("اطبع عنصر 0 من {}", (value,)), "X005"

    def generate(self, *, fault=False):
        scope = Scope()
        body = self.block(scope, self.rng.randint(4, 24), 3)
        tail, error = self.fault(scope) if fault else (self.printing(scope), None)
        return TreeProgram((*body, tail), error)


def deletions(items):
    width = len(items)
    while width:
        for start in range(0, len(items), width):
            yield items[:start] + items[start + width:]
        width = (width + 1) // 2 if width > 1 else 0


def edits(items, candidates):
    for i, item in enumerate(items):
        for candidate in candidates(item):
            yield items[:i] + (candidate,) + items[i + 1:]


def smaller_expressions(expr):
    size = len(expr.render())
    for replacement in (*expr.args, constant(expr.kind)):
        if replacement.kind == expr.kind and len(replacement.render()) < size:
            yield replacement
    for args in edits(expr.args, smaller_expressions):
        yield replace(expr, args=args)


def smaller_statements(stmt):
    for body in smaller_blocks(stmt.body, allow_empty=False):
        yield replace(stmt, body=body)
    for following in smaller_blocks(stmt.following):
        yield replace(stmt, following=following)
    for args in edits(stmt.args, smaller_expressions):
        yield replace(stmt, args=args)


def smaller_blocks(body, *, allow_empty=True):
    yield from (candidate for candidate in deletions(body) if candidate or allow_empty)
    yield from edits(body, smaller_statements)


COUNTER_HEADER = re.compile(r"^( *)طالما (عداد_\d+) < .+$", re.MULTILINE)


def keeps_loop_steps(source):
    return all(source.startswith(f"\n{match[1]}    {match[2]} += 1\n", match.end())
               for match in COUNTER_HEADER.finditer(source))
