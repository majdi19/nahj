# lang0 surface syntax "نحو" (v0.1, provisional winner of the syntax bake-off)

Binding spec for the parser and interpreter lanes. Arabic rationale for Majdi: `../بدائل-الصياغة.md`.
Spellings below are normalized forms (harakat ignored: عرّف == عرف). All keyword spellings and
aliases live in `كلمات.txt`.

## Principles
- Arabic grammar carries structure: **iḍāfa = application** (`علامة الطالب` = field/method/function
  `علامة` applied to `الطالب`), **prepositions mark extra arguments** (`أضف الطالب إلى الطلاب`),
  **و separates items**, **ال marks a reference** to something already defined.
- Blocks by indentation only. **No `:`**, no `[]`, no `{}` in normal code, no underscores in docs.
- Western digits 0-9 in docs (the Arabic keyboard types them); ٠-٩ accepted.
- Comparisons in words; arithmetic with symbols `+ - * / %` and `^` (`*` and `/` are canonical: the formatter rewrites `×` to `*` and `÷` to `/`; both stay accepted as input).

## Names and the article ال
- `ليكن عمر = 18` defines `عمر` (mutable). `ثابت ط = 3.14` defines a constant (X007 on assignment).
- Decision 13: `ليكن NAME = ...` (or `اجعل`) of a name already defined in an enclosing block of the same function assigns to it, exactly like `NAME = ...`; it does not create a second variable. A name defined outside the function is still a new local there.
- «ليكن» is optional: `عمر = 18` defines `عمر` when no such name is visible, else assigns. The new name has the block
  scope of «ليكن». A new name close to a visible one runs, with the warning R004.
- «ليكن» (or its prose spelling «اجعل») of a name that an ENCLOSING block of the same function (or of the same top-level body) already
  declared does not declare a new variable: it assigns, exactly like `NAME = ...` (decision 13). So `اجعل ن = ن + ح` in a loop body
  adds to the outer `ن`. A function starts a fresh scope (a name that exists only outside it is declared again inside), the same
  block keeps redeclaring as before, and a constant is never assigned (an inner «ليكن» of a constant's name declares a new variable).
- Inside the value of «ليكن», outside parentheses and `إذا .. وإلا`, `و NAME =` (a single `=`) starts the next definition;
  every other «و» is the logical one (`و ب == 2`). That NAME must be new: a visible or repeated one is P044.
  `ليكن A و B` without a value is P042; `A و B = 1، 2` is P043.
- **Soft words (by position).** `مرات` / `مرة` are a keyword only right after the count of a `كرر` line; `نوع` `حالة` `كرر` only as the first word of a line;
  `توقف` `تابع` as the first word of a line, after `وإلا`, or as the one-line body at the end of an `إذا` / `طالما` line (`إذا س > 3 توقف`).
  Anywhere else they are ordinary names (`ليكن مرات = 3`, a parameter, a field, a loop variable, a text part `{مرات}`). The value words
  `صح خطأ لا قائمة قاموس نجاح فشل` stay reserved everywhere (P014 suggests a ready name: `نجاح_العملية`).
- **Spellings of a name.** `أ إ آ ٱ` are `ا`, `ة` is `ه`, `ى` is `ي`, and the harakat are ignored (the lexer drops all of them). The first spelling of a
  name in the file is its canonical one: any other spelling of it is read as that one, and the formatter writes the canonical one. Two
  DEFINITIONS in one scope (the file, or one `عرّف`) whose names differ only that way (`كرة` / `كره`) are the error P049. The words of the language are
  never folded (`علي` stays a name, never `على`), and texts and data never are (`"أمل" == "امل"` is false).
- References may be written with or without ال: lookup tries the exact name, then without a leading
  `ال`, then with `ال` added. So `العمر`, `عمر` both refer to `عمر`.
- **Application rule (purely syntactic):** an identifier that does NOT start with `ال`, is not a
  keyword, and is immediately followed by an atom-start token (identifier, number, string, `(`,
  `صح/خطأ`, `قائمة`, `نجاح/فشل/حاول`) is the HEAD of an application; its first argument is the
  next application/atom (right-nested: `اسم صاحب الكتاب` = اسم(صاحب(الكتاب))). An identifier
  starting with `ال` is never a head. Single letters (س، ن) are ordinary names.
- After the first argument, **prepositional arguments**: `PREP expr` repeated, PREP ∈
  {مع، إلى، من، على، في، عند، عن}. Each prep arg is parsed at additive level (no comparisons, no و;
  use parentheses for more). Application binds tighter than arithmetic: `مضروب ن - 1` = (مضروب ن) - 1;
  write `مضروب (ن - 1)`.
- **Comma and parentheses:** outside item contexts a comma before one more value means `مع`: `ناند صح، خطأ` (or `,`) =
  `ناند صح مع خطأ`. Parentheses right after the name may hold the whole list: `ناند(صح، خطأ)`; every comma at their
  level separates that call's arguments (a nested call needs its own parentheses). A parenthesised value without a comma
  is the one first argument, as before. In `اطبع` items, lists and fields a comma still separates items, so write
  `اطبع ناند(صح، خطأ)` there.
- Runtime resolution of `f x ...`: (1) if x is a struct/variant value whose type has field or method
  `f` -> field read / method call (receiver x); (2) else a user function/variable `f` in scope -> call;
  (3) else builtin `f`; else X001. A bare name that holds a zero-parameter function is called.

## Statements
| form | meaning |
|---|---|
| `ليكن NAME = expr` / `ثابت NAME = expr` | define variable / constant |
| `ليكن A = x و B = y` | several definitions on one line, left to right (`y` may use `A`) |
| `ليكن A و B = expr` / `A و B = expr` | one value for every name, computed once (`B` gets `A`'s value, exactly like `B = A`) |
| `PLACE = expr` | assign. PLACE = name (with/without ال) or field chain `علامة الطالب` |
| `اطبع expr (و expr)*` (old word `قل`) | print items joined by one space + newline; `اطبع` alone prints empty line |
| `إذا COND` block, `وإلا إذا COND` block, `وإلا` block | conditional |
| `طالما COND` block | while |
| `كرر EXPR مرات` (or `مرة`) block | repeat N times |
| `لكل NAME في EXPR` block | iterate list / string / dict keys |
| `لكل NAME من A إلى B` block | ascending inclusive integer range A..B; EMPTY when A > B (never counts down) |
| `لكل NAME من A نزولا إلى B` block | descending inclusive range A, A-1, .., B; empty when A < B (`نزولًا` with the fathatan is the same word; the formatter writes it with the fathatan; the word is reserved) |
| `توقف` / `تابع` / `أرجع [expr]` | break / continue / return |
| `عرّف NAME [PARAM] (PREP PARAM ['=' default])*` block | function; first PARAM optional. `،` / `,` stands for `مع`, and the parameters may be inside parentheses: `عرّف ف(أ، ب)` |
| `عدّل NAME PARAM (PREP PARAM ['=' default])*` block | function whose FIRST param is in-out: caller must pass a place; the final value is written back |
| `نوع NAME له FIELD (و FIELD)*` [block of عرّف/عدّل methods] | struct type (`لها` alias) |
| `نوع NAME إما VARIANT (أو VARIANT)*` | enum; VARIANT = `NAME [له/لها FIELD (و FIELD)*]` |
| `حسب EXPR` block of `حالة PATTERN` blocks and optional `وإلا` block | match |
| `دالة NAME` | the function itself; a bare name of a function without parameters calls it |
| `استخدم NAME` | import module (built-in, or NAME.nahj, or NAME.نهج). `NAME من MODULE` names the module: `ضعف 4 من أدوات`, `ط من أدوات` (it wins when two modules have the name) |
| `EXPR` | expression statement (calls like `كافئ المتأخر مع 5`, `أضف س إلى القائمة`) |

Inside a type's methods the receiver is named `ال` + type name (`الطالب`); `عرّف` methods may not
change it (X014), `عدّل` methods may, and their call site must be a place (variable/field chain).
Constructing: `طالب له اسم "سامي" و علامة 70` (fields by name, any order, all required).
Variants: `دائرة لها نق 2`, plain variant just `أحمر`.

## Expressions (precedence low -> high)
1. lambda: `NAME يعطي expr` (one param) — e.g. `رقم يعطي الرقم * 2`
2. `أو`
3. `و` (logical AND) — **except** in item contexts (اطبع items, struct fields, list items) where `و` separates
   items. In item contexts (list literals, `اطبع` items, struct fields, dict entries) the comma `،` (or `,`) is an exact
   synonym of the item-separating `و` (`قائمة 70، 85، 90 و 55`); never in logical contexts (there, between the arguments of
   a call, it means `مع`).
   A full stop `.` (or `۔`) outside strings, comments and numbers ends a statement like `؛` (`ليكن س = 5. اطبع س`); a trailing one is optional/ignored; `3.5` and `٣٫٥` stay decimals.
4. `ليس` prefix
5. comparison (non-associative), words: `يساوي`/`تساوي` (==), `لا يساوي`/`لا تساوي` (!=), `أكبر من`,
   `أصغر من`, `لا يقل عن`/`لا تقل عن` (>=), `لا يزيد عن`/`لا تزيد عن` (<=); also symbols `== != < > <= >=` (and `≠ ≤ ≥`, which the formatter rewrites);
   membership `ضمن` (`س ضمن القائمة`; negated `س ليس ضمن القائمة` or `ليس س ضمن القائمة`; `في` is not membership: X009 with the line written with `ضمن`)
6. `+ -`
7. `* × / ÷ %` (`//` floor division; `×` = `*`, `÷` = `/`)
8. unary `-`
9. `^` (right assoc)
10. postfix fallback `X عند الفشل Y` (Y if X is فشل/لا شيء, else unwrapped X) — parsed after a full app
11. application / atom, then optional relative clause:
    `X التي|الذي|الذين|اللواتي|اللتي PRED` = filter list X where PRED holds for each element e;
    PRED = `COMPARISON-OP additive` (e OP rhs), `NAME` (predicate function/method applied to e), or a function value between
    brackets applied to e: `ب التي (ن يعطي ن > 5)` (a bracketed value that is no lambda or name is refused with the way to write it).
    The clause attaches to the nearest noun phrase: `عدد العلامات التي لا تقل عن 80` = عدد(filter).
12. atoms: number (`3`, `3.5`, and the scientific `1e6`, `1.0e20`, `2.5e-3`, which are floats; Western digits in the exponent; the formatter keeps them as written), string `"..."` (`{expr}` interpolation still supported, and the code inside the braces may hold texts: `"أول: {"ا" + "ب"}"`, `"{ا + ""}"`, like PEP 701; escapes `\س` = `\n`, `\ج` = `\t`, `\\`, `\"`, `\{`, `\}`; in a string that starts like `C:\` the two Arabic letters stay error L008), `صح`, `خطأ` (alias غلط),
    name, `( expr )`, `نجاح X`, `فشل X`, `حاول X` (propagate failure = old ؟), `لا شيء`,
    list literal `قائمة A و B و C` / `قائمة فارغة` / `قائمة` + NEWLINE INDENT one item per line DEDENT,
    dict literal `قاموس "أ" هو 1 و "ب" هو 2` / `قاموس فارغ` / vertical form,
    `قائمة` / `قاموس` alone (end of the statement, `)`, `،`, `و`, or a preposition after it) is the empty one (the formatter writes `قائمة فارغة` / `قاموس فارغ`),
    constructor `NAME له|لها FIELD expr (و FIELD expr)*`; in a list of constructors a lone declared variant name after `و`
    (`قائمة دائرة لها نق 1 و نقطة`) is the next item: a field is a name followed by its value.
    A call may be written with brackets in every position (`مربع(4) + 1`, `ف(أ، ب)`): the commas stand for `مع`, or, for a function that
    has no `مع` slot, fill its slots (`عنصر(1، ق)` = `عنصر 1 من ق`; a user function in the order of its header; a built-in with several slots is refused with the line to write).
Comments: `--` or `#` to end of line.

### Arithmetic in words (قرارات/الحساب-بالكلمات.md)
Each form stands beside the symbol; the formatter keeps what was written.
`أس` and `**` = `^`; `زائد`/`ناقص` = `+`/`-` (binary only); `ضرب`/`تقسيم` = `*`/`/`.
`يساوي`/`تساوي` = `=` after a target at the start of a statement, after `ليكن`/`ثابت NAME`, and for a parameter default;
elsewhere it stays the comparison. Numbers 0..1999 may be words (`ثلاثمئة وخمسة وعشرون`; a glued `و` belongs to the number,
wrong order is P045). The operator words are contextual: a name the file defines wins in the whole file. A number word the
program defines as a name (`ليكن خمسة = 1`, `عرّف ألف`, a parameter, a field ...) is that name from the definition to the end of
the file, and still the number before it; the warning R005 marks the first definition (the x64 compiler prints no warnings).
The name is exact as written (`اربعة` is still 4 after `أربعة` is defined). A name a session already has wins in the later lines. An imported module may not define a number word (P046).

## Variants (accepted spellings) and the formatter

Majdi's rule: write comfortably in several natural forms; `lang0 نسّق ملف.nahj` (`fmt`, WASM export `format`)
rewrites a whole file to ONE canonical form. Three classes of variant:

- **spelling** (hamza, ta marbuta, harakat): accepted, the formatter unifies;
- **agreement** (masculine/feminine, singular/plural: `يقل`/`تقل`, `له`/`لها`, `مرة`/`مرات`, `ليكن`/`لتكن`):
  accepted and KEPT as written (it is grammar: «لتكن العلامات» is right and «ليكن العلامات» reads wrong);
- **synonym**: accepted, the formatter converts to the canonical word.

All are EXPLICIT lists in `كلمات.txt` (generated as `KEYWORDS`, `LINE_START_LET`, `CANONICAL_SPELLING`, `comparison_word`);
there is no generic stripping of و/ف (فشل، في، فارغة، وعد، ولد stay ordinary words).

| canonical | also accepted | class |
|---|---|---|
| ليكن | لتكن (kept); وليكن، فليكن، ولتكن، فلتكن as the FIRST word of a line (-> ليكن / لتكن) | agreement / synonym |
| أرجع، إذا، وإلا، إلى، أو، إما، خطأ | ارجع، اذا، والا، الى، او، اما، خطا (غلط) | spelling (غلط: synonym) |
| اطبع | قل | old word |
| استخدم | استعمل | synonym |
| حالة | حاله | spelling |
| التي | اللتي (الذي، الذين، اللواتي are agreement forms, kept) | spelling |
| عرّف، عدّل | عرف، عدل (with/without shadda or harakat) | spelling |
| أكبر من | اكبر من، أكثر من، اكثر من | spelling / synonym |
| أصغر من | اصغر من، أقل من، اقل من | spelling / synonym |
| لا يقل عن | لا تقل عن (kept); أكبر من أو يساوي، أكبر من أو تساوي (-> لا تقل عن); ليس أقل من، ليس أصغر من | synonym |
| لا يزيد عن | لا تزيد عن (kept); أصغر من أو يساوي، أصغر من أو تساوي؛ ليس أكثر من، ليس أكبر من | synonym |
| يساوي / لا يساوي | تساوي / لا تساوي (kept) | agreement |

Comparison phrases are recognised by the parser (`cmp_phrase`), so a name like `اكبر` that is not followed by `من` is
never touched, and `أكبر` stays the max builtin when used as a function.

**Rejections** (friendly errors): `وإذا` / `فإذا` -> P027 «إذا ولا وإلا إذا؟»; a bare `إلا` -> P028 (did you mean `وإلا`?).

**فاء الجواب** (one-line consequence): after `إذا COND` (or `وإلا إذا COND`) on the SAME line, one of four words
(`فأرجع` [`فارجع`], `فتوقف`, `فتابع`, `فاطبع` [`فقل`]) starts a one-statement block:
`إذا الباقي يساوي 0 فأرجع صح` = `إذا ...` + an indented `أرجع صح`. `فأرجع`/`فاطبع` take their usual arguments.
Only these four words; they are reserved words. Used elsewhere -> P026. A following `وإلا` line still chains.

**Formatter** (`lang0 نسّق ملف.nahj [--فحص]`): keyword/comparison words -> canonical (table above), 4-space indentation,
no trailing spaces, at most one blank line in a row, one final newline; comments, `،` vs `و`, a trailing `.` and agreement
forms are kept. Idempotent, and each run re-parses the result and compares the AST with the original (it refuses with F001
instead of changing meaning). Words inside `{...}` string interpolation are not rewritten.

## Patterns (after `حالة`)
literal (number, string, صح/خطأ) | `VARIANT` | `نجاح NAME` | `فشل NAME` | `بعض NAME` | `لا شيء` | `VARIANT NAME`
(binds the single payload / whole value). Fields of the matched variant are read via the scrutinee:
`حسب الشكل` / `حالة دائرة` / `اطبع نق الشكل`.

## Builtins (v0.1)
Output/input: `اطبع` (old: `قل`); `اسأل "سؤال"` prints the question on stdout without a newline -> line; **auto-converted to a number if the whole line is a number**.
Numbers: `مطلق`, `جذر`, `تقريب X [إلى N]`, `عشوائي من A إلى B`, `صحيح X`, `عشري X`, `نص X`.
Integers are unbounded (`Int(i64)` when small, a big integer otherwise; the result is the same number everywhere). The only limit is the SIZE of a result:
|result| above 1,000,000 bits (about 301,000 digits) is `X004`, decided BEFORE a power or a product is computed, so `10 ^ 10 ^ 10` stops at once.
`/` between integers is the exactly rounded quotient (also above 2^53); beyond the float range it is X004. Integer vs float comparison is exact.
An integer beyond the float range meeting a float (`عشري`, `جذر`, `+ 0.5`, ...) is X004, never infinity. Places that need an `i64` refuse a big integer with their own code, never X004 (which keeps ONE meaning, «result over the size limit»): a
position (`عنصر`, `احذف`, `ضع`) is X005 (out of range: no list has that many places); a repeat count, a loop bound, a digit count or a pin is X002
(the value does not fit the place); the native libraries report X026. Written big literals are fine (`اطبع 123456789012345678901234567890`).
The Arduino output keeps 32-bit integers and says so in a comment at the top of the file.
Collections (1-BASED positions everywhere, with no wrap-around: position 0 and a negative position are errors, the last element is `عنصر (طول X) من X`
or `X[طول X]`; a written `X[0]` / `X[-1]` is the error P048 with the corrected line, a computed one is X005 while running. `العنصر N من X` is the same word as `عنصر N من X`.
A loop `لكل ي من 1 إلى طول س - 1` that reads `س[ي]` leaves out the last element: the warning R008; the range of Nahj includes both ends, and `لكل عنصر في س` is better): `عدد X`/`طول X`, `مجموع`, `متوسط`, `أكبر`, `أصغر`
(of a list), `أول`, `آخر`, `عنصر N من X`, `مرتبة X`, `معكوسة X`, `يحتوي X على Y`,
`طبّق F على X` (map), filter via relative clause, `اجمع X مع "، "` (join strings).
Mutating (first place argument is written back): `أضف V إلى L`, `احذف N من L` (by position),
`رتّب L`, `اعكس L`, `ضع V في D عند K` (dict set; on a list or buffer K is a 1-based position; 0, a negative position and a position past the end are X005).
Dicts: `قيمة K من D` (X006 if missing), `مفاتيح D`, `قيم D`, `يحتوي D على K`.
Strings: `قسّم S عند SEP` (split, replace, contains/`ضمن`, starts and ends match whole letters/grapheme clusters only; CR|LF can be split; exception: in split, replace, contains and ends (not starts) a search text starting with a combining mark matches anywhere. The Python translation still counts code points: follow-up), `أسطر S`, `نظّف S` (trim), `استبدل S من A إلى B`,
`حروف S`, `يبدأ S مع X`, `ينتهي S مع X`,
`رقم_الحرف S` (the Unicode code point of a text of exactly ONE scalar, like Python `ord`; a letter with a haraka is 2 scalars: X002; `حروف` splits by grapheme, this by scalar),
`حرف_الرقم N` (the one-scalar text of code point N, like `chr`; N must be 0..1114111 and not 55296..57343, else X002).
Results: `نجاح`, `فشل`, `حاول`, `عند الفشل`, `نجح X` (bool).
Files (`استخدم ملفات` optional; always available): `اقرأ "path"` -> نتيجة نص, `اكتب S في "path"` -> نتيجة,
`ألحق S في "path"`, `موجود "path"`.
Internet (`استخدم إنترنت` required; native Windows only, elsewhere it answers `فشل`): `اجلب URL [مع خيارات]` -> نتيجة. Options is a dictionary: `"الطريقة"` (GET), `"الترويسات"` (dictionary), `"الجسم"` (text as is; a list or dictionary as JSON), `"المهلة"` (seconds, 30). Success holds a dictionary: `"الحالة"` (number; 404 is a response, not a failure), `"الترويسات"` (small-letter names), `"الجسم"` (UTF-8 text, up to 32 MiB).
Math constants: `ط` is a normal name the user may shadow -> provide `باي` and `ه` in module `رياضيات`.

## Memory and low-level control (decision 09)
Nothing here is a global name: the words appear with `استخدم بتات` / `استخدم ذاكرة` / `استخدم خطر`. An integer stays the unbounded
`صحيح`; a width shows only in an explicit operation or as the element width of a buffer. Width names are texts: `"ط8" "ط16" "ط32" "ط64"`
(unsigned) and `"ص8" "ص16" "ص32" "ص64"` (signed).
- **`استخدم بتات`**: `لف ق إلى "ط8"` (two's complement wrap), `ضيّق ق إلى "ط8"` (the same value, or X027), `بت_و أ مع ب`, `بت_أو`,
  `بت_فرق`, `بت_عكس أ`, `أزح_يسار أ مع ن` (X004 by the size limit, decided before the work), `أزح_يمين أ مع ن` (arithmetic),
  `بت أ عند ن` (0 or 1), `عدد_البتات أ`. Like Python on unbounded integers (a negative number is infinite two's complement). A negative
  count or bit number is X002. **Bit numbers start at 0** (hardware convention): the one exception to counting from 1.
- **`استخدم ذاكرة`**: `احجز 256 من "ط8"` makes a `مخزن`: fixed size, zeroed, elements stored at exactly their width. Read, write, length
  and iteration are the list words (`عنصر`, `ضع`, `عدد`, `لكل`; from 1; 0, a negative position and a position past the end are X005); a value
  that does not fit is X027; `أضف` / `احذف` are type errors. A negative size or one beyond the address space is X002; a reservation that
  fails is X029. A buffer is a VALUE like a list (logical copy, written in place while it has one owner; `عدّل` writes the caller's).
  It prints like a list of its elements; two buffers are equal when width and elements are.
- **`حرّر م`** (م a plain variable name; anything else X014, not a buffer X002): the name now holds «مخزن محرّر»; reading, writing,
  the length, iterating and a second `حرّر` are X028; copying, printing and comparing stay allowed. The memory goes when the last owner
  does (a copy, a closure's snapshot or a running loop keeps reading). Without `حرّر` the memory is released when the function ends.
- **Limit and report (command line, not in the browser)**: `--ذاكرة 64م` (units ك / م / ج, 1ك = 1024 bytes; a bare number is bytes;
  `--ذاكرة=64م` too): passing it is X029 and stops the program. The limit is soft: it is checked before the big operations (a buffer, a
  text or list repeat, a copy made by a write, reading a file) and at every loop round and call, so one operation can overshoot by the
  size of its result, and running out of the machine's own memory still ends the process. `--تقرير`: one line on stderr after the run
  (peak memory, alive at the end, time, engine), also when the program failed.
- **Board (`lang0 أردوينو`)**: integers are `int32_t`, and `int64_t` where `ط32`, `ص64` or a counter reaches (Int <- Long <- Float);
  `ط64` is A008. Shifts go through guarded helpers (a count >= the width is defined). A buffer needs a written constant size and becomes
  a static array, zeroed where it is defined; copying, passing, returning, `حرّر`, a negative position and a buffer in a recursive
  function are A009; a bad position or value prints a message and stops. `عدّاد "مللي"` / `عدّاد "مايكرو"` are `millis()` / `micros()`
  (on the computer: the sum of `انتظر`, micro = milli x 1000). `استخدم خطر` (needed in every file that uses them, never exported from a
  module) allows `اقرأ_عنوان ع مع "ط32"` and `اكتب_عنوان ق في ع مع "ط32"` (`volatile` accesses); without the line X025; on the
  computer X030, unless `--محاكاة`: a fake register space that prints every access (`مسجّل 0x1234 ← 255 (ط32)`; a read gives the last
  write, else 0). `lang0 أردوينو ملف --حجم` builds with PlatformIO and prints its RAM and Flash lines, or says the tools are missing.

```نهج
استخدم بتات
استخدم ذاكرة
ليكن م = احجز 4 من "ط8"
ضع (لف 300 إلى "ط8") في م عند 1
ضع (بت_أو 8 مع 1) في م عند (عدد م)
اطبع م
اطبع أزح_يسار (عنصر 1 من م) مع 4
حرّر م
```

## Display
Western digits by default now (config `DEFAULT_DIGITS = Western`, decimal point `.`), lists print as
`[1، 2، 3]`, strings inside collections quoted, booleans `صح`/`خطأ`, structs `طالب له اسم "سامي" و علامة 70` (`لها` when the type or variant name ends in `ة`, `ى` or `اء`),
variants `دائرة لها نق 2`, `نجاح 5`, `فشل "..."`, `لا شيء`.

## Python bridge (optional, cargo feature `python`; off by default)

### Arabic name layer (everything in Arabic, no English)
Data files `pylib/<python_module>.txt` (format: `pylib/README.md`) give Python libraries Arabic names; they are
embedded in every build (`src/pylib.rs`, list generated by `build.rs`), so a new file needs no code change.
```نهج
استخدم رياضيات
استخدم إحصاء
اطبع جذر 16 من رياضيات          -- explicit: «من M» selects library M even if a built-in has the same name
اطبع باي                         -- constants are plain names
ليكن علامات = قائمة 70 و 85 و 90 و 55
اطبع متوسط العلامات               -- bare name: used when no user name / built-in / method has it
اطبع انحراف العلامات من إحصاء
اطبع قوة 2 مع 10 من رياضيات      -- more arguments: repeated «مع»
```
- `استخدم NAME` where NAME is an Arabic library name (or alias, e.g. `رياضة`) imports the Python module and opens its
  Arabic names. Resolution order for `f x ...`: field/method of x, user names, نهج built-ins, then members of imported
  libraries (in import order). `f ... من M` (M an imported library) goes to the library first.
- Results are plain values (no `نتيجة`). A Python exception stops the program with X024 (message + the long form to
  catch it: `نادِ "sqrt" من رياضيات مع ...` returns `نتيجة`, which works with `حاول`/`عند الفشل`).
- Unknown Arabic name: X025 with «قصدك؟» from that library's file and the `نادِ "..." من M` hint. `من M` for a library
  never imported: X025. A library whose import fails (not installed): X024.
- A built-in نهج module with the same name (`رياضيات`) keeps working everywhere; with Python it additionally gets the
  Python names (`لوغثنائي`، `باي`...). A `NAME.nahj` file next to the program wins over a library of the same name.
- Without the cargo feature (default build, browser/WASM) `استخدم إحصاء` and `بايثون "x"` give X023: «المكتبة «...» من
  مكتبات بايثون، وبتحتاج نسخة نهج اللي فيها بايثون ... بالمتصفح لسا مش متاحة». The VM falls back to the tree interpreter
  (every program with `استخدم` already does).

### Low-level bridge
- `بايثون "math"` imports a module; `نادِ "sqrt" من م مع 16` calls an attribute (one `مع` per argument);
  `نادِ F مع ...` calls a callable object; `خاصية "pi" من م` reads an attribute.
- All three return `نتيجة`: a Python exception becomes `فشل "ValueError: ..."` (so `حاول` / `عند الفشل` work).
- Conversion by value: صحيح/عشري/نص/منطقي/قائمة/قاموس ⇄ int/float/str/bool/list/dict; `لا شيء` and فراغ -> None,
  `بعض x` -> x; None -> `لا شيء`; tuples -> قائمة. Dict keys must be صحيح/نص/منطقي.
- Integers of any size cross as big integers (up to the size limit); anything else (modules, instances) is an opaque value shown as `<كائن بايثون TYPE>`.
  Opaque objects are shared references, NOT copied: two names hold the same Python object, and mutation
  through one (e.g. `append`) is visible through the other. Lists/dicts crossing the bridge are copies.
- No keyword arguments yet; programs using it need a build with `--features python` and Python 3.14 on PATH.

## Verification (`lang0 تحقق ملف.nahj`, needs Z3; see `spikes/verify.md`)
- Contract clauses are indented lines right after a header, before the body. After `عرّف`: `يشترط COND` (precondition,
  any number) and `يضمن COND` (postcondition; the returned value is `النتيجة`, parameters mean their entry values).
  After `طالما` / `لكل`: `ثابت الحلقة COND` (loop invariant, any number) and `ينقص EXPR` (termination measure, optional).
  Otherwise they are ordinary words (`ينقص = 3` is an assignment); misplaced clause = P025.
- The interpreter checks `يشترط` / `يضمن` at runtime (X021 / X022); loop clauses are ignored when running.
- `تحقق` turns each function that has clauses into proof obligations (SMT-LIB2) and asks `z3 -in -smt2` (env `NAHJ_Z3`, or a
  `.z3-venv` up the tree). Answer per function: `✓ تحقق: الدالة X مُثبتة لكل الأعداد الصحيحة: «...»`, or `✗ الدالة X: ينكسر الوعد «...» عند: ن = -1، النتيجة = -1` with the clause's line.
- Supported subset: integers (unbounded) and booleans, `+ - × // %` (floor semantics, divisor != 0 is an obligation), comparisons,
  `و أو ليس`, `ليكن`/assignment, `إذا/وإلا`, `طالما`, `لكل س من أ إلى ب` and `لكل س من أ نزولا إلى ب` (an empty range is a normal case: no
  precondition on the bounds), `أرجع`, calls to functions of the same file (modular: only their clauses are used), `مطلق` (the builtin only
  when the file does not define its own `مطلق`), `اطبع` (its arguments are checked: divisions by zero and the preconditions of calls inside them).
  Lists and texts, small: `عدد X` / `طول X` of a parameter (a text, a list or a dictionary: only its length is modelled, so a text's
  length stays its number of grapheme clusters) or of a written text (counted at proof time the same way), and `عنصر N من X` of a
  parameter, which then is taken to be a list of integers (an assumption the report states); every read is an obligation that N is
  inside (1..length; X005 otherwise: nothing is counted from the end). A list may be passed where only the length is used. A written list of
  integers (`قائمة 1 و 2`, `قائمة فارغة`) is a list value; two lists of integers compare with `يساوي` / `لا يساوي` (same elements in the
  same order); a parameter compared with a written list is a list of integers. `لكل س في ق` over a list of integers (a parameter it walks
  over is taken to be one, an assumption the report states) walks a snapshot of the list: a hidden position `0 <= k <= عدد ق` at the head,
  `k < عدد ق` and `س = عنصر k+1 من ق` in a round, `k = عدد ق` after it; `س` is visible in the body only, so an invariant cannot name it,
  and neither can `ينقص` (it is read before the element exists). In those loop lines (only there, and only under `لكل … في`) the contextual
  name `المنجز` is the position: the number of rounds finished (0 on entry, between 0 and `عدد ق` at the head, one more after a round,
  `عدد ق` after the loop), so the current element is `عنصر (المنجز + 1) من ق` (the parentheses are needed: `من` takes the whole sum).
  It is not reserved: a variable, parameter, global or function `المنجز` / `منجز` of the program wins. Anywhere else (the body, after the
  loop, `يشترط`/`يضمن`, `طالما`, `لكل … من … إلى`) it is «تعذّر التحقق». A broken invariant shows «المنجز قبل الدورة = n»: n rounds were
  fine, the next one broke it. Order matters for guards: at the head a loop line is checked assuming only the lines ABOVE it, so a read
  like `مكان يساوي 0 أو عنصر مكان من ق يساوي هدف` goes after the line that keeps `مكان` inside the list. Comparing whole
  texts or dictionaries, returning a list, changing one (`أضف`...), `لكل` over a text or dictionary and writing to `س` stay «تعذّر التحقق».
  `عدّل` functions too: their in-out parameter is a variable of the body, and `يضمن` sees the entry values (as when running), so a
  contract cannot speak about the written-back value. A call passes a variable of the calling function for it (a field, an element or a
  global is «تعذّر التحقق»); after the call that variable keeps only its sort, the prover assumes nothing else about it (also inside a
  loop). The written-back value must certainly keep the parameter's sort (no text/decimal assigned, no `ليكن` of the same name).
  Anything else is reported «تعذّر التحقق».
- **Laws and examples** (top level, only `تحقق` looks at them; a normal run skips them): `قانون ف` (or `قانون ف على ط32`, widths `ط8 ط16 ط32 ط64`
  unsigned and `ص8 ص16 ص32 ص64` signed) followed by an indented block of `يشترط` lines (extra assumptions) and at least one `يضمن` line (the claims;
  the names are the function's parameters and `النتيجة`). `تحقق` proves the claims for ALL inputs, or prints the counterexample with what each
  side of the failed comparison came to. With a width the numbers are fixed-width and wrap (`+ - ×` and unary minus; `//` and `%` keep floor semantics);
  only straight-line code is supported there (no loops, calls, lists, `مطلق`, literals outside the width's range). `مثال ف 2 مع 4 = 3` is an
  example: `تحقق` runs the expression and says what came out when it is not the expected value (no solver needed; code with effects is not run).
- Names are resolved like the running program does (`Interp::lookup`: the written name, then its `ال` form; for each, a local, then the
  globals of the file, then built-in variants, built-in functions, built-in modules). A name that a top-level variable, assignment, type,
  variant, an `استخدم` or a built-in could also mean is never taken for the local or the user function the proof is about: «تعذّر التحقق».
  One exception: a top-level `ثابت NAME = 2` (an integer literal, optionally negative), bound once, never assigned, and nothing else of
  that name, is read as its number (`ثابت رسوم = 2` then `أرجع ن - رسوم` is proved). A local of the same name still wins.
  Default values are evaluated in the callee's scope. A callee's result is used only when every value it returns is certainly an integer
  or a truth value. A function's verdict also depends on the proofs of the functions whose `يضمن` it assumed (mutual recursion is fine).
- Inside `لكل س من أ إلى ب` the invariant sees `س` as the next iteration: at the head of the loop `أ <= س <= max(أ، ب + 1)`, in the body only
  `أ <= س <= ب`, and the invariant is checked at `س = أ` even when the range is empty; at exit `س = max(أ، ب + 1)`. Going down (`نزولا`):
  `min(أ، ب - 1) <= س <= أ`, body `ب <= س <= أ`, exit `min(أ، ب - 1)`. `توقف` / `تابع` / writing to the loop variable stay «تعذّر التحقق».
- A proved function comes with its assumptions: the program terminates, results stay within the X004 limit, loop bounds fit an i64, the parameters
  are integers or booleans (the type is inferred, so `ف(0.5)` is outside the proof), and the proof is not for Arduino (32-bit integers).

## Fast path (`--سريع`, cargo feature `fast`, part of `tools`; never in the wasm)

`lang0 --سريع ملف.nahj` (also `--fast`) infers the types of the program, emits Rust, compiles it with the user's own `rustc -O` and runs it; the output, the exit code and the diagnostics are the engine's (anything the fast path cannot do falls back to the engine, with one short note on stderr; `--اشرح` / `--explain` says why). Needs `rustc` on PATH. Details: `docs/المسار-السريع.md`.
