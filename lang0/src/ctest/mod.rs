//! `lang0 اختبر ملف`: the contracts (`يشترط` / `يضمن`) as tests. For every pure function that has one: inputs are made up,
//! those that satisfy the preconditions run, and the first that breaks something is made as small as possible and
//! printed as a line of Nahj. See قرارات/اختبار-العقود-مواصفة.md.
//!
//! Only definitions are loaded: no statement of the program runs, and no function with an effect (`purity`).
//! The numbers come from a fixed seed, so the same file gives the same answer. Each function is tested in its own
//! process (main.rs), whose watchdog ends it when its time is up: an endless loop stops nothing else.

mod gen;
mod infer;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::interp::{al_alternatives, big_stack, CallArg, Ctl, Interp};
use crate::purity;
use crate::span::{FileId, SourceMap, Span};
use crate::value::Value;
use crate::Io;

use gen::{size, Maker, Pool, Rng, V};
use infer::{Infer, Ty};

/// Time of one function: `SOFT` ends the search by itself, `HARD` is the watchdog.
pub const HARD_MS: u64 = 1800;
const SOFT_MS: u64 = 1200;
/// A call slower than this ends the growth of the numbers.
const SLOW_CALL: Duration = Duration::from_millis(if cfg!(debug_assertions) { 60 } else { 5 });
const SMALL_TRIES: usize = 2500;
const PER_STAGE: usize = 90;
const SHRINK_TRIES: usize = 6000;
/// (biggest number, longest list): small steps first, so a function whose time doubles with every step is seen to be slow
/// before it is endless.
const STAGES: [(i64, usize); 21] = [
    (6, 3), (9, 4), (12, 4), (15, 5), (18, 5), (21, 6), (24, 6), (28, 7), (32, 8), (36, 9), (42, 10), (50, 11), (64, 12), (100, 13),
    (150, 14), (300, 14), (1_000, 14), (10_000, 14), (100_000, 14), (1_000_000_000, 14), (1_000_000_000_000_000_000, 14),
];
/// A recursion 2000 deep on an input up to this (doubled) size has no end.
const SMALL_FOR_DEPTH: u128 = 400;

/// The exit codes of one function's process.
pub const OK: u8 = 0;
pub const BROKEN: u8 = 1;
pub const SLOW: u8 = 3;
pub const SKIPPED: u8 = 4;

/// The functions with a contract, in source order: (name as written, why it is not tested).
pub fn targets(prog: &Program, text: &str) -> Vec<(String, Option<&'static str>)> {
    let verdicts = purity::analyze(prog);
    let written = |id: &Ident| text.get(id.span.start as usize..id.span.end as usize).unwrap_or(&id.name).to_string();
    let mut out = Vec::new();
    for s in &prog.stmts {
        let StmtKind::Fn(d) = &s.kind else { continue };
        if d.requires.is_empty() && d.ensures.is_empty() {
            continue;
        }
        let name = &d.name.name;
        let pure = verdicts.iter().filter(|v| !v.method && v.name == *name).all(|v| v.pure);
        let twice = prog.stmts.iter().filter(|s| matches!(&s.kind, StmtKind::Fn(f) if f.name.name == *name)).count() > 1;
        let why = if d.mutating {
            Some("تعدّل متغيرًا لدى مستدعيها")
        } else if !pure {
            Some("قد تؤثر خارج نطاقها، لذا تُتجاوز")
        } else if twice {
            Some("معرّفة أكثر من مرة")
        } else {
            None
        };
        out.push((written(&d.name), why));
    }
    out
}

/// Where the search is, for the watchdog.
#[derive(Default)]
struct Progress {
    now: Option<String>,
    found: Option<Found>,
}

#[derive(Clone)]
struct Found {
    line: String,
    message: String,
}

enum Verdict {
    Ok { note: Option<String> },
    Broken(Found),
    Skipped(String),
}

/// Tests one function, prints its report and returns the exit code (the watchdog leaves the process by itself).
pub fn run_one(path: &str, text: &str, name: &str, hard_ms: u64, seed: u64) -> u8 {
    let shared = Arc::new(Mutex::new(Progress::default()));
    let start = Instant::now();
    {
        let (shared, name) = (shared.clone(), name.to_string());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(hard_ms));
            let p = match shared.lock() {
                Ok(p) => p,
                Err(_) => std::process::exit(SLOW as i32),
            };
            let code = match &p.found {
                Some(f) => report_broken(&name, f),
                None => {
                    println!("؟ «{name}»: انتهت المهلة مع هذه المدخلات:");
                    println!("    {}", p.now.as_deref().unwrap_or("-"));
                    SLOW
                }
            };
            std::process::exit(code as i32);
        });
    }
    let soft = start + Duration::from_millis(SOFT_MS.min(hard_ms * 2 / 3));
    let verdict = search(path, text, &crate::lexer::normalize_ident(name), &shared, soft, seed);
    // the watchdog must not speak any more
    let _quiet = shared.lock();
    match verdict {
        Some(Verdict::Ok { note }) => {
            println!("✓ «{name}»: لم يُعثر على كسر");
            if let Some(n) = note {
                println!("    {n}");
            }
            OK
        }
        Some(Verdict::Broken(f)) => report_broken(name, &f),
        Some(Verdict::Skipped(why)) => {
            println!("- «{name}»: جرى تجاوزها، {why}");
            SKIPPED
        }
        None => {
            println!("- «{name}»: جرى تجاوزها بسبب عطل داخلي عند فحصها");
            SKIPPED
        }
    }
}

fn report_broken(name: &str, f: &Found) -> u8 {
    println!("✗ «{name}» انكسرت:");
    println!("    {}", f.line);
    println!("    {}", f.message);
    BROKEN
}

fn search(path: &str, text: &str, name: &str, shared: &Arc<Mutex<Progress>>, soft: Instant, seed: u64) -> Option<Verdict> {
    let work = |stack: usize| {
        let mut sm = SourceMap::new();
        let file = sm.add(path, text);
        let Ok(prog) = crate::parser::parse(text, file) else {
            return Verdict::Skipped("الملف فيه أخطاء".into());
        };
        let mut input: &[u8] = b"";
        let mut sink = std::io::sink();
        let mut io = Io { input: &mut input, out: &mut sink };
        // SAFETY: the interpreter does not outlive this closure (the same cast as in `interp::run_program_mode`)
        let io: &mut Io<'static> = unsafe { &mut *(&mut io as *mut Io<'_> as *mut Io<'static>) };
        Tester::run(&mut Interp::new(&mut sm, io, file, stack), &prog, text, file, name, shared, soft, seed)
    };
    big_stack::run("lang0-test", &work)
}

/// What one call did.
enum Did {
    /// The precondition with this number said no.
    Reject(usize),
    /// Not the kind of value the function is for.
    WrongType,
    /// Too big to say anything (a limit of the language was met).
    TooBig,
    /// Needs a value that is not loaded.
    Missing,
    Pass,
    Break(String),
}

/// One combination of parameter types, searched.
struct Search {
    accepted: usize,
    wrong: bool,
    missing: bool,
    found: Option<(Vec<V>, String)>,
}

struct Tester<'t, 'i, 'p> {
    it: &'t mut Interp<'i>,
    def: &'p FnDef,
    f: Value,
    before: Value,
    text: &'p str,
    file: FileId,
    shared: &'t Arc<Mutex<Progress>>,
    soft: Instant,
    seed: u64,
    pool: Pool,
    /// The last call was slow.
    slow: bool,
    total: usize,
}

const BEFORE: &str = "%قبل";
const MISSING: &str = "تعتمد على قيمة لا ينفّذها الفحص";

impl<'t, 'i, 'p> Tester<'t, 'i, 'p> {
    fn run(it: &'t mut Interp<'i>, prog: &'p Program, text: &'p str, file: FileId, name: &str, shared: &'t Arc<Mutex<Progress>>, soft: Instant, seed: u64) -> Verdict {
        let defs: Vec<&FnDef> = prog.stmts.iter().filter_map(|s| if let StmtKind::Fn(d) = &s.kind { Some(d) } else { None }).collect();
        let Some(def) = defs.iter().copied().find(|d| d.name.name == name) else {
            return Verdict::Skipped("لم يُعثر عليها".into());
        };
        let consts = pure_constants(prog);
        let infer = Infer::program(&defs, &consts);
        let Some(combos) = infer.combos(name).filter(|c| !c.is_empty()) else {
            return Verdict::Skipped("تعذّر توليد قيم لنوع أحد معاملاتها".into());
        };
        if calls_unloaded(prog, &defs, def, &consts) {
            return Verdict::Skipped(MISSING.into());
        }
        // the definitions, and a function that only checks the preconditions
        let mut stmts: Vec<Stmt> = prog
            .stmts
            .iter()
            .filter(|s| match &s.kind {
                StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_) => true,
                StmtKind::Use { path } => path.len() == 1 && path[0].name == wn!(mod.math),
                _ => false,
            })
            .cloned()
            .collect();
        let mut before = def.clone();
        before.name.name = BEFORE.to_string();
        (before.body, before.ensures, before.ret) = (vec![], vec![], None);
        stmts.push(Stmt { kind: StmtKind::Fn(before), span: def.span });
        let stmts: &'static [Stmt] = Box::leak(stmts.into_boxed_slice());
        it.enter_main();
        if it.exec_body(stmts).is_err() {
            return Verdict::Skipped("لم يستطع الفحص قراءة الدوال والأنواع المعرّفة في الملف.".into());
        }
        for (id, e) in &consts {
            if let Ok(v) = it.eval(e) {
                it.bind(&id.name, v, false);
            }
        }
        let (Some(f), Some(b)) = (it.lookup(name), it.lookup(BEFORE)) else {
            return Verdict::Skipped("لم يُعثر عليها".into());
        };
        let mut t = Tester { it, def, f, before: b, text, file, shared, soft, seed: seed_of(name, seed), pool: pool(prog, def), slow: false, total: 0 };
        t.all(&combos)
    }

    fn all(&mut self, combos: &[Vec<Ty>]) -> Verdict {
        let only = combos.len() == 1;
        let mut viable: Vec<(usize, Search)> = Vec::new();
        for (k, c) in combos.iter().enumerate() {
            let s = self.explore(c, only);
            if s.missing {
                return Verdict::Skipped(MISSING.into());
            }
            if s.accepted > 0 && (only || !s.wrong) {
                viable.push((k, s));
            }
        }
        if viable.is_empty() && !only {
            // no combination is always of the right kind: the one that runs most often, its type errors put aside
            let best = combos
                .iter()
                .enumerate()
                .map(|(k, c)| (k, self.explore(c, true)))
                .filter(|(_, s)| s.accepted > 0)
                .max_by_key(|(k, s)| (s.accepted, usize::MAX - k));
            viable.extend(best);
        }
        if viable.is_empty() {
            return Verdict::Skipped(if self.def.requires.is_empty() {
                "تعذّر تحديد نوع مدخلاتها".into()
            } else {
                "لم يُعثر على مدخلات تحقق شروطها".into()
            });
        }
        let broken = viable.iter().filter(|(_, s)| s.found.is_some()).count();
        let Some((_, s)) = viable.iter().find(|(_, s)| s.found.is_some()) else {
            return Verdict::Ok { note: None };
        };
        let (args, message) = s.found.clone().expect("just found");
        let found = self.found(&args, message);
        // a function that fits two kinds of values and breaks with one only is most likely meant for the other
        if broken < viable.len() {
            return Verdict::Ok { note: Some(format!("تنكسر مع مدخلات كهذه: {}", found.line)) };
        }
        Verdict::Broken(found)
    }

    // ------------------------------------------------------------------------------------------------ one call

    fn args(&self, vs: &[V]) -> Vec<CallArg> {
        self.def
            .params
            .iter()
            .zip(vs)
            .map(|(p, v)| CallArg { name: p.prep.clone(), value: v.to_value(), span: self.def.span })
            .collect()
    }

    fn call(&mut self, vs: &[V]) -> Did {
        self.total += 1;
        if let Ok(mut p) = self.shared.lock() {
            p.now = Some(self.line(vs));
        }
        let start = Instant::now();
        let did = self.call_now(vs);
        self.slow = start.elapsed() > SLOW_CALL && {
            // the machine may only have been busy for a moment: slow is slow twice
            let again = Instant::now();
            self.call_now(vs);
            again.elapsed() > SLOW_CALL
        };
        did
    }

    fn call_now(&mut self, vs: &[V]) -> Did {
        let span = self.def.span;
        let args = self.args(vs);
        let b = self.before.clone();
        if let Err(e) = self.it.call_value(&b, args, span, span) {
            self.reset();
            let Ctl::Err(d) = e else { return Did::Missing };
            let clause = |s: Span| self.def.requires.iter().position(|r| r.span.start <= s.start && s.end <= r.span.end);
            let at = if d.code == "X021" { d.labels.first().and_then(|l| clause(l.0)) } else { clause(d.span) };
            return match kind(&d) {
                Kind::WrongType => Did::WrongType,
                Kind::Missing => Did::Missing,
                _ => Did::Reject(at.unwrap_or(0)),
            };
        }
        let args = self.args(vs);
        let f = self.f.clone();
        match self.it.call_value(&f, args, span, span) {
            Ok(_) | Err(Ctl::Ret(_)) => Did::Pass,
            Err(Ctl::Err(d)) => {
                self.reset();
                match kind(&d) {
                    Kind::WrongType => Did::WrongType,
                    Kind::Missing => Did::Missing,
                    Kind::Limit => Did::TooBig,
                    Kind::Depth if size(vs) > SMALL_FOR_DEPTH => Did::TooBig,
                    _ => Did::Break(d.message.clone()),
                }
            }
        }
    }

    /// After an error: only the main frame, with nothing open in it.
    fn reset(&mut self) {
        self.it.frames.truncate(1);
    }

    fn fails(&mut self, vs: &[V]) -> Option<String> {
        match self.call(vs) {
            Did::Break(m) => Some(m),
            _ => None,
        }
    }

    fn late(&self) -> bool {
        Instant::now() > self.soft
    }

    // ------------------------------------------------------------------------------------------------ the search

    fn explore(&mut self, tys: &[Ty], forgiving: bool) -> Search {
        let mut s = Search { accepted: 0, wrong: false, missing: false, found: None };
        let mut letters: Vec<char> = self.pool.letters.iter().copied().filter(|c| c.is_alphanumeric()).take(2).collect();
        for c in ['ا', 'ب', 'ت'] {
            if letters.len() < 3 && !letters.contains(&c) {
                letters.push(c);
            }
        }
        // everything small, in order of size: what it finds is already the smallest
        let mut next = 0;
        let mut tries = 0;
        let mut complete = true;
        while s.found.is_none() && tries < SMALL_TRIES && next < 400 && !self.late() {
            let cap = SMALL_TRIES;
            let level = gen::tuples(tys, next, &letters, cap);
            complete &= level.len() < cap;
            for vs in level {
                tries += 1;
                self.note(&mut s, vs);
                if s.missing || s.found.is_some() || (s.wrong && !forgiving) || self.slow || self.late() {
                    break;
                }
            }
            if self.slow {
                break;
            }
            if s.missing || (s.wrong && !forgiving) {
                return s;
            }
            next += 1;
            if tys.is_empty() {
                break;
            }
        }
        let was_small = s.found.is_some() && complete;
        if s.found.is_none() && !tys.is_empty() {
            self.random(tys, &mut s, forgiving);
        } else if s.found.is_some() && !forgiving && !tys.is_empty() {
            // a few more inputs, only to see whether these are the right kinds of values
            let mut rng = Rng(self.seed);
            let pool = std::mem::take(&mut self.pool);
            for _ in 0..60 {
                let vs = Maker { rng: &mut rng, pool: &pool, cap: 8, len: 4 }.args(tys);
                let did = self.call(&vs);
                s.wrong |= matches!(did, Did::WrongType);
                if self.slow || self.late() {
                    break;
                }
            }
            self.pool = pool;
        }
        if s.missing || (s.wrong && !forgiving) {
            return s;
        }
        if let Some((vs, m)) = s.found.take() {
            let f = Found { line: self.line(&vs), message: m.clone() };
            if let Ok(mut p) = self.shared.lock() {
                p.found.get_or_insert(f);
            }
            s.found = Some(if was_small { (vs, m) } else { self.shrink(tys, vs, m, next, &letters) });
        }
        s
    }

    /// Runs one input and remembers what it says.
    fn note(&mut self, s: &mut Search, vs: Vec<V>) -> usize {
        match self.call(&vs) {
            Did::Pass => s.accepted += 1,
            Did::Break(m) => {
                s.accepted += 1;
                s.found.get_or_insert((vs, m));
            }
            Did::WrongType => s.wrong = true,
            Did::Missing => s.missing = true,
            Did::TooBig => {}
            Did::Reject(k) => return k,
        }
        self.def.requires.len()
    }

    fn random(&mut self, tys: &[Ty], s: &mut Search, forgiving: bool) {
        let mut rng = Rng(self.seed);
        let pool = std::mem::take(&mut self.pool);
        // the inputs that satisfied the most preconditions: their neighbours are tried too
        let mut best: Vec<(usize, Vec<V>)> = Vec::new();
        'all: for (cap, len) in STAGES {
            let mut kept = 0;
            let mut tries = 0;
            let want = if cap >= 300 { PER_STAGE * 3 } else { PER_STAGE };
            while kept < want && tries < want * 5 {
                tries += 1;
                let mut m = Maker { rng: &mut rng, pool: &pool, cap, len };
                let vs = if !best.is_empty() && m.rng.chance(45) {
                    let of = m.rng.pick(&best).1.clone();
                    m.near(tys, &of)
                } else {
                    m.args(tys)
                };
                // a neighbour or a sum may have passed the stage
                if vs.iter().any(|v| v.biggest() > cap as u64) {
                    continue;
                }
                let got = self.note(s, vs.clone());
                if s.missing || s.found.is_some() || (s.wrong && !forgiving) || self.late() {
                    break 'all;
                }
                if self.slow {
                    break 'all;
                }
                kept += (got == self.def.requires.len()) as usize;
                let top = best.iter().map(|b| b.0).max().unwrap_or(0);
                if got >= top {
                    if got > top {
                        best.clear();
                    }
                    if best.len() < 40 {
                        best.push((got, vs));
                    } else {
                        let k = rng.below(40);
                        best[k] = (got, vs);
                    }
                }
            }
        }
        self.pool = pool;
    }

    /// Smaller and smaller while it still breaks; then every small input the enumeration did not reach.
    fn shrink(&mut self, tys: &[Ty], mut vs: Vec<V>, mut message: String, mut next: usize, letters: &[char]) -> (Vec<V>, String) {
        let stop = self.total + SHRINK_TRIES;
        'again: loop {
            for smaller in gen::smaller_args(&vs) {
                if self.total > stop || self.late() {
                    break 'again;
                }
                if let Some(m) = self.fails(&smaller) {
                    (vs, message) = (smaller, m);
                    // للمراقب فقط: بلا تحليل ولا تشغيل؛ التحقق مرة واحدة على النتيجة النهائية
                    let f = Found { line: self.line(&vs), message: message.clone() };
                    if let Ok(mut p) = self.shared.lock() {
                        p.found = Some(f);
                    }
                    continue 'again;
                }
            }
            break;
        }
        let stop = self.total + SHRINK_TRIES;
        while (next as u128) < size(&vs) {
            let level = gen::tuples(tys, next, letters, SHRINK_TRIES);
            for small in level {
                if self.total > stop || self.late() {
                    return (vs, message);
                }
                if let Some(m) = self.fails(&small) {
                    return (small, m);
                }
            }
            next += 1;
        }
        (vs, message)
    }

    // ------------------------------------------------------------------------------------------------ the line

    fn line(&self, vs: &[V]) -> String {
        let id = &self.def.name;
        let written = self.text.get(id.span.start as usize..id.span.end as usize).unwrap_or(&id.name);
        // a word that starts with the article is never the head of a call
        let head = written.strip_prefix("ال").filter(|r| !r.is_empty()).unwrap_or(written);
        let mut out = format!("{} {head}", w!(fn.say));
        for (p, v) in self.def.params.iter().zip(vs) {
            if let Some(prep) = &p.prep {
                out.push(' ');
                out.push_str(prep);
            }
            out.push(' ');
            out.push_str(&v.source());
        }
        out
    }

    /// The line for these arguments, run as it is written to be sure that it breaks.
    fn found(&mut self, vs: &[V], message: String) -> Found {
        let line = self.line(vs);
        let whole = format!("{}\n{line}\n", self.text.trim_end());
        let sure = crate::parser::parse(&whole, self.file).is_ok_and(|p| {
            let p: &'static Program = Box::leak(Box::new(p));
            let Some(StmtKind::Expr(Expr { kind: ExprKind::Call { args, .. }, .. })) = p.stmts.last().map(|s| &s.kind) else { return false };
            let r = args.first().map(|a| self.it.eval(&a.value));
            self.reset();
            matches!(r, Some(Err(Ctl::Err(d))) if d.message == message)
        });
        Found { line: if sure { line } else { format!("{line}   # لم يُتحقّق من هذا السطر") }, message }
    }
}

enum Kind {
    WrongType,
    Missing,
    Limit,
    Depth,
    Break,
}

/// What a run-time error says about the function that raised it.
fn kind(d: &Diagnostic) -> Kind {
    match d.code {
        "X003" | "X005" | "X006" | "X011" | "X021" | "X022" => Kind::Break,
        // an empty list where one value is needed at least
        "X008" if d.message.contains("قائمة فارغة") => Kind::Break,
        "X008" if d.message.contains("المدى") => Kind::Limit,
        // a root or a logarithm of a number that has none
        "X002" if d.message.starts_with("لا جذر تربيعي") || d.message.starts_with("يتطلب اللوغاريتم") => Kind::Break,
        "X015" => Kind::Depth,
        "X001" | "X017" | "X025" => Kind::Missing,
        "X004" | "X029" => Kind::Limit,
        _ => Kind::WrongType,
    }
}

/// FNV-1a of the name (and of `--بذرة`): every function has its own numbers, the same in every run.
fn seed_of(name: &str, seed: u64) -> u64 {
    name.bytes().chain(seed.to_le_bytes()).fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01B3))
}

/// The constants of the file whose value is computed from nothing but pure things.
fn pure_constants(prog: &Program) -> Vec<(&Ident, &Expr)> {
    let all: Vec<(&Ident, &Expr)> = prog
        .stmts
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::Bind { mutable: false, name, value, .. } => Some((name, value)),
            _ => None,
        })
        .collect();
    if all.is_empty() {
        return all;
    }
    // the same analysis, on a function that returns the value
    let mut probe = prog.clone();
    for (k, (id, e)) in all.iter().enumerate() {
        let mut name = (*id).clone();
        name.name = format!("%ثابت{k}");
        let ret = Stmt { kind: StmtKind::Return(Some((*e).clone())), span: e.span };
        let def = FnDef { public: false, mutating: false, name, params: vec![], ret: None, body: vec![ret], requires: vec![], ensures: vec![], span: e.span };
        probe.stmts.push(Stmt { kind: StmtKind::Fn(def), span: e.span });
    }
    let verdicts = purity::analyze(&probe);
    all.into_iter().enumerate().filter(|(k, _)| verdicts.iter().any(|v| v.pure && v.name == format!("%ثابت{k}"))).map(|(_, c)| c).collect()
}

/// Does the function call, by itself or through others, a name that a line of the program that is not loaded gives a value to
/// (`ليكن مطلق = ...` and then `مطلق س`)? It would run something else here.
fn calls_unloaded(prog: &Program, defs: &[&FnDef], def: &FnDef, consts: &[(&Ident, &Expr)]) -> bool {
    let mut unloaded: Vec<&str> = Vec::new();
    for s in &prog.stmts {
        match &s.kind {
            StmtKind::Bind { name, .. } if !consts.iter().any(|(c, _)| c.span == name.span) => unloaded.push(&name.name),
            StmtKind::Assign { target: Expr { kind: ExprKind::Name(id), .. }, .. } => unloaded.push(&id.name),
            _ => {}
        }
    }
    if unloaded.is_empty() {
        return false;
    }
    let same = |a: &str, b: &str| a == b || al_alternatives(a).iter().any(|x| x == b);
    let mut p = Pool::default();
    walk_fn(def, &mut p);
    let mut k = 0;
    while k < p.heads.len() {
        let h = p.heads[k].clone();
        if unloaded.iter().any(|u| same(&h, u)) {
            return true;
        }
        defs.iter().filter(|d| same(&h, &d.name.name)).for_each(|d| walk_fn(d, &mut p));
        k += 1;
    }
    false
}

/// The numbers and texts written in the function under test, then in the rest of the definitions.
fn pool(prog: &Program, def: &FnDef) -> Pool {
    let mut p = Pool::default();
    walk_fn(def, &mut p);
    for s in &prog.stmts {
        match &s.kind {
            StmtKind::Fn(d) => walk_fn(d, &mut p),
            StmtKind::Bind { mutable: false, value, .. } => walk(value, &mut p),
            _ => {}
        }
    }
    p.ints.truncate(40);
    p.texts.truncate(20);
    for t in &p.texts {
        for c in t.chars().filter(|c| !c.is_control()) {
            if !p.letters.contains(&c) && p.letters.len() < 30 {
                p.letters.push(c);
            }
        }
    }
    p
}

fn walk_fn(d: &FnDef, p: &mut Pool) {
    d.requires.iter().chain(&d.ensures).for_each(|e| walk(e, p));
    walk_block(&d.body, p);
}

fn walk_block(b: &[Stmt], p: &mut Pool) {
    for s in b {
        match &s.kind {
            StmtKind::Bind { value, .. } => walk(value, p),
            StmtKind::Assign { target, value, .. } => {
                walk(target, p);
                walk(value, p);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => walk(e, p),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    walk(c, p);
                    walk_block(b, p);
                }
                if let Some(b) = else_block {
                    walk_block(b, p);
                }
            }
            StmtKind::While { cond, body, .. } => {
                walk(cond, p);
                walk_block(body, p);
            }
            StmtKind::For { iter, body, .. } => {
                walk(iter, p);
                walk_block(body, p);
            }
            StmtKind::Fn(d) => walk_fn(d, p),
            StmtKind::Match { scrutinee, arms } => {
                walk(scrutinee, p);
                for a in arms {
                    pattern(&a.pattern, p);
                    walk_block(&a.body, p);
                }
            }
            _ => {}
        }
    }
}

fn pattern(pat: &Pattern, p: &mut Pool) {
    match pat {
        Pattern::Int(n, _) => add_int(*n, p),
        Pattern::Str(t, _) => add_text(t, p),
        Pattern::Ctor { args, .. } | Pattern::List(args, _) => args.iter().for_each(|a| pattern(a, p)),
        _ => {}
    }
}

fn add_int(n: i64, p: &mut Pool) {
    if !p.ints.contains(&n) {
        p.ints.push(n);
    }
}

fn add_text(t: &str, p: &mut Pool) {
    if !t.is_empty() && !p.texts.iter().any(|x| x == t) {
        p.texts.push(t.to_string());
    }
}

fn walk(e: &Expr, p: &mut Pool) {
    match &e.kind {
        ExprKind::Int(n) => add_int(*n, p),
        ExprKind::Float(f) => {
            add_int(*f as i64, p);
            add_int(f.ceil() as i64, p);
        }
        ExprKind::Str(parts) => {
            for x in parts {
                match x {
                    StrPart::Text(t) => add_text(t, p),
                    StrPart::Expr(x) => walk(x, p),
                }
            }
        }
        ExprKind::List(items) => items.iter().for_each(|x| walk(x, p)),
        ExprKind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
            walk(k, p);
            walk(v, p);
        }),
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => walk(expr, p),
        ExprKind::Binary { left, right, .. } => {
            walk(left, p);
            walk(right, p);
        }
        ExprKind::Call { callee, args } => {
            match &callee.kind {
                ExprKind::Name(id) if !p.heads.contains(&id.name) => p.heads.push(id.name.clone()),
                _ => {}
            }
            walk(callee, p);
            args.iter().for_each(|a| walk(&a.value, p));
        }
        ExprKind::Field { object, .. } => walk(object, p),
        ExprKind::Index { object, index } => {
            walk(object, p);
            walk(index, p);
        }
        ExprKind::Lambda { body, .. } => walk(body, p),
        ExprKind::Cond { cond, then, other } => {
            walk(cond, p);
            walk(then, p);
            walk(other, p);
        }
        _ => {}
    }
}
