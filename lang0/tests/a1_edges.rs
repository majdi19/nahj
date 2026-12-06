//! Stage A1, criterion 2 and «حسم الفجوات» item 3: the EDGE of the integer size limit (|result| <= 1,000,000 bits).
//! `tests/a1/edge_cases.py` checks 2^999999 accepted / 2^1000000 refused, the same edge for products and sums, the exact-length
//! cases where the certain pre-check does not decide, and 0 / 1 / -1 to a huge exponent, on every engine against Python.
//! Generated Python checks `*` and `^` but not `+` and `-` (documented in the script, and skipped loudly there).

#[path = "a1/support.rs"]
mod support;

#[test]
fn edge_cases_self_check() {
    support::run_script("edge_cases.py", &["--self-check"]);
}

#[test]
fn edge_interpreter() {
    support::run_script("edge_cases.py", &["--engines", "interp"]);
}

#[test]
fn edge_vm() {
    support::run_script("edge_cases.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn edge_generated_python() {
    support::run_script("edge_cases.py", &["--engines", "py"]);
}

#[test]
fn edge_wasm() {
    if !support::wasm_wanted("edge_wasm") {
        return;
    }
    support::run_script("edge_cases.py", &["--engines", "wasm"]);
}
