//! Stage A1, criterion 3, the prover part (decision pages 01 and 02). Needs `--features verify` and Z3.
//!
//! Every file in `tests/a1/verify/` has header lines `-- expect: NAME proved|refuted|unsupported` (one per function).
//! `lang0 تحقق FILE` is run with the binary of this cargo run and the verdict of each function is read from the report:
//!   `✓ ...الدالة NAME`            proved
//!   `✗ الدالة NAME: ...`          refuted (a counterexample exists)
//!   `؟ تعذّر التحقق من الدالة «NAME»`   unsupported            (any other `؟`: Z3 could not decide)
//! The fixtures:
//!   proved_*        the sum at n = 0 (no `يشترط ن >= 1` any more), descending mirrors, empty ranges, a file-defined `مطلق`,
//!                   `اطبع 10 // ن` under a precondition, the preconditions of calls inside `اطبع`
//!   refuted_*       `يضمن 1 == 2` after `من 1 إلى -5` (and `من 5 إلى 2`, a variable bound, the descending mirrors), the sum
//!                   without `يشترط` (falls at n = -2), proofs that assume the loop runs at least once, a wrong file-defined
//!                   `مطلق`, `اطبع 10 // ن` and `اطبع ج ن` without the needed precondition
//!   unsupported_*   `توقف`, `تابع` and writing to the loop variable stay «تعذّر التحقق»
//! A proved verdict must also list its assumptions (page 01: terminates, numbers within the X004 limit, loop bounds within i64,
//! parameters integers or booleans, not for Arduino): asserted through the stable tokens `X004` and `i64` and a mention of Arduino.
//! Z3 comes from `NAHJ_Z3` (e.g. `.../spike-verify/.z3-venv/bin/z3.exe`). A missing Z3 FAILS the tests; A1_SKIP_Z3=1 skips them
//! knowingly (and loudly).

#![cfg(feature = "verify")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    Proved,
    Unknown,
    Unsupported,
    Refuted,
}

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("a1").join("verify")
}

fn fixtures(prefix: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(fixture_dir())
        .expect("tests/a1/verify")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "l0"))
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
        .collect();
    v.sort();
    v
}

/// Z3, or a loud failure (or a loud, deliberate skip with A1_SKIP_Z3).
fn z3() -> Option<PathBuf> {
    if std::env::var("A1_SKIP_Z3").is_ok() {
        eprintln!("!!!!!! A1_SKIP_Z3 is set: the prover tests are NOT run. !!!!!!");
        return None;
    }
    match lang0::verify::z3::find() {
        Some(p) if p.is_file() => Some(p),
        other => panic!(
            "Z3 not found ({other:?}). Set NAHJ_Z3 to z3.exe. \
             A missing solver must not pass silently; set A1_SKIP_Z3=1 to skip these tests knowingly."
        ),
    }
}

fn strip_marks(s: &str) -> String {
    s.chars().filter(|c| !('\u{64B}'..='\u{652}').contains(c) && *c != '\u{670}' && *c != '\u{640}').collect()
}

/// (function name -> verdict, worst one wins) from the report on stdout.
fn parse_report(out: &str) -> BTreeMap<String, Verdict> {
    let mut m: BTreeMap<String, Verdict> = BTreeMap::new();
    for line in out.lines() {
        let Some(first) = line.chars().next() else { continue };
        let verdict = match first {
            '✓' => Verdict::Proved,
            '✗' => Verdict::Refuted,
            '؟' => {
                if strip_marks(line).contains("تعذر التحقق") {
                    Verdict::Unsupported
                } else {
                    Verdict::Unknown
                }
            }
            _ => continue, // indented detail lines and the summary
        };
        let Some(at) = line.find("الدالة ") else { continue };
        let rest = &line[at + "الدالة ".len()..];
        let rest = rest.trim_start_matches('«');
        let name: String = rest.chars().take_while(|&c| !matches!(c, ' ' | ':' | '»')).collect();
        if name.is_empty() {
            continue;
        }
        let e = m.entry(name).or_insert(verdict);
        if verdict > *e {
            *e = verdict;
        }
    }
    m
}

fn expectations(src: &str) -> Vec<(String, Verdict)> {
    let mut v = vec![];
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("-- expect:") else { continue };
        let mut it = rest.split_whitespace();
        let (Some(name), Some(word)) = (it.next(), it.next()) else { panic!("bad expectation line {line:?}") };
        let verdict = match word {
            "proved" => Verdict::Proved,
            "refuted" => Verdict::Refuted,
            "unsupported" => Verdict::Unsupported,
            other => panic!("unknown verdict {other:?} in {line:?}"),
        };
        v.push((name.to_string(), verdict));
    }
    v
}

struct Run {
    out: String,
    err: String,
    success: bool,
}

fn run_verify(path: &Path, z3: &Path) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_lang0"))
        .arg("تحقق")
        .arg(path)
        .env("NAHJ_Z3", z3)
        .output()
        .expect("cannot run the lang0 binary");
    Run { out: String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), err: String::from_utf8_lossy(&o.stderr).to_string(), success: o.status.success() }
}

fn check_group(prefix: &str, min_files: usize) {
    let Some(z3) = z3() else { return };
    let files = fixtures(prefix);
    assert!(files.len() >= min_files, "expected at least {min_files} `{prefix}*` fixtures, found {}", files.len());
    let mut failures: Vec<String> = vec![];
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        let expect = expectations(&src);
        assert!(!expect.is_empty(), "{name} has no `-- expect:` line");
        let run = run_verify(path, &z3);
        let got = parse_report(&run.out);
        for (fname, want) in &expect {
            match got.get(fname) {
                Some(g) if g == want => {}
                other => failures.push(format!("{name}: function {fname}: expected {want:?}, the report says {other:?}\n--- report ---\n{}{}", run.out, run.err)),
            }
        }
        let all_proved = expect.iter().all(|(_, v)| *v == Verdict::Proved);
        if all_proved && !run.success {
            failures.push(format!("{name}: everything is proved, so the command must exit 0\n{}{}", run.out, run.err));
        }
        if !all_proved && run.success {
            failures.push(format!("{name}: something is not proved, so the command must not exit 0\n{}", run.out));
        }
        if prefix == "proved_" {
            // the assumptions of a proved verdict are listed
            let all = format!("{}{}", run.out, run.err);
            let lower = all.to_lowercase();
            for token in ["X004", "i64"] {
                if !all.contains(token) {
                    failures.push(format!("{name}: the proved verdict does not list its assumptions (no `{token}` in the report)\n{}", run.out));
                }
            }
            if !(lower.contains("arduino") || all.contains("أردوينو")) {
                failures.push(format!("{name}: the assumptions do not say the proof is not for Arduino\n{}", run.out));
            }
        }
    }
    assert!(failures.is_empty(), "{} problem(s):\n\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn proved_fixtures_are_proved_and_list_their_assumptions() {
    check_group("proved_", 10);
}

/// The negative cases of page 02 (and their descending mirrors), the file-defined `مطلق`, `اطبع 10 // ن` and the call
/// preconditions inside `اطبع`: every one must be REJECTED. «ممنوع القص» (stage A page): never skip these.
#[test]
fn refuted_fixtures_are_rejected() {
    check_group("refuted_", 12);
}

#[test]
fn break_continue_and_loop_variable_writes_stay_unsupported() {
    check_group("unsupported_", 3);
}

/// Guards against deleting a fixture the criteria depend on.
#[test]
fn the_fixtures_the_pages_ask_for_exist() {
    let have: Vec<String> = fixtures("").iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
    for want in [
        "proved_sum_n0.l0",
        "proved_empty_range_ascending.l0",
        "proved_empty_range_descending.l0",
        "proved_user_abs.l0",
        "proved_say_division_guarded.l0",
        "proved_say_call_precondition.l0",
        "refuted_post_after_empty_ascending.l0",
        "refuted_post_after_empty_descending.l0",
        "refuted_sum_missing_precondition.l0",
        "refuted_sum_descending_missing_precondition.l0",
        "refuted_assumes_loop_runs_ascending.l0",
        "refuted_assumes_loop_runs_descending.l0",
        "refuted_user_abs_shadows_builtin.l0",
        "refuted_say_division_by_zero.l0",
        "refuted_say_call_precondition.l0",
    ] {
        assert!(have.iter().any(|h| h == want), "fixture {want} is missing from tests/a1/verify");
    }
}

/// The existing playground proofs must keep working after the loop rule changes (13 and 14 prove, 15 is refuted).
#[test]
fn the_playground_proofs_still_behave() {
    let Some(z3) = z3() else { return };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/playground");
    for (file, ok) in [("13-برهان-المجموع.l0", true), ("14-برهان-أكبر.l0", true), ("15-برهان-خاطئ.l0", false)] {
        let run = run_verify(&dir.join(file), &z3);
        assert_eq!(run.success, ok, "{file}:\n{}{}", run.out, run.err);
    }
}
