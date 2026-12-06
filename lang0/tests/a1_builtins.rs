//! Stage A1, criterion 2 (decision page 01 «النسيان مخبّى»): EVERY builtin x a big positive and a big negative integer.
//!
//! `tests/a1/builtin_table.py` holds the table (one or more rows per builtin, expected values from Python 3 or an explicit
//! error code). Branches such as `_ =>` stop the compiler from complaining when a new integer representation is forgotten
//! in one builtin, so the safety net is this pair of tests:
//!   1. `every_registered_builtin_has_rows_in_the_table`: the registry (read from the real statics, not from a copy) must be
//!      a subset of `tests/a1/builtin_keys.txt`. Add a builtin, and this test fails until the table has rows for it.
//!   2. the table itself, on each engine.
//! Positions that need an i64 (index, repeat count, range bounds, pins) are the `POSITIONS:*` rows: a clear error, never a
//! truncated value. The Python engine needs `--features codegen-python`; the wasm engine needs node and a rebuilt lang0.wasm.

#[path = "a1/support.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;

fn add(set: &mut BTreeSet<String>, label: &str, fns: &[lang0::value::BuiltinFn]) {
    for f in fns {
        if !f.name.starts_with('%') {
            set.insert(format!("{label}:{}", f.name));
        }
    }
}

/// Every entry of the registry, as the same `TABLE:name` keys the Python table uses.
fn registry_keys() -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    add(&mut s, "GLOBAL", lang0::stdlib::GLOBAL_FNS);
    add(&mut s, "FILES", lang0::stdlib::files::FILES_FNS);
    add(&mut s, "ARDUINO", lang0::stdlib::arduino::ARDUINO_FNS);
    #[cfg(feature = "python")]
    add(&mut s, "PYTHON", lang0::stdlib::python::PYTHON_FNS);
    #[cfg(not(feature = "python"))]
    add(&mut s, "PYTHON", lang0::stdlib::pystub::PYTHON_STUBS);
    add(&mut s, "MATH", lang0::stdlib::math::MATH_FNS);
    // the native Python-library names: keyed by Python module path and attribute (the Arabic names live in pylib/*.txt)
    for m in &lang0::pylib::registry().modules {
        if lang0::stdlib::nlib::has_module(&m.py_path) {
            for attr in lang0::stdlib::nlib::names(&m.py_path) {
                s.insert(format!("NLIB:{}:{}", m.py_path, attr));
            }
        }
    }
    s
}

fn table_keys() -> BTreeSet<String> {
    let text = fs::read_to_string(support::a1_dir().join("builtin_keys.txt")).expect("tests/a1/builtin_keys.txt (run builtin_table.py --write-keys)");
    text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

#[test]
fn every_registered_builtin_has_rows_in_the_table() {
    let reg = registry_keys();
    let table = table_keys();
    assert!(reg.len() > 150, "the registry looks empty ({} keys): this test is reading the wrong thing", reg.len());
    let missing: Vec<&String> = reg.difference(&table).collect();
    assert!(
        missing.is_empty(),
        "{} builtin(s) have no row in tests/a1/builtin_table.py (add rows, then run `builtin_table.py --write-keys`): {missing:?}",
        missing.len()
    );
    let stale: Vec<&String> = table.difference(&reg).collect();
    if !stale.is_empty() {
        eprintln!("note: the table has rows for names that are no longer in the registry: {stale:?}");
    }
}

#[test]
fn table_self_check() {
    support::run_script("builtin_table.py", &["--self-check"]);
}

#[test]
fn builtin_table_interpreter() {
    support::run_script("builtin_table.py", &["--engines", "interp"]);
}

#[test]
fn builtin_table_vm() {
    support::run_script("builtin_table.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn builtin_table_generated_python() {
    // programs the transpiler refuses (T0xx) are skipped and counted, like in topy_diff
    support::run_script("builtin_table.py", &["--engines", "py"]);
}

#[test]
fn builtin_table_wasm() {
    if !support::wasm_wanted("builtin_table_wasm") {
        return;
    }
    support::run_script("builtin_table.py", &["--engines", "wasm"]);
}
