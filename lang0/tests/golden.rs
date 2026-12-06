//! Golden tests. For every `tests/cases/NAME.l0`:
//! - `NAME.in`  (optional): stdin for the program
//! - `NAME.out` (optional): exact expected stdout (also checked when an error is expected)
//! - `NAME.err` (optional): the run must FAIL; each non-empty line is an error code
//!   (e.g. `X003`) that must appear among the reported diagnostics.
//! Cases for features not implemented yet live in `tests/cases/pending/` (not run).

use std::fs;
use std::path::Path;

use lang0::span::SourceMap;
use lang0::Io;

#[test]
fn golden_cases() {
    run_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases"));
}

#[test]
fn golden_nahw_cases() {
    run_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases").join("nahw"));
}

fn run_dir(dir: &Path) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "l0"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "no golden cases found");
    let mut failures = vec![];
    for path in &entries {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        // the Python bridge examples only run when the feature is on
        if !cfg!(feature = "python") && (src.contains("بايثون \"") || src.contains("مكتبة بايثون")) {
            continue;
        }
        let input = fs::read_to_string(path.with_extension("in")).unwrap_or_default();
        let expected_out = fs::read_to_string(path.with_extension("out")).ok();
        let expected_err = fs::read_to_string(path.with_extension("err")).ok();

        let mut sm = SourceMap::new();
        let id = sm.add(path.to_string_lossy().to_string(), src);
        let mut inp = input.as_bytes();
        let mut out: Vec<u8> = vec![];
        let result = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
        let out = String::from_utf8_lossy(&out).replace("\r\n", "\n");

        if let Some(exp) = &expected_out {
            let exp = exp.replace("\r\n", "\n");
            if out != exp {
                failures.push(format!("{name}: stdout mismatch\n--- expected ---\n{exp}\n--- got ---\n{out}"));
            }
        }
        match (&result, &expected_err) {
            (Ok(()), Some(_)) => failures.push(format!("{name}: expected an error, but it ran successfully")),
            (Err(d), None) => failures.push(format!("{name}: unexpected error\n{}", lang0::diag::render(d, &sm))),
            (Err(d), Some(codes)) => {
                for code in codes.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    if !d.iter().any(|x| x.code == code) {
                        failures.push(format!(
                            "{name}: expected error code {code}, got {:?}",
                            d.iter().map(|x| x.code).collect::<Vec<_>>()
                        ));
                    }
                }
            }
            (Ok(()), None) => {}
        }
    }
    if !failures.is_empty() {
        panic!("{} of {} golden cases failed:\n\n{}", failures.len(), entries.len(), failures.join("\n\n"));
    }
}

/// The playground examples must run (09 must fail with X001 and a "هل تقصد" suggestion).
#[test]
fn playground_examples() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/playground");
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "l0"))
        .collect();
    entries.sort();
    assert!(entries.len() >= 9, "playground examples not found");
    let mut failures = vec![];
    for path in &entries {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(path).unwrap();
        // the Python bridge examples only run when the feature is on
        if !cfg!(feature = "python") && (src.contains("بايثون \"") || src.contains("مكتبة بايثون")) {
            continue;
        }
        let input = fs::read_to_string(path.with_extension("in")).unwrap_or_default();
        let mut sm = SourceMap::new();
        let id = sm.add(path.to_string_lossy().to_string(), src);
        let mut inp = input.as_bytes();
        let mut out: Vec<u8> = vec![];
        let result = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
        let must_fail = name.starts_with("09");
        // verified examples (names contain «برهان»): proven, except «خاطئ» which runs fine but the verifier finds a counterexample
        // (skipped with a message when Z3 is not installed)
        #[cfg(feature = "verify")]
        if name.contains("برهان") {
            match lang0::verify::z3::find() {
                None => eprintln!("تخطّي التحقق من {name}: Z3 غير موجود"),
                Some(z3) => {
                    let mut vsm = SourceMap::new();
                    let vid = vsm.add(path.to_string_lossy().to_string(), fs::read_to_string(path).unwrap());
                    let report = lang0::verify_source(&vsm, vid, &z3).unwrap();
                    let wrong = name.contains("خاطئ");
                    if report.ok() == wrong {
                        failures.push(format!("{name}: verifier said ok={} but expected ok={}\n{}", report.ok(), !wrong, lang0::verify::render(&report, &vsm)));
                    }
                }
            }
        }
        match result {
            Ok(()) if must_fail => failures.push(format!("{name}: expected X001 but it succeeded")),
            Ok(()) => {}
            Err(d) if must_fail => {
                let ok = d.iter().any(|x| x.code == "X001" && x.help.as_deref().map_or(false, |h| h.contains("هل تقصد")));
                if !ok {
                    failures.push(format!("{name}: expected X001 with a «هل تقصد» suggestion
{}", lang0::diag::render(&d, &sm)));
                }
            }
            Err(d) => failures.push(format!("{name}: failed
{}", lang0::diag::render(&d, &sm))),
        }
    }
    if !failures.is_empty() {
        panic!("{}", failures.join("

"));
    }
}
