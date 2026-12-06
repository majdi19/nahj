//! The Python bridge as an OPTIONAL component. The shipped `lang0.exe` is built without the `python` feature, so it imports no Python DLL
//! and runs on a machine with no Python. The bridge lives in a second executable of the same crate (`--features python,tools`),
//! `lang0-python.exe`, kept next to it. When the program uses the bridge and the component is there, `lang0.exe` hands the whole run to it
//! (same arguments; stdin, stdout, stderr and the exit code pass through). Otherwise the program runs here and the Python builtins end with
//! the coded Arabic diagnostic X023, which says whether the component or Python itself is missing.

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use lang0::lexer;
use lang0::pylib;
use lang0::span::FileId;
use lang0::stdlib::nlib;
use lang0::token::Tok;

#[cfg(windows)]
pub const COMPONENT: &str = "lang0-python.exe";
#[cfg(not(windows))]
pub const COMPONENT: &str = "lang0-python";

/// Exit codes of a process the loader could not start: DLL not found, entry point not found, bad image.
const LOADER_FAILURES: [u32; 3] = [0xC000_0135, 0xC000_0139, 0xC000_007B];

/// `python\lang0-python.exe` beside this executable (the shipped layout: the component with its own Python runtime in one
/// folder, so that runtime's DLL is the one the loader takes), else the component directly beside it (an installed Python).
pub fn component_path() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join(lang0::PYTHON_DIR).join(COMPONENT), dir.join(COMPONENT)].into_iter().find(|p| p.is_file())
}

/// Does this program (the main file only) use the Python bridge? Token-level, so words inside strings and comments do not count.
/// True for the low-level builtins, for `استخدم M` of a library that has no pure-Rust names, and for a name of a library that
/// is partly native when that name is one of the Python-only ones.
pub fn uses_bridge(text: &str) -> bool {
    let Ok(toks) = lexer::lex(text, FileId(0)) else { return false };
    // the registry is built only for a program that has an `استخدم` (it is large: it must not cost every start)
    let mut used: Vec<&pylib::PyModule> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match &t.tok {
            Tok::Ident(n) if matches!(n.as_str(), lang0::wp!(lib.python.import) | lang0::wp!(lib.python.call) | lang0::wp!(lib.python.attr)) => return true,
            Tok::Kw(k) if *k == lang0::config::Kw::Use => {
                if let Some(Tok::Ident(n)) = toks.get(i + 1).map(|t| &t.tok) {
                    if let Some(m) = pylib::registry().module(n) {
                        if !nlib::has_module(&m.py_path) {
                            return true;
                        }
                        used.push(m);
                    }
                }
            }
            _ => {}
        }
    }
    toks.iter().any(|t| match &t.tok {
        Tok::Ident(n) => used.iter().any(|m| m.member(n).is_some_and(|e| nlib::lookup(&m.py_path, &e.py).is_none())),
        _ => false,
    })
}

#[cfg(windows)]
mod os {
    extern "system" {
        pub fn SetErrorMode(mode: u32) -> u32;
    }
    /// Child processes inherit this: a missing DLL ends the child with an exit code instead of a Windows dialog.
    pub fn quiet_loader<T>(f: impl FnOnce() -> T) -> T {
        // SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX
        let old = unsafe { SetErrorMode(0x0001 | 0x0002) };
        let r = f();
        unsafe { SetErrorMode(old) };
        r
    }
}
#[cfg(not(windows))]
mod os {
    pub fn quiet_loader<T>(f: impl FnOnce() -> T) -> T {
        f()
    }
}

/// Hand the run to the component when the program needs it. `Some(code)` = it ran there (the code is the program's);
/// `None` = run here (no need, or no component, or Python could not be loaded: the hint for X023 is already set).
pub fn delegate(text: &str) -> Option<ExitCode> {
    if cfg!(feature = "python") || !uses_bridge(text) {
        return None;
    }
    let Some(exe) = component_path() else {
        lang0::stdlib::set_bridge_hint(1);
        return None;
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = os::quiet_loader(|| Command::new(&exe).args(&args).status());
    match status {
        Ok(s) => {
            let code = s.code();
            if code.is_some_and(|c| LOADER_FAILURES.contains(&(c as u32))) {
                // the loader refused it before any program line ran (nothing was printed or read): run here, with the Python message
                lang0::stdlib::set_bridge_hint(2);
                return None;
            }
            Some(match code {
                Some(0) => ExitCode::SUCCESS,
                Some(c) if (1..=255).contains(&c) => ExitCode::from(c as u8),
                _ => ExitCode::from(1),
            })
        }
        Err(_) => {
            lang0::stdlib::set_bridge_hint(1);
            None
        }
    }
}
