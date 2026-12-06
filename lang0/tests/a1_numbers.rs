//! Stage A1, criteria 1 and 2 (decision page 01): unbounded integers on all four engines.
//!
//! Written BEFORE the feature, from the decision pages. Every test drives the engines from outside (the `lang0` binary,
//! node + lang0.wasm, generated Python), so this file compiles against any build.
//!   - random arithmetic: 10,000 operations against Python (`tests/a1/gen_random_arith.py`)
//!   - `مضروب 30`, division by zero, `10 ^ 10 ^ 10` under 1 s, the largest integer printed under 2 s (`limits_cases.py`)
//!   - the VM must run the batches natively (not through the fallback to the tree interpreter)
//! The Python engine needs `--features codegen-python`; the wasm engine needs node and a rebuilt lang0.wasm
//! (A1_WASM_COUNT=1000 lowers wasm to 1,000 operations, the only cut the page allows).

#[path = "a1/support.rs"]
mod support;
mod scratch_dir;
use scratch_dir::Scratch;

use std::fs;

use lang0::span::SourceMap;
use lang0::Io;

#[test]
fn python_references_are_self_consistent() {
    support::run_script("gen_random_arith.py", &["--self-check"]);
    support::run_script("limits_cases.py", &["--self-check"]);
}

#[test]
fn random_arithmetic_interpreter() {
    support::run_script("gen_random_arith.py", &["--engines", "interp"]);
}

#[test]
fn random_arithmetic_vm() {
    support::run_script("gen_random_arith.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn random_arithmetic_generated_python() {
    support::run_script("gen_random_arith.py", &["--engines", "py"]);
}

#[test]
fn random_arithmetic_wasm() {
    if !support::wasm_wanted("random_arithmetic_wasm") {
        return;
    }
    let extra = support::wasm_count_args();
    let mut args: Vec<&str> = vec!["--engines", "wasm"];
    args.extend(extra.iter().map(|s| s.as_str()));
    support::run_script("gen_random_arith.py", &args);
}

#[test]
fn limits_interpreter() {
    support::run_script("limits_cases.py", &["--engines", "interp"]);
}

#[test]
fn limits_vm() {
    support::run_script("limits_cases.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn limits_generated_python() {
    support::run_script("limits_cases.py", &["--engines", "py"]);
}

#[test]
fn limits_wasm() {
    if !support::wasm_wanted("limits_wasm") {
        return;
    }
    support::run_script("limits_cases.py", &["--engines", "wasm"]);
}

type InProcess = (String, Result<(), Vec<&'static str>>, bool, Option<String>);

fn run_in_process(src: &str, name: &str, vm: bool) -> InProcess {
    let mut sm = SourceMap::new();
    let id = sm.add(name.to_string(), src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, info) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    let out = String::from_utf8_lossy(&out).replace("\r\n", "\n");
    let r = r.map_err(|d| d.iter().map(|x| x.code).collect::<Vec<&'static str>>());
    (out, r, info.native_vm, info.fallback)
}

/// The VM falls back to the tree interpreter for what it cannot compile, which would make every "vm" test above pass
/// vacuously. Plain arithmetic programs MUST run natively on the VM, and give exactly the expected lines (or the expected X-code).
#[test]
fn the_vm_runs_the_arithmetic_batches_natively() {
    let dir = Scratch::new("lang0_a1_emit");
    support::run_script("gen_random_arith.py", &["--emit", dir.to_str().unwrap(), "--count", "1500"]);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "l0"))
        .collect();
    files.sort();
    assert!(files.len() > 5, "no programs were emitted");
    let mut failures: Vec<String> = vec![];
    for path in &files {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        let expected_out = fs::read_to_string(path.with_extension("out")).ok().map(|s| s.replace("\r\n", "\n"));
        let expected_err: Option<Vec<String>> =
            fs::read_to_string(path.with_extension("err")).ok().map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect());
        for vm in [false, true] {
            let engine = if vm { "vm" } else { "tree" };
            let (out, r, native, fallback) = run_in_process(&src, &name, vm);
            if vm && !native {
                failures.push(format!("{name}: the VM did not run it natively (fallback: {fallback:?})"));
            }
            match (&expected_out, &expected_err, &r) {
                (Some(exp), _, Ok(())) => {
                    if &out != exp {
                        let at = out.lines().zip(exp.lines()).position(|(a, b)| a != b).unwrap_or(0);
                        failures.push(format!(
                            "{name} [{engine}]: output differs from line {}: got {:?}, expected {:?}",
                            at + 1,
                            out.lines().nth(at),
                            exp.lines().nth(at)
                        ));
                    }
                }
                (Some(_), _, Err(codes)) => failures.push(format!("{name} [{engine}]: failed with {codes:?}, expected the batch to run")),
                (_, Some(codes), Err(got)) => {
                    if !got.iter().any(|g| codes.iter().any(|c| c.as_str() == *g)) {
                        failures.push(format!("{name} [{engine}]: failed with {got:?}, expected one of {codes:?}"));
                    }
                }
                (_, Some(codes), Ok(())) => failures.push(format!("{name} [{engine}]: should have failed with one of {codes:?}")),
                (None, None, _) => {}
            }
        }
    }
    assert!(failures.is_empty(), "{} problems:\n{}", failures.len(), failures.join("\n"));
}
