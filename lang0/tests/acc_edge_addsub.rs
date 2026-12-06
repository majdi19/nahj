//! Acceptance 1.5 (29 November): generated Python applies X004 to `+` and `-` at the edge of the size limit.
//! `accept/edge_addsub.py` re-runs the addition/subtraction rows that `a1/edge_cases.py` skips on `py`, plus more edge rows, on every engine.

#[path = "accept/support.rs"]
mod support;

mod edge_addsub {
    use super::support;

    #[test]
    fn self_check() {
        support::run_script("edge_addsub.py", &["--self-check"]);
    }

    #[test]
    fn interpreter() {
        support::run_script("edge_addsub.py", &["--engines", "interp"]);
    }

    #[test]
    fn vm() {
        support::run_script("edge_addsub.py", &["--engines", "vm"]);
    }

    #[test]
    fn wasm() {
        if !support::wasm_wanted("edge_addsub::wasm") {
            return;
        }
        support::run_script("edge_addsub.py", &["--engines", "wasm"]);
    }

    #[cfg(feature = "codegen-python")]
    #[test]
    fn generated_python() {
        support::run_script("edge_addsub.py", &["--engines", "py"]);
    }
}
