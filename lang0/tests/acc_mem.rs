//! Acceptance 5 (29 November), page 09: bits, buffers, `حرّر`, memory limit and report, native run, Arduino. The scripts are in `tests/accept/mem_*.py`
//! (expected values written from the page BEFORE the code; see `accept/mem_README.md` for what the page does not decide).
//!
//! Written before the feature; every behaviour test is active.
//! The self-checks need no binary (they only check that the scripts are well formed and that their Python oracle is right).
//! The Arduino tests need the tools build: `cargo test --features tools --test acc_mem`. Each Arduino group is its own test, in the
//! cut order of the page («ط64/ص64 ← مخازن أردوينو ← عدّاد والمسجّلات ← --حجم»).

#[path = "accept/support.rs"]
mod support;

#[test]
fn self_check_bits() {
    support::run_script("mem_bits.py", &["--self-check"]);
}

#[test]
fn self_check_buffers() {
    support::run_script("mem_buffers.py", &["--self-check"]);
}

#[test]
fn self_check_limit() {
    support::run_script("mem_limit.py", &["--self-check"]);
}

#[test]
fn self_check_native() {
    support::run_script("mem_native.py", &["--self-check"]);
}

#[test]
fn self_check_arduino() {
    support::run_script("mem_arduino.py", &["--self-check"]);
}

// ---- 5.1 bits: interpreter and VM (the wasm and Python engines are not specified by the page for the bit operations)
#[test]
fn bits_interpreter() {
    support::run_script("mem_bits.py", &["--engines", "interp"]);
}

#[test]
fn bits_vm() {
    support::run_script("mem_bits.py", &["--engines", "vm"]);
}

// ---- 5.2 buffers and `حرّر`
#[test]
fn buffers_interpreter() {
    support::run_script("mem_buffers.py", &["--engines", "interp"]);
}

#[test]
fn buffers_vm() {
    support::run_script("mem_buffers.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn buffers_generated_python_refuses_with_t006() {
    support::run_script("mem_buffers.py", &["--engines", "py"]);
}

// ---- 5.3 memory limit and report
#[test]
fn limit_and_report_interpreter() {
    support::run_script("mem_limit.py", &["--engines", "interp"]);
}

#[test]
fn limit_and_report_vm() {
    support::run_script("mem_limit.py", &["--engines", "vm"]);
}

// ---- 3.2 / page 09 last line: native on the VM
#[test]
fn libraries_run_natively_on_the_vm() {
    support::run_script("mem_native.py", &["--engines", "interp,vm"]);
}

// ---- 5.4 Arduino (tools build), one test per cut group
#[cfg(feature = "codegen-arduino")]
mod arduino {
    use super::support;

    /// run one feature group of `mem_arduino.py` (`base` is what stays when time is short)
    fn group(name: &str) {
        support::run_script("mem_arduino.py", &["--only", name]);
    }

    #[test]
    fn base_int_long_shift_and_bits() {
        group("base");
    }

    #[test]
    fn w64_long_and_the_u64_error() {
        group("w64");
    }

    #[test]
    fn static_buffers_and_what_is_refused() {
        group("buffers");
    }

    #[test]
    fn counters_milli_and_micro() {
        group("counters");
    }

    #[test]
    fn registers_khatar_and_the_simulation_log() {
        group("registers");
    }

    #[test]
    fn size_report_or_tools_missing() {
        group("size");
    }
}
