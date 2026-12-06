#!/usr/bin/env python3
"""فحص توافق نهج بين المحرك ومترجم x64 المستقل."""

import argparse
from collections import Counter
from contextlib import contextmanager, suppress
from dataclasses import dataclass, replace
import hashlib
from itertools import chain
import json
import math
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

# Keep bytecode for the local generator out of the worktree.
sys.dont_write_bytecode = True
from مولّد_تفاضلي_x64 import GENERATORS, Program, قوالب
from مولّد_مركّب_x64 import Composer, Statement, TreeProgram, keeps_loop_steps, smaller_blocks


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
MATCH = "تطابق"
UNSUPPORTED = "غير_مدعوم"
SYNTAX = "رفض_نحوي"
OUTPUT = "فرق_مخرج"
EXIT = "فرق_رمز"
ERROR = "فرق_خطأ"
ABNORMAL = "توقف_غير_طبيعي"
INVALID = "غير_مقبول_على_المحرك"
MIXED = "خليط"
TEMPLATES = "قوالب"
KINDS = (MIXED, TEMPLATES, *GENERATORS)
FAULT_RATE = 0.05
SHRINK_TIMEOUT = 6
TREE_BUDGET = 120
LINE_BUDGET = 120
DIFFERENCES = (SYNTAX, OUTPUT, EXIT, ERROR, ABNORMAL)
STATES = (MATCH, UNSUPPORTED, *DIFFERENCES, INVALID)
REFUSAL = "رفض: خارج الجزء المدعوم"
SYNTAX_ERROR = "خطأ نحوي:"
ERROR_CODE = re.compile(r"(?m)^[ \t]*(?:خطأ(?: تشغيل)?[ \t]+)?\[?(X0[0-9]{2})\]?(?=[:\s]|$)")
ERROR_LINE = re.compile(r"(?m)^[ \t]*(?:(?:←|-->)[ \t]+[^\r\n]*?)?(?:السطر|\bline)[ \t]+(\d+)"
                        r"|^[ \t]*(?:←|-->)[ \t]+[^\r\n]*?:(\d+):\d+[ \t]*$")


def decode(data):
    return data.decode("utf-8", "replace")


@dataclass(frozen=True)
class Process:
    code: int | None
    stdout: bytes
    stderr: bytes
    problem: str = ""

    @property
    def message(self):
        return next((line.strip() for line in decode(self.stderr).splitlines() if line.strip()), "")

    @property
    def diagnostic(self):
        text = decode(self.stderr)
        match = ERROR_CODE.search(text)
        if not match:
            return None, None
        location = ERROR_LINE.search(text, match.end())
        return match[1], int(location[1] or location[2]) if location else None


@dataclass(frozen=True)
class Comparison:
    state: str
    engine: Process
    compiler: Process | None = None
    native: Process | None = None
    detail: str = ""

    @property
    def signature(self):
        if self.detail == "فرق مزروع":
            return self.state, "", self.detail
        reporting_process = self.native or self.compiler
        message = reporting_process.message if reporting_process else ""
        if self.native is None and self.compiler and not message:
            message = decode(self.compiler.stdout).partition("\n")[0].strip()
        if self.state == SYNTAX:
            message = self.detail
        discriminator = ""
        if self.state == EXIT:
            discriminator = (self.engine.code, self.native.code)
        elif self.state == ERROR:
            discriminator = (self.engine.diagnostic[0], self.native.diagnostic[0])
        elif self.state == ABNORMAL:
            discriminator = self.detail
        return self.state, message, discriminator


class Harness:
    def __init__(self, directory, engine, compiler, timeout, inject):
        self.directory = directory
        self.engine = engine
        self.compiler = compiler
        self.timeout = timeout
        self.inject = inject
        self.source = directory / "src.nahj"
        self.exe = directory / "out.exe"

    def run(self, *args):
        # File handles avoid subprocess's pipe-reader threads on Windows.
        with tempfile.TemporaryFile(dir=self.directory) as out, tempfile.TemporaryFile(dir=self.directory) as err:
            code, problem = None, ""
            try:
                process = subprocess.run(args, stdin=subprocess.DEVNULL, stdout=out, stderr=err,
                                         cwd=self.directory, timeout=self.timeout)
                code = process.returncode
            except subprocess.TimeoutExpired:
                problem = "انتهاء المهلة"
            except OSError as exc:
                problem = f"تعذّر التشغيل ({exc.winerror if hasattr(exc, 'winerror') else exc.errno})"
            out.seek(0)
            err.seek(0)
            return Process(code, out.read(), err.read(), problem)

    def compare(self, program):
        try:
            self.source.write_bytes(program.source.encode("utf-8"))
            engine = self.run(self.engine, self.source.name)
            intended = program.runtime_error and engine.code == 1 and engine.diagnostic[0] == program.runtime_error
            if engine.code != 0 and not intended:
                return Comparison(INVALID, engine, detail=engine.problem or engine.message or f"رمز {engine.code}")

            compiler = self.run(self.compiler, self.source.name, self.exe.name)
            outcome = self.compare_x64(engine, compiler)
            if self.inject and "اطبع 7" in program.source:
                return replace(outcome, state=OUTPUT, detail="فرق مزروع")
            return outcome
        finally:
            self.exe.unlink(missing_ok=True)
            self.source.unlink(missing_ok=True)

    def compare_x64(self, engine, compiler):
        if compiler.code == 1:
            for line in decode(compiler.stderr + b"\n" + compiler.stdout).splitlines():
                message = line.strip()
                if message.startswith(REFUSAL):
                    return Comparison(UNSUPPORTED, engine, compiler, detail=message.removeprefix("رفض: "))
                if message.startswith(SYNTAX_ERROR):
                    return Comparison(SYNTAX, engine, compiler, detail=message)
        if compiler.code != 0:
            detail = compiler.problem or f"رمز {compiler.code}"
            return Comparison(ABNORMAL, engine, compiler, detail=f"المترجم — {detail}")
        if not self.exe.is_file():
            return Comparison(ABNORMAL, engine, compiler, detail="المترجم — لم ينشئ ملفًا تنفيذيًا")

        native = self.run(self.exe)
        if native.code not in (0, 70) and not (native.code == 1 and native.diagnostic[0]):
            detail = native.problem or f"رمز {native.code}"
            return Comparison(ABNORMAL, engine, compiler, native, f"البرنامج الناتج — {detail}")
        if engine.code != native.code:
            return Comparison(EXIT, engine, compiler, native)
        if engine.diagnostic != native.diagnostic:
            return Comparison(ERROR, engine, compiler, native)
        if engine.stdout != native.stdout:
            return Comparison(OUTPUT, engine, compiler, native)
        return Comparison(MATCH, engine, compiler, native)


@contextmanager
def work_directory():
    root = ROOT / "tmp_تفاضلي"
    if root.resolve() != root:
        raise ValueError(f"مسار الملفات المؤقتة يشير إلى موقع آخر: {root}")
    root.mkdir(exist_ok=True)
    try:
        with tempfile.TemporaryDirectory(dir=root) as directory:
            yield Path(directory)
    finally:
        with suppress(OSError):
            root.rmdir()


def line_deletions(lines):
    width = len(lines)
    while width:
        for start in range(0, len(lines), width):
            yield lines[:start] + lines[start + width:]
        width = (width + 1) // 2 if width > 1 else 0


def indentation(line):
    return len(line) - len(line.lstrip(" "))


def block_deletions(lines):
    for start, line in enumerate(lines):
        depth = indentation(line)
        end = start + 1
        while end < len(lines) and indentation(lines[end]) > depth:
            end += 1
        if end > start + 1:
            yield lines[:start] + lines[end:]


EXPR_START = re.compile(r"^ *(?:اطبع|أرجع|ليكن \w+ =|إذا|حسب) +")
OPERATORS = ("+", "-", "*", "/", "//", "%", "^", "<", "<=", ">", ">=", "==", "!=", "و", "أو")
TOKEN = re.compile(r'"(?:\\.|[^"\\])*"|(?<!\w)-?[0-9]+(?:\.[0-9]+)?(?!\w)|[()]|(?<= )(?:'
                   + "|".join(map(re.escape, OPERATORS)) + r")(?= )")


def smaller_literals(token):
    if token.startswith('"'):
        parts = re.findall(r"\\.|[^\\]", token[1:-1])
        half = len(parts) // 2
        yield '""'
        if half:
            yield '"' + "".join(parts[:half]) + '"'
            yield '"' + "".join(parts[-half:]) + '"'
        for i in range(len(parts)):
            yield '"' + "".join(parts[:i] + parts[i + 1:]) + '"'
    elif "." in token:
        whole, fraction = token.split(".")
        yield from ("0.0", "1.0", whole + ".0", whole + "." + fraction[:max(1, len(fraction) // 2)])
    elif token.lstrip("-").isdigit():
        number = int(token)
        half = abs(number) // 2
        yield from ("0", "1", "-1", str(-half if number < 0 else half))


def smaller_expressions(line, start, end, operator):
    yield from ("0", "1", '""', "صح", "خطأ")
    if operator:
        left = line[start:operator.start()].strip()
        right = line[operator.end():end].strip()
        yield from (half for half in (left, right) if half)


def expression_edits(line):
    prefix = EXPR_START.match(line)
    stack = [(prefix.end(), None)] if prefix else []
    for match in TOKEN.finditer(line, prefix.end() if prefix else 0):
        token = match[0]
        start, end = match.span()
        if token == "(":
            stack.append((start, None))
        elif token == ")" and len(stack) > bool(prefix):
            opening, operator = stack.pop()
            for replacement in smaller_expressions(line, opening + 1, start, operator):
                yield opening, end, replacement
        elif token in OPERATORS:
            if stack and stack[-1][1] is None:
                stack[-1] = stack[-1][0], match
        else:
            for replacement in smaller_literals(token):
                yield start, end, replacement
    if prefix:
        start, operator = stack[0]
        for replacement in smaller_expressions(line, start, len(line), operator):
            yield start, len(line), replacement


def expression_changes(lines):
    for i, line in enumerate(lines):
        for start, end, replacement in expression_edits(line):
            if (len(replacement), replacement) < (end - start, line[start:end]):
                yield lines[:i] + [line[:start] + replacement + line[end:]] + lines[i + 1:]


def generate(kind, rng, variant):
    if kind == TEMPLATES:
        return قوالب.generate(rng, variant)
    return Composer(rng, None if kind == MIXED else kind).generate(fault=rng.random() < FAULT_RATE)


NUMBER_OR_STRING = re.compile(r'"(?:\\.|[^"\\])*"|\(-[0-9]+(?:\.[0-9]+)?\)|(?<!\w)[0-9]+(?:\.[0-9]+)?(?!\w)')


def shape(source):
    return NUMBER_OR_STRING.sub("#", source)


FLATTENABLE = ("إذا ", "كرر ", "لكل ", "طالما ")


def flattenings(stmt):
    """Statement sequences that can stand in for one compound statement."""
    if stmt.syntax.startswith(FLATTENABLE):
        yield stmt.body
    if stmt.following and stmt.following[-1].syntax == "وإلا":
        yield stmt.following[-1].body
    if stmt.syntax == "إذا {}":
        yield (Statement("اطبع {}", stmt.args),)
    if stmt.syntax == "حسب {}":
        yield (Statement("اطبع {}", stmt.args),)
        for arm in stmt.body:
            yield arm.body


def flattened_blocks(body):
    for i, stmt in enumerate(body):
        for replacement in flattenings(stmt):
            yield body[:i] + tuple(replacement) + body[i + 1:]
        for inner in flattened_blocks(stmt.body):
            yield body[:i] + (replace(stmt, body=inner),) + body[i + 1:]
        for k, arm in enumerate(stmt.following):
            for inner in flattened_blocks(arm.body):
                arms = stmt.following[:k] + (replace(arm, body=inner),) + stmt.following[k + 1:]
                yield body[:i] + (replace(stmt, following=arms),) + body[i + 1:]


def minimize(harness, program, outcome):
    signature = outcome.signature
    visited = {program.source}
    runtime_error = program.runtime_error
    saved_timeout = harness.timeout
    harness.timeout = min(saved_timeout, SHRINK_TIMEOUT)

    def attempt(source):
        if source in visited or not keeps_loop_steps(source):
            return None
        visited.add(source)
        check = harness.compare(Program(source, runtime_error))
        return check if check.signature == signature else None

    try:
        source = program.source
        if isinstance(program, TreeProgram):
            tree, runs = program, 0
            while runs < TREE_BUDGET:
                for body in chain(flattened_blocks(tree.body), smaller_blocks(tree.body)):
                    candidate = TreeProgram(body, runtime_error)
                    if candidate.source in visited or not keeps_loop_steps(candidate.source):
                        continue
                    runs += 1
                    check = attempt(candidate.source)
                    if check:
                        tree, outcome = candidate, check
                        break
                    if runs >= TREE_BUDGET:
                        break
                else:
                    break
            source = tree.source

        lines = source.splitlines()
        spent = 0
        while spent < LINE_BUDGET:
            candidates = chain(line_deletions(lines), block_deletions(lines), expression_changes(lines))
            for candidate in candidates:
                text = "".join(line + "\n" for line in candidate)
                if text in visited or not keeps_loop_steps(text):
                    continue
                spent += 1
                check = attempt(text)
                if check:
                    lines, outcome = candidate, check
                    break
                if spent >= LINE_BUDGET:
                    break
            else:
                break
        return "".join(line + "\n" for line in lines), outcome
    finally:
        harness.timeout = saved_timeout


def excerpt(data):
    text = data.decode("utf-8", "backslashreplace")
    return repr(text[:280] + ("…" if len(text) > 280 else ""))


def process_summary(name, process):
    code, line = process.diagnostic
    return [f"{name} | الخروج {process.code} | الخطأ {code or '—'} | السطر {line or '—'}",
            f"stdout = {excerpt(process.stdout)}", f"stderr = {excerpt(process.stderr)}"]


class CaseStore:
    def __init__(self, directory):
        self.directory = directory
        self.by_source = {}
        self.by_signature = {}
        for note in sorted(directory.glob("*/فرق.txt")):
            minimized = note.with_name("مصغّر.nahj")
            if minimized.is_file():
                self.by_source[minimized.read_bytes()] = note.parent
                signature = note.read_text(encoding="utf-8").partition("\n")[0].removeprefix("توقيع ")
                self.by_signature[signature] = note.parent

    @staticmethod
    def digest(outcome):
        return hashlib.sha256(json.dumps(outcome.signature).encode("utf-8")).hexdigest()

    def find(self, outcome):
        # A stored signature stays the same after minimizing, so skip the work.
        return self.by_signature.get(self.digest(outcome))

    def keep(self, original, reduced, outcome, seed, number, kind):
        data = reduced.encode("utf-8")
        signature = self.digest(outcome)
        existing = self.by_source.get(data) or self.by_signature.get(signature)
        if existing:
            return existing

        self.directory.mkdir(parents=True, exist_ok=True)
        while True:
            case = self.directory / f"{outcome.state}_{seed}_{number}"
            try:
                case.mkdir()
                break
            except FileExistsError:
                number += 1

        lines = [f"توقيع {signature}", f"{kind} | {outcome.state} {outcome.detail}".rstrip()]
        lines.extend(process_summary("المحرك", outcome.engine))
        lines.extend(process_summary("مترجم x64", outcome.compiler))
        if outcome.native:
            lines.extend(process_summary("برنامج x64", outcome.native))
        files = {"أصلي.nahj": original.encode("utf-8"), "مصغّر.nahj": data,
                 "فرق.txt": ("\n".join(lines) + "\n").encode("utf-8")}
        try:
            for name, contents in files.items():
                (case / name).write_bytes(contents)
        except BaseException:
            for name in files:
                (case / name).unlink(missing_ok=True)
            case.rmdir()
            raise
        self.by_source[data] = self.by_signature[signature] = case
        return case


def summarize(counts):
    total = sum(counts.values())
    accepted = total - counts[INVALID]
    return {"المولّد": total, "المقبول": accepted, "نسبة_القبول": round(100 * accepted / total, 2) if total else 0,
            "الفروق": sum(counts[state] for state in DIFFERENCES),
            "التصنيفات": {state: counts[state] for state in STATES}}


def report(stats, reasons, invalid_reasons, cases, args, shapes):
    totals = Counter()
    print("الصنف | تطابق | غير مدعوم | فروق | قبول المحرك")
    for kind, counts in stats.items():
        totals.update(counts)
    for kind, counts in [*stats.items(), ("المجموع", totals)]:
        summary = summarize(counts)
        print(f"{kind} | {counts[MATCH]} | {counts[UNSUPPORTED]} | {summary['الفروق']} | "
              f"{summary['المقبول']}/{summary['المولّد']} ({summary['نسبة_القبول']:.2f}%)")
    print(f"الأشكال المختلفة | {len(shapes)}/{totals.total()}")
    if reasons:
        print("أسباب الرفض")
        for reason, count in sorted(reasons.items()):
            print(f"{count} | {reason}")
    rejected = Counter()
    for counts in invalid_reasons.values():
        rejected.update(counts)
    if rejected:
        print("أسباب عدم القبول على المحرك")
        for reason, count in sorted(rejected.items(), key=lambda item: (-item[1], item[0]))[:10]:
            print(f"{count} | {reason}")
    if cases:
        print("الحالات المحفوظة")
        for case in cases:
            print(case.name)
    if args.report:
        result = {"البذرة": args.seed, "العدد": args.count, "تجربة_تصغير": args.inject,
                  "الأصناف": {kind: summarize(counts) for kind, counts in stats.items()},
                  "المجموع": summarize(totals), "الأشكال_المختلفة": len(shapes), "أسباب_الرفض": dict(sorted(reasons.items())),
                  "أسباب_عدم_القبول": {kind: dict(sorted(counts.items())) for kind, counts in invalid_reasons.items()},
                  "الحالات": list(map(str, cases))}
        args.report.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return int(any(totals[state] for state in DIFFERENCES))


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", line_buffering=True)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--محرك", dest="engine", type=Path, required=True)
    parser.add_argument("--x64", dest="compiler", type=Path, required=True)
    parser.add_argument("--عدد", dest="count", type=int, default=2000)
    parser.add_argument("--بذرة", dest="seed", type=int, default=1)
    parser.add_argument("--دفعة", dest="batch", type=int, default=50)
    parser.add_argument("--صنف", dest="kinds", choices=KINDS, nargs="+", action="extend",
                        help="خليط (الافتراضي)، أو قوالب، أو اسم صنف قديم يرجّح ميزاته في المولّد المركّب")
    parser.add_argument("--اعرض", dest="show", type=int, metavar="N", help="اطبع أول N برنامج دون تشغيل")
    parser.add_argument("--مهلة", dest="timeout", type=float, default=10)
    parser.add_argument("--حالات", dest="cases", type=Path, default=HERE / "حالات_تفاضلي_x64")
    parser.add_argument("--تقرير", dest="report", type=Path)
    parser.add_argument("--تجربة_تصغير", dest="inject", action="store_true")
    args = parser.parse_args()
    if args.count < 1 or args.batch < 1 or not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("العدد وحجم الدفعة والمهلة يجب أن تكون موجبة")
    for path in (args.engine, args.compiler):
        if not path.is_file():
            parser.error(f"ملف تنفيذي غير موجود: {path}")

    kinds = list(dict.fromkeys(args.kinds or [MIXED]))
    stats = {kind: Counter() for kind in kinds}
    reasons = Counter()
    invalid_reasons = {kind: Counter() for kind in kinds}
    cases = {}
    store = CaseStore(args.cases)
    rng = random.Random(args.seed)
    if args.show:
        for offset in range(args.show):
            variant, selector = divmod(offset, len(kinds))
            program = generate(kinds[selector], rng, variant)
            note = f" | خطأ مقصود {program.runtime_error}" if program.runtime_error else ""
            print(f"--- برنامج {offset + 1} ({kinds[selector]}){note}")
            print(program.source, end="")
        return 0
    shapes = set()
    with work_directory() as directory:
        harness = Harness(directory, args.engine.resolve(), args.compiler.resolve(), args.timeout, args.inject)
        for offset in range(args.count):
            variant, selector = divmod(offset, len(kinds))
            kind, number = kinds[selector], offset + 1
            program = generate(kind, rng, variant)
            if args.inject and number == 1:
                if isinstance(program, TreeProgram):
                    program = replace(program, body=(Statement("اطبع 7"), *program.body))
                else:
                    program = replace(program, source="اطبع 7\n" + program.source)
            shapes.add(shape(program.source))
            outcome = harness.compare(program)
            stats[kind][outcome.state] += 1
            if outcome.state == UNSUPPORTED:
                reasons[outcome.detail] += 1
            elif outcome.state == INVALID:
                invalid_reasons[kind][outcome.detail] += 1
            elif outcome.state in DIFFERENCES:
                case = store.find(outcome)
                if case is None:
                    reduced, final = minimize(harness, program, outcome)
                    case = store.keep(program.source, reduced, final, args.seed, number, kind)
                cases[case] = None
            if number % args.batch == 0 or number == args.count:
                print(f"التقدّم {number}/{args.count}")
        return report(stats, reasons, invalid_reasons, cases, args, shapes)


if __name__ == "__main__":
    sys.exit(main())
