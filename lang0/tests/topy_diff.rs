//! Differential test for the Nahj -> Python transpiler (`codegen::python`).
//!
//! For every golden case in `tests/cases/nahw/` and every `tests/fixtures/playground/*.l0` (Arduino and
//! Python-bridge examples are skipped on purpose) the program is transpiled, run with `python -I`
//! and compared with the Nahj interpreter: same stdout, and both succeed or both fail.
//! Programs the transpiler refuses (T0xx) are listed as "unsupported", not as failures.
//! Skipped silently when no `python` is found.

#![cfg(feature = "codegen-python")]

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

mod scratch_dir;
use scratch_dir::Scratch;

use lang0::codegen::python::{transpile_source, Options};
use lang0::span::SourceMap;
use lang0::Io;

/// Arduino / Python-bridge examples: no Python meaning.
const SKIP_EXAMPLES: &[&str] = &["10-", "11-", "12-"];

fn find_python() -> Option<String> {
    for c in ["python", "python3", "py"] {
        if let Ok(o) = Command::new(c).arg("--version").output() {
            if o.status.success() {
                return Some(c.to_string());
            }
        }
    }
    None
}

fn run_nahj(path: &Path, src: &str, input: &str) -> (String, bool) {
    let mut sm = SourceMap::new();
    let id = sm.add(path.to_string_lossy().to_string(), src.to_string());
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r.is_ok())
}

fn run_python(py: &str, code: &str, name: &str, input: &str, cwd: &Path) -> (String, bool) {
    let dir = Scratch::new("lang0_topy_diff");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.py"));
    fs::write(&file, code).unwrap();
    let mut child = Command::new(py)
        .args(["-I", "-X", "utf8"])
        .arg(&file)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn python");
    child.stdin.take().unwrap().write_all(input.as_bytes()).ok();
    let mut stdout = child.stdout.take().unwrap();
    let t = std::thread::spawn(move || {
        let mut b = vec![];
        stdout.read_to_end(&mut b).ok();
        b
    });
    let mut stderr = child.stderr.take().unwrap();
    let t2 = std::thread::spawn(move || {
        let mut b = vec![];
        stderr.read_to_end(&mut b).ok();
        b
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let out = t.join().unwrap();
    let _err = t2.join().unwrap();
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), status.map_or(false, |s| s.success()))
}

fn collect(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "l0"))
        .collect();
    v.sort();
    v
}

#[test]
fn python_output_matches_the_interpreter() {
    let Some(py) = find_python() else {
        eprintln!("topy_diff: python not found, skipping");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut cases = collect(&root.join("tests").join("cases").join("nahw"));
    // extra programs written for this test (no expected output files: the interpreter is the oracle);
    // `err_*` / `bad_*` ones are meant to fail in both.
    let extra = collect(&root.join("tests").join("topy_cases"));
    let extra_names: Vec<String> = extra.iter().map(|p| p.to_string_lossy().to_string()).collect();
    cases.extend(extra);
    let ex_dir = root.join("tests").join("fixtures").join("playground");
    let mut skipped_by_design: Vec<String> = vec![];
    if ex_dir.is_dir() {
        for p in collect(&ex_dir) {
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            if SKIP_EXAMPLES.iter().any(|s| n.starts_with(s)) {
                skipped_by_design.push(n);
            } else {
                cases.push(p);
            }
        }
    }
    let (mut identical, mut attempted) = (0usize, 0usize);
    let mut unsupported: Vec<String> = vec![];
    let mut failures: Vec<String> = vec![];
    for path in &cases {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        // the Python bridge needs the `python` cargo feature
        if src.contains("بايثون \"") || src.contains("مكتبة بايثون") {
            skipped_by_design.push(format!("{name}.l0"));
            continue;
        }
        let input = fs::read_to_string(path.with_extension("in")).unwrap_or_default();
        let mut sm = SourceMap::new();
        let id = sm.add(path.to_string_lossy().to_string(), src.clone());
        let code = match transpile_source(&sm.get(id).text, id, Options { contest: false, strict: name.starts_with("bad_") || name.starts_with("strict_") }) {
            Ok(c) => c,
            Err(d) => {
                let codes: Vec<&str> = d.iter().map(|x| x.code).collect();
                unsupported.push(format!("{name}: {}", codes.join(",")));
                continue;
            }
        };
        attempted += 1;
        let (nout, nok) = run_nahj(path, &src, &input);
        let expect_fail = name.starts_with("err_") || name.starts_with("bad_");
        if extra_names.contains(&path.to_string_lossy().to_string()) && nok == expect_fail {
            failures.push(format!("{name}: the interpreter {} (the test program itself is wrong)", if nok { "succeeded" } else { "failed" }));
            continue;
        }
        let cwd = path.parent().unwrap();
        let (pout, pok) = run_python(&py, &code, &name, &input, cwd);
        // contest programs also run in the Codeforces mode (empty prompts only)
        let contest_ok = if name.starts_with("contest_") {
            let c = transpile_source(&sm.get(id).text, id, Options { contest: true, strict: false }).expect("contest mode transpiles");
            let (cout, cok) = run_python(&py, &c, &format!("{name}_contest"), &input, cwd);
            if cout != nout || cok != nok {
                failures.push(format!("{name} (contest mode): nahj ok={nok} python ok={cok}
--- nahj ---
{nout}
--- python ---
{cout}
--- code ---
{c}"));
            }
            cout == nout && cok == nok
        } else {
            true
        };
        // strict mode must match too (it only adds checks)
        let strict_ok = if !name.starts_with("bad_") && !name.starts_with("strict_") {
            let c = transpile_source(&sm.get(id).text, id, Options { contest: false, strict: true }).expect("strict mode transpiles");
            let (sout, sok) = run_python(&py, &c, &format!("{name}_strict"), &input, cwd);
            if sout != nout || sok != nok {
                failures.push(format!("{name} (strict mode): nahj ok={nok} python ok={sok}
--- nahj ---
{nout}
--- python ---
{sout}
--- code ---
{c}"));
            }
            sout == nout && sok == nok
        } else {
            true
        };
        if nout == pout && nok == pok && contest_ok && strict_ok {
            identical += 1;
        } else {
            failures.push(format!(
                "{name}: nahj ok={nok} python ok={pok}\n--- nahj ---\n{nout}\n--- python ---\n{pout}\n--- code ---\n{code}"
            ));
        }
    }
    eprintln!("topy_diff: identical {identical}/{attempted} attempted; transpile refused: {unsupported:?}; skipped by design: {skipped_by_design:?}");
    assert!(failures.is_empty(), "{} of {} differ:\n\n{}", failures.len(), attempted, failures.join("\n\n"));
}
