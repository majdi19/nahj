//! Running Z3 as an external process (`z3 -in -smt2`). No Z3 crate: the compiler only emits SMT-LIB2 text.
//!
//! The binary, in this order: the env var `NAHJ_Z3` (or the old `NOON_Z3`); `z3` next to the executable or in a `z3/` folder next to it
//! (what `editor/build.ps1` installs); only when cargo runs us (`cargo run` / `cargo test` set `CARGO_MANIFEST_DIR` at
//! run time, never compiled in), a `.z3-venv` (`python -m venv .z3-venv && .z3-venv/Scripts/pip install z3-solver`)
//! found by walking up from the crate folder, the current directory or the executable; then `z3` on the PATH.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What Z3 said about one script (`check-sat` + `get-value`).
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Unsat,
    /// `sat` with the values of the requested constants, as (name, printed value).
    Sat(Vec<(String, String)>),
    Unknown(String),
}

fn candidates_in(dir: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for venv in [".z3-venv", ".venv-z3", "z3-venv"] {
        for sub in ["bin", "Scripts"] {
            for exe in ["z3.exe", "z3"] {
                v.push(dir.join(venv).join(sub).join(exe));
            }
        }
    }
    v
}

/// A Z3 shipped with the program: `dir/z3[.exe]`, else `dir/z3/z3[.exe]`.
fn beside(dir: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "z3.exe" } else { "z3" };
    [dir.join(name), dir.join("z3").join(name)].into_iter().find(|p| p.is_file())
}

/// The developer's `.z3-venv`, walking up from each start (cargo runs only).
fn dev_venv(starts: &[PathBuf]) -> Option<PathBuf> {
    starts.iter().flat_map(|s| s.ancestors().take(8)).flat_map(candidates_in).find(|c| c.is_file())
}

/// Locate a Z3 executable, or None.
pub fn find() -> Option<PathBuf> {
    // the new name first, then the old one (scripts that set it keep working)
    for var in ["NAHJ_Z3", "NOON_Z3"] {
        if let Ok(p) = std::env::var(var) {
            if !p.trim().is_empty() {
                return Some(PathBuf::from(p));
            }
        }
    }
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if let Some(p) = exe_dir.as_deref().and_then(beside) {
        return Some(p);
    }
    if let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") {
        let mut starts = vec![PathBuf::from(manifest)];
        starts.extend(std::env::current_dir().ok());
        starts.extend(exe_dir);
        if let Some(p) = dev_venv(&starts) {
            return Some(p);
        }
    }
    // on the PATH?
    let ok = Command::new("z3").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    ok.then(|| PathBuf::from("z3"))
}

/// Run one SMT-LIB2 script. `timeout_ms` bounds the solver.
pub fn run(z3: &Path, script: &str, timeout_ms: u32) -> Result<Answer, String> {
    let mut child = Command::new(z3)
        .args(["-in", "-smt2", &format!("-t:{timeout_ms}")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("لم يعمل برنامج التحقق في المسار {}. قد يعني هذا أنه غير مثبت. السبب: {e}", z3.display()))?;
    child.stdin.take().ok_or("Z3 stdin")?.write_all(script.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    parse_output(&text)
}

pub fn parse_output(text: &str) -> Result<Answer, String> {
    let text = text.trim_start();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    match first.trim() {
        "unsat" => Ok(Answer::Unsat),
        "sat" => {
            let toks = tokenize(rest);
            let mut pos = 0;
            let sx = parse_sx(&toks, &mut pos);
            let mut values = vec![];
            if let Some(Sx::List(items)) = sx {
                for it in items {
                    if let Sx::List(pair) = it {
                        if pair.len() == 2 {
                            // a name, or a term like `(seq.len v3)` written back the way it was asked
                            values.push((sx_text(&pair[0]), value_text(&pair[1])));
                        }
                    }
                }
            }
            Ok(Answer::Sat(values))
        }
        "unknown" | "timeout" => Ok(Answer::Unknown(first.trim().to_string())),
        other => Err(format!("أرسل برنامج الإثبات Z3 جوابًا لا تفهمه نهج: {other} {}", rest.lines().next().unwrap_or(""))),
    }
}

#[derive(Debug)]
enum Sx {
    Atom(String),
    List(Vec<Sx>),
}

fn tokenize(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' | ')' => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push(ch.to_string());
            }
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_sx(toks: &[String], pos: &mut usize) -> Option<Sx> {
    let t = toks.get(*pos)?;
    *pos += 1;
    if t == "(" {
        let mut items = vec![];
        while toks.get(*pos).map(|t| t.as_str()) != Some(")") {
            items.push(parse_sx(toks, pos)?);
        }
        *pos += 1;
        Some(Sx::List(items))
    } else {
        Some(Sx::Atom(t.clone()))
    }
}

/// An S-expression printed back with single spaces: `(seq.len v3)`.
fn sx_text(v: &Sx) -> String {
    match v {
        Sx::Atom(a) => a.clone(),
        Sx::List(items) => format!("({})", items.iter().map(sx_text).collect::<Vec<_>>().join(" ")),
    }
}

/// The elements of a sequence value: `(seq.++ (seq.unit 1) (seq.unit (- 2)))`, `(seq.unit 3)`, `(as seq.empty (Seq Int))`.
fn seq_items(v: &Sx) -> Option<Vec<String>> {
    let Sx::List(items) = v else { return None };
    match items.as_slice() {
        [Sx::Atom(op), x] if op == "seq.unit" => Some(vec![value_text(x)]),
        [Sx::Atom(op), rest @ ..] if op == "seq.++" => {
            let mut out = vec![];
            for r in rest {
                out.extend(seq_items(r)?);
            }
            Some(out)
        }
        [Sx::Atom(a), Sx::Atom(e), _] if a == "as" && e == "seq.empty" => Some(vec![]),
        _ => None,
    }
}

/// `(- 5)` -> `-5`, `true` -> `صح`, a sequence -> `[1، -2]` (the way the program prints a list).
fn value_text(v: &Sx) -> String {
    if let Some(items) = seq_items(v) {
        return format!("[{}]", items.join("، "));
    }
    match v {
        Sx::Atom(a) => match a.as_str() {
            "true" => w!(kw.true).into(),
            "false" => w!(kw.false).into(),
            _ => a.clone(),
        },
        Sx::List(items) => match items.as_slice() {
            [Sx::Atom(op), x] if op == "-" => format!("-{}", value_text(x)),
            _ => "؟".into(),
        },
    }
}
