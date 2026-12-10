//! `--version` (and `نسخة`, `version`) print the language name and the version of Cargo.toml: the x64 compiler prints the same line
//! (`نهج-بنهج/فحص_إصدار_صغير_x64.py` compares them).

use std::process::Command;

#[test]
fn the_version_line_is_name_and_cargo_version() {
    for arg in ["--version", "نسخة", "version"] {
        let o = Command::new(env!("CARGO_BIN_EXE_lang0")).arg(arg).output().expect("run lang0");
        let out = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n");
        assert!(o.status.success(), "{arg}");
        assert_eq!(out, format!("نهج {}\n", env!("CARGO_PKG_VERSION")), "{arg}");
    }
}
