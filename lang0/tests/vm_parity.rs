//! VM parity: the bytecode VM must behave exactly like the tree interpreter, on every suite, in every mode.
//!
//! The VM is the default; the tests also select each engine explicitly.
//! What is compared, per program, between `run_source_with(.., vm=false)` and `(.., vm=true)`:
//!   stdout, the rendered diagnostics, and the `--json` report (which carries ok/error, code, line, column of every diagnostic)
//! and, through the real `lang0` binary (`--vm` against nothing): exit code, stdout and stderr, plain / `--json` / `--echo-marked`.
//! Also: call depth (deepest recursion that works and the error beyond it), deeply nested sources (never a crash), output printed
//! before an error, the REPL session, and wasm (node + lang0.wasm, both engines through `set_vm`).
//!
//! A run that FELL BACK to the tree interpreter is not a VM run: `RunInfo.native_vm` tells, and every suite has a floor of programs
//! that must run natively (`native_floor`). The floors only go up. A known difference is listed in `KNOWN_DIFFS` with its reason;
//! the test fails when a listed difference disappears (remove it) or a new one shows up. Nothing is loosened to get green.
//!
//! Environment: VM_PARITY_LIST=1 prints every fallback with its reason; A1_SKIP_WASM=1 skips the wasm test (loudly);
//! LANG0_WASM = the lang0.wasm to test (default ../web/lang0.wasm, which must be built from this source: web/build.sh);
//! A1_NODE = node.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

mod scratch_dir;
use scratch_dir::Scratch;

use lang0::span::SourceMap;
use lang0::Io;

// ------------------------------------------------------------------------------------------------ what is known

/// Differences between the engines that exist today: (suite, program, aspect, reason). Empty rows are not allowed to hide:
/// the test compares this table with what it measures, in both directions.
const KNOWN_DIFFS: &[(&str, &str, &str, &str)] = &[
    // wasm against native: platform limits that hit BOTH wasm engines the same way (the two wasm engines agree with each other)
    ("vm_cases", "recursion_deep_ok", "wasm:tree", "recursion depth 1500 works natively (limit 2000); wasm's limit is 400 (MAX_DEPTH, the host stack is ~1 MB): X015"),
    ("vm_cases", "recursion_deep_ok", "wasm:vm", "same as wasm:tree: wasm's MAX_DEPTH is 400"),
    ("topy_cases", "deep_recursion", "wasm:tree", "deep recursion works natively (limit 2000), X015 on wasm (limit 400)"),
    ("topy_cases", "deep_recursion", "wasm:vm", "same as wasm:tree: wasm's MAX_DEPTH is 400"),
    ("nahw", "file_write_read", "wasm:tree", "files do not exist in the browser: the file functions give an error on wasm"),
    ("nahw", "file_write_read", "wasm:vm", "same as wasm:tree"),
];

/// Per suite, the number of programs that run NATIVELY on the VM (no fallback, no parse error). Measured on 29 November 2026
/// before any A2 VM change (core build; programs that call Python are skipped without the `python` feature, they all fall back).
/// These numbers may only go up. Raise them when the VM learns more, never lower them.
fn native_floor(suite: &str) -> usize {
    match suite {
        "cases" => 2, // 19 of its 21 programs are parse-error cases: they never reach an engine
        "nahw" => 46, // A2 step 3 (was 36)
        "vm_cases" => 35, // +3: the contract_* programs (the VM checks the contracts itself since A2 step 2)
        "topy_cases" => 72, // A2 step 3 (was 45)
        "playground" => 16, // A2 step 3 (was 8): all of them
        "a1_verify" => 46, // A2 step 3 (was 37)
        "a1_batches" => 21,
        other => panic!("no native floor for suite {other}"),
    }
}

/// Where the VM is BELOW its floor today, and why: (suite, programs, reason). The floor above was measured while the VM ran
/// functions with `يشترط`/`يضمن` natively and silently skipped the contracts (the tree interpreter checks them at run time: X022).
/// A2 made such functions fall back (a wrong answer is worse than a slow one). To get the programs back the VM must check the
/// contracts itself; then delete the row. The test fails when a row is no longer needed or a suite drops below floor minus gap.
const FLOOR_GAPS: &[(&str, usize, &str)] = &[];
// (29 November, A2 step 2: the VM checks the contracts itself, the two rows for a1_verify and playground are gone.)

fn floor_gap(suite: &str) -> usize {
    FLOOR_GAPS.iter().find(|g| g.0 == suite).map_or(0, |g| g.1)
}

// ------------------------------------------------------------------------------------------------ helpers

static SERIAL: Mutex<()> = Mutex::new(());

/// The tests of this file share process-wide switches (echo mode, seed, the VM fallback record): one at a time.
fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn lang0_bin() -> &'static str {
    env!("CARGO_BIN_EXE_lang0")
}

fn norm(s: &str) -> String {
    s.replace("\r\n", "\n")
}

/// Standard input for programs that ask and have no `.in` file of their own.
const STD_INPUT: &str = "7\nمرحبا\n2.5\n";

struct Prog {
    suite: &'static str,
    name: String,
    path: PathBuf,
    src: String,
    input: String,
    asks: bool,
    /// keeps the generated batch files (some `path`s are in it) as long as the program is used
    _batch: Arc<Scratch>,
}

fn l0_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "l0")).collect(),
        Err(_) => vec![],
    };
    v.sort();
    v
}

fn find_python() -> String {
    for c in ["python", "python3", "py"] {
        if let Ok(o) = Command::new(c).arg("--version").output() {
            if o.status.success() {
                return c.to_string();
            }
        }
    }
    panic!("python 3 not found: the a1 batch programs are generated by tests/a1/gen_random_arith.py");
}

/// The a1 programs: the random-arithmetic batches (written by the a1 script) and the verifier fixtures of tests/a1/verify.
fn a1_batch_dir() -> Scratch {
    let dir = Scratch::new("lang0_a2_parity_batches");
    let out = Command::new(find_python())
        .args(["-X", "utf8"])
        .arg(root().join("tests").join("a1").join("gen_random_arith.py"))
        .args(["--emit", dir.to_str().unwrap(), "--count", "1500"])
        .env("PYTHONUTF8", "1")
        .output()
        .expect("cannot start python for gen_random_arith.py");
    assert!(out.status.success(), "gen_random_arith.py --emit failed: {}", String::from_utf8_lossy(&out.stderr));
    dir
}

fn programs() -> Vec<Prog> {
    let t = root().join("tests");
    let batch = Arc::new(a1_batch_dir());
    let suites: Vec<(&'static str, Vec<PathBuf>)> = vec![
        ("cases", l0_files(&t.join("cases"))),
        ("nahw", l0_files(&t.join("cases").join("nahw"))),
        ("vm_cases", l0_files(&t.join("vm_cases"))),
        ("topy_cases", l0_files(&t.join("topy_cases"))),
        ("playground", l0_files(&t.join("fixtures/playground"))),
        ("a1_verify", l0_files(&t.join("a1").join("verify"))),
        ("a1_batches", l0_files(&batch)),
    ];
    let mut v = vec![];
    for (suite, files) in suites {
        assert!(!files.is_empty(), "suite {suite}: no programs found");
        for path in files {
            let src = fs::read_to_string(&path).unwrap();
            if !cfg!(feature = "python") && src.contains("بايثون \"") {
                continue; // needs the Python bridge
            }
            let asks = src.contains("اسأل");
            let input = match fs::read_to_string(path.with_extension("in")) {
                Ok(i) => i,
                Err(_) if asks => STD_INPUT.to_string(),
                Err(_) => String::new(),
            };
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            v.push(Prog { suite, name, path, src, input, asks, _batch: batch.clone() });
        }
    }
    v
}

// ------------------------------------------------------------------------------------------------ in-process runs

struct Run {
    out: String,
    rendered: String,
    report: String,
    ok: bool,
    native: bool,
    fallback: Option<String>,
}

fn run_src(path: &str, src: &str, input: &str, vm: bool) -> Run {
    let mut sm = SourceMap::new();
    let id = sm.add(path.to_string(), src.to_string());
    let warns = lang0::warnings(&sm, id);
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let (r, info) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    let out = norm(&String::from_utf8_lossy(&out));
    let rendered = match &r {
        Ok(()) => String::new(),
        Err(d) => lang0::diag::render(d, &sm),
    };
    let report = lang0::json::run_report_with(Some(&out), &r, &warns, &sm, id);
    Run { out, rendered, report, ok: r.is_ok(), native: info.native_vm, fallback: info.fallback }
}

/// Diagnostics as `severity:code:line:col`, the form wasm results are compared in.
fn diag_list(path: &str, src: &str, input: &str, vm: bool) -> (bool, String, Vec<String>) {
    let mut sm = SourceMap::new();
    let id = sm.add(path.to_string(), src.to_string());
    let warns = lang0::warnings(&sm, id);
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    let mut v = vec![];
    let all: Vec<&lang0::diag::Diagnostic> = match &r {
        Ok(()) => warns.iter().collect(),
        Err(d) => warns.iter().chain(d.iter()).collect(),
    };
    for d in all {
        let (l, c) = sm.line_col(id, d.span.start);
        let sev = if matches!(d.severity, lang0::diag::Severity::Error) { "error" } else { "warning" };
        v.push(format!("{sev}:{}:{l}:{c}", d.code));
    }
    (r.is_ok(), norm(&String::from_utf8_lossy(&out)), v)
}

fn set_seed() {
    std::env::set_var("LANG0_SEED", "12345");
}

fn check_known(found: &[(String, String, String)], mine: impl Fn(&str) -> bool) {
    let mut unexpected = vec![];
    for (s, n, a) in found {
        if !KNOWN_DIFFS.iter().any(|k| k.0 == s && k.1 == n && k.2 == a) {
            unexpected.push(format!("{s}/{n} [{a}]"));
        }
    }
    let mut gone = vec![];
    for k in KNOWN_DIFFS {
        if mine(k.2) && !found.iter().any(|(s, n, a)| s == k.0 && n == k.1 && a == k.2) {
            gone.push(format!("{}/{} [{}] ({})", k.0, k.1, k.2, k.3));
        }
    }
    assert!(
        unexpected.is_empty() && gone.is_empty(),
        "KNOWN_DIFFS is out of date.\nNEW differences (fix them, or list them with a reason):\n  {}\nLISTED but no longer different (remove them from the table):\n  {}",
        unexpected.join("\n  "),
        gone.join("\n  ")
    );
}

// ------------------------------------------------------------------------------------------------ 1. every suite, in process

#[test]
fn vm_matches_tree_interpreter() {
    let _g = serial();
    set_seed();
    lang0::stdlib::set_echo_input(0);
    let progs = programs();
    assert!(progs.len() > 200, "suites not found ({} programs)", progs.len());

    let mut found: Vec<(String, String, String)> = vec![];
    let mut details: Vec<String> = vec![];
    let mut native: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    let mut reasons: BTreeMap<(&'static str, String), Vec<String>> = BTreeMap::new();
    let mut with_error = 0;
    for p in &progs {
        let path = p.path.to_string_lossy().to_string();
        let tree = run_src(&path, &p.src, &p.input, false);
        let vm = run_src(&path, &p.src, &p.input, true);
        let e = native.entry(p.suite).or_default();
        e.0 += 1;
        if vm.native {
            e.1 += 1;
            if !vm.ok {
                with_error += 1;
            }
        } else {
            reasons.entry((p.suite, vm.fallback.clone().unwrap_or_default())).or_default().push(p.name.clone());
        }
        for (aspect, a, b) in [("stdout", &tree.out, &vm.out), ("diagnostics", &tree.rendered, &vm.rendered), ("report", &tree.report, &vm.report)] {
            if a != b {
                found.push((p.suite.to_string(), p.name.clone(), aspect.to_string()));
                details.push(format!("{}/{} [{aspect}]\n--- tree ---\n{a}\n--- vm ---\n{b}", p.suite, p.name));
            }
        }
        if tree.ok != vm.ok {
            found.push((p.suite.to_string(), p.name.clone(), "exit".to_string()));
        }
    }
    for (s, (total, nat)) in &native {
        eprintln!("VM coverage [{s}]: {nat} of {total} programs ran natively (floor {} minus known gap {})", native_floor(s), floor_gap(s));
    }
    eprintln!("({with_error} native runs ended with a runtime error that matched the tree interpreter)");
    for ((s, r), ns) in &reasons {
        eprintln!("  fallback [{s}] [{r}]: {}{}", ns.len(), if std::env::var("VM_PARITY_LIST").is_ok() { format!("  {}", ns.join(", ")) } else { String::new() });
    }
    let mut low = vec![];
    for (s, (_, nat)) in &native {
        let (floor, gap) = (native_floor(s), floor_gap(s));
        if *nat + gap < floor {
            low.push(format!("{s}: {nat} native < floor {floor} - known gap {gap}"));
        }
        if gap > 0 && *nat >= floor {
            low.push(format!("{s}: {nat} native reaches the floor {floor}: delete its FLOOR_GAPS row"));
        }
    }
    assert!(low.is_empty(), "the native floor is not met:\n  {}", low.join("\n  "));
    if std::env::var("VM_PARITY_LIST").is_ok() && !details.is_empty() {
        eprintln!("{}", details.join("\n\n"));
    }
    check_known(&found, |a| !a.starts_with("cli:") && !a.starts_with("wasm:"));
    if !details.is_empty() {
        eprintln!("(known differences only: {})", found.len());
    }
}

// ------------------------------------------------------------------------------------------------ 2. the real binary

struct Cli {
    code: Option<i32>,
    out: String,
    err: String,
}

fn cli(vm: bool, mode: &[&str], path: &Path, input: &str) -> Cli {
    let mut c = Command::new(lang0_bin());
    // the VM is the default engine: no flag at all must be the VM
    if !vm {
        c.arg("--مفسّر");
    }
    c.args(mode).arg(path).env("LANG0_SEED", "12345").env_remove("LANG0_VM").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().expect("cannot start lang0");
    {
        let mut si = child.stdin.take().unwrap();
        let _ = si.write_all(input.as_bytes());
    }
    let o = child.wait_with_output().unwrap();
    Cli { code: o.status.code(), out: norm(&String::from_utf8_lossy(&o.stdout)), err: norm(&String::from_utf8_lossy(&o.stderr)) }
}

#[test]
fn cli_ask_strips_only_stream_bom() {
    let path = scratch("ask_bom.nahj", concat!(
        "ليكن الجواب = اسأل \"بدك تكمل؟ \"\n",
        "طالما الجواب يساوي \"نعم\"\n",
        "    اطبع \"كمان مرة\"\n",
        "    الجواب = اسأل \"بدك تكمل؟ \"\n",
        "اطبع \"خلصنا\"\n",
    ));
    for (input, expected) in [
        ("\u{feff}نعم\r\nنعم\r\nلا\r\n", "بدك تكمل؟ كمان مرة\nبدك تكمل؟ كمان مرة\nبدك تكمل؟ خلصنا\n"),
        ("نعم\r\n\u{feff}نعم\r\nلا\r\n", "بدك تكمل؟ كمان مرة\nبدك تكمل؟ خلصنا\n"),
        ("\u{feff}\u{feff}نعم\r\nنعم\r\nلا\r\n", "بدك تكمل؟ خلصنا\n"),
    ] {
        let tree = cli(false, &[], &path, input);
        let vm = cli(true, &[], &path, input);
        assert_eq!(
            [(tree.code, tree.out.as_str()), (vm.code, vm.out.as_str())],
            [(Some(0), expected); 2],
            "interpreter and VM with stdin {input:?}",
        );
    }
}

#[test]
fn cli_matches_plain_json_and_echo_marked() {
    let _g = serial();
    let progs = programs();
    let mut found: Vec<(String, String, String)> = vec![];
    let mut details: Vec<String> = vec![];
    let mut spawned = 0;
    for p in &progs {
        let mut modes: Vec<(&str, Vec<&str>)> = vec![("cli:plain", vec![]), ("cli:json", vec!["--json"])];
        if p.asks || !p.input.is_empty() {
            modes.push(("cli:echo-marked", vec!["--echo-marked"]));
        }
        for (aspect, flags) in modes {
            let t = cli(false, &flags, &p.path, &p.input);
            let v = cli(true, &flags, &p.path, &p.input);
            spawned += 2;
            let mut diff = vec![];
            if t.code != v.code {
                diff.push(format!("exit code {:?} vs {:?}", t.code, v.code));
            }
            if t.out != v.out {
                diff.push(format!("stdout differs\n--- tree ---\n{}\n--- vm ---\n{}", t.out, v.out));
            }
            if t.err != v.err {
                diff.push(format!("stderr differs\n--- tree ---\n{}\n--- vm ---\n{}", t.err, v.err));
            }
            if !diff.is_empty() {
                found.push((p.suite.to_string(), p.name.clone(), aspect.to_string()));
                details.push(format!("{}/{} [{aspect}]\n{}", p.suite, p.name, diff.join("\n")));
            }
        }
    }
    eprintln!("CLI parity: {spawned} processes");
    if std::env::var("VM_PARITY_LIST").is_ok() && !details.is_empty() {
        eprintln!("{}", details.join("\n\n"));
    }
    check_known(&found, |a| a.starts_with("cli:"));
}

/// No flag, `--vm` and `LANG0_VM=1` choose the VM; `--مفسّر` and `LANG0_VM=0` choose the tree interpreter.
#[test]
fn env_switch_and_flag_choose_the_same_engine() {
    let _g = serial();
    let p = root().join("tests").join("vm_cases").join("recursion_fact_str.l0");
    for (flags, env, want) in [
        (&[][..], None, "native"),
        (&["--vm"][..], Some("0"), "native"),
        (&[][..], Some("1"), "native"),
        (&[][..], Some("0"), "fallback: the tree interpreter is the selected engine"),
        (&["--مفسّر"][..], None, "fallback: the tree interpreter is the selected engine"),
        (&["--interp", "--vm"][..], Some("1"), "fallback: the tree interpreter is the selected engine"),
    ] {
        let mut c = Command::new(lang0_bin());
        c.args(flags).arg("--vm-report").arg(&p).env("LANG0_SEED", "12345").env_remove("LANG0_VM");
        if let Some(e) = env {
            c.env("LANG0_VM", e);
        }
        let o = c.output().unwrap();
        assert!(norm(&String::from_utf8_lossy(&o.stderr)).lines().any(|l| l == want), "{flags:?} {env:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    let flag = cli(true, &[], &p, "");
    let mut c = Command::new(lang0_bin());
    c.arg(&p).env("LANG0_SEED", "12345").env("LANG0_VM", "1").env("LANG0_VM_TRACE", "1");
    let o = c.output().unwrap();
    assert_eq!(norm(&String::from_utf8_lossy(&o.stdout)), flag.out);
    assert!(!String::from_utf8_lossy(&o.stderr).contains("fallback"), "this program runs natively on the VM");
}

// ------------------------------------------------------------------------------------------------ 3. call depth

fn depth_program(n: u64) -> String {
    format!("عرّف مجموع_حتى ن\n    إذا ن يساوي 0\n        أرجع 0\n    أرجع ن + مجموع_حتى (ن - 1)\nاطبع مجموع_حتى {n}\n")
}

/// One source file in a folder of its own, removed with the value.
struct OneFile {
    path: PathBuf,
    _dir: Scratch,
}

impl std::ops::Deref for OneFile {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

fn scratch(name: &str, src: &str) -> OneFile {
    let dir = Scratch::new("lang0_a2_parity");
    fs::create_dir_all(&*dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, src).unwrap();
    OneFile { path, _dir: dir }
}

/// Succeeds with the right answer, or fails with exactly the language's depth error. Anything else (a crash, a different
/// error, a wrong number) panics: a deep program must give a diagnostic, never take the process down.
fn depth_ok(vm: bool, n: u64) -> bool {
    let p = scratch(if vm { "depth_vm.l0" } else { "depth_tree.l0" }, &depth_program(n));
    let r = cli(vm, &[], &p, "");
    match r.code {
        Some(0) => {
            assert_eq!(r.out.trim(), (n * (n + 1) / 2).to_string(), "depth {n} (vm={vm}): wrong answer");
            true
        }
        Some(1) => {
            assert!(r.err.contains("X015"), "depth {n} (vm={vm}): failed, but not with the depth error X015:\n{}", r.err);
            assert!(!r.err.contains("panicked"), "depth {n} (vm={vm}): an internal panic:\n{}", r.err);
            false
        }
        other => panic!("depth {n} (vm={vm}): the process ended with {other:?} (a crash?)\n{}", r.err),
    }
}

/// The deepest `n` for which `مجموع_حتى n` works (n + 1 frames deep with the call from the top level).
fn deepest(vm: bool) -> u64 {
    assert!(depth_ok(vm, 10), "a shallow recursion must work");
    let (mut lo, mut hi) = (10u64, 20);
    while depth_ok(vm, hi) {
        lo = hi;
        hi *= 2;
        assert!(hi < 5_000_000, "no depth limit up to {hi} (vm={vm})");
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if depth_ok(vm, mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Measured 29 Nov 2026 (native, release): both engines stop at the same depth with X015.
#[test]
fn call_depth_native() {
    let _g = serial();
    let tree = deepest(false);
    let vm = deepest(true);
    eprintln!("deepest working recursion (native): tree {tree}, vm {vm}; beyond it: X015 on both");
    assert!(depth_ok(false, 100_000) == false && depth_ok(true, 100_000) == false, "a very deep program must give X015 on both engines");
    assert_eq!(tree, vm, "the engines disagree on how deep a program may recurse");
}

// ------------------------------------------------------------------------------------------------ 4. deep sources never crash

fn nested_sources() -> Vec<(&'static str, String)> {
    vec![
        ("parens_5000", format!("اطبع {}1{}\n", "(".repeat(5000), ")".repeat(5000))),
        ("sum_chain_50000", format!("اطبع {}\n", vec!["1"; 50_000].join(" + "))),
        ("list_nest_3000", format!("اطبع {}1{}\n", "[".repeat(3000), "]".repeat(3000))),
        ("call_nest_2000", format!("عرّف ع ن\n    أرجع ن\nاطبع {}1{}\n", "ع (".repeat(2000), ")".repeat(2000))),
        ("and_chain_20000", format!("اطبع {}\n", vec!["صح"; 20_000].join(" و "))),
        // just inside the parser's limits (nesting 64, chains 1000): these must RUN, on both engines, identically
        ("ok_sum_chain_900", format!("اطبع {}\n", vec!["1"; 900].join(" + "))),
        ("ok_and_chain_900", format!("اطبع {}\n", vec!["صح"; 900].join(" و "))),
        ("ok_parens_30", format!("اطبع {}1{}\n", "(".repeat(30), ")".repeat(30))),
        ("ok_call_nest_20", format!("عرّف ع ن\n    أرجع ن\nاطبع {}1{}\n", "ع (".repeat(20), ")".repeat(20))),
        ("ok_if_nest_20", {
            let mut s = String::new();
            for i in 0..20 {
                s.push_str(&"    ".repeat(i));
                s.push_str("إذا صح\n");
            }
            s.push_str(&"    ".repeat(20));
            s.push_str("اطبع 1\n");
            s
        }),
        ("if_nest_300", {
            let mut s = String::new();
            for i in 0..300 {
                s.push_str(&"    ".repeat(i));
                s.push_str("إذا صح\n");
            }
            s.push_str(&"    ".repeat(300));
            s.push_str("اطبع 1\n");
            s
        }),
    ]
}

#[test]
fn deep_sources_give_a_diagnostic_never_a_crash() {
    let _g = serial();
    for (name, src) in nested_sources() {
        let p = scratch(&format!("{name}.l0"), &src);
        let t = cli(false, &[], &p, "");
        let v = cli(true, &[], &p, "");
        for (engine, r) in [("tree", &t), ("vm", &v)] {
            assert!(matches!(r.code, Some(0) | Some(1)), "{name} [{engine}]: the process ended with {:?}\n{}", r.code, r.err);
            assert!(!r.err.contains("panicked"), "{name} [{engine}]: internal panic\n{}", r.err);
        }
        assert_eq!((t.code, &t.out, &t.err), (v.code, &v.out, &v.err), "{name}: the engines differ");
        if name.starts_with("ok_") {
            assert_eq!(t.code, Some(0), "{name}: a program inside the parser's limits must run: {}", t.err);
        }
    }
}

// ------------------------------------------------------------------------------------------------ 5. output before an error

/// (name, program). Each prints something, then fails; the printed part must be identical, and the VM must run it natively.
fn partial_output_programs() -> Vec<(&'static str, &'static str)> {
    vec![
        ("div_zero_top", "اطبع \"أ\"\nاطبع \"ب\"\nاطبع 1 / 0\nاطبع \"لن تُطبع\"\n"),
        ("div_zero_in_fn", "عرّف ف ن\n    اطبع ن\n    أرجع 10 // (ن - 3)\nلكل ك من 1 إلى 6\n    اطبع ف (ك)\n"),
        ("index_out_in_loop", "ليكن ل = قائمة 1 و 2 و 3\nلكل س في ل\n    اطبع س\n    اطبع عنصر (س + 2) من ل\n"),
        ("deep_recursion_after_prints", "اطبع \"قبل\"\nعرّف غ ن\n    أرجع غ (ن + 1)\nاطبع \"قبل ٢\"\nاطبع غ 1\n"),
        ("print_in_loop_then_undefined", "لكل س من 1 إلى 3\n    اطبع \"س\"\nاطبع مجهول\n"),
        ("text_then_type_error", "اطبع \"مرحبا\"\nاطبع 1 + \"ب\"\n"),
        ("partial_line_ask", "اطبع \"أ\"\nليكن س = اسأل \"الاسم؟ \"\nاطبع س\nاطبع 1 / 0\n"),
        ("error_inside_nested_calls", "عرّف أ ن\n    اطبع \"أ\"\n    أرجع ب (ن)\nعرّف ب ن\n    اطبع \"ب\"\n    أرجع 1 // (ن - ن)\nاطبع أ 4\n"),
    ]
}

#[test]
fn output_before_an_error_is_identical() {
    let _g = serial();
    set_seed();
    let mut not_native = vec![];
    for (name, src) in partial_output_programs() {
        let path = format!("{name}.l0");
        let tree = run_src(&path, src, STD_INPUT, false);
        let vm = run_src(&path, src, STD_INPUT, true);
        assert!(!tree.ok, "{name}: it must fail (tree)");
        assert_eq!(tree.out, vm.out, "{name}: output before the error differs");
        assert!(!tree.out.is_empty(), "{name}: it must print before it fails");
        assert_eq!(tree.rendered, vm.rendered, "{name}: diagnostics differ");
        assert_eq!(tree.report, vm.report, "{name}: --json report differs");
        if !vm.native {
            not_native.push(format!("{name}: {:?}", vm.fallback));
        }
        // through the binary as well (stdout is flushed before stderr gets the error, exit code 1)
        let p = scratch(&path, src);
        let (t, v) = (cli(false, &[], &p, STD_INPUT), cli(true, &[], &p, STD_INPUT));
        assert_eq!((t.code, &t.out, &t.err), (v.code, &v.out, &v.err), "{name}: the binary differs");
        assert_eq!(t.code, Some(1), "{name}: exit code");
    }
    eprintln!("partial-output programs that fell back to the tree interpreter: {not_native:?}");
    assert_eq!(not_native, PARTIAL_NOT_NATIVE.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "the set of not-native partial-output programs changed");
}

/// Partial-output programs the VM does not run natively (name: reason). Must stay empty or shrink.
const PARTIAL_NOT_NATIVE: &[&str] = &[];

// ------------------------------------------------------------------------------------------------ 6. the REPL session

/// A session whose program ran on the VM must be the same session as one whose program ran on the tree interpreter: same output and
/// diagnostics of the program, then the same answers to lines that use every top-level name it left (read it, call it, assign to it,
/// define over it). Every program of every suite.
#[test]
fn session_after_a_vm_program_is_the_same_session() {
    let _g = serial();
    set_seed();
    let mut bad: Vec<String> = vec![];
    let (mut native, mut total, mut lines_run) = (0, 0, 0);
    for p in programs() {
        let mut names: Vec<String> = vec![];
        {
            let mut sm = SourceMap::new();
            let id = sm.add("s.l0", p.src.trim_start_matches('\u{FEFF}').to_string());
            let Ok(prog) = lang0::parser::parse(&sm.get(id).text, id) else { continue };
            use lang0::ast::StmtKind as K;
            for s in &prog.stmts {
                match &s.kind {
                    K::Bind { name, .. } => names.push(name.name.clone()),
                    K::Fn(d) => names.push(d.name.name.clone()),
                    K::Type(d) => names.push(d.name.name.clone()),
                    K::Enum(d) => {
                        names.push(d.name.name.clone());
                        names.extend(d.variants.iter().map(|v| v.name.name.clone()));
                    }
                    _ => {}
                }
            }
        }
        let mut lines: Vec<String> = vec![];
        for n in &names {
            for l in [
                format!("{n}"),
                format!("{n} 3"),
                format!("اطبع {n}"),
                format!("{n} 3 و 4"),
                format!("طبّق {n} على قائمة 1 و 2"),
                format!("{n} = {n}"),
                format!("نوع {n}"),
            ] {
                lines.push(l);
            }
        }
        if let Some(n) = names.first() {
            lines.push(format!("ليكن {n} = 7"));
            lines.extend(names.iter().map(|m| format!("{m} 2")));
        }
        total += 1;
        let run = |vm: bool| -> (Vec<String>, bool) {
            lang0::vm::set_enabled(vm);
            let mut s = lang0::repl::Session::new();
            let mut log = vec![];
            let mut inp = p.input.as_bytes();
            let mut out: Vec<u8> = vec![];
            let (r, id) = s.run_program(&p.src, &p.path.to_string_lossy(), &mut Io { input: &mut inp, out: &mut out });
            let native = lang0::vm::report_line() == "native";
            log.push(format!("{}\n{}", norm(&String::from_utf8_lossy(&out)), lang0::json::run_report(None, &r, s.source_map(), id)));
            for l in &lines {
                let mut inp: &[u8] = b"1\n2\n3\n";
                let mut out: Vec<u8> = vec![];
                let r = s.eval_line(l, &mut Io { input: &mut inp, out: &mut out });
                let d = lang0::diag::render(&r.diagnostics, s.source_map());
                log.push(format!("{l}\n{}\n{:?} {}\n{d}", norm(&String::from_utf8_lossy(&out)), r.value_display, r.is_definition));
            }
            (log, native)
        };
        let (t, _) = run(false);
        let (v, n) = run(true);
        native += n as usize;
        lines_run += lines.len();
        for (a, b) in t.iter().zip(&v) {
            if a != b {
                bad.push(format!("{}/{}\n--- tree ---\n{a}\n--- vm ---\n{b}", p.suite, p.name));
            }
        }
    }
    lang0::vm::set_enabled(false);
    eprintln!("session parity: {total} programs, {native} natively on the VM, {lines_run} lines after them");
    assert!(bad.is_empty(), "{} differences:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n\n"));
    assert!(native * 10 >= total * 8, "too few programs ran natively: {native} of {total}");
}

/// The lines typed in a session always run on the tree interpreter, whatever the engine is. This test pins that, and checks the
/// session itself: definitions persist between entries, an error in the middle does not end the session, the next entries continue.
#[test]
fn session_persists_definitions_and_recovers_from_errors() {
    let _g = serial();
    lang0::vm::set_enabled(true);
    lang0::vm::set_enabled(true);
    let sentinel = "session-sentinel".to_string();
    // the fallback record is only written by a VM attempt; the session must never make one
    let before = {
        let mut sm = SourceMap::new();
        let id = sm.add("s.l0", "اطبع 1\n".to_string());
        let mut inp: &[u8] = b"";
        let mut out: Vec<u8> = vec![];
        let _ = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, true);
        lang0::vm::last_fallback_reason()
    };
    assert_eq!(before, None, "a plain program runs natively on the VM");
    let mut s = lang0::repl::Session::new();
    let run = |s: &mut lang0::repl::Session, line: &str| -> (String, Vec<String>, Option<String>) {
        let mut inp: &[u8] = b"";
        let mut out: Vec<u8> = vec![];
        let r = s.eval_line(line, &mut Io { input: &mut inp, out: &mut out });
        let codes = r.diagnostics.iter().map(|d| d.code.to_string()).collect();
        (norm(&String::from_utf8_lossy(&out)), codes, r.value_display)
    };
    let steps: Vec<(&str, &str, Option<&str>, Option<&str>)> = vec![
        // (entry, expected stdout, expected error code, expected shown value)
        ("ليكن س = 5", "", None, None),
        ("عرّف ضعف ن\n    أرجع ن * 2\n", "", None, None),
        ("اطبع ضعف (س)", "10\n", None, None),
        ("اطبع مجهول", "", Some("X001"), None),
        ("اطبع ضعف (س + 1)", "12\n", None, None),
        ("س = س + 10", "", None, None),
        ("س", "", None, Some("15")),
        ("اطبع 1 / 0", "", Some("X003"), None),
        ("اطبع ضعف (ضعف (س))", "60\n", None, None),
    ];
    for (entry, out, code, shown) in steps {
        let (o, codes, value) = run(&mut s, entry);
        assert_eq!(o, out, "entry {entry:?}: stdout");
        match code {
            Some(c) => assert!(codes.iter().any(|x| x == c), "entry {entry:?}: expected {c}, got {codes:?}"),
            None => assert!(codes.is_empty(), "entry {entry:?}: unexpected errors {codes:?}"),
        }
        if let Some(v) = shown {
            assert_eq!(value.as_deref(), Some(v), "entry {entry:?}: shown value");
        }
    }
    // with the VM switched on globally the session behaves the same and never consults the VM
    lang0::vm::set_enabled(true);
    lang0::vm::record_fallback_for_tests(Some(sentinel.clone()));
    let (o, codes, _) = run(&mut s, "اطبع ضعف (3)");
    assert_eq!((o.as_str(), codes.is_empty()), ("6\n", true));
    assert_eq!(lang0::vm::last_fallback_reason(), Some(sentinel), "a typed line touched the VM: it needs its own parity tests now");
    lang0::vm::set_enabled(false);
}

// ------------------------------------------------------------------------------------------------ 7. wasm

fn node() -> String {
    std::env::var("A1_NODE").unwrap_or_else(|_| "node".to_string())
}

/// Runs the programs of every suite through lang0.wasm in node on BOTH engines (`setVm`), and compares each with the native
/// tree interpreter: ok, stdout, and every diagnostic as severity:code:line:col. Needs a lang0.wasm built from this source.
#[test]
fn wasm_matches_native_on_both_engines() {
    if std::env::var("A1_SKIP_WASM").is_ok() {
        eprintln!("!!!!!! wasm_matches_native_on_both_engines: SKIPPED because A1_SKIP_WASM is set. wasm is NOT covered by this run. !!!!!!");
        return;
    }
    let _g = serial();
    set_seed();
    let wasm = PathBuf::from(std::env::var("LANG0_WASM").unwrap_or_else(|_| root().join("..").join("web").join("lang0.wasm").to_string_lossy().to_string()));
    let glue = root().join("..").join("web").join("lang0.js");
    assert!(wasm.is_file(), "lang0.wasm not found at {} (build it: web/build.sh, or set LANG0_WASM)", wasm.display());
    let progs: Vec<Prog> = programs().into_iter().filter(|p| !p.src.contains("ملفات") && !p.src.contains("استخدم")).collect();
    let dir = Scratch::new("lang0_a2_wasm");
    fs::create_dir_all(&dir).unwrap();
    // job file: one program per record, fields separated by a tab, newlines/tabs hex-escaped (no JSON parser needed on this side)
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let mut jobs = String::new();
    for p in &progs {
        jobs.push_str(&format!("{}\t{}\t{}\t{}\n", p.suite, p.name, hex(&p.src), hex(&p.input)));
    }
    let jobs_path = dir.join("jobs.tsv");
    let out_path = dir.join("results.tsv");
    fs::write(&jobs_path, jobs).unwrap();
    let _ = fs::remove_file(&out_path);
    let o = Command::new(node())
        .arg(root().join("tests").join("a2").join("wasm_parity.mjs"))
        .args([wasm.to_str().unwrap(), glue.to_str().unwrap(), jobs_path.to_str().unwrap(), out_path.to_str().unwrap()])
        .output()
        .expect("cannot start node (the wasm engine needs it; set A1_NODE)");
    let log = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success(), "the wasm runner failed:\n{log}");
    eprintln!("{log}");
    let results = fs::read_to_string(&out_path).unwrap();
    let unhex = |h: &str| -> String {
        let bytes: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
        String::from_utf8_lossy(&bytes).to_string()
    };
    // suite \t name \t engine \t ok \t stdout(hex) \t diags(;-joined) \t native(1/0)
    let mut got: BTreeMap<(String, String, String), (bool, String, String)> = BTreeMap::new();
    for line in results.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 7, "bad result line {line}");
        got.insert((f[0].to_string(), f[1].to_string(), f[2].to_string()), (f[3] == "1", unhex(f[4]), f[5].to_string()));
    }
    let mut found: Vec<(String, String, String)> = vec![];
    let mut details = vec![];
    let mut missing_vm = 0;
    for p in &progs {
        let path = p.path.to_string_lossy().to_string();
        let (nok, nout, ndiags) = diag_list("برنامج.l0", &p.src, &p.input, false);
        let _ = &path;
        for engine in ["tree", "vm"] {
            let key = (p.suite.to_string(), p.name.clone(), engine.to_string());
            let Some((ok, out, diags)) = got.get(&key) else {
                found.push((p.suite.to_string(), p.name.clone(), format!("wasm:{engine}:no-result")));
                missing_vm += 1;
                continue;
            };
            let want = ndiags.join(";");
            if *ok != nok || norm(out) != nout || *diags != want {
                found.push((p.suite.to_string(), p.name.clone(), format!("wasm:{engine}")));
                details.push(format!("{}/{} [wasm {engine}]\nnative: ok={nok} diags={want}\nwasm:   ok={ok} diags={diags}\n--- native stdout ---\n{nout}\n--- wasm stdout ---\n{out}", p.suite, p.name));
            }
        }
        // the two wasm engines against each other: this one has no excuses (no platform in between)
        let t = got.get(&(p.suite.to_string(), p.name.clone(), "tree".to_string()));
        let v = got.get(&(p.suite.to_string(), p.name.clone(), "vm".to_string()));
        if t != v {
            found.push((p.suite.to_string(), p.name.clone(), "wasm:vm-vs-tree".to_string()));
            details.push(format!("{}/{} [wasm vm vs wasm tree]\ntree: {t:?}\nvm:   {v:?}", p.suite, p.name));
        }
    }
    eprintln!("wasm: {} programs x 2 engines compared with the native tree interpreter ({missing_vm} without a result)", progs.len());
    if std::env::var("VM_PARITY_LIST").is_ok() && !details.is_empty() {
        eprintln!("{}", details.join("\n\n"));
    }
    check_known(&found, |a| a.starts_with("wasm:"));
}

/// Call depth on wasm (node): the deepest recursion that works on each engine and the error beyond it.
#[test]
fn call_depth_wasm() {
    if std::env::var("A1_SKIP_WASM").is_ok() {
        eprintln!("!!!!!! call_depth_wasm: SKIPPED because A1_SKIP_WASM is set. wasm is NOT covered by this run. !!!!!!");
        return;
    }
    let _g = serial();
    let wasm = PathBuf::from(std::env::var("LANG0_WASM").unwrap_or_else(|_| root().join("..").join("web").join("lang0.wasm").to_string_lossy().to_string()));
    let glue = root().join("..").join("web").join("lang0.js");
    let o = Command::new(node())
        .arg(root().join("tests").join("a2").join("wasm_depth.mjs"))
        .args([wasm.to_str().unwrap(), glue.to_str().unwrap()])
        .output()
        .expect("cannot start node");
    let log = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success(), "wasm depth run failed:\n{log}");
    eprintln!("{log}");
}
