//! Stage A1, criterion 4 (decision page 02, «الكود القديم»): the old-code warning.
//!
//! Before the change `لكل س من 10 إلى 1` counted down; now it is empty. The compiler must WARN (not fail), under the line, with a
//! ready correction, in exactly two situations:
//!   1. both bounds are written numbers and a > b                       `لكل س من 10 إلى 1`
//!   2. the start is not a written number and the end is a written number <= 1     `لكل س من ن إلى 1`   (loop_mutate.l0)
//! and stay silent for everything else (ascending literals, a descending word, variables at both ends, an end above 1, text in
//! comments and strings, other loops). `tests/a1/warn_cases.py` holds 9 must-warn and 16 must-stay-silent programs and reads the
//! warnings the way the editor does: `--json` on the CLI (interpreter and VM) and the `diags` of wasm `run` and `check`.
//! Only stable properties are asserted (severity, the header line, a code, a message and a `suggestion`; the suggestion of
//! situation 1 names the descending word): the page leaves the code and the wording open.

#[path = "a1/support.rs"]
mod support;

#[test]
fn warn_cases_self_check() {
    support::run_script("warn_cases.py", &["--self-check"]);
}

#[test]
fn old_code_warning_interpreter() {
    support::run_script("warn_cases.py", &["--engines", "interp"]);
}

#[test]
fn old_code_warning_vm() {
    support::run_script("warn_cases.py", &["--engines", "vm"]);
}

#[test]
fn old_code_warning_wasm() {
    if !support::wasm_wanted("old_code_warning_wasm") {
        return;
    }
    support::run_script("warn_cases.py", &["--engines", "wasm"]);
}
