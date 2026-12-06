//! Acceptance list of 29 November, section 1 «العيوب» (written BEFORE the code). Each table lives in `tests/accept/*.py` and runs on the four
//! engines (interpreter, VM, wasm, generated Python) through the CLI; expected values come from the spec or from Python.
//!   1.1 `مطلق -3`            abs_negative.py
//!   1.2 `التي` بشرطين        relative_clause.py
//!   1.3 `حاول` بالمستوى الأعلى toplevel_try.py
//!   1.4 `اسأل` والأصفار       ask_zeros.py
//!   1.5 X004 على + و - بالبايثون الناتج: acc_edge_addsub.rs
//! On the day they were written these fail on purpose (the known defects); see the report that came with them.

#[path = "accept/support.rs"]
mod support;

engine_tests!(abs_negative, "abs_negative.py");
engine_tests!(relative_clause, "relative_clause.py");
engine_tests!(toplevel_try, "toplevel_try.py");
engine_tests!(ask_zeros, "ask_zeros.py");
