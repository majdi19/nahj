//! A word of the language is written in `كلمات.txt` only. This test fails when a string of the Rust sources or of the JavaScript
//! sources (editor, VS Code, playground, web) is a word of the table, or quotes one («ليكن») in a message: use `w!(kw.let)` /
//! `W('kw.let')`. Exceptions, each with its reason: `words_guard.txt`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn norm(w: &str) -> String {
    w.chars().filter(|c| !matches!(*c as u32, 0x064B..=0x0652 | 0x0640)).collect()
}

fn fold(w: &str) -> String {
    let f = |c| match c {
        'أ' | 'إ' | 'آ' => 'ا',
        'ة' => 'ه',
        c => c,
    };
    norm(w).chars().map(f).collect()
}

struct Words {
    /// every spelling of the table, normalized and folded
    all: HashSet<String>,
    /// the spellings that a message quotes as code (reserved words, built-in names, contextual words)
    code: HashSet<String>,
}

fn table(root: &Path) -> Words {
    let text = std::fs::read_to_string(root.join("كلمات.txt")).unwrap();
    let (mut all, mut code) = (HashSet::new(), HashSet::new());
    for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        for w in cols[1..].iter().flat_map(|c| c.split_whitespace()).flat_map(|w| w.split('=')) {
            all.insert(norm(w));
            all.insert(fold(w));
            if !cols[0].starts_with("hint.") && !cols[0].starts_with("type.") {
                code.insert(norm(w));
            }
        }
    }
    Words { all, code }
}

/// The string literals of a source: (line, text). `js`: also '...' and `...`, whose `${...}` parts are left out.
fn strings(src: &str, js: bool) -> Vec<(usize, String)> {
    let c: Vec<char> = src.chars().collect();
    let (mut out, mut i, mut line) = (vec![], 0, 1);
    while i < c.len() {
        match c[i] {
            '\n' => line += 1,
            '/' if c.get(i + 1) == Some(&'/') && (!js || i == 0 || c[i - 1] != ':') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    line += (c[i] == '\n') as usize;
                    i += 1;
                }
                i += 1;
            }
            // Rust: a char literal or a lifetime
            '\'' if !js => {
                if c.get(i + 1) == Some(&'\\') {
                    i += 2;
                    while i < c.len() && c[i] != '\'' {
                        i += 1;
                    }
                } else if c.get(i + 2) == Some(&'\'') {
                    i += 2;
                }
            }
            'r' if !js && c.get(i + 1) == Some(&'#') && c.get(i + 2) == Some(&'"') => {
                let at = line;
                let mut s = String::new();
                i += 3;
                while i + 1 < c.len() && !(c[i] == '"' && c[i + 1] == '#') {
                    line += (c[i] == '\n') as usize;
                    s.push(c[i]);
                    i += 1;
                }
                i += 1;
                out.push((at, s));
            }
            q if q == '"' || (js && (q == '\'' || q == '`')) => {
                let at = line;
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != q {
                    if q != '`' && js && c[i] == '\n' {
                        break; // not a string (an apostrophe in a regular expression)
                    }
                    if c[i] == '\\' {
                        i += 1;
                    } else if q == '`' && c[i] == '$' && c.get(i + 1) == Some(&'{') {
                        while i < c.len() && c[i] != '}' {
                            i += 1;
                        }
                        s.push(' ');
                        i += 1;
                        continue;
                    }
                    if let Some(&x) = c.get(i) {
                        line += (x == '\n') as usize;
                        s.push(x);
                    }
                    i += 1;
                }
                out.push((at, s));
            }
            _ => {}
        }
        i += 1;
    }
    out
}

fn tokens(s: &str) -> Vec<String> {
    let mut v = vec![String::new()];
    for c in s.chars() {
        if matches!(c, 'ء'..='غ' | 'ف'..='ي' | '_' | '0'..='9') || matches!(c as u32, 0x064B..=0x0652 | 0x0640) {
            v.last_mut().unwrap().push(c);
        } else {
            v.push(String::new());
        }
    }
    v.into_iter().filter(|t| !t.is_empty()).collect()
}

/// What is wrong with one string literal: the word it writes, if any.
fn found(s: &str, w: &Words) -> Vec<String> {
    let t = s.trim();
    if w.all.contains(&norm(t)) {
        return vec![t.to_string()];
    }
    let mut out = vec![];
    for q in s.split('«').skip(1).filter_map(|p| p.split_once('»')).map(|(q, _)| q) {
        out.extend(tokens(q).into_iter().filter(|x| w.code.contains(&norm(x))));
    }
    out
}

fn files(dir: &Path, ext: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    all.sort();
    for p in all {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if p.is_dir() {
            if !matches!(name.as_str(), "node_modules" | "dist" | "fonts" | "examples" | "target") {
                files(&p, ext, out);
            }
        } else if ext.iter().any(|e| name.ends_with(e)) {
            out.push(p);
        }
    }
}

#[test]
fn words_are_written_in_the_table_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo = root.parent().unwrap().to_path_buf();
    let w = table(&root);
    // exceptions: file | word | reason
    let text = std::fs::read_to_string(root.join("tests/words_guard.txt")).unwrap();
    let mut allowed: HashMap<(String, String), bool> = HashMap::new();
    for l in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let cols: Vec<&str> = l.split('|').map(str::trim).collect();
        assert!(cols.len() == 3 && !cols[2].is_empty(), "words_guard.txt: file | word | reason: {l}");
        for x in cols[1].split_whitespace() {
            allowed.insert((cols[0].to_string(), x.to_string()), false);
        }
    }
    let mut list: Vec<(PathBuf, bool)> = vec![];
    let mut add = |dir: &str, ext: &[&str], js: bool| {
        let mut v = vec![];
        files(&repo.join(dir), ext, &mut v);
        list.extend(v.into_iter().map(|p| (p, js)));
    };
    add("lang0/src", &[".rs"], false);
    add("editor/src", &[".js"], true);
    add("editor/scripts", &["gen-lang.mjs", "gen-lessons.mjs", "gen-guide.mjs"], true);
    add("editors/vscode/scripts", &[".js"], true);
    add("web", &[".js"], true);
    assert!(list.len() > 60, "the sources were not found: {}", list.len());
    let mut bad = vec![];
    for (p, js) in &list {
        let short = p.strip_prefix(&repo).unwrap().to_string_lossy().replace('\\', "/");
        if short.ends_with("tests.rs") || short.contains("/generated-") {
            continue;
        }
        let src = std::fs::read_to_string(p).unwrap();
        let src = match src.find("#[cfg(test)]\nmod ").filter(|_| !js) {
            Some(i) if src[i..].lines().nth(1).is_some_and(|l| l.ends_with('{')) => &src[..i],
            _ => &src[..],
        };
        for (line, s) in strings(src, *js) {
            for x in found(&s, &w) {
                match allowed.get_mut(&(short.clone(), x.clone())) {
                    Some(used) => *used = true,
                    None => bad.push(format!("{short}:{line}: «{x}» in {s:?}")),
                }
            }
        }
    }
    let unused: Vec<String> = allowed.iter().filter(|(_, u)| !**u).map(|((f, x), _)| format!("{f} | {x}")).collect();
    assert!(bad.is_empty(), "words of the language outside كلمات.txt (use w!(id) / W('id')):\n{}", bad.join("\n"));
    assert!(unused.is_empty(), "words_guard.txt: exceptions that are not needed any more:\n{}", unused.join("\n"));
}

#[test]
fn the_guard_catches_a_planted_word() {
    let w = table(Path::new(env!("CARGO_MANIFEST_DIR")));
    let hits = |src: &str, js: bool| strings(src, js).iter().flat_map(|(_, s)| found(s, &w)).collect::<Vec<_>>();
    assert_eq!(hits("if x == \"طول\" {}", false), ["طول"]);
    assert_eq!(hits("if x == \"عرف\" || x == \"عرّف\" {}", false), ["عرف", "عرّف"]);
    assert_eq!(hits("\"قيمه\" => 1", false), ["قيمه"]); // folded
    assert_eq!(hits("out.push_str(\" لها \")", false), ["لها"]);
    assert_eq!(hits("help(\"اكتب «ليكن س» هون\")", false), ["ليكن"]);
    assert_eq!(hits("r#\"طول\"#", false), ["طول"]);
    assert_eq!(hits("const a = ['ليكن', `«قل ${x}»`];", true), ["ليكن", "قل"]);
    assert!(hits("// \"طول\"\nlet c = '\"'; let s = \"كلام عادي من غير كلمات\"; w!(fn.len)", false).is_empty());
    assert!(hits("const a = W('fn.len'); // 'طول'", true).is_empty());
}

/// The x64 compiler is written in Nahj: its sources hold the words of `نهج-بنهج/كلمات_x64_الأساس.txt` (frozen names, so they
/// are not scanned like the Rust sources), and the table reaches it through the generated `كلمات_x64.nahj`. This test fails
/// when the table has a row the x64 compiler does not know, a spelling the generated file does not carry, or when a hand
/// table of the compiler lacks a reserved word of the base.
#[test]
fn the_x64_compiler_follows_the_table() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let nahj = root.parent().unwrap().join("نهج-بنهج");
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap().replace('\r', "");
    // id -> the spellings of columns 2 to 6 (the prose column is not supported by x64)
    let rows = |text: String| -> HashMap<String, Vec<String>> {
        text.trim_start_matches('\u{FEFF}')
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let c: Vec<&str> = l.split('|').map(str::trim).collect();
                let words = c.iter().skip(1).take(5).flat_map(|x| x.split_whitespace());
                (c[0].to_string(), words.map(|w| norm(w.split('=').next().unwrap())).collect())
            })
            .collect()
    };
    let table = rows(read(root.join("كلمات.txt")));
    let base = rows(read(nahj.join("كلمات_x64_الأساس.txt")));
    let generated = read(nahj.join("كلمات_x64.nahj"));
    let known: HashSet<&String> = base.values().flatten().collect();
    let mut bad = vec![];
    for (id, words) in &table {
        if !base.contains_key(id) {
            bad.push(format!("{id}: the x64 compiler does not know this row (code, then a line in كلمات_x64_الأساس.txt)"));
            continue;
        }
        for w in words.iter().filter(|w| !known.contains(w)) {
            let carried = [w.clone(), fold(w).replace('ى', "ي")].iter().any(|k| generated.contains(&format!("== \"{k}\" ")));
            if !carried {
                bad.push(format!("{id}: «{w}» is not in كلمات_x64.nahj (run نهج-بنهج/ابنِ_x64.ps1 -UpdateSeed)"));
            }
        }
    }
    // the reserved words of the base are in the hand tables of the shared parser (`جدول_الكلمات`, relative pronouns)
    let parser = read(nahj.join("مفسر.nahj"));
    let pairs = parser.split("ليكن أزواج = \"").nth(1).and_then(|t| t.split('"').next()).expect("جدول_الكلمات");
    let compiler: HashSet<String> = pairs.split(' ').filter_map(|p| p.split(':').next()).map(String::from).collect();
    let x64 = read(nahj.join("توليد_x64.nahj"));
    for (id, words) in base.iter().filter(|(id, _)| id.starts_with("kw.")) {
        for w in words {
            let who = id == "kw.who" && x64.contains(&format!("ن == \"{w}\""));
            let first_of_line = (id == "kw.let" || id == "kw.while") && parser.contains(w.as_str());
            // reserved for later: no code reads it
            if id != "kw.unsafe" && !compiler.contains(w) && !who && !first_of_line {
                bad.push(format!("{id}: «{w}» is in the base but the x64 compiler's tables lack it"));
            }
        }
    }
    assert!(bad.is_empty(), "the x64 compiler is behind the word table:\n{}", bad.join("\n"));
}
