//! Acceptance 3.3 (29 November): joining text is linear: 200,000 joins take at most 2.5 times as long as 100,000, for the
//! `ن = ن + ...` loop (top level, function, in-out function). Timing tests: best of several runs, repeated rounds, ratio limit 2.5
//! (see `accept/concat_linear.py`). Run them alone on a quiet machine: `cargo test --release --test acc_concat -- --test-threads=1`.

#[path = "accept/support.rs"]
mod support;

#[test]
fn self_check() {
    support::run_script("concat_linear.py", &["--self-check"]);
}

#[test]
fn text_joining_is_linear_on_the_interpreter() {
    support::run_script("concat_linear.py", &["--engines", "interp"]);
}

#[test]
fn text_joining_is_linear_on_the_vm() {
    support::run_script("concat_linear.py", &["--engines", "vm"]);
}
