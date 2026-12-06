//! Acceptance tests for supported language and tooling behavior.
//! Script: `tests/accept/review09.py` (see its docstring for what the page does not decide). Item 8 and 11 stay written, not fixed.
//! The self-check needs no binary. The Arduino group needs the tools build: `cargo test --features tools --test acc_review09`.
//! Item 12's cargo wiring of accept30 (`acc_30.rs`) cannot be tested from outside; the Python error types it needs are tested in `generated_python`.

#[path = "accept/support.rs"]
mod support;

#[test]
fn self_check() {
    support::run_script("review09.py", &["--self-check"]);
}

#[test]
fn interpreter() {
    support::run_script("review09.py", &["--only", "host", "--engines", "interp"]);
}

#[test]
fn vm() {
    support::run_script("review09.py", &["--only", "host", "--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn generated_python() {
    support::run_script("review09.py", &["--only", "py"]);
}

#[cfg(feature = "codegen-arduino")]
mod arduino {
    use super::support;

    fn item(i: &str) {
        support::run_script("review09.py", &["--only", "arduino", "--item", i]);
    }

    #[test]
    fn i2_buffer_names_in_scopes() {
        item("i2");
    }

    #[test]
    fn i3_register_words_and_widths() {
        item("i3");
    }

    #[test]
    fn i6_platformio_fwrapv() {
        item("i6");
    }

    #[test]
    fn i7_integer_of_a_long() {
        item("i7");
    }

    #[test]
    fn i10_constant_buffer_and_no_arg_call() {
        item("i10");
    }
}
