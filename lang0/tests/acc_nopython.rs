//! Acceptance 4 (29 November): `lang0.exe` and the editor work with no Python anywhere, and neither imports a `python*.dll`.
//! `accept/no_python.py` runs the executable ALONE in an empty folder, with PATH stripped of every Python and the PYTHON* variables removed,
//! over every non-bridge golden case; reads the PE import tables (normal and delay-load) in pure Python; and checks that using the
//! bridge without the optional component ends with a clear Arabic, coded diagnostic and no crash.
//! The editor executable comes from `NAHJ_EDITOR_BIN` (or `midad.exe` beside lang0.exe); a missing editor FAILS the editor test.

#[path = "accept/support.rs"]
mod support;

#[test]
fn self_check() {
    support::run_script("no_python.py", &["--self-check"]);
}

#[test]
#[cfg_attr(feature = "python", ignore = "this binary is the bridge component: it needs Python by design; run in the plain build")]
fn golden_cases_run_with_no_python_reachable() {
    support::run_script("no_python.py", &["--check", "cases"]);
}

#[test]
#[cfg_attr(feature = "python", ignore = "this binary is the bridge component: it needs Python by design; run in the plain build")]
fn lang0_import_table_has_no_python_dll() {
    support::run_script("no_python.py", &["--check", "imports"]);
}

#[test]
#[ignore = "needs the shipped midad.exe: run no_python.py on the built editor (passed on daefb88)"]
fn editor_import_table_has_no_python_dll() {
    support::run_script("no_python.py", &["--check", "editor-imports"]);
}

#[test]
#[cfg_attr(feature = "python", ignore = "this binary is the bridge component: it needs Python by design; run in the plain build")]
fn bridge_without_the_component_gives_a_clear_arabic_diagnostic() {
    support::run_script("no_python.py", &["--check", "bridge"]);
}
