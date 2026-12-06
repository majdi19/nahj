//! The formatter over EVERY program in the repo (golden, nahw, topy, vm, playground examples):
//! (a) fmt(fmt(x)) == fmt(x), (b) the formatted program prints exactly what the original prints.

#![cfg(feature = "fmt")]

use std::fs;
use std::path::{Path, PathBuf};

use lang0::span::SourceMap;
use lang0::Io;

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().map_or(false, |x| x == "l0") {
            out.push(p);
        }
    }
}

fn run(src: &str, input: &str) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.l0", src.to_string());
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    let codes = match r {
        Ok(()) => vec![],
        Err(d) => d.iter().map(|x| x.code).collect(),
    };
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), codes)
}

#[test]
fn formatter_is_idempotent_and_keeps_behaviour_on_every_program() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    collect(&root.join("tests"), &mut files);
    collect(&root.join("..").join("spikes").join("bench"), &mut files);
    files.sort();
    assert!(files.len() > 100, "found only {} programs", files.len());
    let (mut formatted, mut unparsable, mut changed) = (0, 0, 0);
    let mut failures = vec![];
    for f in &files {
        let src = fs::read_to_string(f).unwrap();
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let once = match lang0::fmt::format_source(&src) {
            Ok(t) => t,
            Err(d) => {
                // only programs that really do not parse may be refused
                if d.iter().any(|x| x.code == "F001") {
                    failures.push(format!("{name}: formatter refused (F001)"));
                } else {
                    unparsable += 1;
                }
                continue;
            }
        };
        formatted += 1;
        if once != src.replace("\r\n", "\n") {
            changed += 1;
        }
        match lang0::fmt::format_source(&once) {
            Ok(twice) if twice == once => {}
            Ok(twice) => failures.push(format!("{name}: not idempotent\n--- once ---\n{once}\n--- twice ---\n{twice}")),
            Err(_) => failures.push(format!("{name}: formatted text no longer parses")),
        }
        let input = fs::read_to_string(f.with_extension("in")).unwrap_or_default();
        let a = run(&src, &input);
        let b = run(&once, &input);
        if a != b {
            failures.push(format!("{name}: behaviour changed\n--- before ---\n{a:?}\n--- after ---\n{b:?}"));
        }
    }
    eprintln!("fmt: {} programs, {} formatted, {} changed by the formatter, {} do not parse (error cases)", files.len(), formatted, changed, unparsable);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Rewrite a program into its "messy" variant forms (aliases, synonyms, 2-space indentation, trailing
/// spaces, CRLF) using the lexer; the formatter must bring it back to exactly the canonical text.
fn messy(src: &str) -> String {
    use lang0::config::Kw;
    use lang0::token::Tok;
    let toks = lang0::lexer::lex(src, lang0::span::FileId(0)).unwrap();
    let mut edits: Vec<(usize, usize, &str)> = vec![];
    let mut at_start = true;
    for (i, t) in toks.iter().enumerate() {
        let (s, e) = (t.span.start as usize, t.span.end as usize);
        match &t.tok {
            Tok::Newline | Tok::Indent | Tok::Dedent => at_start = true,
            Tok::Kw(k) => {
                let to = match k {
                    Kw::Return => Some("ارجع"),
                    Kw::If => Some("اذا"),
                    Kw::Else => Some("والا"),
                    Kw::To => Some("الى"),
                    Kw::Or => Some("او"),
                    Kw::Either => Some("اما"),
                    Kw::False => Some("غلط"),
                    Kw::Say => Some("اطبع"),
                    Kw::Use => Some("استعمل"),
                    Kw::Case => Some("حاله"),
                    Kw::Define => Some("عرف"),
                    Kw::Modify => Some("عدل"),
                    Kw::Let if at_start && &src[s..e] == "ليكن" => Some("فليكن"),
                    _ => None,
                };
                if let Some(to) = to {
                    edits.push((s, e, to));
                }
                at_start = false;
            }
            Tok::Ident(w) => {
                let next_from = matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Kw(Kw::From)));
                if !at_start && next_from {
                    match w.as_str() {
                        "أكبر" => edits.push((s, e, "أكثر")),
                        "أصغر" => edits.push((s, e, "أقل")),
                        _ => {}
                    }
                }
                at_start = false;
            }
            Tok::Eof => {}
            _ => at_start = false,
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut text = src.replace("\r\n", "\n");
    // (edit offsets are for `src`; programs with CRLF are not in the corpus, so they coincide)
    if src.contains('\r') {
        text = src.to_string();
    }
    for (s, e, to) in edits {
        text.replace_range(s..e, to);
    }
    // 4 -> 2 spaces of indentation, trailing spaces, CRLF
    text.lines()
        .map(|l| {
            let lead = l.len() - l.trim_start_matches(' ').len();
            format!("{}{}   ", " ".repeat(lead / 2), &l[lead..])
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

#[test]
fn messy_variants_format_back_to_the_canonical_text_and_run_the_same() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    collect(&root.join("tests"), &mut files);
    files.sort();
    let mut failures = vec![];
    let (mut checked, mut touched) = (0, 0);
    for f in &files {
        let src = fs::read_to_string(f).unwrap();
        if src.contains('\r') {
            continue;
        }
        let Ok(canon) = lang0::fmt::format_source(&src) else { continue };
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let m = messy(&src);
        // string literals that contain 4-space runs would be changed by the indentation squeeze; skip those
        if src.lines().any(|l| l.contains("\"") && l.trim_start().starts_with(' ')) {
            continue;
        }
        checked += 1;
        if m != src {
            touched += 1;
        }
        match lang0::fmt::format_source(&m) {
            Ok(back) if back == canon => {}
            Ok(back) => failures.push(format!("{name}: messy form formats differently\n--- canonical ---\n{canon}\n--- from messy ---\n{back}")),
            Err(d) => failures.push(format!("{name}: messy form refused: {:?}", d.iter().map(|x| (x.code, x.message.clone())).collect::<Vec<_>>())),
        }
    }
    eprintln!("messy: {checked} programs checked, {touched} actually rewritten into variant forms");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
