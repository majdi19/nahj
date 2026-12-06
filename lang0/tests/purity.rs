//! D15: the inferred purity against labelled cases (tests/purity/*.nahj, rules in قرارات/النقاء-القواعد.md).
//! Every top-level function carries a label line `# نقية: name` or `# غير_نقية: name`. Not one impure function may be
//! called pure, and at least 80% of the pure ones must be found.

use lang0::lexer::normalize_ident;
use lang0::span::SourceMap;

#[test]
fn labelled_cases() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/purity");
    let (mut cases, mut pure, mut found) = (0, 0, 0);
    let (mut false_pure, mut missed, mut broken) = (Vec::new(), Vec::new(), Vec::new());
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&path).unwrap();
        let mut sm = SourceMap::default();
        let id = sm.add(file.clone(), src.clone());
        let Ok(prog) = lang0::parser::parse(&src, id) else {
            broken.push(format!("{file}: does not parse"));
            continue;
        };
        let verdicts = lang0::purity::analyze(&prog);
        let mut labelled = 0;
        for line in src.lines() {
            let Some(rest) = line.trim().strip_prefix('#') else { continue };
            let Some((label, name)) = rest.split_once(':') else { continue };
            let want = match label.trim() {
                "نقية" => true,
                "غير_نقية" => false,
                _ => continue,
            };
            let name = normalize_ident(name.trim());
            let Some(v) = verdicts.iter().find(|v| !v.method && v.name == name) else {
                broken.push(format!("{file}: no function {name}"));
                continue;
            };
            labelled += 1;
            cases += 1;
            pure += want as usize;
            match (want, v.pure) {
                (true, true) => found += 1,
                (false, true) => false_pure.push(format!("{file}: {name}")),
                (true, false) => missed.push(format!("{file}: {name}")),
                _ => {}
            }
        }
        let functions = verdicts.iter().filter(|v| !v.method).count();
        if labelled < functions {
            broken.push(format!("{file}: {functions} functions, {labelled} labels"));
        }
    }
    println!("cases {cases}, truly pure {pure}, found {found}, false pure {}", false_pure.len());
    println!("missed: {missed:#?}");
    assert!(broken.is_empty(), "broken cases: {broken:#?}");
    assert!(cases >= 200, "only {cases} cases");
    assert!(false_pure.is_empty(), "called pure but labelled impure: {false_pure:#?}");
    assert!(found * 100 >= pure * 80, "found {found} of {pure} pure functions");
}
