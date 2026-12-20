# lang0 architecture and contracts (internal, for builders)

Working codename `lang0` (Arabic placeholder «اللغة», extension `.nahj`; the old `.l0` still opens). Name, extension
and digit style live ONLY in `src/config.rs`, and the words ONLY in `كلمات.txt`. Never hard-code them elsewhere.
Design rationale (Arabic): `../تصميم-اللغة.md`. This file is the binding spec for v0.1.

## Pipeline and ownership

```
كلمات.txt       the word table (every word of the language; `w!(id)`)
src/config.rs   branding + the keyword enum              (main session)
src/span.rs     files, spans, line/col                (main session)
src/diag.rs     Diagnostic + render                   (main session)
src/token.rs    token contract                        (main session, frozen)
src/ast.rs      AST contract                          (main session, frozen; ask before changing)
src/lexer.rs    text -> tokens                        (main session, done)
src/parser.rs   tokens -> AST                         (parser lane)
src/interp.rs   AST -> execution (may split into src/interp/*, src/value.rs, src/stdlib/*)  (interpreter lane)
src/main.rs     CLI                                   (main session; REPL lane later)
tests/golden.rs golden runner                         (main session)
tests/cases/*.l0            active golden cases (must pass)
tests/cases/pending/*.l0    written ahead of features; move to cases/ when they pass
```

Public API (stable): `lang0::run_source(&mut SourceMap, FileId, &mut Io) -> Result<(), Vec<Diagnostic>>`,
`parser::parse(src, file)`, `parser::parse_tokens(tokens, file)`,
`interp::run_program(&Program, &mut SourceMap, FileId, &mut Io) -> Result<(), Diagnostic>`,
`lexer::lex`, `lexer::lex_expr(src, file, base_offset)` (for string interpolation), `lexer::normalize_ident`.

Big integer literals have their own token (`Tok::BigInt`) and AST nodes (`ExprKind::BigInt`, `Pattern::BigInt`): `Tok::Int` / `ExprKind::Int` stay `i64`. The range loop has two synthetic calls (`parser::RANGE_FN` ascending, `parser::RANGE_DOWN_FN` for `نزولا`); `lint.rs` holds the old-code warning (R001).

## Error codes and messages

Every error is a `Diagnostic` with a stable code and an Arabic message in simple language:
message = what happened; `with_help` = why + how to fix; `with_suggestion` = corrected line when obvious.
Prefixes: `L` lexer (L001-L012 used), `P` parser, `R` pre-run checks, `X` runtime.
Never panic on user input. Never show Rust error text to users.

Runtime codes (interpreter lane must use these):
| code | meaning |
|---|---|
| X001 | undefined name (suggest close names: "قصدك «...»؟", and if name starts with و and the rest exists suggest splitting) |
| X002 | operand types don't fit (e.g. نص + عدد; help: use نص(...) or "{...}"); also a big integer where only an i64 fits (repeat count, loop bound, digit count, pin) |
| X003 | division / modulo by zero |
| X004 | result too big: an integer over 1,000,000 bits (decision 01), or a conversion beyond the float range |
| X005 | list/string index out of range (also a big integer used as a position) |
| X006 | missing dictionary key |
| X007 | assigning to a `ليكن` binding (help: use متغير) |
| X008 | wrong number of arguments / unknown named argument / missing field |
| X009 | calling something that is not a function |
| X010 | no such field or method |
| X011 | no `طابق` arm matched |
| X012 | `؟` hit فشل/لا_شيء at top level: program stops; message includes the failure text |
| X013 | value doesn't match a written type annotation (params, return, `ليكن س: نوع`) |
| X014 | mutating method called on a `ليكن` binding / mutating هذا in a non-mutating method |
| X015 | recursion too deep (limit ~ 2000 frames; must not overflow the Rust stack) |
| X016 | input ended while `اسأل` was waiting |
| X017 | module not found for `استخدم` |
| X018 | condition is not صح/خطأ nor the whole number 1 or 0 (no other truthiness: `إذا ٥` is an error) |
| X019 | `توقف`/`تابع` outside a loop, `أرجع` outside a function |
| X020 | file error inside `ملفات` (only when not returned as فشل) |
| X023 | Python library used without the `python` feature (browser / default build) |
| X024 | Python raised an error / library could not be imported (Arabic name layer) |
| X025 | Arabic name not in the library file, or library never imported with `استخدم` (also `اقرأ_عنوان` / `اكتب_عنوان` in a file without `استخدم خطر`) |
| X026 | a native library function rejected its arguments |
| X027 | a value does not fit the width (`ضيّق`, a write into a buffer); never a silent wrap (decision 09) |
| X028 | a buffer used after `حرّر` (read, write, length, iteration, a second `حرّر`) |
| X029 | the memory limit of `--ذاكرة` was passed, or a reservation the machine cannot give |

Parser codes: P001.. chosen by the parser lane; document them in a table at the top of parser.rs.
Key teaching cases: missing `:` after إذا/طالما/لكل/دالة/نوع/طابق header; `=` used where `==` meant in a
condition; missing closing bracket (point to the opening one); unexpected indent; empty block; `ليكن`
with a list pattern (help: use طابق); `else` without `إذا`.

Decision 09 (memory and low-level control), where the code lives: `stdlib/mem.rs` (the libraries `بتات` and `ذاكرة`, the buffer value
`Value::Buf`, the limit and its safe points), `main.rs` (the counting allocator, `--ذاكرة`, `--تقرير`, `--محاكاة`), `stdlib/arduino.rs`
(`عدّاد`, the registers of `استخدم خطر`), `codegen/arduino/low.rs` (the board side; refusals are `A008` for `ط64` and `A009` for what a
static buffer cannot do). A register access on the computer without `--محاكاة` is reported as X023 (the library is not available here).

## Laws and examples (`قانون` / `مثال`)

Contracts (`يشترط` / `يضمن`, `src/verify/`) live inside the function and also run (X021 / X022). Laws and examples are the other kind:
written beside the function, for `lang0 تحقق` only. A normal run, the VM, the Python and Arduino converters and the formatter's
AST check treat them as no-ops (`StmtKind::Law` / `StmtKind::Example`, parsed at top level only; `قانون` and `مثال` are contextual
words from `كلمات.txt`: `ctx.law`, `ctx.example`, so they stay ordinary names anywhere else).
The x64 compiler (`نهج-بنهج/توليد_x64.nahj`, `بعد_القانون`) reads them the same way, refuses the badly written ones and emits nothing.

```
قانون معدل_بين على ط32          -- header: the function, optional width (a name of `stdlib::mem::width_code`)
    يشترط أ لا يزيد عن ب         -- extra assumptions, on top of the function's own `يشترط`
    يضمن النتيجة لا تقل عن أ     -- one or more claims; parameters of the function and `النتيجة` are the only names

مثال معدل_بين 2 مع 4 = 3         -- an expression, `=`, its expected value
```

* **A law is a second `يضمن` of the function, proved in other numbers.** `verify::gen::generate` copies the function, adds the law's
  `يشترط` and replaces its `يضمن` by the law's, and runs the normal forward symbolic execution. The function's own `يضمن` is not
  re-proved by a law. Result: an `FnVcs` with `law: Some(LawInfo)` (key `%قانونN`, so no function depends on it), rendered as
  «✓ قانون ... مبرهن لكل المدخلات» or «✗ قانون ...: ينكسر الوعد ...» with the counterexample (`عند:`), what the two sides of the
  failed comparison came to (`قيمة «النتيجة» = ...، وقيمة «أ» = ...`) and the position of the claim.
* **Without a width** the law is about the same unbounded integers as every contract (calls to other functions are modular).
* **With a width** (`على ط8|16|32|64` unsigned, `ص8..ص64` signed, the names of the `بتات` library) `Gen::bv` is set: every number is
  `(_ BitVec n)`, `+ - ×` and unary minus wrap (`bvadd bvsub bvmul bvneg`, like `لف ق إلى "ط32"`), comparisons are `bvult/bvslt...`,
  `//` and `%` are `bvudiv/bvurem` (unsigned) or the floor forms of `bvsdiv/bvsrem` (signed, the interpreter's semantics), `^` with a
  literal exponent is repeated `bvmul`. A zero divisor stays an obligation. Literals outside the range, loops, calls, lists and
  `مطلق` are «تعذّر التحقق» (straight-line arithmetic only). Z3's `#xffffffff` is decoded back to a number with `Bv::decode`.
  The proof is about the written code computed in that width: nothing makes the real program wrap; the law says what happens if the
  numbers are `ط32` (a buffer element, a register, a port to C or Arduino, the 32-bit `ESP32` side).
* **Examples** (`verify/examples.rs`) run in a fresh interpreter that has only the definitions (functions, types, enums, `رياضيات` /
  `بتات`, and the constants made of plain values); no top-level statement runs, output goes nowhere, an example whose code is impure
  (`purity`) is «لم يُشغَّل», an error shows its X code, and a watchdog ends the command if one never finishes (30 s). They need no
  solver: `lang0 تحقق` runs them first and, when Z3 is missing, still runs them and fails only if the file also has clauses or laws.
  `lang0 اختبر` (random contract tests) does not run them, and `افحص` is static, so `تحقق` is where examples are checked.
* Parser errors: P041 (unknown width, a law without `يضمن`, a line in a law that is not a clause).

## Semantics

What a program may write is in `SYNTAX.md` (the only list of words, statements and builtins; the words themselves are the rows of
`كلمات.txt`). This section is what every engine must agree on.

- **Dynamic at runtime.** Names have no written types; a wrong kind of value is X002 where it is used.
- **Value semantics everywhere.** Assignment, argument passing and capture copy *logically*. Use
  `Rc` + `Rc::make_mut` (copy-on-write) for List/Dict/Struct/Str payloads so copies are O(1) until
  mutated. A function can never change a caller's variable except via its return value, or as an in-out place
  (`عدّل` functions and methods, whose first argument is written back).
- **Bindings:** `ليكن` may be assigned again, `ثابت` may not (X007). Re-binding the same name in the same scope is
  allowed. Block scopes: each indented block is a scope. `ليكن X = ...` (or `اجعل`) where an ENCLOSING block of the same
  function (or of the same top-level body) already declared a mutable `X` assigns to it, exactly as `X = ...` does: it is
  rewritten to an assignment right after parsing (`parser/implicit.rs`), so every engine and converter sees the same tree. A
  function starts a fresh scope; a constant is never assigned (`قرارات/13-ليكن-داخل-كتلة-يسند.md`).
- **Functions:** `عرّف` definitions are hoisted within their block (mutual recursion works).
  Named functions see the enclosing scope's names *by lookup at call time for globals* and
  *captured by value* for locals. Lambdas `س يعطي تعبير` capture by value, when they are
  created, the nearest visible binding of each name (a local before a global of the same name).
  A function without `أرجع` gives `فراغ`. Parameters after a preposition may have defaults.
- **Conditions must be منطقي** (X018). The whole numbers 1 and 0 stand for صح and خطأ in boolean contexts only (`إذا`,
  `طالما`, contracts, `التي`, `و`/`أو`/`ليس`, whose results are always منطقي); printing and equality do not change.
  `و`/`أو` short-circuit. `ليس` negates.
- **Numbers:** `صحيح` is unbounded: `Value::Int(i64)` when it fits, `Value::Big(Rc<BigInt>)` beyond (built ONLY by `Value::from_big`, which narrows; all arithmetic lives in `src/num.rs`, used by the interpreter, the VM slow path and the native libraries). A result over `num::MAX_BITS` (1,000,000 bits) is X004, refused BEFORE a product or power is computed when the overflow is certain. `/` always returns عشري (exactly rounded, also above 2^53). `//` floor division
  (ints -> int). `%` modulo (sign of divisor, like Python). `^` power: int^non-negative int -> int
  (checked), otherwise float. Mixed int/float -> float. Comparisons across int/float allowed.
- **Strings:** UTF-8, immutable values. `طول` counts grapheme clusters (letter + harakat = 1), use
  `unicode-segmentation`. A position gives a 1-grapheme string. `+` concatenates strings only. `*` with صحيح repeats.
- **Equality:** `يساوي` is deep structural. Different types are simply unequal (not an error).
  Order comparisons on different non-numeric types -> X002.
- **Positions:** 1-based for lists, strings and buffers (`عنصر 1 من ق` is the first); the last is `عنصر (عدد ق) من ق`; there
  is no counting from the end: 0, a negative position and a position beyond the end are X005 (a written `ق[0]` / `ق[-1]` is P048). `لكل س من A إلى B` includes both ends and never counts down.
- **Dicts:** insertion-ordered; keys must be صحيح/نص/منطقي. `قيمة K من D` on a missing key -> X006.
- **Result/Option:** built-in enums `نتيجة` = `نجاح` | `فشل` and `خيار` = `بعض` | `لا شيء`. `حاول X`: on نجاح/بعض the inner value;
  on فشل/لا شيء it returns that from the current function; at top level it stops the program with X012 (with the failure text).
  `X عند الفشل Y` gives Y instead.
- **Types:** `نوع طالب له اسم و علامة` is a struct type; `طالب له اسم "سامي" و علامة 70` makes a value (all fields, any order). A field is
  read and written by its name before the value (`علامة الطالب`). Inside the methods the receiver is `ال` + the type name; `عدّل` methods change it.
- **Enums:** `نوع شكل إما دائرة لها نق أو مربع له ضلع`. A variant without fields is a value.
- **Match:** `حسب` tries the cases in order. No case matched -> X011.
- **Modules:** `استخدم أدوات` loads `أدوات.nahj` (or `أدوات.نهج`) from the importing file's directory (normalized name match) and runs it once.
  Missing -> X017.
- **Packs** (cargo feature `packs`, part of `tools`; `src/packs.rs`): a one-word `استخدم NAME` also finds
  `حزم/NAME/NAME.nahj` (beside the importing file, in the pack folder the importing pack sits in, beside the executable).
  The user's own `NAME.nahj` wins; a pack wins over a Python library name. At most 48 KB; problems are X017. When a
  pack and another module bring the same name into one file it is X017 (top level only); between the user's own files
  and built-in modules the later import still wins.
  **Not known to:** the web (the core is built without the feature), `تحقق`, the Python translation and Arduino.
- **Paths** of the file functions are relative to the main program file's directory.
- **Recursion limit** X015 instead of crashing (an explicit depth counter; the interpreter runs on a thread with a big stack).

## Printing (display) rules

Digits are Western (0-9 and `.`) unless `config::DEFAULT_DIGITS` says otherwise; Arabic digits are accepted in sources.
- صحيح: `123`, `-5`. عشري: integral -> `2.0`; otherwise the shortest round-trip (`0.1`).
- نص: raw in `قل`; quoted `"..."` inside a list, dict or struct. منطقي: `صح` / `خطأ`. Unit: `فراغ`.
- قائمة: `[1، 2، 3]` (Arabic comma + space). قاموس: `{"أ": 1، "ب": 2}`.
- struct: `طالب له اسم "علي" و علامة 90`. enum: `نجاح 5`, `فشل "ما زبط"`, `لا شيء`, `ممزوج له نسبة 2`. A function: `<دالة>` or `<دالة الاسم>`.
- `قل` joins its items with one space and ends with a newline.

## Build and machine rules

- `CARGO_BUILD_JOBS=3`, use `timeout` on every cargo command, never leave processes running.
- At most two lanes compile at the same time.
- Each lane works in its own git worktree under `.worktrees/<lane>` on branch `lane/<lane>`; the main
  session merges. Touch only the files your lane owns; if a contract (token.rs / ast.rs) seems
  wrong, stop and report instead of changing it.
- Dependencies: keep minimal. Allowed now: unicode-normalization, unicode-segmentation, indexmap.
- Done = `cargo test` green, `cargo clippy` not required yet, commit on your branch with a clear message.
