//! Hook H1 (packs) and the clash between two imports. Every program runs on both engines and they must agree.
#![cfg(feature = "packs")]

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use lang0::span::SourceMap;
use lang0::{packs, Io};

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nahj-packs-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn put(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// (stdout, rendered diagnostics) of `main` as a program of `dir`.
fn run_on(dir: &Path, main: &str, vm: bool) -> (String, String) {
    let mut sm = SourceMap::new();
    let id = sm.add(dir.join("برنامج.nahj").display().to_string(), main.to_string());
    let mut input = Cursor::new(Vec::new());
    let mut out = Vec::new();
    let r = {
        // `Io` wants 'static trait objects behind the references
        let mut io = Io { input: &mut input, out: &mut out };
        lang0::run_source_with(&mut sm, id, &mut io, vm).0
    };
    let diags = match r {
        Ok(()) => String::new(),
        Err(d) => lang0::diag::render(&d, &sm),
    };
    (String::from_utf8(out).unwrap(), diags)
}

fn run(dir: &Path, main: &str) -> (String, String) {
    let tree = run_on(dir, main, false);
    let vm = run_on(dir, main, true);
    assert_eq!(tree, vm, "the engines differ on:\n{main}");
    tree
}

const ONE: &str = "عرّف مفرد\n    أرجع 1\n";

#[test]
fn a_pack_is_found_in_its_folder() {
    let d = temp("found");
    put(&d, "حزم/عدّة/عدّة.nahj", ONE);
    assert_eq!(run(&d, "استخدم عدّة\nاطبع مفرد\n"), ("1\n".into(), String::new()));
    // the name matches without its harakat, like every module name
    assert_eq!(run(&d, "استخدم عدة\nاطبع مفرد\n").0, "1\n");
}

#[test]
fn the_users_own_file_wins() {
    let d = temp("local");
    put(&d, "حزم/عدة/عدة.nahj", ONE);
    put(&d, "عدة.nahj", "عرّف مفرد\n    أرجع 100\n");
    assert_eq!(run(&d, "استخدم عدة\nاطبع مفرد\n").0, "100\n");
}

#[test]
fn a_pack_wins_over_a_python_library_name() {
    let d = temp("pylib");
    // `كسور` is also the Arabic name of Python's fractions
    put(&d, "حزم/كسور/كسور.nahj", "عرّف نصف\n    أرجع 0.5\n");
    assert_eq!(run(&d, "استخدم كسور\nاطبع نصف\n"), ("0.5\n".into(), String::new()));
}

#[test]
fn a_pack_may_use_another_pack() {
    let d = temp("deps");
    put(&d, "حزم/أولى/أولى.nahj", ONE);
    put(&d, "حزم/ثانية/ثانية.nahj", "استخدم أولى\nعرّف مثنى\n    أرجع مفرد + مفرد\n");
    // the dependency sits beside it in the same pack folder
    assert_eq!(run(&d, "استخدم ثانية\nاطبع مثنى\n"), ("2\n".into(), String::new()));
}

/// A module may not take a number word (the importer would read a number): an error at the definition (P046).
#[test]
fn a_module_cannot_define_a_number_word() {
    let d = temp("numword");
    put(&d, "حزم/عدة/عدة.nahj", "عرّف تسعة\n    أرجع 9\n");
    let (out, e) = run(&d, "استخدم عدة\nاطبع تسعة\n");
    assert!(out.is_empty() && e.contains("P046") && e.contains("تسعة_") && !e.contains("P001"), "{out} {e}");
}

#[test]
fn packs_from_memory() {
    let d = temp("memory");
    assert!(packs::add("ذاكرية_واحدة", "عرّف تاسعها\n    أرجع 9\n"));
    assert_eq!(run(&d, "استخدم ذاكرية_واحدة\nاطبع تاسعها\n"), ("9\n".into(), String::new()));
    assert!(packs::add("ذاكرية_واحدة", "عرّف تاسعها\n    أرجع 99\n"));
    assert_eq!(run(&d, "استخدم ذاكرية_واحدة\nاطبع تاسعها\n").0, "99\n");
    assert_eq!(packs::used_names("استخدم أ\nاستخدم رياضيات\nعرّف س\n    استخدم أ\n    أرجع 1\nاطبع \"استخدم ب\"\n"), ["أ", "رياضيات"]);
}

#[test]
fn a_missing_pack_says_so() {
    let d = temp("missing");
    let (_, e) = run(&d, "استخدم غايبة\n");
    assert!(e.contains("X017") && e.contains("غايبة") && e.contains("حزم"), "{e}");
}

#[test]
fn an_empty_pack_folder_says_so() {
    let d = temp("empty");
    fs::create_dir_all(d.join("حزم/فاضية")).unwrap();
    let (_, e) = run(&d, "استخدم فاضية\n");
    assert!(e.contains("X017") && e.contains("ملفها مفقود"), "{e}");
}

#[test]
fn an_oversized_pack_is_refused() {
    let d = temp("big");
    let big = format!("{ONE}{}", "# حشو\n".repeat(6000));
    assert!(big.len() > packs::MAX_PACK_BYTES);
    put(&d, "حزم/ضخمة/ضخمة.nahj", &big);
    let (_, e) = run(&d, "استخدم ضخمة\nاطبع واحد\n");
    assert!(e.contains("X017") && e.contains("أكبر من المسموح"), "{e}");
    packs::add("ضخمة_بالذاكرة", &big);
    let (_, e) = run(&d, "استخدم ضخمة_بالذاكرة\n");
    assert!(e.contains("أكبر من المسموح"), "{e}");
    // the user's own file has no limit
    put(&d, "كبيري.nahj", &big);
    assert_eq!(run(&d, "استخدم كبيري\nاطبع واحد\n").0, "1\n");
}

#[test]
fn a_broken_pack_is_named() {
    let d = temp("broken");
    put(&d, "حزم/مكسورة/مكسورة.nahj", "عرّف (\n");
    let (_, e) = run(&d, "استخدم مكسورة\n");
    assert!(e.contains("في الحزمة «مكسورة»"), "{e}");
    put(&d, "حزم/ثنائية/ثنائية.nahj", "");
    fs::write(d.join("حزم/ثنائية/ثنائية.nahj"), [0xff, 0xfe, 0x00, 0x81]).unwrap();
    let (_, e) = run(&d, "استخدم ثنائية\n");
    assert!(e.contains("X017") && e.contains("UTF-8"), "{e}");
}

#[test]
fn names_never_leave_the_pack_folder() {
    let d = temp("traversal");
    put(&d, "برّا.nahj", ONE);
    fs::create_dir_all(d.join("داخل")).unwrap();
    for bad in ["../برّا", "..", "a/b", "a\\b", "c:", "", "a b", "x.y"] {
        assert!(!packs::add(bad, ONE), "accepted {bad:?}");
    }
    // the language itself cannot write such a name
    for src in ["استخدم ..\n", "استخدم ../برّا\n", "استخدم \"../برّا\"\n"] {
        let (out, e) = run(&d.join("داخل"), src);
        assert!(out.is_empty() && !e.is_empty(), "{src}");
    }
}

#[test]
fn a_cycle_between_packs_is_an_error() {
    let d = temp("cycle");
    packs::add("دائرة_أ", "استخدم دائرة_ب\n");
    packs::add("دائرة_ب", "استخدم دائرة_أ\n");
    let (_, e) = run(&d, "استخدم دائرة_أ\n");
    assert!(e.contains("X017") && e.contains("دورة"), "{e}");
}

#[test]
fn a_name_shared_with_a_pack_is_an_error() {
    let d = temp("clash");
    put(&d, "حزم/أولى/أولى.nahj", "عرّف متر\n    أرجع 1\n");
    put(&d, "ثانية.nahj", "عرّف متر\n    أرجع 2\n");
    // pack then file, file then pack, pack then pack
    let (out, e) = run(&d, "استخدم أولى\nاطبع متر\nاستخدم ثانية\nاطبع متر\n");
    assert_eq!(out, "1\n");
    assert!(e.contains("X017") && e.contains("«متر»") && e.contains("«أولى»") && e.contains("«ثانية»"), "{e}");
    let (out, e) = run(&d, "استخدم ثانية\nاطبع متر\nاستخدم أولى\n");
    assert_eq!(out, "2\n");
    assert!(e.contains("X017") && e.contains("«متر»"), "{e}");
    put(&d, "حزم/ثالثة/ثالثة.nahj", "عرّف متر\n    أرجع 3\n");
    let (_, e) = run(&d, "استخدم أولى\nاستخدم ثالثة\n");
    assert!(e.contains("X017") && e.contains("«ثالثة»"), "{e}");
    // the same pack twice, and the same function reached through another module, are not clashes
    put(&d, "ناقلة.nahj", "استخدم أولى\nعرّف غيره\n    أرجع متر\n");
    assert_eq!(run(&d, "استخدم أولى\nاستخدم أولى\nاطبع متر\n"), ("1\n".into(), String::new()));
    assert_eq!(run(&d, "استخدم أولى\nاستخدم ناقلة\nاطبع متر و غيره\n"), ("1 1\n".into(), String::new()));
    // private names never clash
    put(&d, "حزم/خاصة1/خاصة1.nahj", "عرّف _مساعد\n    أرجع 1\nعرّف أ1\n    أرجع _مساعد\n");
    put(&d, "حزم/خاصة2/خاصة2.nahj", "عرّف _مساعد\n    أرجع 2\nعرّف أ2\n    أرجع _مساعد\n");
    assert_eq!(run(&d, "استخدم خاصة1\nاستخدم خاصة2\nاطبع أ1 و أ2\n"), ("1 2\n".into(), String::new()));
    // a built-in module and a pack
    put(&d, "حزم/جذوري/جذوري.nahj", "عرّف جا س\n    أرجع س\n");
    let (_, e) = run(&d, "استخدم رياضيات\nاستخدم جذوري\n");
    assert!(e.contains("X017") && e.contains("«جا»"), "{e}");
}

/// No pack: the later import wins, exactly as without the feature, in both engines.
#[test]
fn one_name_from_two_user_files_behaves_as_before() {
    let d = temp("twofiles");
    put(&d, "أولى.nahj", "عرّف متر\n    أرجع 1\n");
    put(&d, "ثانية.nahj", "عرّف متر\n    أرجع 2\n");
    assert_eq!(run(&d, "استخدم أولى\nاطبع متر\nاستخدم ثانية\nاطبع متر\n").1, "");
    // either order: the later one wins
    assert_eq!(run(&d, "استخدم أولى\nاستخدم ثانية\nاطبع متر\n"), ("2\n".into(), String::new()));
    assert_eq!(run(&d, "استخدم ثانية\nاستخدم أولى\nاطبع متر\n"), ("1\n".into(), String::new()));
    // a built-in module and a user file
    put(&d, "جذوري.nahj", "عرّف جا س\n    أرجع س\n");
    assert_eq!(run(&d, "استخدم رياضيات\nاستخدم جذوري\nاطبع (جا 5)\n"), ("5\n".into(), String::new()));
    // an unrelated pack in the same program changes nothing for the two files
    put(&d, "حزم/وحيدة/وحيدة.nahj", "عرّف وحيد\n    أرجع 7\n");
    assert_eq!(run(&d, "استخدم وحيدة\nاستخدم أولى\nاستخدم ثانية\nاطبع متر و وحيد\n"), ("2 7\n".into(), String::new()));
}

/// `استخدم توافيق` binds the name `توافيق` to the module after its members; a call of that name goes to the member of the same
/// name (the analogue of `package.function`). The interpreter and the VM do the same.
#[test]
fn a_function_named_like_its_module_is_called() {
    let d = temp("selfname");
    let body = "عرّف توافيق ل مع ك
    أرجع (عدد ل) * ك
عرّف ثاني
    أرجع 5
";
    put(&d, "حزم/توافيق/توافيق.nahj", body);
    let main = "استخدم توافيق
ليكن ق = قائمة 1 و 2 و 3
قل توافيق ق مع 2
ليكن ن = توافيق ق مع 3
قل ن + 1
قل ثاني
";
    assert_eq!(run(&d, main), ("6
10
5
".into(), String::new()));
    // from inside a function, inside an expression, and with the other import order
    let main = "استخدم توافيق
عرّف داخل ل
    أرجع (توافيق ل مع 2) + 1
قل داخل (قائمة 4 و 5)
قل توافيق (قائمة 1) مع 7
";
    assert_eq!(run(&d, main), ("5
7
".into(), String::new()));
    // a file module of that name behaves the same
    put(&d, "ضعف.nahj", "عرّف ضعف س
    أرجع س * 2
");
    assert_eq!(run(&d, "استخدم ضعف
قل ضعف 21
"), ("42
".into(), String::new()));
    // the member spelled without the hamza of the module name (names fold the same way)
    put(&d, "حزم/أداة/أداة.nahj", "عرّف اداة س
    أرجع س + 1
");
    assert_eq!(run(&d, "استخدم أداة
قل أداة 1
"), ("2
".into(), String::new()));
}

/// Only a function of the module's own name is a call target: a module that has no such member, or has it as a plain value,
/// is still «not a function» (X009), and the other names of the module and its built-in modules work as before.
#[test]
fn a_module_without_a_function_of_its_name_is_not_callable() {
    let d = temp("selfname2");
    put(&d, "حزم/عدة/عدة.nahj", "عرّف مفرد س
    أرجع س
");
    let (_, e) = run(&d, "استخدم عدة
قل عدة 1
");
    assert!(e.contains("X009"), "{e}");
    put(&d, "حزم/قيمة_فقط/قيمة_فقط.nahj", "ليكن قيمة_فقط = 3
");
    let (_, e) = run(&d, "استخدم قيمة_فقط
قل قيمة_فقط 1
");
    assert!(e.contains("X009"), "{e}");
    assert_eq!(run(&d, "استخدم عدة
قل مفرد 4
قل عدة
").0, "4
<وحدة عدة>
");
    assert_eq!(run(&d, "استخدم رياضيات
قل جذر 16
"), ("4.0
".into(), String::new()));
    let (_, e) = run(&d, "استخدم رياضيات
قل رياضيات 16
");
    assert!(e.contains("X009"), "{e}");
}

/// Random programs: a few modules that define random names, imported in a random order, on files and in packs.
/// The expected result is computed here, independently of the engines.
#[test]
fn random_programs() {
    let names = ["تاء", "باء", "جيم", "دال", "هاء", "واو_", "_سري"];
    let mut state: u64 = 0x1234_5678_9abc_def1;
    let mut rand = move |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let (mut clashes, mut clean) = (0, 0);
    for case in 0..400u64 {
        let d = temp(&format!("rand{case}"));
        let count = 2 + rand(3);
        // module -> its (name, value) definitions
        let mut defs: Vec<Vec<(usize, u64)>> = Vec::new();
        let mut is_pack: Vec<bool> = Vec::new();
        for m in 0..count {
            let mut mine = Vec::new();
            for n in 0..names.len() {
                if rand(5) == 0 {
                    mine.push((n, m * 10 + n as u64));
                }
            }
            let mut src = String::new();
            for (n, v) in &mine {
                src.push_str(&format!("عرّف {}\n    أرجع {v}\n", names[*n]));
            }
            src.push_str("# نهاية\n");
            let pack = rand(2) == 0;
            is_pack.push(pack);
            let rel = if !pack { format!("وحدة{m}.nahj") } else { format!("حزم/وحدة{m}/وحدة{m}.nahj") };
            put(&d, &rel, &src);
            defs.push(mine);
        }
        let mut main = String::new();
        // name -> (module, value, from a pack)
        let mut owner: Vec<Option<(u64, u64, bool)>> = vec![None; names.len()];
        let mut expect_out = String::new();
        let mut expect_clash = false;
        for _ in 0..(1 + rand(5)) {
            let m = rand(count);
            main.push_str(&format!("استخدم وحدة{m}\n"));
            let mine = &defs[m as usize];
            let pack = is_pack[m as usize];
            if mine.iter().any(|(n, _)| !names[*n].starts_with('_') && owner[*n].is_some_and(|(o, _, p)| o != m && (p || pack))) {
                expect_clash = true;
                break;
            }
            for (n, v) in mine {
                owner[*n] = Some((m, *v, pack));
            }
            // read one public name that is bound now
            let bound: Vec<usize> = (0..names.len()).filter(|n| owner[*n].is_some() && !names[*n].starts_with('_')).collect();
            if !bound.is_empty() {
                let n = bound[rand(bound.len() as u64) as usize];
                main.push_str(&format!("اطبع {}\n", names[n]));
                expect_out.push_str(&format!("{}\n", owner[n].unwrap().1));
            }
        }
        let (out, e) = run(&d, &main);
        assert_eq!(out, expect_out, "case {case}:\n{main}\n{e}");
        if expect_clash {
            clashes += 1;
            assert!(e.contains("X017") && e.contains("في وحدتين"), "case {case}:\n{main}\n{e}");
        } else {
            clean += 1;
            assert!(e.is_empty(), "case {case}:\n{main}\n{e}");
        }
        let _ = fs::remove_dir_all(&d);
    }
    assert!(clashes > 40 && clean > 100, "clashes {clashes}, clean {clean}");
}
