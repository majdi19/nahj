//! Bytecode compiler + stack VM: the default engine (programs, `--live`, the program part of a session, the browser).
//!
//! A program that uses anything outside the supported subset is detected at compile time and runs on the tree interpreter.
//! `--مفسّر`, `LANG0_VM=0` or the wasm export `set_vm(0)` select the tree interpreter. The lines typed in a session always use it.

pub mod compiler;
#[cfg(moves)]
pub mod liveness;
pub mod op;
#[cfg(memo)]
pub mod memo;
/// Which variables only ever hold numbers: native only (the browser build keeps its size; there every block variable is emptied)
#[cfg(not(target_arch = "wasm32"))]
pub mod scalar;
#[cfg(target_arch = "wasm32")]
pub mod scalar {
    pub fn key(_: &str) -> String {
        String::new()
    }
    pub fn number_only<'a>(_: &[&str], _: &'a [crate::ast::Stmt]) -> std::collections::HashSet<String> {
        Default::default()
    }
}
#[allow(clippy::module_inception)]
pub mod vm;

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;

/// 0 = not chosen (the VM, unless `LANG0_VM=0`), 1 = the VM, 2 = the tree interpreter.
static CHOICE: AtomicU8 = AtomicU8::new(0);
/// `--مفسّر`: the tree interpreter, whatever the default or `LANG0_VM` say.
static INTERPRETER: AtomicBool = AtomicBool::new(false);
static LAST_FALLBACK: Mutex<Option<String>> = Mutex::new(None);
/// Which engine ran the last program of this process: 0 = none (yet), 1 = the VM, 2 = the tree interpreter after a VM fallback,
/// 3 = the tree interpreter because it was the selected engine.
static LAST_ENGINE: AtomicU8 = AtomicU8::new(0);

pub(crate) fn record_engine(code: u8) {
    LAST_ENGINE.store(code, Ordering::Relaxed);
}

/// Did the bytecode VM run the last program (for `--تقرير`)?
pub fn last_native() -> bool {
    LAST_ENGINE.load(Ordering::Relaxed) == 1
}

/// The line `--vm-report` prints on stderr after a run: `native`, or `fallback: REASON`.
pub fn report_line() -> String {
    match LAST_ENGINE.load(Ordering::Relaxed) {
        1 => "native".to_string(),
        2 => format!("fallback: {}", last_fallback_reason().unwrap_or_else(|| "unknown".to_string())),
        3 => "fallback: the tree interpreter is the selected engine".to_string(),
        _ => "fallback: no engine ran (the program did not parse)".to_string(),
    }
}

/// Chooses the engine of this process: the VM (`--vm`) or the tree interpreter.
pub fn set_enabled(on: bool) {
    CHOICE.store(if on { 1 } else { 2 }, Ordering::Relaxed);
}

/// Selects the tree interpreter for this process (the `--مفسّر` flag). It wins over `--vm` and `LANG0_VM`.
pub fn set_interpreter(on: bool) {
    INTERPRETER.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    if INTERPRETER.load(Ordering::Relaxed) {
        return false;
    }
    match CHOICE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => std::env::var_os("LANG0_VM").map_or(true, |v| v != "0"),
    }
}

/// Why the most recent VM-mode run fell back to the tree interpreter (None = it ran natively).
pub fn last_fallback_reason() -> Option<String> {
    LAST_FALLBACK.lock().ok().and_then(|g| g.clone())
}

/// Test hook: writes the fallback record by hand (the session test uses it to prove that typed lines never consult the VM).
#[doc(hidden)]
pub fn record_fallback_for_tests(why: Option<String>) {
    record_fallback(why);
}

pub(crate) fn record_fallback(why: Option<String>) {
    if let Ok(mut g) = LAST_FALLBACK.lock() {
        *g = why;
    }
}
