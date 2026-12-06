//! The optional grammar pieces (`parser/nahw.rs`, spec `قرارات/نحو-مواصفة.md`): each is only a rewriting into ordinary code, so
//! every test compares the grammar form with the ordinary form written by hand (same tree, same output on both engines).

use lang0::config::{set_nahw_here, Nahw};
use lang0::span::{ignoring_spans, FileId, SourceMap};
use lang0::Io;

const OFF: Nahw = Nahw { huwa: false, baad: false, hayy: false };
const ALL: Nahw = Nahw { huwa: true, baad: true, hayy: false };

fn run_one(src: &str, vm: bool, input: &str) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    let codes = match r {
        Ok(()) => vec![],
        Err(d) => d.iter().map(|x| x.code).collect(),
    };
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), codes)
}

fn with<T>(on: Nahw, f: impl FnOnce() -> T) -> T {
    set_nahw_here(Some(on));
    let r = f();
    set_nahw_here(None);
    r
}

/// Both engines, with the given switches.
fn both(on: Nahw, src: &str) -> (String, Vec<&'static str>) {
    with(on, || {
        let a = run_one(src, false, "");
        let b = run_one(src, true, "");
        assert_eq!(a, b, "interpreter and VM differ on:\n{src}");
        a
    })
}

fn out(src: &str) -> String {
    let (o, c) = both(ALL, src);
    assert!(c.is_empty(), "errors {c:?} on:\n{src}");
    o
}

fn codes(src: &str) -> Vec<&'static str> {
    both(ALL, src).1
}

/// The grammar form (switches on) is the tree of the ordinary form (switches off), and it prints the same with every switch off.
fn same(nahw: &str, ordinary: &str) {
    let a = with(ALL, || lang0::parser::parse(nahw, FileId(0))).unwrap_or_else(|e| panic!("{nahw}: {:?}", e.iter().map(|d| d.code).collect::<Vec<_>>()));
    let b = with(OFF, || lang0::parser::parse(ordinary, FileId(0))).unwrap_or_else(|e| panic!("{ordinary}: {:?}", e.iter().map(|d| d.code).collect::<Vec<_>>()));
    assert!(ignoring_spans(|| a == b), "different trees:\n{nahw}\n{ordinary}");
    assert_eq!(both(ALL, nahw), both(OFF, ordinary), "{nahw}");
}

// ------------------------------------------------------------------------------------------- هو

#[test]
fn hua_follows_its_names() {
    let p = "ليكن العلامات = قائمة 1 و 2\nالمجموع هو مجموع العلامات\nاطبع المجموع\nأضف 10 إلى العلامات\nاطبع المجموع\nاطبع \"{المجموع}\"\n";
    assert_eq!(out(p), "3\n13\n13\n");
}

#[test]
fn hua_is_the_zero_parameter_function() {
    same("ليكن س = 2\nضعف_س هو س * 2\nاطبع ضعف_س\nس = 5\nاطبع ضعف_س\n", "ليكن س = 2\nعرّف ضعف_س\n    أرجع س * 2\nاطبع ضعف_س\nس = 5\nاطبع ضعف_س\n");
}

#[test]
fn hua_cycles_are_refused_before_running() {
    for p in ["أ هو ب + 1\nب هو أ + 1\n", "أ هو أ + 1\n", "أ هو ب\nب هو ت\nت هو أ * 2\n"] {
        assert_eq!(codes(p), vec!["P032"], "{p}");
    }
    // a mention that is not certainly evaluated is not a static cycle (it would not recurse for ever)
    assert_eq!(out("أ هو (س يعطي ب)\nب هو أ\nاطبع 1\n"), "1\n");
    assert_eq!(out("ليكن ك = غلط\nأ هو 1 إذا ك وإلا 2\nب هو أ إذا ك وإلا أ + 1\nاطبع ب\n"), "3\n");
}

#[test]
fn hua_errors_and_what_stays_a_call() {
    assert_eq!(codes("إذا صح\n    أ هو 1\n"), vec!["P033"]);
    assert_eq!(codes("عدد هو 1\n"), vec!["P038"]);
    assert_eq!(codes("أ هو 1\nأ هو 2\n"), vec!["P038"]);
    assert_eq!(codes("ليكن أ = 1\nأ هو 2\n"), vec!["P038"]);
    assert_eq!(codes("أ هو 1\nأ = 2\n"), vec!["P038"]);
    // a program that owns `هو` keeps calling it
    assert_eq!(out("عرّف هو س\n    أرجع س * 2\nعرّف اطبعه س\n    اطبع س\nاطبعه (هو 5)\n"), "10\n");
    // dictionaries keep their `هو`
    assert_eq!(out("ليكن ق = قاموس \"أ\" هو 1\nاطبع ق\n"), both(OFF, "ليكن ق = قاموس \"أ\" هو 1\nاطبع ق\n").0);
}

/// 1000 random programs: permanent definitions over changing variables and over each other. The expected output is computed here
/// by a small evaluator of its own, so an agreement of the engines with each other is not enough.
#[test]
fn hua_random_programs_equal_recomputation() {
    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }
    }
    #[derive(Clone)]
    enum E {
        Var(usize),
        Def(usize),
        Lit(i64),
        Sum,
        Add(Box<E>, Box<E>),
        Mul(Box<E>, Box<E>),
    }
    const VARS: [&str; 3] = ["س", "ص", "ع"];
    const DEFS: [&str; 4] = ["أول_قيمة", "ثانية_قيمة", "ثالثة_قيمة", "رابعة_قيمة"];
    fn gen(r: &mut Rng, d: usize, earlier: usize) -> E {
        match r.below(if d == 0 { 4 } else { 6 }) {
            0 => E::Var(r.below(3) as usize),
            1 if earlier > 0 => E::Def(r.below(earlier as u64) as usize),
            2 => E::Sum,
            1 | 3 => E::Lit(r.below(9) as i64),
            4 => E::Add(Box::new(gen(r, d - 1, earlier)), Box::new(gen(r, d - 1, earlier))),
            _ => E::Mul(Box::new(gen(r, d - 1, earlier)), Box::new(E::Lit(r.below(3) as i64))),
        }
    }
    fn show(e: &E) -> String {
        match e {
            E::Var(i) => VARS[*i].to_string(),
            E::Def(i) => DEFS[*i].to_string(),
            E::Lit(n) => n.to_string(),
            E::Sum => "(مجموع القائمة_كلها)".to_string(),
            E::Add(a, b) => format!("({} + {})", show(a), show(b)),
            E::Mul(a, b) => format!("({} * {})", show(a), show(b)),
        }
    }
    fn value(e: &E, vars: &[i64; 3], list: &[i64], defs: &[E]) -> i64 {
        match e {
            E::Var(i) => vars[*i],
            E::Def(i) => value(&defs[*i], vars, list, defs),
            E::Lit(n) => *n,
            E::Sum => list.iter().sum(),
            E::Add(a, b) => value(a, vars, list, defs) + value(b, vars, list, defs),
            E::Mul(a, b) => value(a, vars, list, defs) * value(b, vars, list, defs),
        }
    }
    let mut r = Rng(0x2026_1201_ABCD);
    for case in 0..1000 {
        let mut vars = [1i64, 2, 3];
        let mut list = vec![1i64];
        let mut src = String::from("ليكن س = 1\nليكن ص = 2\nليكن ع = 3\nليكن القائمة_كلها = قائمة 1\n");
        let defs: Vec<E> = (0..4).map(|k| gen(&mut r, 2, k)).collect();
        for (k, e) in defs.iter().enumerate() {
            src.push_str(&format!("{} هو {}\n", DEFS[k], show(e)));
        }
        let mut want = String::new();
        for _ in 0..8 {
            match r.below(4) {
                0 => {
                    let (i, n) = (r.below(3) as usize, r.below(9) as i64);
                    vars[i] = n;
                    src.push_str(&format!("{} = {n}\n", VARS[i]));
                }
                1 => {
                    let n = r.below(9) as i64;
                    list.push(n);
                    src.push_str(&format!("أضف {n} إلى القائمة_كلها\n"));
                }
                _ => {
                    let k = r.below(4) as usize;
                    want.push_str(&format!("{}\n", value(&defs[k], &vars, &list, &defs)));
                    src.push_str(&format!("اطبع {}\n", DEFS[k]));
                }
            }
        }
        let (o, c) = both(Nahw { huwa: true, ..OFF }, &src);
        assert!(c.is_empty(), "case {case}: {c:?}\n{src}");
        assert_eq!(o, want, "case {case}\n{src}");
    }
}

// ------------------------------------------------------------------------------------------- بعد

#[test]
fn after_gives_a_changed_copy() {
    let p = "ليكن ق = قائمة 1 و 2\nليكن الكبيرة = بعد أضف 3 إلى ق\nاطبع ق\nاطبع الكبيرة\nليكن م = بعد اعكس ق\nاطبع ق و م\n";
    let o = out(p);
    assert_eq!(o.lines().count(), 3);
    assert!(o.starts_with("[1، 2]\n[1، 2، 3]\n"), "{o}");
}

#[test]
fn after_is_copy_then_change() {
    let list = "ليكن ق = قائمة 3 و 1 و 2\n";
    same(&format!("{list}ليكن ك = بعد أضف 5 إلى ق\nاطبع ك\nاطبع ق\n"), &format!("{list}ليكن ك = ق\nأضف 5 إلى ك\nاطبع ك\nاطبع ق\n"));
    same(&format!("{list}ليكن ك = بعد رتّب ق\nاطبع ك\n"), &format!("{list}ليكن ك = ق\nرتّب ك\nاطبع ك\n"));
    same(&format!("{list}كرر 2 مرات\n    ليكن ك = بعد احذف 1 من ق\n    اطبع ك\n"), &format!("{list}كرر 2 مرات\n    ليكن ك = ق\n    احذف 1 من ك\n    اطبع ك\n"));
    let m = "عدّل زوّد ق مع ن\n    أضف ن إلى ق\nليكن ق = قائمة 1\n";
    same(&format!("{m}ليكن ك = بعد زوّد ق مع 4\nاطبع ك\nاطبع ق\n"), &format!("{m}ليكن ك = ق\nزوّد ك مع 4\nاطبع ك\nاطبع ق\n"));
}

#[test]
fn after_errors() {
    let q = "ليكن ق = قائمة 1\n";
    assert_eq!(codes(&format!("{q}ليكن ك = بعد طول ق\n")), vec!["P037"]);
    assert_eq!(codes(&format!("{q}ثابت ك = بعد أضف 1 إلى ق\n")), vec!["P037"]);
    assert_eq!(codes(&format!("{q}ليكن ك = بعد أضف 1 إلى (قائمة 2)\n")), vec!["P037"]);
    assert_eq!(codes(&format!("{q}ليكن ك = 1\nليكن ك = بعد أضف ك إلى ق\n")), vec!["P037"]);
    // a user's `بعد` stays a name
    assert_eq!(out("عرّف بعد س\n    أرجع س + 1\nليكن ك = بعد 4\nاطبع ك\n"), "5\n");
}

// ------------------------------------------------------------------------------------------- never an obstacle

/// Every program of the repository is the same tree (or the same parse errors) with every switch on and with every switch off.
#[test]
fn switches_do_not_change_any_program_of_the_repository() {
    let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")];
    let mut seen = 0;
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = f.path();
            if p.is_dir() {
                let n = f.file_name().to_string_lossy().into_owned();
                if !(n.starts_with('.') || n.starts_with("target") || n == "node_modules" || n == "dist") {
                    dirs.push(p);
                }
                continue;
            }
            if !p.extension().map_or(false, |e| lang0::config::is_source_ext(e)) {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(&p) else { continue };
            let a = with(OFF, || lang0::parser::parse(&src, FileId(0)));
            let b = with(ALL, || lang0::parser::parse(&src, FileId(0)));
            match (a, b) {
                (Ok(x), Ok(y)) => assert!(ignoring_spans(|| x == y), "tree changed: {}", p.display()),
                (Err(x), Err(y)) => assert_eq!(x.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>(), y.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>(), "{}", p.display()),
                _ => panic!("parses with one setting only: {}", p.display()),
            }
            seen += 1;
        }
    }
    assert!(seen > 250, "{seen}");
}

#[test]
fn python_output_of_the_pieces_runs_like_nahj() {
    let py = ["python", "python3", "py"].into_iter().find(|c| std::process::Command::new(c).arg("--version").output().map_or(false, |o| o.status.success()));
    let Some(py) = py else { return };
    let src = "ليكن ق = قائمة 3 و 1 و 3\nأكبرها هو أكبر ق\nليكن ك = بعد أضف 9 إلى ق\nاطبع ك\nاطبع ق\nاطبع أكبرها\n";
    #[cfg(feature = "codegen-python")]
    {
        let want = out(src);
        let code = with(ALL, || lang0::codegen::python::transpile_source(src, FileId(0), lang0::codegen::python::Options::default())).unwrap_or_else(|d| panic!("{:?}", d.iter().map(|x| (x.code, x.message.clone())).collect::<Vec<_>>()));
        let o = std::process::Command::new(py).args(["-I", "-X", "utf8", "-c", &code]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), want, "{}\n{code}", String::from_utf8_lossy(&o.stderr));
    }
}

// ------------------------------------------------------------------------------------------- the two directions

#[cfg(feature = "fmt")]
#[test]
fn each_piece_converts_both_ways() {
    use lang0::nahw_fmt::convert;
    let programs = [
        "ليكن س = 2
ضعف_س هو س * 2
اطبع ضعف_س
",
        "ليكن ق = قائمة 1
ليكن ك = بعد أضف 5 إلى ق
اطبع ك و ق
",
    ];
    for p in programs {
        let plain = convert(p, false).unwrap();
        assert!(plain != p, "nothing converted:
{p}");
        same(p, &plain);
        assert_eq!(convert(&plain, true).unwrap(), p, "back:
{plain}");
        assert_eq!(convert(&plain, false).unwrap(), plain);
    }
}
