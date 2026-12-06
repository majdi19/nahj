//! The source extensions: `.nahj` is the current one (`.نهج` its Arabic spelling); the earlier `.noon`, `.نون` and `.l0` still
//! run, import and are found when a program is named without its extension (`قرارات/اسم-اللغة.md`).

use std::path::{Path, PathBuf};
use std::process::Command;

use lang0::config;

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nahj-exts-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(dir: &Path, program: &str) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).arg(program).current_dir(dir).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n") + &String::from_utf8_lossy(&o.stderr);
    (o.status.success(), text.trim().to_string())
}

fn module(value: u32) -> String {
    format!("عرّف قيمتي س\n    أرجع س + {value}\n")
}

const MAIN: &str = "استخدم مكتبتي\nاطبع قيمتي 1\n";

#[test]
fn the_list() {
    assert_eq!(config::FILE_EXT, "nahj");
    assert_eq!(config::all_exts().collect::<Vec<_>>(), ["nahj", "نهج", "noon", "نون", "l0"]);
}

#[test]
fn every_extension_runs_and_imports() {
    for ext in config::all_exts() {
        let d = folder(&format!("one-{ext}"));
        std::fs::write(d.join(format!("مكتبتي.{ext}")), module(10)).unwrap();
        std::fs::write(d.join(format!("برنامجي.{ext}")), MAIN).unwrap();
        assert_eq!(run(&d, &format!("برنامجي.{ext}")), (true, "11".to_string()), "{ext}");
        // named without its extension
        assert_eq!(run(&d, "برنامجي"), (true, "11".to_string()), "{ext}, no extension");
        std::fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn the_current_extension_wins_over_the_earlier_one() {
    let d = folder("both");
    std::fs::write(d.join("مكتبتي.nahj"), module(10)).unwrap();
    std::fs::write(d.join("مكتبتي.noon"), module(20)).unwrap();
    std::fs::write(d.join("برنامجي.nahj"), MAIN).unwrap();
    std::fs::write(d.join("برنامجي.noon"), "اطبع 0\n").unwrap();
    assert_eq!(run(&d, "برنامجي"), (true, "11".to_string()));
    std::fs::remove_dir_all(&d).unwrap();
}

#[cfg(feature = "packs")]
#[test]
fn a_pack_with_either_extension() {
    for ext in ["nahj", "noon"] {
        let d = folder(&format!("pack-{ext}"));
        let pack = d.join(config::PACK_DIR).join("مكتبتي");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join(format!("مكتبتي.{ext}")), module(5)).unwrap();
        std::fs::write(d.join("برنامجي.nahj"), MAIN).unwrap();
        assert_eq!(run(&d, "برنامجي.nahj"), (true, "6".to_string()), "{ext}");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
