# Reference docs source («الدليل»)

ONE source for the in-editor guide, the future website and the PDF.
Files: `lang0/docs/ref/*.md`, one file per topic (`كلمات.md` for keywords, `أرقام.md`, `نصوص.md`, `قوائم.md`, `قواميس.md`, `ملفات.md`, `أخطاء.md`, `أنواع.md`, `أردوينو.md`, `براهين.md`...). Python-library names come automatically from `lang0/pylib/*.txt` (no duplication).

Each entry is a level-2 heading followed by fixed fields, in this exact shape:

```
## متوسط
- النوع: دالة
- الصيغة: `متوسط القائمة`
- الشرح: بترجع معدل أرقام القائمة (مجموعها / عددها).
- متى تستعملها: لما بدك معدل علامات أو قراءات.
- كلمات البحث: معدل، وسط، average، mean
- مثال:
```نهج
ليكن علامات = قائمة 70 و 80 و 90
اطبع متوسط العلامات
```
- الناتج:
```
80.0
```
```

Rules:
- `النوع` ∈ {كلمة, دالة, ثابت, نوع, وحدة, عبارة}.
- Simple Levantine-friendly Arabic, one or two short sentences; the example must be SMALL (≤ 6 lines) and must actually run with `lang0` and print exactly `الناتج`.
- `كلمات البحث` lists intent words for «شو الدالة اللي بحتاجها؟» (Arabic synonyms, plus the English concept name so programmers coming from Python find it).
- User code docs: a comment block starting with `--- ` right above `عرّف` is the user's doc and shows in the guide too (implemented in the LSP/editor later).

Error pages (`أخطاء.md`): an entry may also carry `- أسباب شائعة:` (one line), and a corrected program: `- الحل:` (a ```نهج block) then `- ناتج الحل:` (its output block; leave it out when the program prints nothing).
Put `الحل` and `ناتج الحل` BEFORE `مثال` and `الناتج`: the test `a1_guide.rs` and the editor generator take the LAST code block as the example.
`python scripts/check_error_ref.py` runs every example (and every `الحل`) with the built `lang0` on both engines and compares with the page (`--file أخطاء.md` for one page; `--exe` or `$LANG0_EXE` for the binary).
`ملاحظات-رسائل-الأخطاء.md` is a page of notes without `## ` entries (confusing engine messages with a suggested text); it is not part of the guide.
