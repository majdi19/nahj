//! Automatic memoisation of pure, explosively recursive functions (A5, piece «تذكّر», `src/vm/memo.rs`), behind `--تذكر`
//! (off by default). With the flag a function that is pure (D15), calls itself from two or more places and calls no other
//! function of the program may keep its results by argument. Nothing a program can see changes except the time: every
//! program here is run twice, with and without the flag, and must print the same and exit the same way.

use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

fn run(path: &std::path::Path, args: &[&str]) -> (Option<i32>, String, Duration) {
    let t = Instant::now();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).arg(path).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), t.elapsed())
}

fn write(case: &str, src: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("nahj-memo-{}-{case}.nahj", std::process::id()));
    fs::write(&path, src).unwrap();
    path
}

/// Same output and exit code with the flag, with the flag under a memory limit (where it does nothing), and without.
fn same(case: &str, src: &str) -> String {
    let path = write(case, src);
    let plain = run(&path, &[]);
    let on = run(&path, &["--تذكر"]);
    let limited = run(&path, &["--تذكر", "--ذاكرة", "256م"]);
    let tree = run(&path, &["--تذكر", "--مفسر"]);
    let _ = fs::remove_file(&path);
    assert_eq!((on.0, &on.1), (plain.0, &plain.1), "[{case}] with the flag (left) differs from without it (right)");
    assert_eq!((tree.0, &tree.1), (plain.0, &plain.1), "[{case}] the tree interpreter with the flag differs");
    // under a limit an error of the limit itself may differ in position only; the answer must not
    assert_eq!(limited.1, plain.1, "[{case}] under a memory limit");
    plain.1
}

const FIB: &str = "عرّف فيب ن\n    إذا ن أصغر من 2\n        أرجع ن\n    ليكن أ = فيب (ن - 1)\n    ليكن ب = فيب (ن - 2)\n    أرجع أ + ب\n";

#[test]
fn fib_90_takes_no_time_with_the_flag() {
    let path = write("fib90", &format!("{FIB}اطبع فيب 90\n"));
    let (code, out, took) = run(&path, &["--تذكر"]);
    let _ = fs::remove_file(&path);
    assert_eq!((code, out.as_str()), (Some(0), "2880067194370816120\n"));
    assert!(took < Duration::from_millis(1500), "fib 90 took {took:?}");
}

#[test]
fn small_results_are_the_same() {
    assert_eq!(same("fib25", &format!("{FIB}اطبع فيب 25\nاطبع فيب 1\nاطبع فيب 0\n")), "75025\n1\n0\n");
    // binomial: two self calls with two arguments
    same("binom", "عرّف ن_اختر ن مع ك\n    إذا ك يساوي 0\n        أرجع 1\n    إذا ك يساوي ن\n        أرجع 1\n    ليكن أ = ن_اختر (ن - 1) مع (ك - 1)\n    ليكن ب = ن_اختر (ن - 1) مع ك\n    أرجع أ + ب\nاطبع ن_اختر 16 مع 7\nاطبع ن_اختر 18 مع 9\n");
    // texts and booleans as arguments
    same("text_arg", "عرّف ع س مع ن\n    إذا ن أصغر من 1\n        أرجع س\n    ليكن أ = ع (س + \"ا\") مع (ن - 1)\n    ليكن ب = ع س مع (ن - 1)\n    أرجع أ + ب\nاطبع طول (ع \"ب\" مع 10)\n");
}

#[test]
fn an_integer_and_the_float_with_the_same_value_stay_apart() {
    // the result tells which one it was given
    same(
        "int_float",
        "عرّف ن ش\n    إذا ش أصغر من 1\n        أرجع ش\n    ليكن أ = ن (ش - 1)\n    ليكن ب = ن (ش - 2)\n    أرجع أ + ب\nاطبع ن 12\nاطبع ن 12.0\nاطبع ن 12\nاطبع ن 12.0\n",
    );
}

#[test]
fn whatever_is_not_pure_is_left_alone() {
    // a call that prints is not memoised: the output has a line for every call
    same("prints", "عرّف ط ن\n    اطبع \"نداء\"\n    إذا ن أصغر من 2\n        أرجع ن\n    ليكن أ = ط (ن - 1)\n    ليكن ب = ط (ن - 2)\n    أرجع أ + ب\nاطبع ط 12\nاطبع ط 12\n");
    // reads a global variable that changes between the calls
    same("global", "ليكن ع = 0\nعرّف ق ن\n    إذا ن أصغر من 2\n        أرجع ن + ع\n    ليكن أ = ق (ن - 1)\n    ليكن ب = ق (ن - 2)\n    أرجع أ + ب\nاطبع ق 10\nع = 5\nاطبع ق 10\nع = 7\nاطبع ق 10\n");
    // writes a global variable
    same("writes_global", "ليكن ع = 0\nعرّف ق ن\n    ع = ع + 1\n    إذا ن أصغر من 2\n        أرجع ن\n    ليكن أ = ق (ن - 1)\n    ليكن ب = ق (ن - 2)\n    أرجع أ + ب\nاطبع ق 10\nاطبع ع\nاطبع ق 10\nاطبع ع\n");
    // a list as the argument is not a key
    same("list_arg", "عرّف م ق مع ن\n    إذا ن أصغر من 1\n        أرجع طول ق\n    ليكن أ = م ق مع (ن - 1)\n    ليكن ب = م ق مع (ن - 2)\n    أرجع أ + ب\nاطبع م (قائمة 1 و 2) مع 10\n");
    // calls another function of the program
    same("other_fn", "عرّف زد ن\n    أرجع ن + 1\nعرّف ف ن\n    إذا ن أصغر من 2\n        أرجع ن\n    ليكن أ = ف (زد (ن - 2))\n    ليكن ب = ف (ن - 2)\n    أرجع أ + ب\nاطبع ف 15\n");
}

#[test]
fn an_error_is_the_same_error() {
    // a division by zero deep in the recursion
    same("zero", "عرّف ق ن\n    إذا ن يساوي 3\n        أرجع 10 / (ن - 3)\n    إذا ن أصغر من 2\n        أرجع ن\n    ليكن أ = ق (ن - 1)\n    ليكن ب = ق (ن - 2)\n    أرجع أ + ب\nاطبع ق 10\n");
    // the recursion limit (X015): a result computed near the top must not be handed to a deeper caller that would hit the limit
    same(
        "depth",
        "عرّف د ن مع ك\n    إذا ن يساوي 0\n        أرجع 0\n    إذا ك يساوي 1\n        أرجع د (ن - 1) مع 0\n    أرجع 1 + (د (ن - 1) مع 1)\nعرّف م ن\n    إذا ن يساوي 0\n        أرجع د 1500 مع 0\n    أرجع م (ن - 1)\nاطبع د 1500 مع 0\nاطبع م 600\n",
    );
    // and when it fits, the cached value is the right one
    same("depth_fits", "عرّف د ن مع ك\n    إذا ن يساوي 0\n        أرجع 0\n    إذا ك يساوي 1\n        أرجع د (ن - 1) مع 0\n    أرجع 1 + (د (ن - 1) مع 1)\nعرّف م ن\n    إذا ن يساوي 0\n        أرجع د 1500 مع 0\n    أرجع م (ن - 1)\nاطبع د 1500 مع 0\nاطبع م 100\n");
}
