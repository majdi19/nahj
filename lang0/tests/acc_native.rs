//! Acceptance 3.2 (29 November): `نوع`, enums, `حسب`, short functions, `حاول`, `عدّل` and `استخدم` (Nahj module, native library) run
//! NATIVELY on the VM, and a program with all of them does not fall back to the interpreter. `accept/vm_native.py` explains how a native
//! run is detected from outside and specifies the one CLI flag: `--vm-report` (prints `native` or `fallback: REASON` on stderr).

#[path = "accept/support.rs"]
mod support;

#[test]
fn self_check() {
    support::run_script("vm_native.py", &["--self-check"]);
}

#[test]
fn interpreter_outputs_match_the_written_expectations() {
    support::run_script("vm_native.py", &["--engines", "interp"]);
}

#[test]
fn constructs_run_natively_on_the_vm() {
    support::run_script("vm_native.py", &["--engines", "interp,vm"]);
}
