//! Moves programs from this build's word table to a NEW table (`lang0-words`, cargo feature `words`; driven by `scripts/كلمات.py`).
//!
//! Works on tokens, never on text: strings and comments stay as they are, the code inside `"{...}"` is moved. Reserved words and
//! the names of built-in functions and native modules (`kw.`, `fn.`, `lib.`, `mod.`) are moved; a built-in name is moved only
//! when nothing in the program could give the name another meaning, otherwise it stays (the old spelling is still accepted) and
//! a note says so. Other rows of the table (`ctx.`, `type.`, `variant.`, `cmp.`) may not change here: `changes` refuses them.

use std::collections::{HashMap, HashSet};

use crate::config::Kw;
use crate::lexer::{self, normalize_ident};
use crate::span::FileId;
use crate::token::{StrPiece, Tok, Token};
use crate::value::fold_name;
use crate::words::{Row, ROWS};

const FID: FileId = FileId(0);

/// A row of the new table, owned.
pub struct NewRow {
    pub id: String,
    pub word: String,
    pub synonyms: Vec<String>,
    pub forms: Vec<String>,
    pub line_start: Vec<(String, String)>,
}

pub fn parse_table(text: &str) -> Vec<NewRow> {
    let split = |c: Option<&&str>| -> Vec<String> { c.map_or(vec![], |c| c.split_whitespace().map(String::from).collect()) };
    text.trim_start_matches('\u{FEFF}')
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| {
            let c: Vec<&str> = l.split('|').map(str::trim).collect();
            let word = c.get(1).unwrap_or(&"").to_string();
            let mut synonyms = split(c.get(2));
            synonyms.extend(split(c.get(3)));
            let line_start = split(c.get(5)).into_iter().map(|w| match w.split_once('=') {
                Some((a, b)) => (a.to_string(), b.to_string()),
                None => (w.clone(), word.clone()),
            });
            NewRow { id: c[0].to_string(), synonyms, forms: split(c.get(4)), line_start: line_start.collect(), word }
        })
        .collect()
}

/// One row whose words changed: the old spelling (normalized) -> the new one (as shown).
pub struct Changes {
    kw: HashMap<String, (String, String)>, // old normalized -> (old shown, new shown)
    /// folded old built-in name -> the new word; two ids with one old spelling and two new ones: `None`
    names: HashMap<String, Option<String>>,
    /// spellings that are reserved words only in the new table: a program that has one as a name cannot be moved
    new_kw: HashSet<String>,
    pub rows: Vec<String>,
}

pub fn changes(new: &[NewRow]) -> Result<Changes, Vec<String>> {
    let mut c = Changes { kw: HashMap::new(), names: HashMap::new(), new_kw: HashSet::new(), rows: vec![] };
    let mut errors = vec![];
    let find = |id: &str| new.iter().find(|r| r.id == id);
    let same = |a: &[&str], b: &[String]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y);
    for old in ROWS {
        let Some(n) = find(old.id) else {
            errors.push(format!("أُزيل المعرّف {} من الجدول", old.id));
            continue;
        };
        let starts_same = old.line_start.len() == n.line_start.len() && old.line_start.iter().zip(&n.line_start).all(|(x, y)| x.0 == y.0 && x.1 == y.1);
        let accepted = |w: &str| {
            let w = normalize_ident(w);
            n.synonyms.iter().chain(&n.forms).chain(std::iter::once(&n.word)).any(|x| normalize_ident(x) == w)
        };
        let lost: Vec<&str> = old.synonyms.iter().copied().filter(|s| !accepted(s)).collect();
        if old.word == n.word && same(old.forms, &n.forms) && starts_same && lost.is_empty() {
            continue; // new synonyms only: nothing to move
        }
        match old.id.split('.').next().unwrap_or("") {
            "kw" => {
                // the same place of the new row, or the word when the row has no such place any more
                let mut add = |o: &str, to: Option<&str>| {
                    let to = to.unwrap_or(&n.word);
                    if o != to {
                        c.kw.insert(normalize_ident(o), (o.to_string(), to.to_string()));
                    }
                };
                add(old.word, None);
                for (i, f) in old.forms.iter().enumerate() {
                    match n.forms.get(i) {
                        Some(x) => add(f, Some(x)),
                        None if accepted(f) => {} // still accepted: stays as written
                        None => add(f, None),
                    }
                }
                for s in &lost {
                    add(s, None);
                }
                // the first-of-line spellings that stand for the word itself take the new one with the same letter (`و` / `ف`)
                let is_old = |w: &str| old.line_start.iter().any(|(a, _)| *a == w);
                for (s, _) in old.line_start.iter().filter(|(_, to)| *to == old.word) {
                    let like = |a: &&(String, String)| a.1 == n.word && a.0.chars().next() == s.chars().next();
                    let fresh = n.line_start.iter().filter(like).find(|(a, _)| !is_old(a));
                    let kept = n.line_start.iter().any(|(a, _)| a == s);
                    match fresh.or_else(|| n.line_start.iter().filter(|_| !kept).find(like)) {
                        Some((x, _)) => add(s, Some(x)),
                        None if kept => {}
                        None => add(s, None),
                    }
                }
                if !accepted(old.word) {
                    c.rows.push(format!("{}: «{}» ← «{}» (الكلمة القديمة لم تعد مقبولة)", old.id, old.word, n.word));
                } else {
                    c.rows.push(format!("{}: «{}» ← «{}»", old.id, old.word, n.word));
                }
            }
            "fn" | "lib" | "mod" => {
                let moving = lost.iter().copied().chain((old.word != n.word).then_some(old.word));
                for w in moving {
                    let e = c.names.entry(fold_name(&normalize_ident(w))).or_insert_with(|| Some(n.word.clone()));
                    if e.as_deref() != Some(&n.word) {
                        *e = None;
                    }
                    c.rows.push(format!("{}: «{w}» ← «{}»", old.id, n.word));
                }
            }
            _ => errors.push(format!("{}: لا يدعم هذا الأمر تغيير «{}» (كلمة سياقية أو نوع قيمة)", old.id, old.word)),
        }
    }
    // a word that keeps its old spelling under another id (`اقرأ` of files and of Arduino) makes a moved name ambiguous
    for old in ROWS.iter().filter(|r: &&Row| matches!(r.id.split('.').next(), Some("fn" | "lib" | "mod"))) {
        let key = fold_name(&normalize_ident(old.word));
        if find(old.id).is_some_and(|n| n.word == old.word) && c.names.contains_key(&key) {
            c.names.insert(key, None);
        }
    }
    let old_kw: HashSet<String> = ROWS.iter().filter(|r| r.id.starts_with("kw.")).flat_map(|r| std::iter::once(&r.word).chain(r.synonyms).chain(r.forms).map(|w| normalize_ident(w))).collect();
    for n in new.iter().filter(|n| n.id.starts_with("kw.")) {
        c.new_kw.extend(std::iter::once(&n.word).chain(&n.synonyms).chain(&n.forms).map(|w| normalize_ident(w)).filter(|w| !old_kw.contains(w)));
    }
    for n in new {
        if !ROWS.iter().any(|r| r.id == n.id) {
            errors.push(format!("المعرّف {} جديد ويحتاج إلى شفرة", n.id));
        }
    }
    if errors.is_empty() { Ok(c) } else { Err(errors) }
}

/// The moved text and notes (what was left alone and why). `Err`: the program does not parse, so it is not touched.
/// `file_there`: is there a file of that name beside the program (a module)?
pub fn rename_source(src: &str, c: &Changes, file_there: &dyn Fn(&str) -> bool) -> Result<(String, Vec<String>), String> {
    let body = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let shift = src.len() - body.len();
    // the lexer takes CR as a blank, so offsets stay right
    if let Err(d) = crate::parser::parse(body, FID) {
        return Err(d.first().map_or(String::new(), |d| format!("[{}] {}", d.code, d.message)));
    }
    let tokens = all_tokens(body);
    let bound = bound_names(&tokens, file_there);
    if let Some(n) = tokens.iter().find_map(|t| match &t.tok {
        Tok::Ident(n) if c.new_kw.contains(n) => Some(n),
        _ => None,
    }) {
        return Err(format!("يستعمل البرنامج «{n}» اسمًا، وهي كلمة محجوزة في الجدول الجديد"));
    }
    let mut edits: Vec<(usize, usize, String)> = vec![];
    let mut notes = vec![];
    let mut noted: HashSet<String> = HashSet::new();
    for (i, t) in tokens.iter().enumerate() {
        let (s, e) = (t.span.start as usize, t.span.end as usize);
        match &t.tok {
            Tok::Kw(_) => {
                let raw = &body[s..e];
                if let Some((old, new)) = c.kw.get(&normalize_ident(raw)) {
                    // written without its harakat (`عرف`): the new word the same way
                    let to = if raw == old { new.clone() } else { normalize_ident(new) };
                    edits.push((s, e, to));
                }
            }
            Tok::Ident(n) => {
                let key = fold_name(n);
                let bare = key.strip_prefix("ال").filter(|r| r.chars().count() > 1);
                let Some(to) = c.names.get(&key) else {
                    if let Some(b) = bare.filter(|b| c.names.contains_key(*b)) {
                        if !bound.names.contains(&key) && noted.insert(key.clone()) {
                            notes.push(format!("لم يتغيّر «{n}»، فقد يكون «{b}» المدمج مع أل التعريف"));
                        }
                    }
                    continue;
                };
                let why = match to {
                    None => Some("يوجد أكثر من اسم مدمج بهذه التهجئة".to_string()),
                    Some(_) if bound.names.contains(&key) || bound.names.contains(&format!("ال{key}")) => Some("الاسم معرّف في البرنامج".to_string()),
                    Some(to) if bound.names.contains(&fold_name(&normalize_ident(to))) => Some(format!("الاسم «{to}» معرّف لغرض آخر في البرنامج")),
                    Some(_) if of_library(&tokens, i, n) => Some("اسم من مكتبة بايثون".to_string()),
                    Some(_) if bound.opaque.is_some() => Some(format!("ربما عرّفتها «{}»", bound.opaque.as_deref().unwrap_or(""))),
                    Some(to) => {
                        edits.push((s, e, if *n == body[s..e] { normalize_ident(to) } else { to.clone() }));
                        // the same as the table writes it when the program does
                        if let Some(last) = edits.last_mut() {
                            if ROWS.iter().any(|r| r.word == &body[s..e]) {
                                last.2 = to.clone();
                            }
                        }
                        None
                    }
                };
                if let Some(w) = why {
                    if noted.insert(key.clone()) {
                        notes.push(format!("لم يتغيّر «{n}»: {w}"));
                    }
                }
            }
            _ => {}
        }
    }
    edits.sort();
    let mut out = String::with_capacity(src.len());
    out.push_str(&src[..shift]);
    let mut at = 0;
    for (s, e, t) in &edits {
        out.push_str(&body[at..*s]);
        out.push_str(t);
        at = *e;
    }
    out.push_str(&body[at..]);
    Ok((out, notes))
}

/// The tokens of the program and of the code inside its strings, with offsets into `src`.
fn all_tokens(src: &str) -> Vec<Token> {
    let mut out = vec![];
    let mut todo = vec![lexer::lex(src, FID).unwrap_or_default()];
    while let Some(ts) = todo.pop() {
        for t in ts {
            if let Tok::Str(pieces) = &t.tok {
                for p in pieces {
                    if let StrPiece::Code(code, at) = p {
                        todo.push(lexer::lex_expr(code, FID, *at).unwrap_or_default());
                    }
                }
            }
            out.push(t);
        }
    }
    out.retain(|t| t.span.end > t.span.start || matches!(t.tok, Tok::Newline));
    out
}

#[derive(Default)]
struct Bound {
    /// folded names the program gives a meaning to
    names: HashSet<String>,
    /// an import whose names are unknown (a file)
    opaque: Option<String>,
}

/// `جذر 16 من رياضيات`: the name is a member of the Python library written after `من` on the same line.
fn of_library(tokens: &[Token], i: usize, name: &str) -> bool {
    let line = tokens[i + 1..].iter().take_while(|t| !matches!(t.tok, Tok::Newline)).collect::<Vec<_>>();
    line.windows(2).any(|p| match (&p[0].tok, &p[1].tok) {
        (Tok::Kw(Kw::From), Tok::Ident(m)) => crate::pylib::registry().module(m).is_some_and(|m| m.member(name).is_some()),
        _ => false,
    })
}

/// Every name the program could bind, wherever it does: more than the real scopes on purpose (a doubt leaves the name alone).
fn bound_names(tokens: &[Token], file_there: &dyn Fn(&str) -> bool) -> Bound {
    let mut b = Bound::default();
    let name = |i: usize| match tokens.get(i).map(|t| &t.tok) {
        Some(Tok::Ident(n)) => Some(fold_name(n)),
        _ => None,
    };
    for i in 0..tokens.len() {
        match &tokens[i].tok {
            // the whole header: names, parameters, fields, variants and payloads
            Tok::Kw(Kw::Define | Kw::Modify | Kw::Type | Kw::Case) => {
                let mut j = i + 1;
                while j < tokens.len() && !matches!(tokens[j].tok, Tok::Newline) {
                    b.names.extend(name(j));
                    j += 1;
                }
            }
            // fields and variants may go on for lines (`له` / `إما` / `أو` / `و` at the start of one)
            Tok::Kw(Kw::Has | Kw::Either) => {
                let mut j = i + 1;
                while j < tokens.len() && matches!(&tokens[j].tok, Tok::Ident(_) | Tok::Newline | Tok::Indent | Tok::Comma | Tok::Kw(Kw::And | Kw::Or | Kw::Has)) {
                    b.names.extend(name(j));
                    j += 1;
                }
            }
            Tok::Kw(Kw::Let | Kw::Const | Kw::For) => b.names.extend(name(i + 1)),
            Tok::Kw(Kw::And) if crate::parser::in_target_list(tokens, i) => b.names.extend(name(i - 1)),
            Tok::Kw(Kw::Gives) if i > 0 => b.names.extend(name(i - 1)),
            Tok::Assign if i > 0 => b.names.extend(name(i - 1)),
            Tok::Kw(Kw::Use) => {
                let Some(Tok::Ident(n)) = tokens.get(i + 1).map(|t| &t.tok) else { continue };
                let want = fold_name(n);
                let native = crate::stdlib::native_modules().keys().any(|k| fold_name(k) == want);
                if let Some(m) = crate::pylib::registry().module(n).filter(|_| native || !file_there(n)) {
                    // a library of Python brings its own names; where a native module has the name too, it is the native one
                    let own: Vec<String> = m.member_names().iter().map(|x| fold_name(x)).collect();
                    if native {
                        let mine: HashSet<String> = ROWS.iter().filter(|r| r.id.starts_with("lib.") || r.id.starts_with("fn.")).map(|r| fold_name(&normalize_ident(r.word))).collect();
                        b.names.extend(own.into_iter().filter(|x| !mine.contains(x)));
                    } else {
                        b.names.extend(own);
                    }
                } else if !native {
                    b.opaque.get_or_insert_with(|| n.clone());
                }
            }
            _ => {}
        }
    }
    b
}

/// A Markdown file: every fenced block without a language, or marked nahj / noon / نهج, is moved; the rest of the text stays.
pub fn rename_markdown(text: &str, c: &Changes) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut notes = vec![];
    let mut block: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let t = line.trim_end();
        match &mut block {
            None => {
                out.push_str(line);
                if let Some(info) = t.trim_start().strip_prefix("```") {
                    if matches!(info.trim(), "" | "nahj" | "نهج" | "noon" | "نون" | "l0") {
                        block = Some(String::new());
                    } else {
                        // another language: up to its end, untouched
                        block = Some("\u{0}".into());
                    }
                }
            }
            Some(code) if t.trim_start() == "```" => {
                match code.strip_prefix('\u{0}') {
                    Some(other) => out.push_str(other),
                    None => match rename_source(code, c, &|_| false) {
                        Ok((s, n)) => {
                            out.push_str(&s);
                            notes.extend(n);
                        }
                        Err(_) => out.push_str(code), // not a program (an output, a piece)
                    },
                }
                out.push_str(line);
                block = None;
            }
            Some(code) => code.push_str(line),
        }
    }
    if let Some(code) = block {
        out.push_str(code.strip_prefix('\u{0}').unwrap_or(&code));
    }
    (out, notes)
}

/// `lang0-words NEW_TABLE [--check] FILES...`: rewrites the files in place (`--check`: only says what it would do).
pub fn main(args: &[String]) -> i32 {
    let Some(table) = args.first().and_then(|p| std::fs::read_to_string(p).ok()) else {
        eprintln!("lang0-words جدول.txt [--check] ملفات...");
        return 2;
    };
    let c = match changes(&parse_table(&table)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e.join("\n"));
            return 2;
        }
    };
    let check = args.iter().any(|a| a == "--check");
    if args.len() == 1 || (check && args.len() == 2) {
        println!("{}", c.rows.join("\n"));
        return 0;
    }
    let (mut moved, mut same, mut skipped) = (0, 0, 0);
    for p in args[1..].iter().filter(|a| *a != "--check") {
        let Ok(src) = std::fs::read_to_string(p) else {
            println!("SKIP {p}: تعذّرت القراءة");
            skipped += 1;
            continue;
        };
        let r = if p.ends_with(".md") { Ok(rename_markdown(&src, &c)) } else {
            let dir = std::path::Path::new(p).parent().map(|d| d.to_path_buf()).unwrap_or_default();
            rename_source(&src, &c, &|n| crate::config::all_exts().any(|x| dir.join(format!("{n}.{x}")).exists()))
        };
        match r {
            Ok((out, notes)) => {
                for n in notes {
                    println!("NOTE {p}: {n}");
                }
                if out == src {
                    same += 1;
                } else {
                    moved += 1;
                    println!("MOVED {p}");
                    if !check && std::fs::write(p, out).is_err() {
                        println!("SKIP {p}: تعذّرت الكتابة");
                        return 1;
                    }
                }
            }
            Err(e) => {
                skipped += 1;
                println!("SKIP {p}: {e}");
            }
        }
    }
    println!("TOTAL moved {moved} same {same} skipped {skipped}");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = include_str!("../كلمات.txt");

    /// Old words come from the table (`‹kw.let›`), so the tests hold whatever its words are; the new ones are made up.
    fn t(s: &str) -> String {
        ROWS.iter().fold(s.to_string(), |s, r| s.replace(&format!("‹{}›", r.id), r.word))
    }
    fn try_with(rows: &[(&str, &str)]) -> Result<Changes, Vec<String>> {
        let new: Vec<String> = TABLE
            .lines()
            .map(|l| match rows.iter().find(|(id, _)| l.split('|').next().unwrap().trim() == *id) {
                Some((id, r)) => format!("{id} | {}", t(r)),
                None => l.to_string(),
            })
            .collect();
        changes(&parse_table(&new.join("\n")))
    }
    fn with(rows: &[(&str, &str)]) -> Changes {
        try_with(rows).map_err(|e| e.join("\n")).unwrap()
    }
    fn mv(src: &str, c: &Changes) -> String {
        rename_source(&t(src), c, &|_| false).unwrap().0
    }

    #[test]
    fn no_change_is_the_same_text() {
        let c = with(&[]);
        assert!(c.rows.is_empty());
        let src = "-- تعليق ‹kw.let›\n‹kw.let› س = 1\r\n‹kw.say› \"‹kw.let› {‹fn.len› ق}\"\n";
        assert_eq!(mv(src, &c), t(src));
    }

    #[test]
    fn a_reserved_word() {
        let c = with(&[("kw.let", "دحرج | ‹kw.let› |  |  | ودحرج فدحرج")]);
        assert_eq!(mv("‹kw.let› ‹kw.let›ة = \"‹kw.let›\" -- ‹kw.let›\n", &c), t("دحرج ‹kw.let›ة = \"‹kw.let›\" -- ‹kw.let›\n"));
        assert_eq!(mv("‹kw.if› ‹kw.true›\n    ‹kw.let› س = 1\n", &c), t("‹kw.if› ‹kw.true›\n    دحرج س = 1\n"));
        // the first-of-line spelling takes the new one of the row
        if let Some((s, _)) = ROWS.iter().find(|r| r.id == "kw.let").unwrap().line_start.first() {
            assert_eq!(mv(&format!("‹kw.say› 1\n{s} س = 1\n"), &c), t("‹kw.say› 1\nودحرج س = 1\n"));
        }
        // an agreement form that the new row accepts stays as written
        let row = ROWS.iter().find(|r| r.id == "kw.equals").unwrap();
        if let Some(f) = row.forms.first() {
            let c = with(&[("kw.equals", &format!("يدحرج | {f} ‹kw.equals› |"))]);
            let src = format!("‹kw.say› 1 {f} 1 ‹kw.and› 2 ‹kw.equals› 2\n");
            assert_eq!(mv(&src, &c), t(&src).replace(&format!(" {} ", row.word), " يدحرج "));
        }
    }

    #[test]
    fn a_word_with_shadda() {
        let c = with(&[("kw.define", "دحرّج | ‹kw.define› |")]);
        let bare = normalize_ident(&t("‹kw.define›"));
        let src = format!("‹kw.define› ف س\n    ‹kw.return› س\n{bare} ج س\n    ‹kw.return› س\n");
        let want = if bare == t("‹kw.define›") { "دحرّج" } else { "دحرج" };
        assert_eq!(mv(&src, &c), t(&format!("دحرّج ف س\n    ‹kw.return› س\n{want} ج س\n    ‹kw.return› س\n")));
    }

    #[test]
    fn a_built_in_name_and_the_code_in_strings() {
        let c = with(&[("fn.len", "دحرجة | ‹fn.len› |")]);
        assert_eq!(
            mv("‹kw.let› ق = ‹kw.list› 1 ‹kw.and› 2\n‹kw.say› ‹fn.len› ق\n‹kw.say› \"‹fn.len›: {‹fn.len› ق} ‹fn.len›\"\n", &c),
            t("‹kw.let› ق = ‹kw.list› 1 ‹kw.and› 2\n‹kw.say› دحرجة ق\n‹kw.say› \"‹fn.len›: {دحرجة ق} ‹fn.len›\"\n")
        );
    }

    #[test]
    fn a_name_of_the_program_is_left_alone() {
        let c = with(&[("fn.len", "دحرجة | ‹fn.len› |")]);
        for src in [
            "‹kw.let› ‹fn.len› = 3\n‹kw.say› ‹fn.len›\n",
            "‹kw.define› ف ‹fn.len›\n    ‹kw.return› ‹fn.len›\n",
            "‹kw.type› غرفة ‹kw.has› ‹fn.len› ‹kw.and› عرض\n‹kw.let› غ = غرفة ‹kw.has› ‹fn.len› 3 ‹kw.and› عرض 4\n‹kw.say› ‹fn.len› غ\n",
            "‹kw.for› ‹fn.len› ‹kw.from› 1 ‹kw.to› 3\n    ‹kw.say› ‹fn.len›\n",
            "‹kw.let› د = ‹fn.len› ‹kw.gives› ‹fn.len› + 1\n‹kw.say› 1\n",
            "‹kw.use› ملفي\n‹kw.say› ‹fn.len› 3\n",
            "‹kw.let› دحرجة = 2\n‹kw.say› ‹fn.len› \"نهج\"\n",
        ] {
            let (out, notes) = rename_source(&t(src), &c, &|_| false).unwrap();
            assert_eq!(out, t(src));
            assert!(!notes.is_empty(), "{src}");
        }
        // the article may be the built-in or a name: left alone, with a note
        let (out, notes) = rename_source(&t("‹kw.say› ال‹fn.len›\n"), &c, &|_| false).unwrap();
        assert_eq!((out, notes.len()), (t("‹kw.say› ال‹fn.len›\n"), 1));
    }

    #[test]
    fn a_spelling_of_two_built_ins_is_left_alone() {
        // `اقرأ` is the files' and Arduino's
        let c = with(&[("lib.files.read", "دحرجة | ‹lib.files.read› |")]);
        if t("‹lib.files.read›") == t("‹lib.arduino.read›") {
            let src = t("‹kw.say› ‹lib.files.read› \"ملف\"\n");
            let (out, notes) = rename_source(&src, &c, &|_| false).unwrap();
            assert_eq!((out, notes.len()), (src, 1));
        }
    }

    #[test]
    fn a_name_of_a_library_is_left_alone() {
        let c = with(&[("fn.sqrt", "دحرجة | ‹fn.sqrt› |")]);
        let src = t("‹kw.use› ‹mod.math›\n‹kw.say› (‹fn.sqrt› 16 ‹kw.from› ‹mod.math›)\n‹kw.say› ‹fn.sqrt› 9\n");
        let (out, notes) = rename_source(&src, &c, &|_| false).unwrap();
        // (only when the library has the word; the second call has no library)
        if crate::pylib::registry().module(w!(mod.math)).is_some_and(|m| m.member(w!(fn.sqrt)).is_some()) {
            assert_eq!((out, notes.len()), (src.replace(&t("‹fn.sqrt› 9"), "دحرجة 9"), 1));
        }
        // a file of the same name beside the program wins over the library: nothing is known about its names
        let c = with(&[("fn.len", "دحرجة | ‹fn.len› |")]);
        let src = t("‹kw.use› إحصاء\n‹kw.say› ‹fn.len› \"نهج\"\n");
        assert_eq!(rename_source(&src, &c, &|n| n == "إحصاء").unwrap().0, src);
        assert_eq!(rename_source(&src, &c, &|_| false).unwrap().0, src.replace(w!(fn.len), "دحرجة"));
    }

    #[test]
    fn a_name_that_becomes_reserved_stops_the_move() {
        let c = with(&[("kw.let", "دحرج | ‹kw.let› |")]);
        assert!(rename_source(&t("‹kw.let› دحرج = 1\n"), &c, &|_| false).is_err());
        assert!(rename_source(&t("‹kw.let› س = \"دحرج\"\n"), &c, &|_| false).is_ok());
    }

    #[test]
    fn a_spelling_that_is_not_accepted_any_more_moves() {
        if let Some(s) = ROWS.iter().find(|r| r.id == "kw.use").and_then(|r| r.synonyms.first()) {
            let c = with(&[("kw.use", "‹kw.use› |")]);
            assert_eq!(mv(&format!("{s} ‹mod.math›\n"), &c), t("‹kw.use› ‹mod.math›\n"));
        }
    }

    #[test]
    fn modules_move() {
        let c = with(&[("mod.math", "دحرجة | ‹mod.math› |"), ("lib.math.ceil", "تدحرج | ‹lib.math.ceil› |")]);
        assert_eq!(mv("‹kw.use› ‹mod.math›\n‹kw.say› ‹lib.math.ceil› 2.5\n", &c), t("‹kw.use› دحرجة\n‹kw.say› تدحرج 2.5\n"));
    }

    #[test]
    fn markdown_moves_only_its_programs() {
        let c = with(&[("kw.let", "دحرج | ‹kw.let› |")]);
        let md = t("‹kw.let› كلام\n```\n‹kw.let› س = 1\n```\n```python\n‹kw.let› = 1\n```\n```\nناتج ‹kw.let› ::\n```\n");
        assert_eq!(rename_markdown(&md, &c).0, md.replacen(&t("‹kw.let› س"), "دحرج س", 1));
    }

    #[test]
    fn refused_tables() {
        assert!(try_with(&[("type.int", "دحرجة")]).is_err());
        assert!(try_with(&[("ctx.is", "دحرجة")]).is_err());
        let lost = TABLE.lines().filter(|l| !l.starts_with("kw.let ")).collect::<Vec<_>>().join("\n");
        assert!(changes(&parse_table(&lost)).is_err());
        assert!(changes(&parse_table(&format!("{TABLE}\nkw.make | دحرج\n"))).is_err());
    }
}
