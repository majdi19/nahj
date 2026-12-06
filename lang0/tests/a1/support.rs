//! Helpers shared by the stage-A1 acceptance tests. Included with `#[path = "a1/support.rs"] mod support;`.
//!
//! The reference values come from Python 3, so most tests start a script from `tests/a1/` with the `lang0` binary of this
//! cargo run (`LANG0_BIN`). A script exits 0 = pass, 1 = a real failure, 2 = the harness cannot run (a missing engine, node,
//! lang0.wasm...). Both 1 and 2 fail the test: nothing in here passes silently because something was missing.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn a1_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("a1")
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
    panic!("python 3 not found: the stage-A1 tests take their expected values from it. Put python on PATH.");
}

/// Runs `tests/a1/<script>` and panics (with the script's output) unless it exits 0.
pub fn run_script(script: &str, args: &[&str]) {
    let out = Command::new(find_python())
        .args(["-X", "utf8"])
        .arg(a1_dir().join(script))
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

/// `--wasm-count N` when A1_WASM_COUNT is set (the one cut decision page 01 allows: 1000 instead of 10000 on wasm).
pub fn wasm_count_args() -> Vec<String> {
    match std::env::var("A1_WASM_COUNT") {
        Ok(n) if !n.trim().is_empty() => vec!["--wasm-count".to_string(), n.trim().to_string()],
        _ => vec![],
    }
}
