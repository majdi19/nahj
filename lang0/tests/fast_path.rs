//! The opt-in fast path (`lang0 --سريع`): the same output, exit code and diagnostics as the engine, a cache that is not rebuilt,
//! and a silent fall back. Needs the `fast` feature and a `rustc` on PATH (without one the tests only check the fall back).
#![cfg(feature = "fast")]

use std::path::PathBuf;
use std::process::Command;

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_lang0")
}

fn have_rustc() -> bool {
    Command::new("rustc").arg("-V").output().map(|o| o.status.success()).unwrap_or(false)
}

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("nahj-fast-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Run {
    out: Vec<u8>,
    err: String,
    code: i32,
}

fn run(args: &[&str], cache: &PathBuf) -> Run {
    let o = Command::new(exe()).args(args).env("NAHJ_FAST_CACHE", cache).env("NAHJ_BIDI", "0").output().unwrap();
    Run { out: o.stdout, err: String::from_utf8_lossy(&o.stderr).into_owned(), code: o.status.code().unwrap_or(-1) }
}

fn program(dir: &Dir, name: &str, src: &str) -> String {
    let p = dir.0.join(name);
    std::fs::write(&p, src).unwrap();
    p.to_string_lossy().into_owned()
}

fn cached_exes(cache: &PathBuf) -> usize {
    std::fs::read_dir(cache).map(|r| r.flatten().filter(|e| e.path().extension().is_some_and(|x| x == std::env::consts::EXE_EXTENSION) && !e.path().to_string_lossy().contains(".tmp")).count()).unwrap_or(0)
}

const SUM: &str = "ليكن م = 0\nلكل ع من 1 إلى 1000\n    م = م + ع * ع\nاطبع م\nاطبع \"تمّ\"\n";

#[test]
fn same_output_as_the_engine_and_a_cache_that_is_not_rebuilt() {
    let d = Dir::new("same");
    let cache = d.0.join("cache");
    let f = program(&d, "p.nahj", SUM);
    let engine = run(&[&f], &cache);
    let fast = run(&["--سريع", &f], &cache);
    assert_eq!(engine.out, fast.out);
    assert_eq!(engine.code, fast.code);
    if have_rustc() {
        assert!(fast.err.is_empty(), "no note when the fast path ran: {}", fast.err);
        assert_eq!(cached_exes(&cache), 1);
        let before = std::fs::read_dir(&cache).unwrap().flatten().find(|e| e.path().extension().is_some_and(|x| x == std::env::consts::EXE_EXTENSION)).unwrap().metadata().unwrap().len();
        let again = run(&["--fast", &f], &cache);
        assert_eq!(again.out, engine.out);
        assert_eq!(cached_exes(&cache), 1, "the second run reuses the compiled program");
        assert!(before > 0);
    }
}

#[test]
fn a_program_beyond_the_fast_path_falls_back_with_one_note() {
    let d = Dir::new("fallback");
    let cache = d.0.join("cache");
    // text input is not something the fast path emits: the engine runs it
    let f = program(&d, "q.nahj", "ليكن س = (2 ^ 70) + 1\nاطبع س\nاطبع س % 1000\n");
    let engine = run(&[&f], &cache);
    let fast = run(&["--سريع", &f], &cache);
    assert_eq!(engine.out, fast.out);
    assert_eq!(engine.code, fast.code);
    assert_eq!(fast.err.lines().filter(|l| l.starts_with("ملاحظة")).count(), usize::from(have_rustc()).max(1));
    let explained = run(&["--سريع", "--اشرح", &f], &cache);
    assert!(explained.err.contains("المسار السريع:"), "{}", explained.err);
    // without the flag nothing is said and nothing is compiled
    assert!(!engine.err.contains("ملاحظة"));
}

#[test]
fn a_runtime_error_is_the_engines_error() {
    let d = Dir::new("error");
    let cache = d.0.join("cache");
    let f = program(&d, "e.nahj", "ليكن ق = قائمة 1 و 2 و 3\nاطبع \"قبل\"\nاطبع عنصر 7 من ق\nاطبع \"بعد\"\n");
    let engine = run(&[&f], &cache);
    let fast = run(&["--سريع", &f], &cache);
    assert_eq!(engine.out, fast.out);
    assert_eq!(engine.code, fast.code);
    assert_eq!(engine.err, fast.err);
    assert_eq!(engine.code, 1);
}
