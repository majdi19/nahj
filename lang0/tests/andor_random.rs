//! `و` / `أو` short-circuit (قرارات/تقصير-و-أو.md), seeded random programs checked against an independent calculator.
//!
//! Every program is a few statements (`ليكن`, `إذا`, the conditional expression, `طالما`) over random trees of `و` / `أو` / `ليس`.
//! The leaves are: a pure comparison, a function that PRINTS a marker and returns صح or خطأ (so the order and the number of
//! evaluations show in the output), a division by zero (X003), a position outside the list (X005) and a value that is not a
//! bool (X018). The calculator below evaluates the same tree with an explicit short-circuit and says what must be printed and
//! which error stops the program. Checked: tree interpreter = calculator, bytecode VM = calculator (and the VM really ran the
//! program, no fallback), and, with the `codegen-python` feature and a `python`, the strict Python translation (stdout and
//! success) on a sample, plus the plain translation on the programs without a non-bool leaf.
//!
//! `NAHJ_ANDOR_SEED` (default 20261202), `NAHJ_ANDOR_N` (default 3000), `NAHJ_ANDOR_PY_EVERY` (default 8) change the run.

use std::collections::BTreeMap;

use lang0::span::SourceMap;
use lang0::Io;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
}

#[derive(Clone, Debug)]
enum E {
    Pure(bool, usize), // which spelling
    Trace(bool, u32),
    DivZero,
    BadIndex,
    NonBool,
    And(Box<E>, Box<E>),
    Or(Box<E>, Box<E>),
    Not(Box<E>),
}

fn gen(r: &mut Rng, d: usize, mark: &mut u32) -> E {
    if d == 0 || r.chance(30) {
        return match r.below(100) {
            0..=19 => E::Pure(r.chance(50), r.below(2)),
            20..=79 => {
                *mark += 1;
                E::Trace(r.chance(50), *mark)
            }
            80..=86 => E::DivZero,
            87..=93 => E::BadIndex,
            _ => E::NonBool,
        };
    }
    match r.below(10) {
        0..=4 => E::And(Box::new(gen(r, d - 1, mark)), Box::new(gen(r, d - 1, mark))),
        5..=8 => E::Or(Box::new(gen(r, d - 1, mark)), Box::new(gen(r, d - 1, mark))),
        _ => E::Not(Box::new(gen(r, d - 1, mark))),
    }
}

/// The calculator: what the tree prints and whether it stops with an error. Short-circuit is written out here.
fn eval(e: &E, out: &mut Vec<String>) -> Result<bool, &'static str> {
    match e {
        E::Pure(v, _) => Ok(*v),
        E::Trace(v, m) => {
            out.push(format!("{} {m}", if *v { "ص" } else { "غ" }));
            Ok(*v)
        }
        E::DivZero => Err("X003"),
        E::BadIndex => Err("X005"),
        E::NonBool => Err("X018"),
        E::And(a, b) => {
            if !eval(a, out)? {
                return Ok(false);
            }
            eval(b, out)
        }
        E::Or(a, b) => {
            if eval(a, out)? {
                return Ok(true);
            }
            eval(b, out)
        }
        E::Not(a) => Ok(!eval(a, out)?),
    }
}

fn has_non_bool(e: &E) -> bool {
    match e {
        E::NonBool => true,
        E::And(a, b) | E::Or(a, b) => has_non_bool(a) || has_non_bool(b),
        E::Not(a) => has_non_bool(a),
        _ => false,
    }
}

/// `prec`: 0 = nothing around it, 1 = inside `أو`, 2 = inside `و`. `و` binds tighter than `أو`.
fn show(e: &E, prec: u8) -> String {
    match e {
        E::Pure(true, 0) => "أ أكبر من 1".into(),
        E::Pure(true, _) => "ب يساوي 0".into(),
        E::Pure(false, 0) => "أ أصغر من 1".into(),
        E::Pure(false, _) => "ب لا يساوي 0".into(),
        E::Trace(true, m) => format!("(صدّق {m})"),
        E::Trace(false, m) => format!("(كذّب {m})"),
        E::DivZero => "((10 // ب) أكبر من 1)".into(),
        E::BadIndex => "((عنصر 9 من ق) يساوي 1)".into(),
        E::NonBool => "أ".into(),
        E::Not(a) => format!("(ليس ({}))", show(a, 0)),
        E::And(a, b) => {
            let s = format!("{} و {}", show(a, 2), show(b, 2));
            if prec > 2 {
                format!("({s})")
            } else {
                s
            }
        }
        E::Or(a, b) => {
            let s = format!("{} أو {}", show(a, 1), show(b, 1));
            if prec > 1 {
                format!("({s})")
            } else {
                s
            }
        }
    }
}

/// A program, the expected stdout and the error that stops it (if any).
#[allow(dead_code)] // `non_bool` is read only with the codegen-python feature
struct Prog {
    src: String,
    out: String,
    error: Option<&'static str>,
    non_bool: bool,
}

fn yes_no(v: bool) -> String {
    if v { "ي" } else { "ن" }.into()
}

fn program(r: &mut Rng) -> Prog {
    let mut src: Vec<String> = [
        "عرّف صدّق م",
        "    قل \"ص\" و م",
        "    أرجع صح",
        "عرّف كذّب م",
        "    قل \"غ\" و م",
        "    أرجع خطأ",
        "ليكن أ = 3",
        "ليكن ب = 0",
        "ليكن ق = قائمة 1 و 2",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let (mut out, mut error, mut mark, mut non_bool) = (vec![], None, 0u32, false);
    let mut counter = 0;
    for _ in 0..2 + r.below(4) {
        if error.is_some() {
            break;
        }
        let mut e = gen(r, 3, &mut mark);
        if matches!(e, E::NonBool) {
            e = E::Pure(true, 0);
        }
        non_bool |= has_non_bool(&e);
        counter += 1;
        let text = show(&e, 0);
        let res: Result<bool, &'static str>;
        match r.below(4) {
            0 => {
                src.push(format!("ليكن ن{counter} = {text}"));
                src.push(format!("قل ن{counter}"));
                res = eval(&e, &mut out);
                if let Ok(v) = res {
                    out.push(if v { "صح" } else { "خطأ" }.into());
                }
            }
            1 => {
                src.push(format!("إذا {text}"));
                src.push("    قل \"ي\"".into());
                src.push("وإلا".into());
                src.push("    قل \"ن\"".into());
                res = eval(&e, &mut out);
                if let Ok(v) = res {
                    out.push(yes_no(v));
                }
            }
            2 => {
                src.push(format!("قل \"ي\" إذا {text} وإلا \"ن\""));
                res = eval(&e, &mut out);
                if let Ok(v) = res {
                    out.push(yes_no(v));
                }
            }
            _ => {
                // a loop: the left side of `و` is a counter test, the tree is on the right
                src.push(format!("ليكن ك{counter} = 0"));
                src.push(format!("طالما (ك{counter} أصغر من 2) و ({text})"));
                src.push(format!("    ك{counter} = ك{counter} + 1"));
                src.push("    قل \"د\"".into());
                let mut k = 0;
                let mut last = Ok(true);
                while k < 2 {
                    last = eval(&e, &mut out);
                    match last {
                        Ok(true) => {
                            k += 1;
                            out.push("د".into());
                        }
                        _ => break,
                    }
                }
                res = last;
            }
        }
        if let Err(c) = res {
            error = Some(c);
        }
    }
    let mut text = src.join("\n");
    text.push('\n');
    let mut o = out.join("\n");
    if !out.is_empty() {
        o.push('\n');
    }
    Prog { src: text, out: o, error, non_bool }
}

fn run(src: &str, vm: bool) -> (String, Vec<&'static str>, bool) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, info) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (
        String::from_utf8_lossy(&out).replace("\r\n", "\n"),
        match r {
            Ok(()) => vec![],
            Err(d) => d.iter().map(|x| x.code).collect(),
        },
        info.native_vm,
    )
}

fn env_num(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[cfg(feature = "codegen-python")]
fn find_python() -> Option<String> {
    ["python", "python3", "py"].iter().find(|c| std::process::Command::new(c).arg("--version").output().map_or(false, |o| o.status.success())).map(|s| s.to_string())
}

#[cfg(feature = "codegen-python")]
fn run_python(py: &str, code: &str, tag: &str) -> (String, bool) {
    // a folder of this run: two runs at once on one machine must not remove each other's files
    let dir = std::env::temp_dir().join(format!("lang0_andor_random_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{tag}.py"));
    std::fs::write(&file, code).unwrap();
    let o = std::process::Command::new(py).args(["-I", "-X", "utf8"]).arg(&file).stdin(std::process::Stdio::null()).output().expect("spawn python");
    let _ = std::fs::remove_file(&file);
    (String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), o.status.success())
}

#[test]
fn and_or_short_circuit_agrees_with_the_calculator_in_every_engine() {
    let seed = env_num("NAHJ_ANDOR_SEED", 20261202).max(1);
    let n = env_num("NAHJ_ANDOR_N", 3000) as usize;
    let py_every = env_num("NAHJ_ANDOR_PY_EVERY", 8).max(1) as usize;
    eprintln!("andor_random: seed {seed}, {n} programs");
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..8 {
        r.next();
    }
    #[cfg(feature = "codegen-python")]
    let py = find_python();
    #[cfg(feature = "codegen-python")]
    if py.is_none() {
        eprintln!("andor_random: python not found, the Python part is skipped");
    }
    let (mut failed, mut errors, mut vm_native, mut traced) = (vec![], 0usize, 0usize, 0usize);
    let mut by_code: BTreeMap<&str, usize> = BTreeMap::new();
    #[allow(unused_mut, unused_variables)]
    let (mut py_runs, mut py_plain_runs) = (0usize, 0usize);
    for i in 0..n {
        let p = program(&mut r);
        traced += p.out.matches('\n').count();
        if let Some(c) = p.error {
            errors += 1;
            *by_code.entry(c).or_insert(0) += 1;
        }
        let want_codes: Vec<&str> = p.error.into_iter().collect();
        for vm in [false, true] {
            let (out, codes, native) = run(&p.src, vm);
            if vm {
                vm_native += native as usize;
            }
            if out != p.out || codes != want_codes || (vm && !native) {
                failed.push(format!("#{i} {}: stdout {:?} codes {:?} native {native}\n  want stdout {:?} codes {:?}\n{}", if vm { "vm" } else { "tree" }, out, codes, p.out, want_codes, p.src));
            }
        }
        #[cfg(feature = "codegen-python")]
        if let (Some(py), true) = (&py, i % py_every == 0) {
            use lang0::codegen::python::{transpile_source, Options};
            for strict in [true, false] {
                if !strict && p.non_bool {
                    continue; // without `--صارم` a non-bool operand is not an error in Python (a type difference, not a short-circuit one)
                }
                let code = match transpile_source(&p.src, lang0::span::FileId(0), Options { contest: false, strict }) {
                    Ok(c) => c,
                    Err(d) => {
                        failed.push(format!("#{i} python (strict {strict}) refused: {:?}\n{}", d.iter().map(|x| x.code).collect::<Vec<_>>(), p.src));
                        continue;
                    }
                };
                let (out, ok) = run_python(py, &code, &format!("p{i}_{strict}"));
                if strict {
                    py_runs += 1
                } else {
                    py_plain_runs += 1
                }
                if out != p.out || ok != p.error.is_none() {
                    failed.push(format!("#{i} python (strict {strict}): ok {ok} stdout {:?}\n  want ok {} stdout {:?}\n{}\n--- python ---\n{code}", out, p.error.is_none(), p.out, p.src));
                }
            }
        }
        #[cfg(not(feature = "codegen-python"))]
        let _ = py_every;
    }
    eprintln!("andor_random: {n} programs, {traced} printed lines, {errors} stopped by an error {by_code:?}, VM native {vm_native}/{n}, python strict {py_runs} plain {py_plain_runs}");
    assert!(failed.is_empty(), "{} difference(s) in {n} programs:\n\n{}", failed.len(), failed.iter().take(5).cloned().collect::<Vec<_>>().join("\n\n"));
    assert!(errors > n / 10 && errors < n * 9 / 10, "the generator should produce both failing and passing programs ({errors} of {n} fail)");
}
