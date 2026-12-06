//! Helpers shared by the acceptance drivers of 29 November (`tests/acc_*.rs`). Included with `#[path = "accept/support.rs"] mod support;`.
//!
//! Same contract as `tests/a1/support.rs`: a Python script under `tests/accept/` exits 0 = pass, 1 = a real failure, 2 = the harness
//! cannot run (missing engine, node, lang0.wasm...). Both 1 and 2 fail the test: nothing passes silently because something was missing.
//! The scripts drive the binary through the CLI only, so these files compile against any build of the crate.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn accept_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("accept")
}

pub fn lang0_bin() -> &'static str {
    env!("CARGO_BIN_EXE_lang0")
}

pub fn find_python() -> String {
    for c in ["python", "python3", "py"] {
        if let Ok(o) = Command::new(c).arg("--version").output() {
            if o.status.success() {
                return c.to_string();
            }
        }
    }
    panic!("python 3 not found: the acceptance tests take their expected values from it. Put python on PATH.");
}

/// Runs `tests/accept/<script>` and panics (with the script's output) unless it exits 0.
pub fn run_script(script: &str, args: &[&str]) {
    let out = Command::new(find_python())
        .args(["-X", "utf8"])
        .arg(accept_dir().join(script))
        .args(args)
        .env("LANG0_BIN", lang0_bin())
        .env("PYTHONUTF8", "1")
        .output()
        .unwrap_or_else(|e| panic!("cannot start python for {script}: {e}"));
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    match out.status.code() {
        Some(0) => eprintln!("{text}"),
        Some(2) => panic!("{script}: the harness cannot run. A missing engine is a failure, not a pass:\n{text}"),
        _ => panic!("{script} failed:\n{text}"),
    }
}

/// The wasm engine needs node and a lang0.wasm built from the branch under test (`web/build.sh`, or `LANG0_WASM`).
/// Returns false only when the caller opted out with A1_SKIP_WASM, and says so loudly.
pub fn wasm_wanted(test: &str) -> bool {
    if std::env::var("A1_SKIP_WASM").is_ok() {
        eprintln!("!!!!!! {test}: SKIPPED because A1_SKIP_WASM is set. The wasm engine is NOT covered by this run. !!!!!!");
        return false;
    }
    true
}

/// Four tests for a table script that takes `--engines`: `<name>_self_check`, `_interpreter`, `_vm`, `_wasm`, and
/// `_generated_python` (only with `--features codegen-python`).
#[macro_export]
macro_rules! engine_tests {
    ($name:ident, $script:expr) => {
        mod $name {
            use super::support;

            #[test]
            fn self_check() {
                support::run_script($script, &["--self-check"]);
            }

            #[test]
            fn interpreter() {
                support::run_script($script, &["--engines", "interp"]);
            }

            #[test]
            fn vm() {
                support::run_script($script, &["--engines", "vm"]);
            }

            #[test]
            fn wasm() {
                if !support::wasm_wanted(concat!(stringify!($name), "::wasm")) {
                    return;
                }
                support::run_script($script, &["--engines", "wasm"]);
            }

            #[cfg(feature = "codegen-python")]
            #[test]
            fn generated_python() {
                support::run_script($script, &["--engines", "py"]);
            }
        }
    };
}
