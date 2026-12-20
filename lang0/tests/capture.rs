//! Capture and shadowing, against an INDEPENDENT oracle (`قرارات/التقاط-الأسماء.md`): random programs with `ليكن` that shadows in functions,
//! and that assigns where an enclosing block of the same function declared the name (`قرارات/13-ليكن-داخل-كتلة-يسند.md`), whose expected
//! output is computed by the small evaluator below. Comparing the engines with each other is not
//! enough: the VM falls back to the interpreter for what it does not compile, so both had the same wrong result.
//!
//! Engines: interpreter, VM, wasm (node + `web/lang0.wasm`), the Python output.
//! `NAHJ_FUZZ_SEED` (default 20261201) and `NAHJ_FUZZ_N` (default 800) change the run; the seed is printed.

use std::collections::HashMap;
use std::process::Command;
use std::rc::Rc;

use lang0::span::SourceMap;
use lang0::Io;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick(&mut self, v: &[String]) -> String {
        v[self.below(v.len())].clone()
    }
}

// ------------------------------------------------------------------------------------------------ programs

enum E {
    Int(i128),
    Name(String),
    Bin(char, Box<E>, Box<E>),
    Call(String, Box<E>),
}
enum S {
    Let(String, E),
    Assign(String, E),
    Say(E),
    /// `ليكن f = p يعطي body`
    Lam(String, String, Rc<E>),
    /// `ليكن f = p يعطي (q يعطي body)`
    Lam2(String, String, String, Rc<E>),
    /// `ليكن g = f arg` where the call gives a function
    LetCall(String, String, E),
    /// a nested `عرّف f p` with one `أرجع`
    Def(String, String, Rc<E>),
    If(E, Vec<S>, Vec<S>),
    Repeat(usize, Vec<S>),
    For(String, i128, i128, Vec<S>),
}
/// a top-level function: its block, then `أرجع q يعطي body`
struct Maker {
    name: String,
    param: String,
    body: Vec<S>,
    q: String,
    ret: Rc<E>,
}

const INTS: [&str; 4] = ["س", "ص", "ع", "عدد"];

// ------------------------------------------------------------------------------------------------ generator

#[derive(Clone, Copy, PartialEq)]
enum K {
    Int,
    Fn,
    /// a function that gives a function
    Fn2,
}
struct Gen {
    r: Rng,
    /// visible names, innermost last: (name, kind, may be assigned)
    scopes: Vec<Vec<(String, K, bool)>>,
    /// scopes below this index belong to the caller: not assignable
    base: usize,
    n: usize,
}
impl Gen {
    fn find(&self, name: &str) -> Option<(K, bool, usize)> {
        self.scopes.iter().enumerate().rev().find_map(|(i, s)| s.iter().rev().find(|x| x.0 == name).map(|x| (x.1, x.2, i)))
    }
    fn visible(&self, k: K) -> Vec<String> {
        let mut v: Vec<String> = self.scopes.iter().flatten().map(|x| x.0.clone()).filter(|n| self.find(n).map(|f| f.0) == Some(k)).collect();
        v.sort();
        v.dedup();
        v
    }
    fn fresh(&mut self, p: &str) -> String {
        self.n += 1;
        format!("{p}{}", self.n)
    }
    fn expr(&mut self, d: usize, calls: &mut bool) -> E {
        match self.r.below(if d == 0 { 3 } else { 7 }) {
            0 => E::Int(self.r.below(10) as i128),
            1 | 2 => E::Name(self.int_name()),
            6 if *calls => {
                let f = self.visible(K::Fn);
                if f.is_empty() {
                    return E::Name(self.int_name());
                }
                *calls = false;
                let f = self.r.pick(&f);
                E::Call(f, Box::new(self.expr(0, &mut false)))
            }
            _ => {
                let op = ['+', '-', '×'][self.r.below(3)];
                E::Bin(op, Box::new(self.expr(d - 1, calls)), Box::new(self.expr(d - 1, calls)))
            }
        }
    }
    fn int_name(&mut self) -> String {
        let v = self.visible(K::Int);
        let n = self.r.pick(&v);
        // the same variable by its other spelling, when nothing else has that spelling
        if n == "عدد" && self.r.below(3) == 0 {
            return "العدد".into();
        }
        n
    }
    fn e(&mut self) -> E {
        self.expr(2, &mut true)
    }
    fn any_int(&mut self) -> String {
        INTS[self.r.below(INTS.len())].to_string()
    }
    /// the name of a new local function. Always a fresh one: `ليكن f = ...` of a function an enclosing block declared is an
    /// assignment now, and a function value in a variable is read live by the lambdas that mention it (not by value, as an
    /// integer is), so the oracle below, which captures by value, would not hold
    fn fn_name(&mut self) -> String {
        self.fresh("ف")
    }
    fn add(&mut self, n: &str, k: K, assignable: bool) {
        self.scopes.last_mut().unwrap().push((n.to_string(), k, assignable));
    }
    fn under(&mut self, ps: &[&str]) -> Rc<E> {
        self.scopes.push(ps.iter().map(|p| (p.to_string(), K::Int, false)).collect());
        let b = self.e();
        self.scopes.pop();
        Rc::new(b)
    }
    fn block(&mut self, d: usize) -> Vec<S> {
        self.scopes.push(vec![]);
        let v = (0..2 + self.r.below(4)).map(|_| self.stmt(d)).collect();
        self.scopes.pop();
        v
    }
    fn stmt(&mut self, d: usize) -> S {
        let inner = self.scopes.len() > 1;
        match self.r.below(if d == 0 { 10 } else { 15 }) {
            0 | 1 if inner => {
                let (mut n, e) = (self.any_int(), self.e());
                // a name an enclosing block of this function declared is assigned, so it must stay of the same sort
                if let Some((k, _, i)) = self.find(&n) {
                    if i >= self.base && i + 1 < self.scopes.len() && k != K::Int {
                        n = self.fresh("م");
                    }
                }
                self.add(&n, K::Int, true);
                S::Let(n, e)
            }
            0..=2 => {
                let v: Vec<String> = self.visible(K::Int).into_iter().filter(|n| matches!(self.find(n), Some((_, true, i)) if i >= self.base)).collect();
                if v.is_empty() {
                    return S::Say(self.e());
                }
                let n = self.r.pick(&v);
                S::Assign(n, self.e())
            }
            3 | 4 => {
                let p = self.any_int();
                let b = self.under(&[&p]);
                let f = self.fn_name();
                self.add(&f, K::Fn, false);
                S::Lam(f, p, b)
            }
            5 => {
                let (p, q) = (self.any_int(), self.any_int());
                let b = self.under(&[&p, &q]);
                let f = self.fresh("ز");
                self.add(&f, K::Fn2, false);
                S::Lam2(f, p, q, b)
            }
            6 => {
                let v = self.visible(K::Fn2);
                if v.is_empty() {
                    return S::Say(self.e());
                }
                let f = self.r.pick(&v);
                let e = self.expr(1, &mut false);
                let g = self.fn_name();
                self.add(&g, K::Fn, false);
                S::LetCall(g, f, e)
            }
            7 if inner => {
                let p = self.any_int();
                let b = self.under(&[&p]);
                let f = self.fresh("د");
                self.add(&f, K::Fn, false);
                S::Def(f, p, b)
            }
            7..=9 => {
                let f = self.visible(K::Fn);
                if f.is_empty() {
                    return S::Say(self.e());
                }
                let f = self.r.pick(&f);
                S::Say(E::Call(f, Box::new(self.expr(1, &mut false))))
            }
            10 | 11 => {
                let c = self.e();
                let a = self.block(d - 1);
                let b = if self.r.below(2) == 0 { self.block(d - 1) } else { vec![] };
                S::If(c, a, b)
            }
            12 => S::Repeat(1 + self.r.below(2), self.block(d - 1)),
            _ => {
                let v = self.any_int();
                let a = self.r.below(5) as i128;
                self.scopes.push(vec![(v.clone(), K::Int, false)]);
                let b = self.block(d - 1);
                self.scopes.pop();
                S::For(v, a, a + self.r.below(2) as i128, b)
            }
        }
    }
    fn program(&mut self) -> (Vec<Maker>, Vec<S>) {
        self.scopes = vec![INTS.iter().map(|n| (n.to_string(), K::Int, true)).collect()];
        let mut makers = vec![];
        for _ in 0..2 {
            let (name, param, q) = (self.fresh("بناء"), self.any_int(), self.any_int());
            self.scopes.push(vec![(param.clone(), K::Int, true)]);
            self.base = 1;
            // the function's own scope (no extra block: `أرجع` sees it)
            let body: Vec<S> = (0..1 + self.r.below(4)).map(|_| self.stmt(1)).collect();
            let ret = self.under(&[&q]);
            self.scopes.pop();
            makers.push(Maker { name, param, body, q, ret });
        }
        self.base = 0;
        for m in &makers {
            self.scopes[0].push((m.name.clone(), K::Fn2, false));
        }
        let mut main = vec![];
        for _ in 0..5 + self.r.below(6) {
            let s = self.stmt(2);
            main.push(s);
        }
        (makers, main)
    }
}

// ------------------------------------------------------------------------------------------------ text

fn et(e: &E) -> String {
    match e {
        E::Int(n) => n.to_string(),
        E::Name(n) => n.clone(),
        E::Bin(o, a, b) => format!("({} {o} {})", et(a), et(b)),
        E::Call(f, a) => format!("({f} ({}))", et(a)),
    }
}
fn small(e: &E) -> String {
    format!("({}) % 997", et(e))
}
fn lines(ss: &[S], ind: usize, out: &mut Vec<String>) {
    let p = "    ".repeat(ind);
    for s in ss {
        match s {
            S::Let(n, e) => out.push(format!("{p}ليكن {n} = {}", small(e))),
            S::Assign(n, e) => out.push(format!("{p}{n} = {}", small(e))),
            S::Say(e) => out.push(format!("{p}اطبع {}", small(e))),
            S::Lam(f, x, b) => out.push(format!("{p}ليكن {f} = {x} يعطي {}", small(b))),
            S::Lam2(f, x, y, b) => out.push(format!("{p}ليكن {f} = {x} يعطي ({y} يعطي {})", small(b))),
            S::LetCall(g, f, e) => out.push(format!("{p}ليكن {g} = {f} ({})", et(e))),
            S::Def(f, x, b) => {
                out.push(format!("{p}عرّف {f} {x}"));
                out.push(format!("{p}    أرجع {}", small(b)));
            }
            S::If(c, a, b) => {
                out.push(format!("{p}إذا ({}) % 2 يساوي 0", et(c)));
                lines(a, ind + 1, out);
                if !b.is_empty() {
                    out.push(format!("{p}وإلا"));
                    lines(b, ind + 1, out);
                }
            }
            S::Repeat(n, b) => {
                out.push(format!("{p}كرر {n} مرات"));
                lines(b, ind + 1, out);
            }
            S::For(v, a, z, b) => {
                out.push(format!("{p}لكل {v} من {a} إلى {z}"));
                lines(b, ind + 1, out);
            }
        }
    }
}
fn text(makers: &[Maker], main: &[S]) -> String {
    let mut out: Vec<String> = INTS.iter().enumerate().map(|(i, n)| format!("ليكن {n} = {}", i + 2)).collect();
    for m in makers {
        out.push(format!("عرّف {} {}", m.name, m.param));
        lines(&m.body, 1, &mut out);
        out.push(format!("    أرجع {} يعطي {}", m.q, small(&m.ret)));
    }
    lines(main, 0, &mut out);
    out.push(INTS.map(|n| format!("اطبع {n}")).join("\n"));
    out.join("\n") + "\n"
}

// ------------------------------------------------------------------------------------------------ oracle

#[derive(Clone)]
enum V {
    Int(i128),
    /// parameter, body, what it captured by value; `live`: a named function, which reads the globals when it is called
    Fun(Rc<(String, Body, HashMap<String, V>, bool)>),
    Maker(usize),
}
enum Body {
    Value(Rc<E>),
    Gives(String, Rc<E>),
}
struct Or<'a> {
    makers: &'a [Maker],
    globals: HashMap<String, V>,
    out: String,
    /// running the main program (whose top level is `globals`) and not a function
    in_main: bool,
}
/// the local scopes of the running function (the main program has none of its own at its top level)
type Scopes = Vec<HashMap<String, V>>;

impl Or<'_> {
    fn get(&self, sc: &Scopes, n: &str) -> V {
        let n = if n == "العدد" { "عدد" } else { n };
        sc.iter().rev().find_map(|s| s.get(n)).or_else(|| self.globals.get(n)).unwrap_or_else(|| panic!("oracle: no name {n}")).clone()
    }
    fn snap(&self, sc: &Scopes, with_globals: bool) -> HashMap<String, V> {
        let mut m = if with_globals { self.globals.clone() } else { HashMap::new() };
        for s in sc {
            m.extend(s.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        m
    }
    fn int(&mut self, sc: &Scopes, e: &E) -> i128 {
        match e {
            E::Int(n) => *n,
            E::Name(n) => match self.get(sc, n) {
                V::Int(i) => i,
                _ => panic!("oracle: not a number"),
            },
            E::Bin(o, a, b) => {
                let (a, b) = (self.int(sc, a), self.int(sc, b));
                match o {
                    '+' => a + b,
                    '-' => a - b,
                    _ => a * b,
                }
            }
            E::Call(f, a) => {
                let a = self.int(sc, a);
                let f = self.get(sc, f);
                match self.call(f, a) {
                    V::Int(i) => i,
                    _ => panic!("oracle: not a number"),
                }
            }
        }
    }
    fn small(&mut self, sc: &Scopes, e: &E) -> i128 {
        self.int(sc, e).rem_euclid(997)
    }
    fn call(&mut self, f: V, a: i128) -> V {
        match f {
            V::Fun(c) => {
                let sc = vec![c.2.clone(), HashMap::from([(c.0.clone(), V::Int(a))])];
                match &c.1 {
                    Body::Value(b) => V::Int(self.small(&sc, b)),
                    Body::Gives(q, b) => V::Fun(Rc::new((q.clone(), Body::Value(b.clone()), self.snap(&sc, true), false))),
                }
            }
            V::Maker(i) => {
                let ms = self.makers;
                let m = &ms[i];
                let mut sc = vec![HashMap::from([(m.param.clone(), V::Int(a))])];
                let main = std::mem::replace(&mut self.in_main, false);
                self.run(&mut sc, &m.body);
                self.in_main = main;
                V::Fun(Rc::new((m.q.clone(), Body::Value(m.ret.clone()), self.snap(&sc, true), false)))
            }
            V::Int(_) => panic!("oracle: not a function"),
        }
    }
    /// `ليكن n = v`: assigns when an enclosing block of the same function (the main program's top level included) has `n`;
    /// declares in the block otherwise (the same block declaring it again keeps the old reading)
    fn bind(&mut self, sc: &mut Scopes, n: &str, v: V) {
        if let Some((last, outer)) = sc.split_last_mut() {
            if !last.contains_key(n) {
                if let Some(x) = outer.iter_mut().rev().find_map(|m| m.get_mut(n)) {
                    *x = v;
                    return;
                }
                if self.in_main {
                    if let Some(x) = self.globals.get_mut(n) {
                        *x = v;
                        return;
                    }
                }
            }
        }
        self.set_new(sc, n, v);
    }
    fn set_new(&mut self, sc: &mut Scopes, n: &str, v: V) {
        match sc.last_mut() {
            Some(s) => s.insert(n.to_string(), v),
            None => self.globals.insert(n.to_string(), v),
        };
    }
    fn block(&mut self, sc: &mut Scopes, b: &[S]) {
        sc.push(HashMap::new());
        self.run(sc, b);
        sc.pop();
    }
    fn run(&mut self, sc: &mut Scopes, ss: &[S]) {
        for s in ss {
            match s {
                S::Let(n, e) => {
                    let v = self.small(sc, e);
                    self.bind(sc, n, V::Int(v));
                }
                S::Assign(n, e) => {
                    let v = V::Int(self.small(sc, e));
                    match sc.iter_mut().rev().find_map(|m| m.get_mut(n)) {
                        Some(x) => *x = v,
                        None => *self.globals.get_mut(n).expect("oracle: assign") = v,
                    }
                }
                S::Say(e) => {
                    let v = self.small(sc, e);
                    self.out.push_str(&format!("{v}\n"));
                }
                S::Lam(f, p, b) => {
                    let v = V::Fun(Rc::new((p.clone(), Body::Value(b.clone()), self.snap(sc, true), false)));
                    self.bind(sc, f, v);
                }
                S::Lam2(f, p, q, b) => {
                    let v = V::Fun(Rc::new((p.clone(), Body::Gives(q.clone(), b.clone()), self.snap(sc, true), false)));
                    self.bind(sc, f, v);
                }
                S::LetCall(g, f, e) => {
                    let (a, f) = (self.int(sc, e), self.get(sc, f));
                    let v = self.call(f, a);
                    self.bind(sc, g, v);
                }
                S::Def(f, p, b) => {
                    let v = V::Fun(Rc::new((p.clone(), Body::Value(b.clone()), self.snap(sc, false), true)));
                    self.set_new(sc, f, v);
                }
                S::If(c, a, b) => {
                    if self.int(sc, c).rem_euclid(2) == 0 {
                        self.block(sc, a);
                    } else {
                        self.block(sc, b);
                    }
                }
                S::Repeat(n, b) => (0..*n).for_each(|_| self.block(sc, b)),
                S::For(v, a, z, b) => {
                    for i in *a..=*z {
                        sc.push(HashMap::from([(v.clone(), V::Int(i))]));
                        self.block(sc, b);
                        sc.pop();
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ engines

fn run(src: &str, vm: bool) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r.map_or_else(|d| d.iter().map(|x| x.code).collect(), |_| vec![]))
}
fn json(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

#[test]
fn random_programs_match_the_oracle_on_every_engine() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (seed, n) = (env("NAHJ_FUZZ_SEED", 20261201), env("NAHJ_FUZZ_N", 800) as usize);
    eprintln!("capture: seed {seed}, {n} programs");
    let mut g = Gen { r: Rng(seed ^ 0x9E37_79B9_7F4A_7C15), scopes: vec![], base: 0, n: 0 };
    let (mut failed, mut shown): (HashMap<&str, usize>, Vec<String>) = (HashMap::new(), vec![]);
    let mut fail = |engine: &'static str, i: usize, got: &str, want: &str, src: &str| {
        *failed.entry(engine).or_default() += 1;
        if shown.len() < 6 {
            shown.push(format!("#{i} {engine}\n{src}--- got\n{got}\n--- want\n{want}"));
        }
    };
    let (mut srcs, mut wants, mut py, mut refused) = (vec![], vec![], vec![], HashMap::<String, usize>::new());
    for i in 0..n {
        g.n = 0;
        let (makers, main) = g.program();
        let src = text(&makers, &main);
        let mut o = Or { makers: &makers, globals: HashMap::new(), out: String::new(), in_main: true };
        for (k, v) in INTS.iter().enumerate() {
            o.globals.insert(v.to_string(), V::Int(k as i128 + 2));
        }
        for (k, m) in makers.iter().enumerate() {
            o.globals.insert(m.name.clone(), V::Maker(k));
        }
        o.run(&mut vec![], &main);
        for v in INTS {
            let V::Int(x) = o.globals[v] else { panic!() };
            o.out.push_str(&format!("{x}\n"));
        }
        let want = o.out;
        for (engine, vm) in [("interp", false), ("vm", true)] {
            let (got, codes) = run(&src, vm);
            if got != want || !codes.is_empty() {
                fail(engine, i, &format!("{got}{codes:?}"), &want, &src);
            }
        }
        #[cfg(feature = "codegen-python")]
        match lang0::codegen::python::transpile_source(&src, lang0::span::FileId(0), lang0::codegen::python::Options::default()) {
            Ok(code) => py.push((i, code)),
            Err(d) => *refused.entry(d[0].code.to_string()).or_default() += 1,
        }
        srcs.push(src);
        wants.push(want);
    }
    let dir = std::env::temp_dir().join(format!("nahj_capture_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = |v: Vec<String>| format!("[{}]", v.join(","));

    // Python: one process runs every program
    let mut py_ran = 0;
    if !py.is_empty() {
        let f = dir.join("py.json");
        std::fs::write(&f, list(py.iter().map(|(_, c): &(usize, String)| json(c)).collect())).unwrap();
        let driver = "import sys,json,io,contextlib\nfor i,c in enumerate(json.load(open(sys.argv[1],encoding='utf8'))):\n    b=io.StringIO()\n    try:\n        with contextlib.redirect_stdout(b): exec(compile(c,'<nahj>','exec'),{'__name__':'__main__'})\n        s=b.getvalue()\n    except BaseException as e: s=b.getvalue()+'PYERR '+repr(e)\n    open(sys.argv[1]+'.%d'%i,'w',encoding='utf8',newline='\\n').write(s)\n";
        let ok = Command::new("python").args(["-I", "-X", "utf8", "-c", driver]).arg(&f).status().map_or(false, |s| s.success());
        assert!(ok, "the Python leg did not run");
        for (k, (i, code)) in py.iter().enumerate() {
            let got = std::fs::read_to_string(dir.join(format!("py.json.{k}"))).unwrap();
            py_ran += 1;
            if got != wants[*i] {
                fail("python", *i, &format!("{got}\n{}", code.split("\n\n\n").last().unwrap_or("")), &wants[*i], &srcs[*i]);
            }
        }
    }

    // wasm: one node process
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let (jobs, res, want) = (dir.join("jobs.json"), dir.join("res.jsonl"), dir.join("want.json"));
    std::fs::write(&jobs, list(srcs.iter().map(|s| format!("{{\"src\":{}}}", json(s))).collect())).unwrap();
    std::fs::write(&want, list(wants.iter().map(|s| json(s)).collect())).unwrap();
    let wasm = std::env::var("LANG0_WASM").map(std::path::PathBuf::from).unwrap_or_else(|_| root.join("../web/lang0.wasm"));
    let ok = Command::new("node").arg(root.join("tests/a1/wasm_runner.mjs")).arg(wasm).arg(root.join("../web/lang0.js")).args([&jobs, &res]).status();
    assert!(ok.map_or(false, |s| s.success()), "the wasm leg did not run");
    let check = "const f=require('fs'),a=process.argv,w=JSON.parse(f.readFileSync(a[2],'utf8')),r=f.readFileSync(a[1],'utf8').trim().split('\\n').map(x=>JSON.parse(x));if(r.length!==w.length)process.exit(9);console.log(r.filter(x=>!x.ok||x.stdout.replace(/\\r\\n/g,'\\n')!==w[x.i]).map(x=>x.i).join(' '))";
    let o = Command::new("node").args(["-e", check]).args([&res, &want]).output().unwrap();
    assert!(o.status.success(), "wasm results: {}", String::from_utf8_lossy(&o.stderr));
    for i in String::from_utf8_lossy(&o.stdout).split_whitespace().map(|x| x.parse::<usize>().unwrap()) {
        fail("wasm", i, "", &wants[i], &srcs[i]);
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("capture: python ran {py_ran}, refused {refused:?}; failures {failed:?}");
    assert!(failed.is_empty(), "seed {seed}: {failed:?}\n{}", shown.join("\n=====\n"));
}
