//! Laws (`قانون`) and examples (`مثال`) through the real command line. Needs `--features tools` (the prover and the formatter);
//! the proofs need Z3 (`NAHJ_Z3`, as for tests/a1_verify.rs: a missing solver fails, A1_SKIP_Z3=1 skips knowingly).

#![cfg(all(feature = "verify", feature = "fmt"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const MID_BAD: &str = "عرّف معدل_بين أ مع ب\n    أرجع (أ + ب) // 2\n\nقانون معدل_بين على ط32\n    يشترط أ لا يزيد عن ب\n    يضمن النتيجة لا تقل عن أ\n    يضمن النتيجة لا تزيد عن ب\n";
const MID_GOOD: &str = "عرّف معدل_بين أ مع ب\n    أرجع أ + (ب - أ) // 2\n\nقانون معدل_بين على ط32\n    يشترط أ لا يزيد عن ب\n    يضمن النتيجة لا تقل عن أ\n    يضمن النتيجة لا تزيد عن ب\n";

fn z3() -> Option<PathBuf> {
    if std::env::var("A1_SKIP_Z3").is_ok() {
        eprintln!("!!!!!! A1_SKIP_Z3 is set: the law proofs are NOT run. !!!!!!");
        return None;
    }
    match lang0::verify::z3::find() {
        Some(p) if p.is_file() => Some(p),
        other => panic!("Z3 not found ({other:?}): set NAHJ_Z3, or A1_SKIP_Z3=1 to skip knowingly"),
    }
}

fn file(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lang0-laws-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, src).unwrap();
    p
}

struct Out {
    out: String,
    err: String,
    code: i32,
}

fn lang0(args: &[&str], path: &Path, z3: Option<&Path>) -> Out {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lang0"));
    c.args(args).arg(path);
    match z3 {
        Some(z) => {
            c.env("NAHJ_Z3", z);
        }
        // no solver anywhere: not the variable, not a dev venv, not the PATH
        None => {
            // keep the rest of the PATH: a build with Python needs its DLL folder (an empty PATH exits with 0xC0000135)
            let path = std::env::var_os("PATH").unwrap_or_default();
            let kept: Vec<_> = std::env::split_paths(&path).filter(|d| !d.join("z3.exe").exists() && !d.join("z3").exists()).collect();
            c.env("NAHJ_Z3", "").env_remove("CARGO_MANIFEST_DIR").env("PATH", std::env::join_paths(kept).unwrap());
        }
    }
    let o = c.output().expect("cannot run lang0");
    Out { out: String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), err: String::from_utf8_lossy(&o.stderr).to_string(), code: o.status.code().unwrap_or(-1) }
}

#[test]
fn the_midpoint_bug_fails_with_a_counterexample_and_the_fix_proves() {
    let Some(z) = z3() else { return };
    let bad = lang0(&["تحقق"], &file("bad.nahj", MID_BAD), Some(&z));
    assert_eq!(bad.code, 1, "{}{}", bad.out, bad.err);
    assert!(bad.out.contains("✗ قانون معدل_بين على ط32: ينكسر الوعد «النتيجة لا تقل عن أ»"), "{}", bad.out);
    assert!(bad.out.contains("عند: أ = ") && bad.out.contains("، ب = "), "{}", bad.out);
    assert!(bad.out.contains("قيمة «النتيجة» = ") && bad.out.contains("وقيمة «أ» = "), "{}", bad.out);
    assert!(bad.out.contains("bad.nahj، السطر 6"), "{}", bad.out);
    let good = lang0(&["تحقق"], &file("good.nahj", MID_GOOD), Some(&z));
    assert_eq!(good.code, 0, "{}{}", good.out, good.err);
    assert!(good.out.contains("✓ قانون معدل_بين على ط32 مبرهن لكل المدخلات"), "{}", good.out);
}

#[test]
fn examples_run_without_a_solver() {
    let ok = file("ex_ok.nahj", "عرّف ضعف ن\n    أرجع ن * 2\n\nمثال ضعف 4 = 8\n");
    let r = lang0(&["تحقق"], &ok, None);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("✓ مثال ضعف 4 = 8") && r.out.contains("أمثلة ناجحة: 1، أمثلة فاشلة: 0"), "{}", r.out);
    let bad = file("ex_bad.nahj", "عرّف ضعف ن\n    أرجع ن * 2\n\nمثال ضعف 4 = 9\n");
    let r = lang0(&["تحقق"], &bad, None);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("✗ مثال ضعف 4: المتوقع 9، لكن الناتج 8") && r.out.contains("ex_bad.nahj، السطر 4"), "{}", r.out);
    // a file with a law does need the solver: its examples still run, and the missing proof is said and fails (2)
    let law = file("ex_law.nahj", &format!("{MID_GOOD}مثال معدل_بين 2 مع 4 = 3\n"));
    let r = lang0(&["تحقق"], &law, None);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.out.contains("✓ مثال معدل_بين 2 مع 4 = 3") && r.err.contains("Z3"), "{}{}", r.out, r.err);
}

#[test]
fn a_normal_run_and_the_static_check_skip_laws_and_examples() {
    let p = file("normal.nahj", &format!("{MID_BAD}مثال معدل_بين 2 مع 4 = 100\nاطبع معدل_بين 2 مع 4\n"));
    let r = lang0(&[], &p, None);
    assert_eq!((r.code, r.out.as_str()), (0, "3\n"), "{}", r.err);
    let r = lang0(&["افحص"], &p, None);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn the_formatter_keeps_laws_and_examples() {
    let src = format!("{MID_BAD}\nمثال معدل_بين 2 مع 4 = 3\n");
    let once = lang0::fmt::format_source(&src).expect("formats");
    assert_eq!(once, src);
    assert_eq!(lang0::fmt::format_source(&once).unwrap(), once);
}
