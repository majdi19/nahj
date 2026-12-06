# Arabic name layer for Python libraries (data files)

One file per Python module: `lang0/pylib/<python_module>.txt` (e.g. `math.txt`, `numpy.txt`).
UTF-8, LF. Lines:

```
# comment
وحدة رياضيات = math            # module line: Arabic module name(s) -> Python import path (exactly one per file)
وحدة رياضة = math              # extra Arabic aliases for the module are allowed
دالة جذر = sqrt                # function: Arabic name -> Python attribute
دالة جذر تربيعي = sqrt         # NOT allowed: Arabic names are ONE word (use another line with another word)
ثابت باي = pi                  # constant / attribute (not called)
دالة متوسط = mean
```

Rules:
- Kinds: `وحدة` (module), `دالة` (callable), `ثابت` (non-callable attribute), `نوع` (class/constructor, callable).
- Arabic name = ONE word, letters only (no underscores, no digits, no Latin); harakat allowed but ignored.
  Prefer short, natural Modern Standard Arabic a 13-year-old understands (جذر، جيب، متوسط، وسيط، عشوائي).
- Python side = exact attribute name, verified to exist (`hasattr(module, name)`) in Python 3.14.
  Dotted paths allowed for submodules: `دالة اختر = random.choice` is NOT needed (same module); for
  e.g. numpy linear algebra use `دالة محدد = linalg.det`.
- No Arabic name may be reused inside one file for two different Python names.
- Avoid names that are نهج keywords: ليكن ثابت عرف عدل أرجع إذا وإلا طالما كرر مرات لكل في من إلى مع على عند عن
  توقف تابع نوع له إما أو و ليس حسب حالة استخدم صح خطأ اطبع قل حاول نجاح فشل قائمة قاموس يعطي ضمن التي لا يساوي يقل يزيد.
- Keep 15–60 entries per module: the functions a student/engineer actually uses.

Runtime semantics (implemented in `src/stdlib/python.rs` + `src/pylib.rs`):
- `استخدم رياضيات` imports the mapped Python module and makes its Arabic names callable:
  `جذر 16 من رياضيات` (explicit) or `جذر 16` (when the name doesn't clash with a نهج builtin or user name;
  نهج builtins and user names win). Extra positional args with `مع`. Constants: `باي من رياضيات` / `باي`.
- Unknown Arabic name -> Arabic error with «قصدك؟» suggestions from the module's file; English escape hatch:
  `نادِ "isqrt" من رياضيات مع 17`.
- Without the `python` feature (browser/WASM) the files are still compiled in, so the error says clearly
  that this library needs the desktop version, never a raw X001.

## Native names (no Python) — `src/stdlib/nlib/`
Many names of these files also exist as pure Rust: `رياضيات`، `إحصاء`، `عشوائي`، `وقت`، `تاريخ`، `حروف`،
`جيسون`، and the file helpers of `نظام`/`مسارات`. They work in the default build and in the browser.
- Order: native name first (even when the `python` feature is on, and Python is not even started);
  a name the native table lacks goes to Python only when the feature is on, otherwise error X023 that
  names it. `نادِ "..." من M` always goes to Python.
- The Arabic names are ONLY in the data files here: `nlib` tables are keyed by the Python attribute
  of the entry (`sqrt`, `path.join`). `tests/native_libs.rs` checks every native key has an entry.
- Results follow Python (ints stay ints: `متوسط` of 1 و 2 و 3 is 2). Differences are documented at the
  top of each `nlib/*.rs` file (random sequence differs, `خلط` returns a new list, `حول` keeps Arabic
  unescaped and takes an indent number, dates are structs `تقويم`/`موعد`/`وقت`, big ints stop at 64 bits).
- Native errors are X026 (Arabic message), not X024.
- Adding a name: implement it in the matching `nlib/*.rs` table, add a case to `tests/native_cases.inc`
  (expected values come from real Python).
