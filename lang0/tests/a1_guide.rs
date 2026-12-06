//! Stage A1, criterion 4 (page `المرحلة-أ.md`): the guide, `SYNTAX.md`, the examples, the formatter and the editor words are
//! updated, and EVERY complete code block of the guide runs under a test.
//!
//!   - `docs/ref/*.md`: each entry has an example (```نهج) and its output (the block after `- الناتج:`). The example is written to
//!     `مثال.l0` in a scratch folder and run with the `lang0` binary (tree interpreter and VM). What it prints on stdout followed by
//!     its diagnostics on stderr must equal the block (the error entries show the rendered diagnostic). Python-bridge examples are
//!     skipped when the `python` feature is off, like the golden tests do.
//!   - `SYNTAX.md`: every fenced block is a complete program and must run without an error (blocks marked with another language
//!     tag, e.g. ```text, are not Nahj).
//!   - the descending loop is documented: SYNTAX.md and the guide say `نزولا`, no longer claim that `من 3 إلى 1` counts down, and
//!     the editor's word lists know the word.
//!   - the examples and tests no longer contain a literal old-style descending loop (`scan_descending_loops.py --check`).
//! Known today: the entry `X023` of `أخطاء.md` still shows the old «needs Python» message for `استخدم إحصاء`, which is native now.

#[path = "a1/support.rs"]
mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Example {
    file: String,
    title: String,
    code: Option<String>,
    output: Option<String>,
}

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn parse_guide(md: &str, file: &str) -> Vec<Example> {
    let text = md.replace("\r\n", "\n");
    let mut entries: Vec<Example> = vec![];
    let mut cur: Option<Example> = None;
    let mut field = String::new();
    let mut fence: Option<(bool, Vec<&str>)> = None; // (is the output block, lines so far)
    for raw in text.lines() {
        if fence.is_some() {
            if raw.trim() == "```" {
                let (is_output, lines) = fence.take().unwrap();
                if let Some(e) = cur.as_mut() {
                    let body = lines.join("\n");
                    if is_output {
                        e.output = Some(body);
                    } else {
                        e.code = Some(body);
                    }
                }
            } else {
                fence.as_mut().unwrap().1.push(raw);
            }
            continue;
        }
        if let Some(t) = raw.strip_prefix("## ") {
            if let Some(e) = cur.take() {
                entries.push(e);
            }
            cur = Some(Example { file: file.to_string(), title: t.trim().to_string(), code: None, output: None });
            field.clear();
            continue;
        }
        if raw.starts_with("```") {
            fence = Some((field == "الناتج", vec![]));
            continue;
        }
        if let Some(rest) = raw.strip_prefix("- ") {
            if let Some(i) = rest.find(':') {
                field = rest[..i].trim().to_string();
            }
        }
    }
    if let Some(e) = cur.take() {
        entries.push(e);
    }
    entries
}

fn guide_examples() -> Vec<Example> {
    let dir = crate_dir().join("docs").join("ref");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).expect("lang0/docs/ref").filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "md")).collect();
    files.sort();
    let mut all = vec![];
    for f in files {
        let md = fs::read_to_string(&f).unwrap();
        all.extend(parse_guide(&md, &f.file_name().unwrap().to_string_lossy()));
    }
    all
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0_a1_{name}_{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    d
}

/// stdout followed by stderr (the rendered diagnostics), line ends normalised, run in `dir`.
fn run_program(code: &str, vm: bool, dir: &Path) -> (String, bool) {
    fs::write(dir.join("مثال.l0"), format!("{code}\n")).unwrap();
    // a private copy: the guide shows lang0 WITHOUT the Python component, which a full build leaves next to the binary in target/
    let exe = dir.join("lang0-guide.exe");
    if !exe.exists() {
        std::fs::copy(support::lang0_bin(), &exe).expect("copy lang0");
    }
    let mut cmd = Command::new(&exe);
    if vm {
        cmd.arg("--vm");
    }
    let o = cmd.arg("مثال.l0").current_dir(dir).env("LANG0_SEED", "12345").stdin(Stdio::null()).output().expect("cannot run lang0");
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).replace("\r\n", "\n");
    (without_pack_hint(&text), o.status.success())
}

/// An engine built with packs adds one sentence to the X017 help; the guide shows the core engine's text.
fn without_pack_hint(text: &str) -> String {
    const START: &str = " وإن كانت حزمة، فضعها في مجلد «";
    let mut out = text.to_string();
    while let Some(i) = out.find(START) {
        let Some(j) = out[i..].find("».") else { break };
        out.replace_range(i..i + j + "».".len(), "");
    }
    out
}

fn needs_python(code: &str) -> bool {
    code.contains("بايثون \"") || code.contains("مكتبة بايثون")
}

#[test]
fn every_guide_example_runs_and_prints_its_output() {
    let examples = guide_examples();
    assert!(examples.len() >= 100, "found only {} guide entries: the parser of this test is broken or the guide shrank", examples.len());
    let dir = scratch("guide");
    let mut failures: Vec<String> = vec![];
    let mut ran = 0;
    for e in &examples {
        let (Some(code), Some(expected)) = (&e.code, &e.output) else {
            failures.push(format!("{} / {}: the entry lacks an example or an output block", e.file, e.title));
            continue;
        };
        if needs_python(code) && !cfg!(feature = "python") {
            continue;
        }
        // the X023 entry shows the error of a Python-only library in a build WITHOUT Python; with the feature on the import just works
        if cfg!(feature = "python") && expected.contains("[X023]") {
            continue;
        }
        for vm in [false, true] {
            let (got, _) = run_program(code, vm, &dir);
            ran += 1;
            if got.trim_end() != expected.replace("\r\n", "\n").trim_end() {
                failures.push(format!(
                    "{} / {} [{}]\n--- expected ---\n{}\n--- got ---\n{}",
                    e.file,
                    e.title,
                    if vm { "vm" } else { "tree" },
                    expected.trim_end(),
                    got.trim_end()
                ));
            }
        }
    }
    let _ = fs::remove_dir_all(&dir);
    assert!(ran >= 200, "only {ran} runs happened");
    assert!(failures.is_empty(), "{} guide example(s) failed:\n\n{}", failures.len(), failures.join("\n\n"));
}

/// Every fenced block of SYNTAX.md is a complete program (the one tagged with another language is skipped): it must run.
#[test]
fn every_complete_block_of_syntax_md_runs() {
    let text = fs::read_to_string(crate_dir().join("SYNTAX.md")).expect("SYNTAX.md").replace("\r\n", "\n");
    let mut blocks: Vec<(usize, String)> = vec![];
    let mut cur: Option<(usize, Vec<&str>)> = None;
    let mut skip = false;
    for (i, line) in text.lines().enumerate() {
        if let Some(tag) = line.strip_prefix("```") {
            match cur.take() {
                Some((start, lines)) => {
                    if !skip {
                        blocks.push((start, lines.join("\n")));
                    }
                }
                None => {
                    let tag = tag.trim();
                    skip = !(tag.is_empty() || tag == "نهج");
                    cur = Some((i + 1, vec![]));
                }
            }
        } else if let Some((_, lines)) = cur.as_mut() {
            lines.push(line);
        }
    }
    assert!(!blocks.is_empty(), "no fenced Nahj block found in SYNTAX.md");
    let dir = scratch("syntax");
    let mut failures = vec![];
    for (line, code) in &blocks {
        if needs_python(code) && !cfg!(feature = "python") {
            continue;
        }
        for vm in [false, true] {
            let (out, ok) = run_program(code, vm, &dir);
            if !ok {
                failures.push(format!("SYNTAX.md block at line {line} [{}] failed:\n{out}", if vm { "vm" } else { "tree" }));
            }
        }
    }
    let _ = fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn strip_marks(s: &str) -> String {
    s.chars().filter(|c| !('\u{64B}'..='\u{652}').contains(c) && *c != '\u{670}').collect()
}

#[test]
fn the_descending_loop_is_documented_and_the_old_claims_are_gone() {
    let syntax = fs::read_to_string(crate_dir().join("SYNTAX.md")).unwrap();
    assert!(strip_marks(&syntax).contains("نزولا"), "SYNTAX.md does not mention the descending word `نزولا`");
    assert!(!syntax.contains("descending if A > B"), "SYNTAX.md still says `من A إلى B` descends when A > B");
    let guide: String = guide_examples().iter().map(|e| format!("{}\n", e.title)).collect();
    assert!(strip_marks(&guide).contains("نزولا"), "no guide entry is about `نزولا`");
    let words = fs::read_to_string(crate_dir().join("docs").join("ref").join("كلمات.md")).unwrap();
    assert!(!words.contains("بتعد تنازلي"), "docs/ref/كلمات.md still says the loop counts down when أ > ب");
    // the word lists of the editors
    let repo = crate_dir().join("..");
    for rel in ["editor/src/lang-mode.js", "editors/vscode/syntaxes/lang0.tmLanguage.json"] {
        let t = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert!(strip_marks(&t).contains("نزول"), "{rel} does not know the word `نزولا`");
    }
}

/// The inventory `قرارات/جرد-الحلقات-النازلة.md` lists the loops to convert; this stays red until the certain ones
/// (both bounds written, a > b) are converted: converting before the switch is the page's rule.
#[test]
fn no_certain_old_style_descending_loop_is_left_in_the_repository() {
    support::run_script("scan_descending_loops.py", &["--check"]);
}

#[test]
fn the_inventory_file_exists() {
    let inv = crate_dir().join("..").join("قرارات").join("جرد-الحلقات-النازلة.md");
    let text = fs::read_to_string(&inv).expect("قرارات/جرد-الحلقات-النازلة.md");
    assert!(text.contains("## "), "the inventory file is empty");
}
