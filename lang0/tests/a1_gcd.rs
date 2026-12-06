//! Fix round D: `قاسم` / `مضاعف` on operands of about 1,000,000 bits finish in about 2 seconds (Lehmer's algorithm), not minutes.
//! The thresholds are for an optimised build; the debug build used by `cargo test` is slower, so it gets a knowing multiplier.

#[path = "a1/support.rs"]
mod support;

fn slack() {
    if cfg!(debug_assertions) && std::env::var("A1_TIME_SLACK").is_err() {
        std::env::set_var("A1_TIME_SLACK", "25");
    }
}

#[test]
fn gcd_self_check() {
    support::run_script("gcd_cases.py", &["--self-check"]);
}

#[test]
fn gcd_interpreter() {
    slack();
    support::run_script("gcd_cases.py", &["--engines", "interp"]);
}

#[test]
fn gcd_vm() {
    slack();
    support::run_script("gcd_cases.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn gcd_generated_python() {
    support::run_script("gcd_cases.py", &["--engines", "py"]);
}

#[test]
fn gcd_wasm() {
    if !support::wasm_wanted("gcd_wasm") {
        return;
    }
    slack();
    support::run_script("gcd_cases.py", &["--engines", "wasm"]);
}
