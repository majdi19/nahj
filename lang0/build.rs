//! Build-time data:
//! - scans `pylib/*.txt` and generates the `include_str!` list used by `src/pylib.rs`, so a new data file needs no code change;
//! - reads `كلمات.txt` (the word table) and generates `words.rs` (see `src/words.rs` for what is in it).

use std::path::{Path, PathBuf};
use std::{env, fs};

/// The value of `pub const NAME: &str = "...";` in `src/config.rs` (the one place that holds the names; the file is not a module of the build script).
#[cfg(windows)]
fn config_str(src: &str, name: &str) -> String {
    let head = format!("pub const {name}: &str = \"");
    let from = src.find(&head).unwrap_or_else(|| panic!("{name} is not in src/config.rs")) + head.len();
    src[from..from + src[from..].find('"').expect("closing quote")].to_string()
}

/// The Windows version resource of the executables (Explorer's Details tab): product and company name from `config.rs`,
/// the version from `Cargo.toml`. Only when the TARGET is Windows (never the wasm); the resource compiler is found by `embed-resource`.
#[cfg(windows)]
fn version_resource(out_dir: &Path) {
    if env::var("CARGO_CFG_TARGET_OS").map_or(true, |o| o != "windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let mut n = version.split(|c: char| !c.is_ascii_digit()).map(|p| p.parse::<u32>().unwrap_or(0));
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    let config = fs::read_to_string("src/config.rs").expect("src/config.rs");
    println!("cargo:rerun-if-changed=src/config.rs");
    let name = format!("{} ({})", config_str(&config, "LANG_NAME_AR"), config_str(&config, "LANG_BRAND_LATIN"));
    let rc = format!(
        "#pragma code_page(65001)\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nFILEOS 0x40004\nFILETYPE 1\n{{\n BLOCK \"StringFileInfo\"\n {{\n  BLOCK \"040904B0\"\n  {{\n   VALUE \"CompanyName\", \"{name}\"\n   VALUE \"FileDescription\", \"{name}\"\n   VALUE \"FileVersion\", \"{version}\"\n   VALUE \"InternalName\", \"{name}\"\n   VALUE \"ProductName\", \"{name}\"\n   VALUE \"ProductVersion\", \"{version}\"\n  }}\n }}\n BLOCK \"VarFileInfo\"\n {{\n  VALUE \"Translation\", 0x409, 1200\n }}\n}}\n"
    );
    let path = out_dir.join("version.rc");
    fs::write(&path, rc).expect("write version.rc");
    // the resource is a nicety: a machine without a resource compiler still builds (the build says so)
    if let Err(e) = embed_resource::compile(&path, embed_resource::NONE).manifest_optional() {
        println!("cargo:warning=no Windows version resource: {e}");
    }
}
#[cfg(not(windows))]
fn version_resource(_out_dir: &Path) {}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    version_resource(&out_dir);
    let dir = manifest.join("pylib");
    println!("cargo:rerun-if-changed=pylib");
    println!("cargo:rerun-if-changed=build.rs");
    // The switches of the piece «سلاسل» (src/seq.rs): `plain_X` leaves trap X as it was (plain String / Vec / IndexMap).
    // All three with the feature `plain-seq`; one by one with NAHJ_PLAIN=text,list,dict (size measurements).
    println!("cargo:rerun-if-env-changed=NAHJ_PLAIN");
    let plain = env::var("NAHJ_PLAIN").unwrap_or_default();
    let all = env::var_os("CARGO_FEATURE_PLAIN_SEQ").is_some();
    // the web core keeps the plain dictionary: the rare trap, and the wasm size budget (budgets.json)
    let web = env::var("CARGO_CFG_TARGET_ARCH").map_or(false, |a| a == "wasm32");
    // the optional grammar pieces (parser/nahw.rs) are off and the web has no way to switch them on: not in the web builds
    println!("cargo:rustc-check-cfg=cfg(nahw)");
    // the live piece (live.rs) needs the efficient list and is not in the web builds
    println!("cargo:rustc-check-cfg=cfg(live)");
    let plain_list = env::var_os("CARGO_FEATURE_PLAIN_SEQ").is_some() || plain.split(',').any(|p| p == "list");
    if !web && !plain_list {
        println!("cargo:rustc-cfg=live");
    }
    if !web {
        println!("cargo:rustc-cfg=nahw");
    }
    // The piece «فهرس» (src/seq_index.rs, the hidden membership index of lists): native only and on the efficient list;
    // NAHJ_PLAIN=index leaves it out (removal test).
    println!("cargo:rustc-check-cfg=cfg(index)");
    if !web && !plain_list && !plain.split(',').any(|p| p == "index") {
        println!("cargo:rustc-cfg=index");
    }
    // The piece «تذكّر» (src/vm/memo.rs, A5: memoisation of explosive pure recursion): native only, and off until `--تذكر`;
    // NAHJ_PLAIN=memo leaves it out (removal test).
    println!("cargo:rustc-check-cfg=cfg(memo)");
    if !web && !plain.split(',').any(|p| p == "memo") {
        println!("cargo:rustc-cfg=memo");
    }
    // The piece «نقل» (src/vm/liveness.rs, last-use moves): native only; NAHJ_PLAIN=moves leaves it out (removal test).
    println!("cargo:rustc-check-cfg=cfg(moves)");
    if !web && !plain.split(',').any(|p| p == "moves") {
        println!("cargo:rustc-cfg=moves");
    }
    // `slim_text`: native keeps a short text as small as a `String` (seq.rs); the web has one shape, for its size.
    println!("cargo:rustc-check-cfg=cfg(slim_text)");
    if !web && !all && !plain.split(',').any(|p| p == "text") {
        println!("cargo:rustc-cfg=slim_text");
    }
    for trap in ["text", "list", "dict"] {
        println!("cargo:rustc-check-cfg=cfg(plain_{trap})");
        if all || (web && trap == "dict") || plain.split(',').any(|p| p == trap) {
            println!("cargo:rustc-cfg=plain_{trap}");
        }
    }
    println!("cargo:rerun-if-changed=كلمات.txt");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map_or(false, |x| x == "txt"))
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut out = String::from("pub static PYLIB_FILES: &[(&str, &str)] = &[\n");
    for n in &names {
        let abs = dir.join(n).to_string_lossy().replace('\\', "/");
        out.push_str(&format!("    ({:?}, include_str!({:?})),\n", n, abs));
    }
    out.push_str("];\n");
    fs::write(out_dir.join("pylib_files.rs"), out).expect("write pylib_files.rs");

    let table = read_words(&manifest.join("كلمات.txt"));
    fs::write(out_dir.join("words.rs"), words_rs(&table)).expect("write words.rs");

    // the prelude of generated Python, with `⟦id⟧` (or `⟦id=⟧`, the first agreement form) replaced by the word
    println!("cargo:rerun-if-changed=src/codegen/python_prelude.py");
    let mut prelude = fs::read_to_string(manifest.join("src/codegen/python_prelude.py")).expect("python_prelude.py");
    for r in &table {
        prelude = prelude.replace(&format!("⟦{}⟧", r.id), &r.word);
        prelude = prelude.replace(&format!("⟦{}=⟧", r.id), r.forms.first().unwrap_or(&r.word));
    }
    assert!(!prelude.contains('⟦'), "python_prelude.py: an unknown word id");
    fs::write(out_dir.join("python_prelude.py"), prelude).expect("write python_prelude.py");
}

/// One row of the table. Every spelling is as written there (with its shadda), see `norm`.
struct Word {
    id: String,
    word: String,
    /// accepted + old: the formatter rewrites them to `word`
    synonyms: Vec<String>,
    /// grammatical forms the formatter keeps
    forms: Vec<String>,
    /// (spelling, what the formatter writes): the word only as the first word of a line
    line_start: Vec<(String, String)>,
    /// The prose style's words (column 7): accepted like an agreement form and kept by the plain formatter. `~` at the end:
    /// a soft word (only read as this row's word where the program leaves no doubt, see `lexer::resolve_soft_words`);
    /// `+` between two words: a phrase (`متى+كان`), merged by the lexer into the row's keyword.
    prose: Vec<String>,
}

impl Word {
    /// The prose words that are plain words (neither soft nor a phrase).
    fn hard_prose(&self) -> Vec<String> {
        self.prose.iter().filter(|w| !w.contains('~') && !w.contains('+')).cloned().collect()
    }
}

impl Word {
    fn family(&self) -> &str {
        self.id.split('.').next().unwrap_or("")
    }
    /// All spellings, normalized, the canonical one first.
    fn spellings(&self) -> Vec<String> {
        let mut v = vec![norm(&self.word)];
        v.extend(self.forms.iter().chain(&self.synonyms).map(|w| norm(w)));
        v.extend(self.hard_prose().iter().map(|w| norm(w)));
        v
    }
}

/// The same as `lexer::normalize_ident` for the letters a table word may have (checked in `read_words`).
fn norm(w: &str) -> String {
    w.chars().filter(|c| !matches!(*c as u32, 0x064B..=0x0652 | 0x0640)).collect()
}

/// The same as `value::fold_name`.
fn fold(w: &str) -> String {
    norm(w)
        .chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect()
}

fn read_words(path: &Path) -> Vec<Word> {
    let text = fs::read_to_string(path).expect("كلمات.txt");
    let mut rows: Vec<Word> = vec![];
    for (i, line) in text.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let fail = |why: &str| -> ! { panic!("كلمات.txt، السطر {}: {why}: {line}", i + 1) };
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() < 2 || cols.len() > 7 {
            fail("الخانات لازم تكون من 2 لـ7");
        }
        let words = |k: usize| -> Vec<String> { cols.get(k).map_or(vec![], |c| c.split_whitespace().map(String::from).collect()) };
        let id = cols[0].to_string();
        if !id.split('.').all(|p| !p.is_empty() && p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')) || !id.contains('.') {
            fail("المعرّف مش صالح");
        }
        if rows.iter().any(|r| r.id == id) {
            fail("المعرّف مكرّر");
        }
        let one = words(1);
        if one.len() != 1 {
            fail("خانة «الكلمة» لازم فيها كلمة وحدة");
        }
        let mut synonyms = words(2);
        synonyms.extend(words(3));
        let line_start: Vec<(String, String)> = words(5)
            .iter()
            .map(|w| match w.split_once('=') {
                Some((a, b)) => (a.to_string(), b.to_string()),
                None => (w.clone(), one[0].clone()),
            })
            .collect();
        let prose = words(6);
        if !prose.is_empty() && !id.starts_with("kw.") && id != "fn.ask" {
            fail("خانة «مسرودة» لصفوف kw وfn.ask بس");
        }
        let row = Word { id, word: one[0].clone(), synonyms, forms: words(4), line_start, prose };
        let extra: Vec<String> = row.prose.iter().filter(|w| w.contains('~') || w.contains('+')).flat_map(|w| w.trim_end_matches('~').split('+').map(norm).collect::<Vec<_>>()).collect();
        let all = row.spellings().into_iter().chain(row.line_start.iter().flat_map(|(a, b)| [norm(a), norm(b)])).chain(extra);
        for w in all {
            if !w.chars().all(|c| matches!(c, 'ء'..='غ' | 'ف'..='ي' | '_' | '0'..='9')) {
                fail("حروف مش عربية");
            }
        }
        rows.push(row);
    }
    for (a, b) in [("kw.say", "fn.say"), ("kw.await", "lib.arduino.wait")] {
        let word = |id: &str| rows.iter().find(|r| r.id == id).map(|r| norm(&r.word));
        assert!(word(a) == word(b), "كلمات.txt: {a} و{b} نفس الكلمة: لازم يتغيّروا مع بعض");
    }
    // a reserved word is nobody else's name, and a built-in name belongs to one row (folded)
    for (i, r) in rows.iter().enumerate() {
        for q in &rows[i + 1..] {
            let clash = match (r.family(), q.family()) {
                ("hint", _) | (_, "hint") => false,
                ("kw", "kw") => false, // below, with the first-of-line spellings
                ("kw", _) | (_, "kw") => true,
                ("fn" | "lib" | "mod", "fn" | "lib" | "mod") => true,
                _ => false,
            };
            if !clash || may_share(&r.id, &q.id) {
                continue;
            }
            let key = |w: &String| if r.family() == "kw" || q.family() == "kw" { w.clone() } else { fold(w) };
            let mine: Vec<String> = r.spellings().iter().map(key).collect();
            if let Some(w) = q.spellings().iter().map(key).find(|w| mine.contains(w)) {
                panic!("كلمات.txt: «{w}» مكتوبة بـ{} وبـ{}", r.id, q.id);
            }
        }
    }
    // a word belongs to one row of its family
    let mut seen: Vec<(String, String, String)> = vec![];
    for r in &rows {
        let fam = r.family();
        let key = |w: &str| if matches!(fam, "kw" | "cmp" | "hint") { w.to_string() } else { fold(w) };
        let mut mine: Vec<String> = r.spellings().iter().chain(r.line_start.iter().map(|(a, _)| a)).map(|w| key(w)).collect();
        mine.sort();
        mine.dedup();
        for w in mine {
            if let Some((_, _, other)) = seen.iter().find(|(f, x, o)| f == fam && *x == w && !may_share(o, &r.id)) {
                panic!("كلمات.txt: «{w}» مكتوبة بـ{other} وبـ{}", r.id);
            }
            seen.push((fam.to_string(), w, r.id.clone()));
        }
    }
    rows
}

/// Rows that have one word on purpose: the same thing in two families, or a word of two libraries.
fn may_share(a: &str, b: &str) -> bool {
    const PAIRS: &[[&str; 2]] = &[
        ["kw.say", "fn.say"],
        ["kw.say", "fn.print"],
        ["fn.say", "fn.print"],
        ["kw.await", "lib.arduino.wait"],
        ["kw.list", "type.list"],
        ["kw.dict", "type.dict"],
        ["kw.false", "type.error"],
        ["lib.files.read", "lib.arduino.read"],
    ];
    PAIRS.iter().any(|p| p.contains(&a) && p.contains(&b))
}

fn camel(id: &str) -> String {
    id.split('_').map(|p| p[..1].to_uppercase() + &p[1..]).collect()
}

fn words_rs(rows: &[Word]) -> String {
    let mut s = String::from("// GENERATED by build.rs from كلمات.txt. Do not edit.\n");
    let of = |fam: &str| rows.iter().filter(|r| r.family() == fam).collect::<Vec<_>>();
    let list = |v: &[String]| v.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(", ");
    let name = |r: &Word| r.id.split_once('.').map(|(_, n)| n.to_string()).unwrap_or_default();
    let find = |id: &str| rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("كلمات.txt: ناقص السطر {id}"));
    // macros
    let mut mac = |m: &str, doc: &str, f: &dyn Fn(&Word) -> String| {
        s.push_str(&format!("/// {doc}\n#[macro_export]\nmacro_rules! {m} {{\n"));
        for r in rows {
            s.push_str(&format!("    ({}) => {{ {} }};\n", r.id, f(r)));
        }
        s.push_str("}\n");
    };
    let alt = |mut v: Vec<String>| {
        let mut out: Vec<String> = vec![];
        for w in v.drain(..) {
            if !out.contains(&w) {
                out.push(w);
            }
        }
        out.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(" | ")
    };
    mac("w", "The word as shown to people (`عرّف`).", &|r| format!("{:?}", r.word));
    mac("wn", "The normalized word (`عرف`), as the lexer gives it.", &|r| format!("{:?}", norm(&r.word)));
    mac("wp", "A pattern: every accepted spelling, normalized.", &|r| alt(r.spellings()));
    mac("wpf", "A pattern: every accepted spelling, folded (`value::fold_name`).", &|r| alt(r.spellings().iter().map(|w| fold(w)).collect()));
    mac("wa", "The first agreement form, normalized (`تساوي` of `يساوي`); the word itself when it has none.", &|r| format!("{:?}", norm(r.forms.first().unwrap_or(&r.word))));
    // keywords
    s.push_str("pub const KEYWORDS: &[(Kw, &[&str])] = &[\n");
    for r in of("kw") {
        s.push_str(&format!("    (Kw::{}, &[{}]),\n", camel(&name(r)), list(&r.spellings())));
    }
    s.push_str("];\n");
    let starts_of = |id: &str| -> Vec<String> { of("kw").iter().filter(|r| r.id == id).flat_map(|r| r.line_start.iter().map(|(a, _)| norm(a))).collect() };
    if of("kw").iter().any(|r| !r.line_start.is_empty() && r.id != "kw.let" && r.id != "kw.while") {
        panic!("كلمات.txt: خانة «بأول السطر» مدعومة لـkw.let وkw.while بس");
    }
    s.push_str(&format!("pub const LINE_START_LET: &[&str] = &[{}];\n", list(&starts_of("kw.let"))));
    s.push_str(&format!("pub const LINE_START_WHILE: &[&str] = &[{}];\n", list(&starts_of("kw.while"))));
    s.push_str(&format!("pub const WAW_FA_IF: &[&str] = &[{}];\n", list(&find("hint.prefixed_if").spellings())));
    s.push_str(&format!("pub const BARE_ELSE: &[&str] = &[{}];\n", list(&find("hint.bare_else").spellings())));
    s.push_str(&format!(
        "/// The number words by value (`parser/math_words.rs`): the spellings of each row `num.*`, rows split by ` , `.\npub static NUMBER_WORDS: &str = {:?};\n",
        of("num").iter().map(|r| r.spellings().join(" ")).collect::<Vec<_>>().join(" , ")
    ));
    s.push_str("pub const CANONICAL_SPELLING: &[(&str, &str)] = &[\n");
    for r in of("kw") {
        let mut pairs: Vec<(String, String)> = vec![];
        if norm(&r.word) != r.word {
            pairs.push((norm(&r.word), r.word.clone()));
        }
        pairs.extend(r.synonyms.iter().map(|w| (norm(w), r.word.clone())));
        pairs.extend(r.line_start.iter().map(|(a, b)| (norm(a), b.clone())));
        for (a, b) in pairs {
            s.push_str(&format!("    ({a:?}, {b:?}),\n"));
        }
    }
    s.push_str("];\n");
    s.push_str(&format!(
        "/// Comparison words (the first word of `أكبر من` etc.): true = greater, false = smaller.\npub fn comparison_word(normalized: &str) -> Option<bool> {{\n    match normalized {{\n        {} => Some(true),\n        {} => Some(false),\n        _ => None,\n    }}\n}}\n",
        find("cmp.greater").spellings().iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(" | "),
        find("cmp.smaller").spellings().iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(" | ")
    ));
    // built-in names
    let globals: Vec<String> = of("fn").iter().flat_map(|r| std::iter::once(r.word.clone()).chain(r.synonyms.iter().cloned()).chain(r.forms.iter().cloned()).chain(r.hard_prose())).collect();
    s.push_str(&format!("pub static GLOBAL_NAMES: &[&str] = &[{}];\n", list(&globals)));
    // every word of the table, folded and sorted: a name that is one of them is left as written (`parser/fold.rs`)
    let mut every: Vec<String> = rows
        .iter()
        .flat_map(|r| {
            let prose = r.prose.iter().flat_map(|w| w.trim_end_matches('~').split('+').map(String::from).collect::<Vec<_>>());
            r.spellings().into_iter().chain(r.line_start.iter().flat_map(|(a, b)| [a.clone(), b.clone()])).chain(prose).collect::<Vec<_>>()
        })
        .map(|w| fold(&w))
        .collect();
    every.sort();
    every.dedup();
    s.push_str(&format!("/// Every word of the table, folded (`value::fold_name`) and sorted.\npub static ALL_WORDS_FOLDED: &[&str] = &[{}];\n", list(&every)));
    s.push_str("/// Other accepted spellings of built-in names, modules and library names: (normalized spelling, the word as shown,\n/// is it nobody else's word).\npub static BUILTIN_ALIASES: &[(&str, &str, bool)] = &[");
    let builtin = |r: &&Word| matches!(r.family(), "fn" | "lib" | "mod");
    for r in rows.iter().filter(builtin) {
        for a in r.synonyms.iter().chain(&r.forms).chain(r.hard_prose().iter()) {
            let own = !rows.iter().filter(builtin).any(|q| fold(&q.word) == fold(a));
            s.push_str(&format!("({:?}, {:?}, {own}), ", norm(a), r.word));
        }
    }
    s.push_str("];\n");
    // the prose style: (word, prose word shown), phrases and soft words for the lexer
    s.push_str("/// Short word -> prose word as shown (`ليكن` -> `اجعل`): the first prose word of each row.\npub static PROSE_STYLE: &[(&str, &str)] = &[");
    for r in rows.iter().filter(|r| r.family() == "kw" || r.id == "fn.ask") {
        if let Some(p) = r.prose.first() {
            s.push_str(&format!("({:?}, {:?}), ", r.word, p.trim_end_matches('~').replace('+', " ")));
        }
    }
    s.push_str("];\n");
    s.push_str("/// Every prose word that is a keyword (hard, soft or a phrase, the phrase with a space), normalized: (spelling, is it soft).\npub static PROSE_KEYWORDS: &[(&str, bool)] = &[");
    for r in of("kw") {
        for p in &r.prose {
            s.push_str(&format!("({:?}, {}), ", norm(&p.trim_end_matches('~').replace('+', " ")), p.contains('~')));
        }
    }
    s.push_str("];\n");
    s.push_str("pub static PHRASES: &[(&str, &str, Kw)] = &[");
    for r in of("kw") {
        for p in r.prose.iter().filter(|p| p.contains('+')) {
            let mut it = p.split('+').map(norm);
            s.push_str(&format!("({:?}, {:?}, Kw::{}), ", it.next().unwrap(), it.next().expect("عبارة من كلمتين"), camel(&name(r))));
        }
    }
    s.push_str("];\n");
    s.push_str("pub static SOFT_WORDS: &[(&str, Kw)] = &[");
    for r in of("kw") {
        for p in r.prose.iter().filter(|p| p.contains('~')) {
            s.push_str(&format!("({:?}, Kw::{}), ", norm(p.trim_end_matches('~')), camel(&name(r))));
        }
    }
    s.push_str("];\n");
    s.push_str("#[cfg(feature = \"words\")]\npub static ROWS: &[Row] = &[\n");
    for r in rows {
        let starts: Vec<String> = r.line_start.iter().map(|(a, b)| format!("({a:?}, {b:?})")).collect();
        s.push_str(&format!("    Row {{ id: {:?}, word: {:?}, synonyms: &[{}], forms: &[{}], line_start: &[{}], prose: &[{}] }},\n", r.id, r.word, list(&r.synonyms), list(&r.forms), starts.join(", "), list(&r.prose)));
    }
    s.push_str("];\n");
    s
}
