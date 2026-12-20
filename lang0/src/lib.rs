//! lang0: working codename for an Arabic-first general-purpose language.

#[macro_use]
pub mod words;

#[cfg(not(target_arch = "wasm32"))]
pub mod arabic_term;
pub mod ast;
pub mod bundle;
#[cfg(any(feature = "codegen-python", feature = "codegen-arduino"))]
pub mod codegen;
pub mod config;
#[cfg(all(feature = "contract-tests", not(target_arch = "wasm32")))]
pub mod ctest;
pub mod diag;
/// The opt-in fast path (`--سريع`): types inferred, Rust emitted, `rustc -O`; the engine takes over when anything fails. Native only.
#[cfg(all(feature = "fast", not(target_arch = "wasm32")))]
pub mod fast;
#[cfg(feature = "fmt")]
pub mod fmt;
pub mod interp;
pub mod json;
pub mod lexer;
#[cfg(all(feature = "fmt", nahw))]
pub mod nahw_fmt;
pub mod lint;
pub mod nfkc;
#[cfg(live)]
pub mod live;
pub mod num;
#[cfg(feature = "packs")]
pub mod packs;
/// The folder of the shipped Python component, inside the program folder. At the crate root (not in `packs`): the bridge
/// (src/bridge.rs, every build) needs it, and `packs` is off in the default core build.
pub const PYTHON_DIR: &str = "python";
pub mod parser;
pub mod purity;
pub mod pylib;
#[cfg(feature = "words")]
pub mod rename;
pub mod repl;
pub mod seq;
#[cfg(index)]
pub mod seq_index;
#[cfg(not(target_arch = "wasm32"))]
pub mod repl_cli;
pub mod small_sort;
pub mod smap;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod value;
#[cfg(feature = "verify")]
pub mod verify;
pub mod vm;

#[cfg(target_arch = "wasm32")]
pub mod wasm;
#[cfg(all(target_arch = "wasm32", not(feature = "wasm-tools")))]
mod wasm_repl;

use std::io::{BufRead, Write};

use diag::Diagnostic;
use span::{FileId, SourceMap};

/// Program input/output, injectable for tests.
pub struct Io<'a> {
    pub input: &'a mut dyn BufRead,
    pub out: &'a mut dyn Write,
}

/// Lex, parse and run one file already added to `sm`.
pub fn run_source(sm: &mut SourceMap, file: FileId, io: &mut Io) -> Result<(), Vec<Diagnostic>> {
    let src = sm.get(file).text.clone();
    let prog = parser::parse(&src, file)?;
    interp::run_program(&prog, sm, file, io).map_err(|d| vec![d])
}

/// How a run went when the engine was chosen explicitly (see `run_source_with`).
pub struct RunInfo {
    /// true = the bytecode VM executed the program; false = the tree interpreter did.
    pub native_vm: bool,
    /// why the VM declined the program (only when it was requested and fell back)
    pub fallback: Option<String>,
}

/// Like `run_source`, with the engine chosen by the caller (used by tests and benchmarks).
pub fn run_source_with(sm: &mut SourceMap, file: FileId, io: &mut Io, use_vm: bool) -> (Result<(), Vec<Diagnostic>>, RunInfo) {
    let src = sm.get(file).text.clone();
    let prog = match parser::parse(&src, file) {
        Ok(p) => p,
        Err(d) => return (Err(d), RunInfo { native_vm: false, fallback: Some("parse error".into()) }),
    };
    let (r, native) = interp::run_program_mode(&prog, sm, file, io, use_vm);
    let fallback = if use_vm && !native { vm::last_fallback_reason() } else { None };
    (r.map_err(|d| vec![d]), RunInfo { native_vm: native, fallback })
}

/// The warnings of a file that parses (none when it does not: the errors are the news then). See `lint`.
pub fn warnings(sm: &SourceMap, file: FileId) -> Vec<Diagnostic> {
    // the player of a published page shows errors only: the whole of `lint` stays out of its module (it has a size budget)
    if cfg!(all(target_arch = "wasm32", feature = "lawha")) {
        return vec![];
    }
    let src = &sm.get(file).text;
    match parser::parse(src, file) {
        Ok(prog) => lint::warnings(&prog, src),
        Err(_) => vec![],
    }
}

/// Lex and parse only (for `افحص`).
pub fn check_source(sm: &SourceMap, file: FileId) -> Result<(), Vec<Diagnostic>> {
    parser::parse(&sm.get(file).text, file).map(|_| ())
}

/// The examples of a file, run without a solver; and whether the rest of the file (clauses, laws) does need one.
#[cfg(feature = "verify")]
pub fn check_examples_source(sm: &span::SourceMap, file: FileId) -> Result<(Vec<verify::examples::ExampleResult>, bool), Vec<Diagnostic>> {
    let prog = parser::parse(&sm.get(file).text, file)?;
    Ok((verify::examples::run(&prog, sm), verify::needs_solver(&prog)))
}

#[cfg(feature = "verify")]
/// Parse and prove the contracts of one file with the Z3 at `z3` (see `verify`).
pub fn verify_source(sm: &SourceMap, file: FileId, z3: &std::path::Path) -> Result<verify::Report, Vec<Diagnostic>> {
    let prog = parser::parse(&sm.get(file).text, file)?;
    Ok(verify::verify_program(&prog, sm, z3))
}
