//! In the light (core) build the tool subcommands exist but only explain how to get the tools build.
#![cfg(not(feature = "tools"))]

use std::process::Command;

mod scratch_dir;
use scratch_dir::Scratch;

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).output().expect("run lang0");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn tool_commands_answer_with_the_tools_message_in_the_core_build() {
    let dir = Scratch::new("lang0-core-msg-test");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("x.l0");
    std::fs::write(&f, "اطبع 1\n").unwrap();
    let f = f.to_string_lossy().to_string();
    for (args, feature) in [
        (vec!["حوّل", f.as_str(), "--إلى", "بايثون"], "codegen-python"),
        (vec!["نسّق", f.as_str()], "fmt"),
        (vec!["أردوينو", f.as_str()], "codegen-arduino"),
        (vec!["تحقق", f.as_str()], "verify"),
        (vec!["اختبر", f.as_str()], "contract-tests"),
    ] {
        // each tool is only missing when its own feature is off (e.g. `--features fmt` alone is a valid build)
        let have = match feature {
            "codegen-python" => cfg!(feature = "codegen-python"),
            "fmt" => cfg!(feature = "fmt"),
            "contract-tests" => cfg!(feature = "contract-tests"),
            "codegen-arduino" => cfg!(feature = "codegen-arduino"),
            _ => cfg!(feature = "verify"),
        };
        if have {
            continue;
        }
        let (code, err) = run(&args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(err.contains("هذه الأداة غير متاحة في النسخة الخفيفة"), "{args:?}: {err}");
        assert!(err.contains("--features"), "{args:?}: {err}");
    }
}
