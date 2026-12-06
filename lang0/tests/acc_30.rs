//! The 30 acceptance programs of 29 November (`tests/accept30`): the same output on every engine.

#[path = "accept/support.rs"]
mod support;

#[test]
fn thirty_programs_interpreter_and_vm() {
    support::run_script("../accept30/run30.py", &["interp,vm"]);
}

#[test]
fn thirty_programs_wasm() {
    if support::wasm_wanted("thirty_programs_wasm") {
        support::run_script("../accept30/run30.py", &["wasm"]);
    }
}

#[cfg(feature = "codegen-python")]
#[test]
fn thirty_programs_generated_python() {
    support::run_script("../accept30/run30.py", &["py"]);
}
