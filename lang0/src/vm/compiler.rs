//! AST -> bytecode. Anything the compiler cannot give the tree interpreter's exact behaviour for returns `Unsupported`
//! and the caller runs the whole program on the tree interpreter instead (so behaviour never regresses).
//!
//! Compiled natively: numbers/strings/booleans, lists, dictionaries, ليكن/ثابت (typed or not), assignment to names,
//! fields and elements (plain and compound), arithmetic and comparisons, `و`/`أو`, إذا/وإلا, طالما, كرر, لكل,
//! توقف/تابع, functions (top-level, nested, methods, lambdas with captures, in-out `عدّل`, typed, defaults,
//! `يشترط`/`يضمن`), functions as values, `نوع` (structs with methods) and enums at the top level, `حسب` with every
//! pattern, `حاول`, `استخدم` (Nahj modules, compiled with the program, and native libraries), every stdlib builtin.
//!
//! Names are resolved at compile time with the interpreter's rule (exact spelling, then the `ال` alternatives; locals,
//! captures, the file's top level, variants, the standard library). Where that rule depends on what has run so far in a
//! way the compiler cannot see, it falls back. The remaining fallbacks (each with its reason string): a type or enum
//! defined inside a function / block, an enum inside a module, Python libraries, a name whose two spellings are both
//! defined, a nested function used before its definition that captures a later local, and a few rarer shapes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[cfg(moves)]
use super::liveness::{last_uses, Heads, Take};
use super::op::*;
use super::vm::unset;
use crate::ast::*;
use crate::interp::{al_alternatives, collect_names, expr_mentions, field_info, find_entry, is_place_expr, temp_target, Interp};
use crate::span::Span;
use crate::stdlib;
use crate::value::*;

#[derive(Debug)]
pub struct Unsupported(pub String);
type CR<T> = Result<T, Unsupported>;

#[cold]
#[inline(never)]
fn unsupported(why: &'static str) -> Unsupported {
    Unsupported(why.to_string())
}

fn no<T>(why: &'static str) -> CR<T> {
    Err(unsupported(why))
}

/// What is known at compile time about a binding that always holds one user function (a nested function, an imported one).
#[derive(Clone, PartialEq)]
struct FnMeta {
    /// no parameters: reading the name calls it
    zero: bool,
    /// `عدّل` with a plain first parameter: the call writes the first argument back
    inout: bool,
}

#[derive(Clone)]
struct GInfo {
    idx: u32,
    mutable: bool,
    /// chunk index when this global is a top-level function of the file
    func: Option<usize>,
    meta: Option<FnMeta>,
    from_use: bool,
}

#[derive(Clone)]
struct Local {
    name: String,
    slot: u16,
    mutable: bool,
    /// captured from the defining scope: assigning to it is X007 (a name defined outside)
    outer: bool,
    meta: Option<FnMeta>,
    /// a mutable global frozen by a lambda (`LoadFrozen`)
    frozen: bool,
    /// `حرّر` of `استخدم ذاكرة` written inside a function (any other local of that name is an ordinary value)
    free: bool,
}

struct LoopCtx {
    top: u32,
    breaks: Vec<usize>,
    /// the first slot a `تابع` empties: what this round declared
    keep: usize,
}

/// A nested function between the start of its block (hoisting) and its definition statement.
struct Nested<'p> {
    def: &'p FnDef,
    chunk: usize,
    slot: u16,
    hoist_site: u32,
    scope_idx: usize,
    hoist_len: usize,
    used_before: bool,
}

struct Ctx<'p> {
    code: Vec<Op>,
    spans: Vec<Span>,
    scopes: Vec<Vec<Local>>,
    next_slot: usize,
    max_slots: usize,
    loops: Vec<LoopCtx>,
    /// the top level of a file (main program or module body), not a function
    is_main: bool,
    unit: usize,
    local_names: Vec<String>,
    /// `Some` in a function with an epilogue (`يضمن`, a return type, in-out): every return leaves its value on the
    /// stack and jumps there
    ret_jumps: Option<Vec<usize>>,
    try_sites: Vec<u32>,
    /// name of the implicit receiver inside a method
    recv: Option<String>,
    /// out-of-line write-back blocks of `عدّل` methods: (recv site, place site, instruction to continue at)
    deferred: Vec<(usize, u32, u32)>,
    nested: Vec<Nested<'p>>,
    no_frozen: bool,
    /// the explicit library form `f ... من M` of the call whose arguments come next: (site, index of the `من` argument)
    py_pending: Option<(u16, usize)>,
    py_jump: Option<usize>,
    /// reads that move their variable (`liveness::last_uses`)
    #[cfg(moves)]
    takes: HashMap<*const Expr, bool>,
    /// variables of this body that only ever hold numbers or booleans (`scalar.rs`), and which slots hold such a variable now
    numbers: std::collections::HashSet<String>,
    number_slot: Vec<bool>,
}

impl<'p> Ctx<'p> {
    fn set_number(&mut self, slot: u16, yes: bool) {
        let i = slot as usize;
        if i >= self.number_slot.len() {
            self.number_slot.resize(i + 1, false);
        }
        self.number_slot[i] = yes;
    }

    fn is_number(&self, slot: usize) -> bool {
        self.number_slot.get(slot).copied().unwrap_or(false)
    }

    fn new(is_main: bool, unit: usize) -> Ctx<'p> {
        Ctx {
            code: Vec::new(),
            spans: Vec::new(),
            scopes: Vec::new(),
            next_slot: 0,
            max_slots: 0,
            loops: Vec::new(),
            is_main,
            unit,
            local_names: Vec::new(),
            ret_jumps: None,
            try_sites: Vec::new(),
            recv: None,
            deferred: Vec::new(),
            nested: Vec::new(),
            no_frozen: false,
            py_pending: None,
            py_jump: None,
            #[cfg(moves)]
            takes: HashMap::new(),
            numbers: Default::default(),
            number_slot: Vec::new(),
        }
    }
    fn find_local(&self, name: &str) -> Option<&Local> {
        for sc in self.scopes.iter().rev() {
            if let Some(l) = sc.iter().rev().find(|l| l.name == name && !(self.no_frozen && l.frozen)) {
                return Some(l);
            }
        }
        None
    }
    /// top level of a file: declarations become globals
    fn at_root(&self) -> bool {
        self.is_main && self.scopes.is_empty()
    }
}

enum Res {
    Local(Local),
    Global { g: GInfo, name: String, alt: Option<Value> },
    Const(Value),
}

impl Res {
    fn meta(&self) -> Option<FnMeta> {
        match self {
            Res::Local(l) => l.meta.clone(),
            Res::Global { g, .. } => g.meta.clone(),
            Res::Const(_) => None,
        }
    }
}

/// The top level of one file.
#[derive(Default)]
struct UnitC {
    globals: crate::smap::SMap<GInfo>,
    /// types and enums: bound before the first statement runs, so constants
    consts: crate::smap::SMap<Value>,
    /// top-level names in declaration order (the members of a module)
    order: Vec<String>,
}

struct Head {
    name: String,
    params: Vec<ParamMeta>,
    has_recv: bool,
    ncaps: usize,
    typed: bool,
    inout: bool,
    unit: usize,
    def: Option<Rc<FnDef>>,
}

struct BodyOut {
    code: Vec<Op>,
    spans: Vec<Span>,
    nlocals: usize,
    local_names: Vec<String>,
}

enum Body<'p> {
    Def(&'p FnDef),
    Lambda(&'p Expr),
}

struct Todo<'p> {
    chunk: usize,
    unit: usize,
    body: Body<'p>,
    /// (name, may change) of the receiver of a method
    recv: Option<(String, bool)>,
    caps: Vec<Local>,
}

#[derive(Clone)]
enum MSrc {
    Const(Value),
    Global(u32),
    Fn(u32),
}

enum ModV {
    Native(Value),
    Nahj(u32),
    /// only the names of a library are bound, no module value
    None,
}

struct UseInfo {
    name: String,
    /// a library of the Arabic name layer written in Rust: (its registry entry, a built-in Nahj module of that name exists)
    py: Option<(&'static crate::pylib::PyModule, bool)>,
    module: ModV,
    /// sorted by name, the order the tree interpreter binds them in
    members: Vec<(String, MSrc, Option<FnMeta>)>,
}

enum Link<'p> {
    Field(&'p Ident),
    Index(&'p Expr),
}

struct RecvPending<'p> {
    site: usize,
    jskip: usize,
    inline: Option<&'p Expr>,
    deferred: Option<u32>,
}

const BUILTIN_TYPES: [&str; 12] = [w!(type.any), w!(type.int), w!(type.float), w!(type.text), w!(type.bool), w!(type.unit), w!(type.func), w!(type.list), w!(type.dict), w!(type.result), w!(type.option), w!(type.error)];

struct Compiler<'i, 'a, 'p> {
    it: &'i mut Interp<'a>,
    out: Compiled,
    units: Vec<UnitC>,
    heads: Vec<Head>,
    bodies: Vec<Option<BodyOut>>,
    todo: Vec<Todo<'p>>,
    loading: Vec<PathBuf>,
    modcache: crate::smap::SMap<Rc<UseInfo>>,
    /// (unit, `استخدم` statement at the top of it): what `س من وحدة` can name
    mods: Vec<(usize, Rc<UseInfo>)>,
    /// (unit, module) of every `استخدم` at the top of a file
    #[cfg(feature = "packs")]
    used: Vec<(usize, String)>,
    /// the modules that came from a pack
    #[cfg(feature = "packs")]
    pack_names: Vec<String>,
    use_cache: Vec<(usize, Rc<UseInfo>)>,
    unset_const: Option<u32>,
    saw_field: bool,
    zero_module_fn: bool,
    uses_pylib: bool,
    /// a library imported inside a function: found after code that reads globals was already emitted
    late_pylib: bool,
    /// `استخدم ذاكرة` was seen: the name of `حرّر` is the in-out builtin
    free_bound: bool,
    /// (unit, name): bound by `استخدم خطر`, so not exported from that unit
    hidden: Vec<(usize, String)>,
    /// what the main program says about call heads, for `liveness`
    #[cfg(moves)]
    live: Heads<'p>,
}

#[cfg(moves)]
fn by_expr(takes: Vec<Take>) -> HashMap<*const Expr, bool> {
    takes.into_iter().map(|t| (t.expr, t.rewritten)).collect()
}

/// `session`: the top-level names outlive the run, so none of them is moved out.
#[cfg_attr(not(moves), allow(unused_variables))]
pub fn compile<'p>(it: &mut Interp<'_>, prog: &'p Program, session: bool) -> CR<Compiled> {
    let mut c = Compiler {
        it,
        out: Compiled::default(),
        units: Vec::new(),
        heads: Vec::new(),
        bodies: Vec::new(),
        todo: Vec::new(),
        loading: Vec::new(),
        modcache: crate::smap::SMap::new(),
        mods: Vec::new(),
        #[cfg(feature = "packs")]
        used: Vec::new(),
        #[cfg(feature = "packs")]
        pack_names: Vec::new(),
        use_cache: Vec::new(),
        unset_const: None,
        saw_field: false,
        zero_module_fn: false,
        uses_pylib: false,
        late_pylib: false,
        free_bound: false,
        hidden: Vec::new(),
        #[cfg(moves)]
        live: Heads::default(),
    };
    #[cfg(moves)]
    c.live.collect(&prog.stmts);
    let unit = c.new_unit();
    // chunk 0 = the main program; every function, lambda and module body gets its own chunk
    c.root_head("main", unit);
    // enums are known to every file from the start of the program (the interpreter's registry of variants)
    for s in &prog.stmts {
        if let StmtKind::Enum(def) = &s.kind {
            c.it.define_enum(def);
        }
    }
    c.prescan(unit, &prog.stmts)?;
    let mut main = Ctx::new(true, unit);
    #[cfg(moves)]
    if !session && !crate::stdlib::mem::limited() {
        main.takes = by_expr(last_uses(&c.live, &prog.stmts, &[]));
    }
    main.numbers = super::scalar::number_only(&[], &prog.stmts);
    c.stmts_hoisted(&mut main, &prog.stmts)?;
    c.emit(&mut main, Op::Halt, Span::new(crate::span::FileId(0), 0, 0));
    c.finish(0, main)?;
    while let Some(t) = c.todo.pop() {
        c.function(t)?;
    }
    if c.saw_field && c.zero_module_fn {
        // `م.دالة` gives a parameterless function as a VALUE; a variable holding it is called when read, which the
        // compiled reads of plain variables do not model
        return no("field access in a program with parameterless module functions");
    }
    if c.late_pylib {
        // a top-level variable read before its definition is looked up in the imported libraries by the tree
        // interpreter (`PyGlobal`); with an import the compiler met late, some reads were emitted without that
        let reg = crate::pylib::registry();
        for u in &c.units {
            for (n, g) in u.globals.iter() {
                if g.func.is_none() && !g.from_use && reg.modules.iter().any(|m| m.member(n).is_some()) {
                    return no("top-level variable with the name of a library member");
                }
            }
        }
    }
    let mut chunks = Vec::with_capacity(c.heads.len());
    // the piece «تذكّر»: which of the top-level functions are kept (only with `--تذكر`, and never in a session or under a limit)
    #[cfg(memo)]
    {
        let chosen = if super::memo::enabled() && !session && !crate::stdlib::mem::limited() { super::memo::chosen(prog) } else { Default::default() };
        let mut count: std::collections::HashMap<String, usize> = Default::default();
        for h in &c.heads {
            if h.def.is_some() {
                *count.entry(super::scalar::key(&h.name)).or_default() += 1;
            }
        }
        c.out.memo = c
            .heads
            .iter()
            .map(|h| h.def.is_some() && !h.has_recv && h.ncaps == 0 && h.unit == 0 && !h.inout && {
                let k = super::scalar::key(&h.name);
                chosen.contains(&k) && count.get(&k) == Some(&1)
            })
            .collect();
        // the calls and the returns of the kept functions become their own instructions: the others cost nothing
        if c.out.memo.iter().any(|m| *m) {
            let kept = c.out.memo.clone();
            for (i, b) in c.bodies.iter_mut().enumerate() {
                let Some(b) = b else { continue };
                for op in b.code.iter_mut() {
                    match *op {
                        Op::Call(f) if kept[f as usize] => *op = Op::CallMemo(f),
                        Op::Ret if kept[i] => *op = Op::RetMemo,
                        _ => {}
                    }
                }
            }
        }
    }
    for (h, b) in c.heads.into_iter().zip(c.bodies) {
        let Some(b) = b else { return no("internal: a function body was not compiled") };
        let simple = !h.typed && !h.has_recv && h.params.iter().all(|p| p.prep.is_none());
        chunks.push(Chunk {
            name: h.name,
            code: b.code,
            spans: b.spans,
            nparams: h.has_recv as usize + h.params.len() + h.ncaps,
            nlocals: b.nlocals,
            local_names: b.local_names,
            params: h.params,
            has_recv: h.has_recv,
            typed: h.typed,
            inout: h.inout,
            simple,
            unit: h.unit as u32,
            def: h.def,
        });
    }
    c.out.chunks = chunks;
    Ok(c.out)
}

fn cands(name: &str) -> Vec<String> {
    let mut v = vec![name.to_string()];
    v.extend(al_alternatives(name));
    v
}

fn literal(d: &Expr) -> Option<Value> {
    Some(match &d.kind {
        ExprKind::Int(x) => Value::Int(*x),
        ExprKind::Float(x) => Value::Float(*x),
        ExprKind::Bool(x) => Value::Bool(*x),
        ExprKind::Str(parts) => match parts.as_slice() {
            [StrPart::Text(t)] => Value::str(t),
            [] => Value::str(""),
            _ => return None,
        },
        _ => return None,
    })
}

fn has_try(e: &Expr, lambda_too: bool) -> bool {
    let f = |x: &Expr| has_try(x, lambda_too);
    match &e.kind {
        ExprKind::Try(_) => true,
        ExprKind::Lambda { .. } => lambda_too,
        ExprKind::Cond { cond, then, other } => f(cond) || f(then) || f(other),
        ExprKind::Str(parts) => parts.iter().any(|p| matches!(p, StrPart::Expr(x) if f(x))),
        ExprKind::List(items) => items.iter().any(f),
        ExprKind::Dict(pairs) => pairs.iter().any(|(k, v)| f(k) || f(v)),
        ExprKind::Unary { expr, .. } => f(expr),
        ExprKind::Binary { left, right, .. } => f(left) || f(right),
        ExprKind::Call { callee, args } => f(callee) || args.iter().any(|a| f(&a.value)),
        ExprKind::Field { object, .. } => f(object),
        ExprKind::Index { object, index } => f(object) || f(index),
        _ => false,
    }
}

fn fn_names(d: &FnDef, out: &mut Vec<String>) {
    for p in &d.params {
        if let Some(e) = &p.default {
            collect_names(e, out);
        }
    }
    d.requires.iter().chain(d.ensures.iter()).for_each(|e| collect_names(e, out));
    stmt_names(&d.body, out);
}

/// Every name the statements mention, however deep (an over-approximation of the free names).
fn stmt_names(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { value, .. } => collect_names(value, out),
            StmtKind::Assign { target, value, .. } => {
                collect_names(target, out);
                collect_names(value, out);
            }
            StmtKind::Expr(e) => collect_names(e, out),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    collect_names(c, out);
                    stmt_names(b, out);
                }
                if let Some(b) = else_block {
                    stmt_names(b, out);
                }
            }
            StmtKind::While { cond, body, .. } => {
                collect_names(cond, out);
                stmt_names(body, out);
            }
            StmtKind::For { iter, body, .. } => {
                collect_names(iter, out);
                stmt_names(body, out);
            }
            StmtKind::Return(Some(e)) => collect_names(e, out),
            StmtKind::Fn(d) => fn_names(d, out),
            StmtKind::Type(t) => {
                for m in &t.methods {
                    fn_names(&m.def, out);
                }
                for f in &t.fields {
                    if let Some(e) = &f.default {
                        collect_names(e, out);
                    }
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                collect_names(scrutinee, out);
                for a in arms {
                    stmt_names(&a.body, out);
                }
            }
            StmtKind::Test { body, .. } => stmt_names(body, out),
            _ => {}
        }
    }
}

fn place_has_index(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Index { .. } => true,
        ExprKind::Field { object, .. } => place_has_index(object),
        ExprKind::Call { args, .. } if args.len() == 1 => place_has_index(&args[0].value),
        _ => false,
    }
}

impl<'i, 'a, 'p> Compiler<'i, 'a, 'p> {
    // ------------------------------------------------------------ setup

    fn new_unit(&mut self) -> usize {
        self.units.push(UnitC::default());
        self.out.units.push(UnitMeta::default());
        self.units.len() - 1
    }

    fn root_head(&mut self, name: &str, unit: usize) -> usize {
        self.heads.push(Head { name: name.to_string(), params: Vec::new(), has_recv: false, ncaps: 0, typed: false, inout: false, unit, def: None });
        self.bodies.push(None);
        self.heads.len() - 1
    }

    #[inline(never)]
    fn declare_global(&mut self, unit: usize, name: &str, mutable: bool, func: Option<usize>, meta: Option<FnMeta>, from_use: bool) -> CR<u32> {
        if let Some(g) = self.units[unit].globals.get(name) {
            // the same module member bound again by another `استخدم`
            if from_use && g.from_use && g.func.is_none() && g.meta == meta {
                return Ok(g.idx);
            }
            return no("top-level name declared twice");
        }
        let idx = self.out.global_names.len() as u32;
        self.out.global_names.push(name.to_string());
        self.out.global_mut.push(mutable);
        self.out.units[unit].globals.push(idx);
        self.units[unit].globals.insert(name.to_string(), GInfo { idx, mutable, func, meta, from_use });
        self.units[unit].order.push(name.to_string());
        Ok(idx)
    }

    fn prescan(&mut self, unit: usize, stmts: &'p [Stmt]) -> CR<()> {
        // the interpreter's hoisting order: types, enums, then functions
        for s in stmts {
            if let StmtKind::Type(def) = &s.kind {
                self.define_type(unit, def)?;
            }
        }
        for s in stmts {
            if let StmtKind::Enum(def) = &s.kind {
                if unit != 0 {
                    return no("enum defined in a module");
                }
                for v in &def.variants {
                    for f in &v.fields {
                        if let Some(t) = &f.ty {
                            self.check_type(unit, None, t)?;
                        }
                    }
                }
                let Some(v) = self.it.lookup_exact(&def.name.name) else { return no("internal: enum not defined") };
                if self.units[unit].consts.contains_key(&def.name.name) {
                    return no("top-level name declared twice");
                }
                self.units[unit].consts.insert(def.name.name.clone(), v);
                self.out.units[unit].const_names.push(def.name.name.clone());
                self.units[unit].order.push(def.name.name.clone());
            }
        }
        for s in stmts {
            match &s.kind {
                StmtKind::Bind { mutable, name, .. } => {
                    self.declare_global(unit, &name.name, *mutable, None, None, false)?;
                }
                StmtKind::Fn(def) => {
                    let chunk = self.register_fn(def, unit, false)?;
                    self.todo.push(Todo { chunk, unit, body: Body::Def(def), recv: None, caps: Vec::new() });
                    self.declare_global(unit, &def.name.name, false, Some(chunk), None, false)?;
                    self.out.units[unit].fn_names.push(def.name.name.clone());
                }
                StmtKind::Use { path } => {
                    let info = self.use_info(path, s.span)?;
                    #[cfg(feature = "packs")]
                    if !matches!(info.module, ModV::None) {
                        self.one_module(unit, path, &info)?;
                    }
                    for (name, _, meta) in &info.members {
                        self.declare_global(unit, name, false, None, meta.clone(), true)?;
                    }
                    if !matches!(info.module, ModV::None) {
                        self.declare_global(unit, &info.name, false, None, None, true)?;
                        self.mods.push((unit, info.clone()));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A name that a different module already brought, one of the two a pack: the tree interpreter reports it (`packs`).
    #[cfg(feature = "packs")]
    fn one_module(&mut self, unit: usize, path: &[Ident], info: &UseInfo) -> CR<()> {
        let full = path.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(".");
        if self.used.iter().any(|u| u.0 == unit && u.1 == full) {
            return Ok(());
        }
        // without a pack on one side the VM does what it always did
        if self.pack_names.contains(&full) || self.used.iter().any(|u| u.0 == unit && self.pack_names.contains(&u.1)) {
            let names = info.members.iter().map(|m| &m.0).chain(std::iter::once(&info.name));
            for name in names {
                if !name.starts_with('_') && self.units[unit].globals.get(name).is_some_and(|g| g.from_use) {
                    return no("one name from two modules");
                }
            }
        }
        self.used.push((unit, full));
        Ok(())
    }

    fn param_meta(&self, params: &[Param]) -> Vec<ParamMeta> {
        let mut out = Vec::with_capacity(params.len());
        // an earlier parameter is typed or has a computed default: its prologue work comes before a later X008
        let mut active = false;
        for p in params {
            let lit = p.default.as_ref().and_then(literal);
            let has_default = p.default.is_some() && lit.is_none();
            out.push(ParamMeta {
                prep: p.prep.clone(),
                name: p.name.name.clone(),
                lit,
                has_default,
                default_span: p.default.as_ref().map_or(p.name.span, |d| d.span),
                deferred: p.default.is_none() && active,
            });
            if p.ty.is_some() || has_default {
                active = true;
            }
        }
        out
    }

    #[inline(never)]
    fn register_fn(&mut self, def: &'p FnDef, unit: usize, method: bool) -> CR<usize> {
        if self.heads.len() >= 1_000_000 {
            return no("too many functions");
        }
        let params = self.param_meta(&def.params);
        let typed = def.params.iter().any(|p| p.ty.is_some());
        let inout = def.mutating && (method || def.params.first().map_or(false, |p| p.prep.is_none()));
        if unit != 0 && !method && def.params.is_empty() {
            self.zero_module_fn = true;
        }
        let rc = self.it.rc_fn(def);
        self.heads.push(Head { name: def.name.name.clone(), params, has_recv: method, ncaps: 0, typed, inout, unit, def: Some(rc) });
        self.bodies.push(None);
        Ok(self.heads.len() - 1)
    }

    fn fn_meta(def: &FnDef) -> FnMeta {
        FnMeta { zero: def.params.is_empty(), inout: def.mutating && def.params.first().map_or(false, |p| p.prep.is_none()) }
    }

    /// A user type named in an annotation is looked up by the interpreter's `coerce` at run time, in the VM's own frame
    /// (which only holds the main program's types and enums): accept the names where that lookup gives what the
    /// tree interpreter's would.
    #[inline(never)]
    fn check_type(&self, unit: usize, ctx: Option<&Ctx>, t: &TypeExpr) -> CR<()> {
        for a in &t.args {
            self.check_type(unit, ctx, a)?;
        }
        let name = t.name.name.as_str();
        if BUILTIN_TYPES.contains(&name) {
            return Ok(());
        }
        for c in cands(name) {
            if self.units[unit].globals.contains_key(&c) || ctx.map_or(false, |x| x.find_local(&c).is_some()) {
                return no("type annotation with a name that is also a variable");
            }
            if unit != 0 && (self.units[unit].consts.contains_key(&c) || self.units[0].consts.contains_key(&c)) {
                return no("user type in an annotation inside a module");
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn define_type(&mut self, unit: usize, def: &'p TypeDef) -> CR<()> {
        if !def.of_enum && self.units[unit].consts.contains_key(&def.name.name) {
            return no("top-level name declared twice");
        }
        for f in &def.fields {
            if let Some(t) = &f.ty {
                self.check_type(unit, None, t)?;
            }
            if let Some(d) = &f.default {
                // evaluated by the interpreter in a frame of its own: it must not need anything the VM holds
                let mut used = Vec::new();
                collect_names(d, &mut used);
                if has_try(d, true) {
                    return no("حاول or a lambda in a field default");
                }
                for u in used.iter().flat_map(|u| cands(u)) {
                    if self.program_name(&u) {
                        return no("field default that refers to a name of the program");
                    }
                }
            }
        }
        let globals = self.it.frame().globals.clone();
        let mut methods = HashMap::new();
        for m in &def.methods {
            let chunk = self.register_fn(&m.def, unit, true)?;
            let mutating = m.mutating || m.def.mutating;
            self.todo.push(Todo { chunk, unit, body: Body::Def(&m.def), recv: Some((m.recv.clone(), mutating)), caps: Vec::new() });
            let closure = Rc::new(Closure {
                name: m.def.name.name.clone(),
                recv: Some(m.recv.clone()),
                kind: ClosureKind::Def(self.it.rc_fn(&m.def)),
                captures: std::cell::RefCell::new(Rc::new(Vec::new())),
                globals: globals.clone(),
                vm_chunk: chunk as u32,
            });
            methods.insert(m.def.name.name.clone(), MethodInfo { mutating, closure });
        }
        let info = Rc::new(TypeInfo { name: def.name.name.clone(), fields: def.fields.iter().map(field_info).collect(), methods, globals: globals.clone(), missing: crate::interp::missing_method(def) });
        if def.of_enum {
            self.it.enum_methods.insert(def.name.name.clone(), info);
            return Ok(());
        }
        let v = Value::TypeCtor(info);
        if unit == 0 {
            // `coerce` finds user types by name in the VM's frame
            globals.borrow_mut().insert(def.name.name.clone(), Binding { value: v.clone(), mutable: false });
        }
        self.units[unit].consts.insert(def.name.name.clone(), v);
        self.out.units[unit].const_names.push(def.name.name.clone());
        self.units[unit].order.push(def.name.name.clone());
        Ok(())
    }

    /// A name some file of the program defines at its top level (so the VM holds its value, not the interpreter).
    fn program_name(&self, n: &str) -> bool {
        self.units.iter().any(|u| u.globals.contains_key(n) || u.consts.contains_key(n))
    }

    // ------------------------------------------------------------ modules

    fn use_info(&mut self, path: &'p [Ident], span: Span) -> CR<Rc<UseInfo>> {
        let key = path.as_ptr() as usize;
        if let Some(u) = self.use_cache.iter().find(|x| x.0 == key) {
            return Ok(u.1.clone());
        }
        let info = self.load_use(path, span)?;
        self.use_cache.push((key, info.clone()));
        Ok(info)
    }

    #[inline(never)]
    fn load_use(&mut self, path: &[Ident], span: Span) -> CR<Rc<UseInfo>> {
        let Some(last) = path.last() else { return no("empty module path") };
        let importing = self.it.sm.get(span.file).name.clone();
        let mut dir = match Path::new(&importing).parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        if path.len() == 1 {
            let fname = fold_name(&last.name);
            let found = self
                .it
                .native_modules
                .get(&last.name)
                .cloned()
                .or_else(|| self.it.native_modules.iter().find(|(k, _)| fold_name(k) == fname).map(|(_, v)| v.clone()));
            let mut py = None;
            if let Some(pm) = crate::pylib::registry().module(&last.name) {
                #[cfg(not(feature = "packs"))]
                let absent = find_entry(&dir, &last.name, false).is_none();
                #[cfg(feature = "packs")]
                let absent = crate::packs::locate(&dir, &last.name).is_none();
                if found.is_some() || absent {
                    // the names written in Rust need no Python; anything else (a real Python import, X023) is the
                    // tree interpreter's business
                    if !crate::stdlib::nlib::has_module(&pm.py_path) {
                        return no("Python library");
                    }
                    self.uses_pylib = true;
                    py = Some((pm, found.is_some()));
                    if found.is_none() {
                        // `use_pylib` binds the library's names (never over a builtin) to empty modules
                        let members = pm
                            .names
                            .iter()
                            .filter(|n| self.it.builtins.get(n).is_none())
                            .map(|n| (n.clone(), MSrc::Const(Value::Module(Rc::new(ModuleVal { name: n.clone(), members: crate::smap::SMap::new() }))), None))
                            .collect();
                        return Ok(Rc::new(UseInfo { name: last.name.clone(), py, module: ModV::None, members }));
                    }
                }
            }
            if let Some(m) = found {
                let Value::Module(mv) = &m else { return no("internal: native module") };
                let mut members: Vec<(String, MSrc, Option<FnMeta>)> = Vec::new();
                for (k, v) in mv.members.iter() {
                    if matches!(v, Value::Func(_)) {
                        return no("native module with an in-out member");
                    }
                    // a builtin with no value (`طرفية`): its name alone runs it, like a function without parameters
                    let zero = matches!(v, Value::Builtin(b) if stdlib::terminal::is_nullary(b));
                    members.push((k.clone(), MSrc::Const(v.clone()), zero.then_some(FnMeta { zero: true, inout: false })));
                    self.free_bound |= matches!(v, Value::Builtin(b) if b.name == stdlib::mem::FREE);
                }
                crate::small_sort::sort_small(&mut members, |a, b| a.0.cmp(&b.0));
                return Ok(Rc::new(UseInfo { name: last.name.clone(), py, module: ModV::Native(m.clone()), members }));
            }
        }
        // a Nahj module: compiled now, with the program; anything unusual is left to the tree interpreter (which gives
        // the exact X017 at the moment the statement runs)
        for seg in &path[..path.len() - 1] {
            match find_entry(&dir, &seg.name, true) {
                Some(d) => dir = d,
                None => return no("module not found"),
            }
        }
        #[cfg(not(feature = "packs"))]
        let (key, file) = {
            let Some(file) = find_entry(&dir, &last.name, false) else { return no("module not found") };
            (std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone()), file)
        };
        #[cfg(feature = "packs")]
        let (key, src) = {
            let hit = if path.len() == 1 {
                crate::packs::locate(&dir, &last.name)
            } else {
                find_entry(&dir, &last.name, false).map(crate::packs::Found::File)
            };
            let Some(hit) = hit else { return no("module not found") };
            let Ok(mut src) = crate::packs::open(hit, &last.name, span) else { return no("module cannot be opened") };
            if src.is_pack {
                self.pack_names.push(last.name.clone());
            }
            (std::mem::take(&mut src.key), src)
        };
        let key_s = key.to_string_lossy().into_owned();
        if let Some(m) = self.modcache.get(&key_s) {
            // the same file under another name: the same members, its own module name
            return Ok(Rc::new(UseInfo { name: last.name.clone(), py: None, module: ModV::Nahj(self.nahj_index(m)?), members: m.members.clone() }));
        }
        if self.loading.contains(&key) {
            return no("module cycle");
        }
        #[cfg(not(feature = "packs"))]
        let Ok(text) = crate::bundle::read(&file) else { return no("module file cannot be read") };
        #[cfg(not(feature = "packs"))]
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string();
        #[cfg(not(feature = "packs"))]
        let label = file.display().to_string();
        #[cfg(feature = "packs")]
        let (text, label) = (src.text, src.label);
        let fid = self.it.sm.add(label, text.clone());
        let Ok(parsed) = crate::parser::parse_module(&text, fid) else { return no("module with a syntax error") };
        let rc = Rc::new(parsed);
        self.it.programs.push(rc.clone());
        // SAFETY: the program is kept alive by `Interp::programs` for the whole run, which outlives this compiler
        let prog: &'p Program = unsafe { &*Rc::as_ptr(&rc) };
        let unit = self.new_unit();
        let chunk = self.root_head(&last.name, unit);
        self.loading.push(key);
        let r = self.module_body(unit, chunk, prog, span);
        self.loading.pop();
        r?;
        let mut members: Vec<(String, MSrc, Option<FnMeta>)> = Vec::new();
        let mut site_members: Vec<(String, MemberSrc)> = Vec::new();
        let order = self.units[unit].order.clone();
        for name in order {
            if members.iter().any(|m| m.0 == name) || self.hidden.iter().any(|h| h.0 == unit && h.1 == name) {
                continue;
            }
            if let Some(g) = self.units[unit].globals.get(&name).cloned() {
                match g.func {
                    Some(f) => {
                        let meta = self.heads[f].def.as_ref().map(|d| Self::fn_meta(d));
                        members.push((name.clone(), MSrc::Fn(f as u32), meta));
                        site_members.push((name, MemberSrc::Fn(f as u32)));
                    }
                    None => {
                        members.push((name.clone(), MSrc::Global(g.idx), g.meta.clone()));
                        site_members.push((name, MemberSrc::Global(g.idx)));
                    }
                }
            } else if let Some(v) = self.units[unit].consts.get(&name).cloned() {
                let ci = self.const_idx(v.clone());
                members.push((name.clone(), MSrc::Const(v), None));
                site_members.push((name, MemberSrc::Const(ci)));
            }
        }
        crate::small_sort::sort_small(&mut members, |a, b| a.0.cmp(&b.0));
        let m = self.out.mod_sites.len() as u32;
        self.out.mod_sites.push(ModSite { name: last.name.clone(), chunk: chunk as u32, members: site_members });
        let info = Rc::new(UseInfo { name: last.name.clone(), py: None, module: ModV::Nahj(m), members });
        self.modcache.insert(key_s, info.clone());
        Ok(info)
    }

    fn nahj_index(&self, m: &UseInfo) -> CR<u32> {
        match m.module {
            ModV::Nahj(i) => Ok(i),
            _ => no("internal: module kind"),
        }
    }

    fn module_body(&mut self, unit: usize, chunk: usize, prog: &'p Program, span: Span) -> CR<()> {
        self.prescan(unit, &prog.stmts)?;
        let mut ctx = Ctx::new(true, unit);
        ctx.numbers = super::scalar::number_only(&[], &prog.stmts);
        self.stmts_hoisted(&mut ctx, &prog.stmts)?;
        self.emit(&mut ctx, Op::RetUnit, span);
        self.finish(chunk, ctx)
    }

    #[inline(never)]
    fn use_stmt(&mut self, ctx: &mut Ctx<'p>, path: &'p [Ident], span: Span) -> CR<()> {
        let info = self.use_info(path, span)?;
        if info.py.is_some() && !ctx.at_root() {
            self.late_pylib = true;
        }
        if let Some((pm, native)) = info.py {
            self.out.py_sites.push(PySite {
                module: Some(pm),
                native,
                head: Ident { name: String::new(), span },
                m: String::new(),
                m_span: span,
                ai: 0,
                head_known: Known::No,
                m_free: Known::No,
                names: Vec::new(),
                arg_spans: Vec::new(),
                span,
            });
            self.emit(ctx, Op::PyUse(self.out.py_sites.len() as u32 - 1), span);
        }
        if let ModV::Nahj(m) = info.module {
            self.emit(ctx, Op::InitModule(m), span);
            self.emit(ctx, Op::Pop, span);
        }
        if matches!(&info.module, ModV::Native(v) if stdlib::arduino::is_danger(v)) {
            self.hidden.extend(info.members.iter().map(|m| (ctx.unit, m.0.clone())));
            self.hidden.push((ctx.unit, info.name.clone()));
        }
        for (name, src, meta) in &info.members {
            match src {
                MSrc::Const(v) => self.konst(ctx, v.clone(), span),
                MSrc::Global(g) => {
                    self.emit(ctx, Op::LoadGlobal(*g), span);
                }
                MSrc::Fn(f) => {
                    self.emit(ctx, Op::FnValue(*f), span);
                }
            }
            self.bind_name(ctx, name, meta.clone(), span)?;
            if matches!(src, MSrc::Const(Value::Builtin(b)) if b.name == stdlib::mem::FREE) && !ctx.at_root() {
                if let Some(l) = ctx.scopes.last_mut().and_then(|s| s.last_mut()) {
                    l.free = true;
                }
            }
        }
        match &info.module {
            ModV::Native(v) => self.konst(ctx, v.clone(), span),
            ModV::Nahj(m) => {
                self.emit(ctx, Op::MakeModule(*m), span);
            }
            ModV::None => return Ok(()),
        }
        self.bind_name(ctx, &info.name, None, span)
    }

    /// Binds an immutable name to the value on the stack (`bind` of the tree interpreter).
    #[inline(never)]
    fn bind_name(&mut self, ctx: &mut Ctx<'p>, name: &str, meta: Option<FnMeta>, span: Span) -> CR<()> {
        if ctx.at_root() {
            let Some(g) = self.units[ctx.unit].globals.get(name) else { return no("internal: module member not declared") };
            let idx = g.idx;
            self.emit(ctx, Op::StoreGlobal(idx), span);
        } else {
            let slot = self.declare(ctx, name, false)?;
            if let Some(l) = ctx.scopes.last_mut().and_then(|s| s.last_mut()) {
                l.meta = meta;
            }
            self.emit(ctx, Op::StoreLocal(slot), span);
        }
        Ok(())
    }

    // ------------------------------------------------------------ functions

    fn finish(&mut self, chunk: usize, mut ctx: Ctx<'p>) -> CR<()> {
        // the write-back blocks of `عدّل` methods, out of the way of the normal path
        for (site, ps, skip) in std::mem::take(&mut ctx.deferred) {
            let entry = self.here(&ctx);
            let span = self.out.recv_sites[site].span;
            self.emit(&mut ctx, Op::RecvMut(site as u32), span);
            self.emit(&mut ctx, Op::PlaceStore(ps), span);
            self.emit(&mut ctx, Op::Jump(skip), span);
            self.out.recv_sites[site].mutp = MutRecv::At(entry);
        }
        if ctx.code.len() >= u32::MAX as usize / 2 {
            return no("program too large");
        }
        // `Clear` of one slot and the jump after it, as one instruction (the jump stays: other paths target it)
        for i in 1..ctx.code.len() {
            if let (Op::Clear { from, n: 1 }, Op::Jump(to)) = (&ctx.code[i - 1], &ctx.code[i]) {
                ctx.code[i - 1] = Op::ClearJump { slot: *from, to: *to };
            }
        }
        self.bodies[chunk] = Some(BodyOut { code: ctx.code, spans: ctx.spans, nlocals: ctx.max_slots, local_names: ctx.local_names });
        Ok(())
    }

    fn function(&mut self, t: Todo<'p>) -> CR<()> {
        let mut ctx = Ctx::new(false, t.unit);
        let nrecv = t.recv.is_some() as usize;
        let np = self.heads[t.chunk].params.len();
        // lookup order of the tree interpreter: parameters, the receiver, then the captures
        let mut scope: Vec<Local> = Vec::new();
        for (k, c) in t.caps.iter().enumerate() {
            let mut l = c.clone();
            l.slot = (nrecv + np + k) as u16;
            ctx.local_names.push(l.name.clone());
            scope.push(l);
        }
        if let Some((rn, m)) = &t.recv {
            scope.push(Local { name: rn.clone(), slot: 0, mutable: *m, outer: false, meta: None, frozen: false, free: false });
            ctx.local_names.push(rn.clone());
            ctx.recv = Some(rn.clone());
        }
        let pnames: Vec<String> = self.heads[t.chunk].params.iter().map(|p| p.name.clone()).collect();
        for (i, n) in pnames.iter().enumerate() {
            scope.push(Local { name: n.clone(), slot: (nrecv + i) as u16, mutable: true, outer: false, meta: None, frozen: false, free: false });
            ctx.local_names.push(n.clone());
        }
        let ncaps = t.caps.len();
        ctx.scopes.push(scope);
        ctx.next_slot = nrecv + np + ncaps;
        ctx.max_slots = ctx.next_slot;
        if ctx.next_slot >= 60_000 {
            return no("too many locals");
        }
        let def = match t.body {
            Body::Lambda(body) => {
                self.expr(&mut ctx, body)?;
                let land = self.emit(&mut ctx, Op::Ret, body.span) as u32;
                for s in std::mem::take(&mut ctx.try_sites) {
                    self.out.try_sites[s as usize].land = land;
                }
                return self.finish(t.chunk, ctx);
            }
            Body::Def(d) => d,
        };
        {
            let mut ps: Vec<&str> = pnames.iter().map(|s| s.as_str()).collect();
            ps.extend(t.caps.iter().map(|c| c.name.as_str()));
            ps.extend(ctx.recv.as_deref());
            ctx.numbers = super::scalar::number_only(&ps, &def.body);
        }
        let fname = def.name.name.clone();
        #[cfg(moves)]
        if t.unit == 0 && !crate::stdlib::mem::limited() {
            // the first parameter of an in-out function is written back: never moved
            let skip = usize::from(self.heads[t.chunk].inout && t.recv.is_none());
            let params: Vec<&str> = def.params.iter().skip(skip).map(|p| p.name.name.as_str()).collect();
            ctx.takes = by_expr(last_uses(&self.live, &def.body, &params));
        }
        // ---- prologue: defaults, missing parameters and types, in parameter order
        let typed = self.heads[t.chunk].typed;
        for (i, p) in def.params.iter().enumerate() {
            let slot = (nrecv + i) as u16;
            let (has_default, deferred) = (self.heads[t.chunk].params[i].has_default, self.heads[t.chunk].params[i].deferred);
            if let (true, Some(d)) = (has_default, &p.default) {
                if has_try(d, false) {
                    return no("حاول in a default value");
                }
                // the default sees only the parameters before it
                let mut used = Vec::new();
                collect_names(d, &mut used);
                if used.iter().flat_map(|u| cands(u)).any(|u| pnames[i..].contains(&u)) {
                    return no("default value that refers to a later parameter");
                }
                let j = self.emit(&mut ctx, Op::ParamDefault { slot, skip: 0 }, d.span);
                self.expr(&mut ctx, d)?;
                self.emit(&mut ctx, Op::StoreLocal(slot), d.span);
                let h = self.here(&ctx);
                self.patch(&mut ctx, j, h);
            } else if deferred {
                self.out.req_sites.push(ReqSite { slot, pidx: i as u16 });
                self.emit(&mut ctx, Op::ParamRequired(self.out.req_sites.len() as u32 - 1), def.span);
            }
            if let Some(ty) = &p.ty {
                self.check_type(t.unit, Some(&ctx), ty)?;
                let what = format!("الوسيط «{}» بالدالة «{}»", p.name.name, fname);
                self.out.coerce_sites.push(CoerceSite { ty: ty.clone(), what, span: def.span, slot, idx: i as u16, nparams: np as u16 });
                self.emit(&mut ctx, Op::ParamCoerce(self.out.coerce_sites.len() as u32 - 1), def.span);
            }
        }
        if typed {
            self.emit(&mut ctx, Op::ParamsDone(np as u16), def.span);
        }
        // `يشترط`: checked on entry, with the parameters in scope (the same order as the tree interpreter)
        for r in &def.requires {
            if has_try(r, true) {
                return no(concat!("حاول or a lambda inside ", w!(ctx.requires), "/", w!(ctx.ensures)));
            }
            self.expr(&mut ctx, r)?;
            let vals = (0..np).map(|k| (def.params[k].name.name.clone(), (nrecv + k) as u16)).collect();
            let i = self.contract(&fname, r.span, vals);
            self.emit(&mut ctx, Op::Require(i), r.span);
        }
        let inout = self.heads[t.chunk].inout;
        let epilogue = !def.ensures.is_empty() || def.ret.is_some() || inout;
        if !epilogue {
            self.stmts_hoisted(&mut ctx, &def.body)?;
            self.emit(&mut ctx, Op::RetUnit, def.span);
            if !ctx.try_sites.is_empty() {
                let land = self.emit(&mut ctx, Op::Ret, def.span) as u32;
                for s in std::mem::take(&mut ctx.try_sites) {
                    self.out.try_sites[s as usize].land = land;
                }
            }
            return self.finish(t.chunk, ctx);
        }
        // `يضمن` sees the ENTRY values of the receiver / parameters and `النتيجة`; locals of the body are visible to the
        // tree interpreter only when they happen to be bound on the path taken, which is not modelled: fall back.
        let nvars = nrecv + np;
        let (mut entry, mut result) = (0u16, 0u16);
        if !def.ensures.is_empty() {
            entry = self.hidden(&mut ctx, nvars + 1)?;
            result = entry + nvars as u16;
            for i in 0..nvars {
                self.emit(&mut ctx, Op::CopyLocal { src: i as u16, dst: entry + i as u16 }, def.span);
            }
            let mut body_names: Vec<&str> = Vec::new();
            for s in &def.body {
                match &s.kind {
                    StmtKind::Bind { name, .. } => body_names.push(&name.name),
                    StmtKind::Fn(d) => body_names.push(&d.name.name),
                    StmtKind::Use { .. } => return no("يضمن in a function that uses a module"),
                    _ => {}
                }
            }
            for e in &def.ensures {
                if has_try(e, true) {
                    return no(concat!("حاول or a lambda inside ", w!(ctx.requires), "/", w!(ctx.ensures)));
                }
                let mut used = Vec::new();
                collect_names(e, &mut used);
                let is_var = |c: &String| c == wn!(ctx.result) || pnames.contains(c) || t.recv.as_ref().map_or(false, |r| &r.0 == c);
                if used.iter().flat_map(|u| cands(u)).any(|c| body_names.contains(&c.as_str()) && !is_var(&c)) {
                    return no("يضمن reads a local of the function body");
                }
            }
        }
        ctx.ret_jumps = Some(Vec::new());
        self.stmts_hoisted(&mut ctx, &def.body)?;
        self.konst(&mut ctx, Value::Unit, def.span);
        let epi = self.here(&ctx);
        for j in ctx.ret_jumps.take().unwrap_or_default() {
            self.patch(&mut ctx, j, epi);
        }
        for s in std::mem::take(&mut ctx.try_sites) {
            self.out.try_sites[s as usize].land = epi;
        }
        if !def.ensures.is_empty() {
            self.emit(&mut ctx, Op::StoreLocal(result), def.span);
            // captures stay visible; the receiver and the parameters are their entry copies
            let mut scope: Vec<Local> = ctx.scopes[0].iter().filter(|l| l.outer).cloned().collect();
            if let Some((rn, m)) = &t.recv {
                scope.push(Local { name: rn.clone(), slot: entry, mutable: *m, outer: false, meta: None, frozen: false, free: false });
            }
            for (i, n) in pnames.iter().enumerate() {
                scope.push(Local { name: n.clone(), slot: entry + (nrecv + i) as u16, mutable: true, outer: false, meta: None, frozen: false, free: false });
            }
            scope.push(Local { name: w!(ctx.result).to_string(), slot: result, mutable: false, outer: false, meta: None, frozen: false, free: false });
            ctx.scopes = vec![scope];
            ctx.loops.clear();
            for e in &def.ensures {
                self.expr(&mut ctx, e)?;
                let mut vals: Vec<(String, u16)> =
                    (0..np).map(|k| (def.params[k].name.name.clone(), entry + (nrecv + k) as u16)).collect();
                vals.push((w!(ctx.result).to_string(), result));
                let i = self.contract(&fname, e.span, vals);
                self.emit(&mut ctx, Op::Ensure(i), e.span);
            }
            self.emit(&mut ctx, Op::LoadLocal(result), def.span);
        }
        if let Some(rt) = &def.ret {
            self.check_type(t.unit, None, rt)?;
            self.out.ret_sites.push(RetSite { ty: rt.clone(), fname: fname.clone() });
            self.emit(&mut ctx, Op::RetCoerce(self.out.ret_sites.len() as u32 - 1), def.span);
        }
        self.emit(&mut ctx, if inout { Op::RetInout } else { Op::Ret }, def.span);
        self.finish(t.chunk, ctx)
    }

    #[inline(never)]
    fn contract(&mut self, fname: &str, clause: Span, vals: Vec<(String, u16)>) -> u32 {
        self.out.contracts.push(ContractSite { fname: fname.to_string(), clause, vals });
        self.out.contracts.len() as u32 - 1
    }

    // ------------------------------------------------------------ emit helpers

    #[inline(never)]
    fn emit(&mut self, ctx: &mut Ctx<'p>, op: Op, span: Span) -> usize {
        ctx.code.push(op);
        ctx.spans.push(span);
        ctx.code.len() - 1
    }

    fn here(&self, ctx: &Ctx<'p>) -> u32 {
        ctx.code.len() as u32
    }

    #[inline(never)]
    fn patch(&self, ctx: &mut Ctx<'p>, at: usize, target: u32) {
        ctx.code[at] = match ctx.code[at] {
            Op::Jump(_) => Op::Jump(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::AndJump(_) => Op::AndJump(target),
            Op::OrJump(_) => Op::OrJump(target),
            Op::RangeSetup { h, down, .. } => Op::RangeSetup { h, exit: target, down },
            Op::RangeNext { h, .. } => Op::RangeNext { h, exit: target },
            Op::IterNext { h, .. } => Op::IterNext { h, exit: target },
            Op::ParamDefault { slot, .. } => Op::ParamDefault { slot, skip: target },
            Op::LoadFrozen { slot, .. } => Op::LoadFrozen { slot, skip: target },
            Op::PyModArg { site, .. } => Op::PyModArg { site, skip: target },
            Op::PyExplicit { site, .. } => Op::PyExplicit { site, end: target },
            other => other,
        };
    }

    #[inline(never)]
    fn konst(&mut self, ctx: &mut Ctx<'p>, v: Value, span: Span) {
        let i = self.const_idx(v);
        self.emit(ctx, Op::Const(i), span);
    }

    #[inline(never)]
    fn const_idx(&mut self, v: Value) -> u32 {
        let i = self.out.consts.len() as u32;
        self.out.consts.push(v);
        i
    }

    fn unset_idx(&mut self) -> u32 {
        match self.unset_const {
            Some(i) => i,
            None => {
                let i = self.const_idx(unset());
                self.unset_const = Some(i);
                i
            }
        }
    }

    #[inline(never)]
    fn fail_idx(&mut self, f: Fail) -> u32 {
        self.out.fails.push(f);
        self.out.fails.len() as u32 - 1
    }

    #[inline(never)]
    fn fail(&mut self, ctx: &mut Ctx<'p>, f: Fail, span: Span) {
        let i = self.fail_idx(f);
        self.emit(ctx, Op::Fail(i), span);
    }

    #[inline(never)]
    fn declare(&mut self, ctx: &mut Ctx<'p>, name: &str, mutable: bool) -> CR<u16> {
        if ctx.next_slot >= 60_000 {
            return no("too many locals");
        }
        let slot = ctx.next_slot as u16;
        ctx.next_slot += 1;
        ctx.max_slots = ctx.max_slots.max(ctx.next_slot);
        ctx.set_number(slot, ctx.numbers.contains(&super::scalar::key(name)));
        ctx.scopes.last_mut().expect("scope").push(Local { name: name.to_string(), slot, mutable, outer: false, meta: None, frozen: false, free: false });
        if !ctx.local_names.iter().any(|n| n == name) {
            ctx.local_names.push(name.to_string());
        }
        Ok(slot)
    }

    #[inline(never)]
    fn hidden(&mut self, ctx: &mut Ctx<'p>, n: usize) -> CR<u16> {
        if ctx.next_slot + n >= 60_000 {
            return no("too many locals");
        }
        let slot = ctx.next_slot as u16;
        ctx.next_slot += n;
        ctx.max_slots = ctx.max_slots.max(ctx.next_slot);
        for i in 0..n {
            ctx.set_number(slot + i as u16, false);
        }
        Ok(slot)
    }

    // ------------------------------------------------------------ names

    fn std_meaning(&self, unit: usize, n: &str) -> Option<Value> {
        self.units[unit].consts.get(n).cloned().or_else(|| self.it.lookup_std(n))
    }

    #[inline(never)]
    fn match_one(&self, ctx: &Ctx<'p>, n: &str) -> Option<Res> {
        if let Some(l) = ctx.find_local(n) {
            return Some(Res::Local(l.clone()));
        }
        if let Some(g) = self.units[ctx.unit].globals.get(n) {
            let alt = if g.func.is_none() { self.std_meaning(ctx.unit, n) } else { None };
            return Some(Res::Global { g: g.clone(), name: n.to_string(), alt });
        }
        self.std_meaning(ctx.unit, n).map(Res::Const)
    }

    fn lib_member(&self, name: &str) -> bool {
        crate::pylib::registry().modules.iter().any(|m| m.member(name).is_some())
    }

    /// The reference rule of the tree interpreter: exact spelling, then the `ال` alternatives.
    #[inline(never)]
    fn resolve(&self, ctx: &Ctx<'p>, name: &str) -> CR<Option<Res>> {
        let mut first: Option<Res> = None;
        for n in cands(name) {
            let m = self.match_one(ctx, &n);
            match (&first, m) {
                (None, Some(r)) => first = Some(r),
                // the first spelling is a top-level variable that may still be unset when read:
                // the tree interpreter would then try the next spelling, which we do not model
                (Some(Res::Global { g, .. }), Some(_)) if g.func.is_none() => return no("ambiguous spelling of a global"),
                _ => {}
            }
        }
        // like the tree interpreter: a word like `مضروب` with no meaning of the program's is its built-in
        if first.is_none() {
            first = crate::parser::late_builtin(name).and_then(|f| self.std_meaning(ctx.unit, f)).map(Res::Const);
        }
        Ok(first)
    }

    /// Pushes the value a resolved name holds (a plain lookup: a parameterless function is not called).
    #[inline(never)]
    fn load_res(&mut self, ctx: &mut Ctx<'p>, res: &Res, span: Span) -> CR<()> {
        match res {
            Res::Local(l) => {
                if l.frozen && !ctx.no_frozen {
                    // the frozen value; or, when the global was not defined yet when the lambda was made, the live one
                    let j = self.emit(ctx, Op::LoadFrozen { slot: l.slot, skip: 0 }, span);
                    ctx.no_frozen = true;
                    let r = self.resolve(ctx, &l.name);
                    ctx.no_frozen = false;
                    match r? {
                        Some(r) => self.load_res(ctx, &r, span)?,
                        None => self.fail(ctx, Fail::Undefined { name: l.name.clone(), span, assign: false }, span),
                    }
                    let h = self.here(ctx);
                    self.patch(ctx, j, h);
                } else {
                    self.emit(ctx, Op::LoadLocal(l.slot), span);
                }
            }
            Res::Global { g, alt, name } => match (g.func, alt) {
                (Some(chunk), _) => {
                    self.emit(ctx, Op::FnValue(chunk as u32), span);
                }
                (None, Some(v)) => {
                    if matches!(v, Value::Builtin(b) if stdlib::mutating_place(b.name).is_some()) {
                        return no("top-level variable with the name of an in-out builtin");
                    }
                    let c = self.const_idx(v.clone());
                    self.out.alts.push((g.idx, c));
                    self.emit(ctx, Op::LoadGlobalOr(self.out.alts.len() as u32 - 1), span);
                }
                (None, None) => {
                    if self.uses_pylib && self.lib_member(name) {
                        let id = Ident { name: name.clone(), span };
                        let s = self.py_site(&id, String::new(), span, 0, Known::Global(g.idx, false), Known::No, &[], span);
                        self.emit(ctx, Op::PyGlobal(s as u32), span);
                    } else {
                        self.emit(ctx, Op::LoadGlobal(g.idx), span);
                    }
                }
            },
            Res::Const(v) => self.konst(ctx, v.clone(), span),
        }
        Ok(())
    }

    #[inline(never)]
    fn name_expr(&mut self, ctx: &mut Ctx<'p>, id: &Ident, e: &Expr) -> CR<()> {
        let Some(res) = self.resolve(ctx, &id.name)? else {
            if crate::pylib::registry().modules.iter().any(|m| m.member(&id.name).is_some()) {
                // a constant / parameterless function of a library, once that library is imported
                let s = self.py_site(id, String::new(), id.span, 0, Known::No, Known::No, &[], e.span);
                self.emit(ctx, Op::PyName(s as u32), id.span);
                return Ok(());
            }
            self.fail(ctx, Fail::Undefined { name: id.name.clone(), span: id.span, assign: false }, id.span);
            return Ok(());
        };
        if ctx.unit != 0 && self.hidden.iter().any(|h| h.0 == ctx.unit && h.1 == id.name) {
            // under another name it would be exported from the module
            return no("name of `خطر` used as a value in a module");
        }
        match &res {
            Res::Global { g, .. } if g.func.is_some() => {
                let chunk = g.func.unwrap_or(0);
                if self.heads[chunk].params.is_empty() {
                    self.emit(ctx, Op::Call(chunk as u32), e.span);
                } else if self.heads[chunk].inout {
                    return no("in-out function used as a value");
                } else {
                    self.emit(ctx, Op::FnValue(chunk as u32), e.span);
                }
                return Ok(());
            }
            Res::Const(Value::Builtin(b)) if stdlib::mutating_place(b.name).is_some() => return no("in-out builtin used as a value"),
            _ => {}
        }
        let meta = res.meta();
        if matches!(&meta, Some(m) if m.inout && !m.zero) {
            return no("in-out function used as a value");
        }
        self.load_res(ctx, &res, id.span)?;
        #[cfg(moves)]
        if let Some(&rewritten) = ctx.takes.get(&(e as *const Expr)) {
            // only the function's own local, and in the main program a global the statement writes again: a function
            // that reads a global before declaring a local of that name must leave it
            let own = matches!(&res, Res::Local(l) if !l.outer && !l.frozen);
            let global = rewritten && ctx.is_main;
            match ctx.code.last_mut() {
                Some(op @ &mut Op::LoadLocal(s)) if own => *op = Op::TakeLocal(s),
                Some(op @ &mut Op::LoadGlobal(g)) if global => *op = Op::TakeGlobal(g),
                _ => {}
            }
        }
        if matches!(&meta, Some(m) if m.zero) {
            // a parameterless function is called when its name is read
            let s = self.call_site(Value::Unit, 0, &[], e.span, e.span, false);
            self.emit(ctx, Op::CallValue(s), e.span);
        }
        Ok(())
    }

    // ------------------------------------------------------------ statements

    /// Statements of one block, after hoisting its nested functions (the tree interpreter's `exec_flow`).
    fn stmts_hoisted(&mut self, ctx: &mut Ctx<'p>, stmts: &'p [Stmt]) -> CR<()> {
        if !ctx.at_root() {
            if stmts.iter().any(|s| matches!(s.kind, StmtKind::Type(_) | StmtKind::Enum(_))) {
                return no("type or enum defined inside a function or block");
            }
            let fns: Vec<(usize, &'p FnDef)> = stmts.iter().enumerate().filter_map(|(k, s)| if let StmtKind::Fn(d) = &s.kind { Some((k, d)) } else { None }).collect();
            if !fns.is_empty() {
                let scope_idx = ctx.scopes.len() - 1;
                let mut made: Vec<Nested<'p>> = Vec::new();
                for (k, d) in &fns {
                    let chunk = self.register_fn(d, ctx.unit, false)?;
                    let slot = self.declare(ctx, &d.name.name, false)?;
                    if let Some(l) = ctx.scopes.last_mut().and_then(|s| s.last_mut()) {
                        l.meta = Some(Self::fn_meta(d));
                    }
                    let rc = self.it.rc_fn(d);
                    self.out.closure_sites.push(ClosureSite { chunk: chunk as u32, name: d.name.name.clone(), kind: CKind::Def(rc), caps: Vec::new(), target: slot });
                    let site = self.out.closure_sites.len() as u32 - 1;
                    self.emit(ctx, Op::MakeClosure(site), d.span);
                    self.emit(ctx, Op::StoreLocal(slot), d.span);
                    // is the function reachable before its definition statement? (names mentioned before it, and the
                    // sibling functions those names lead to)
                    let mut before = Vec::new();
                    stmt_names(&stmts[..*k], &mut before);
                    let mut reach: Vec<String> = before.iter().flat_map(|n| cands(n)).collect();
                    let mut grew = true;
                    while grew {
                        grew = false;
                        for (_, sib) in &fns {
                            if reach.contains(&sib.name.name) {
                                let mut inner = Vec::new();
                                fn_names(sib, &mut inner);
                                for n in inner.iter().flat_map(|n| cands(n)) {
                                    if !reach.contains(&n) {
                                        reach.push(n);
                                        grew = true;
                                    }
                                }
                            }
                        }
                    }
                    let used_before = reach.contains(&d.name.name);
                    made.push(Nested { def: d, chunk, slot, hoist_site: site, scope_idx, hoist_len: 0, used_before });
                }
                let hoist_len = ctx.scopes[scope_idx].len();
                for mut n in made {
                    self.emit(ctx, Op::SetCaptures(n.hoist_site), n.def.span);
                    n.hoist_len = hoist_len;
                    ctx.nested.push(n);
                }
            }
        }
        for s in stmts {
            self.stmt(ctx, s)?;
        }
        Ok(())
    }

    /// The definition statement of a nested function is reached: its captures are now final (`refresh_fn`).
    #[inline(never)]
    fn nested_fn(&mut self, ctx: &mut Ctx<'p>, d: &'p FnDef) -> CR<()> {
        let Some(k) = ctx.nested.iter().position(|n| std::ptr::eq(n.def, d)) else { return no("internal: nested function not hoisted") };
        let n = ctx.nested.remove(k);
        let mut names = Vec::new();
        fn_names(d, &mut names);
        let mut all: Vec<String> = names.iter().flat_map(|x| cands(x)).collect();
        crate::small_sort::sort_small(&mut all, |a, b| a.cmp(b));
        all.dedup();
        let (mut caps, mut now, mut at_hoist) = (Vec::new(), Vec::new(), Vec::new());
        let mut later = false;
        for name in all {
            let Some(l) = ctx.find_local(&name) else { continue };
            if l.frozen {
                return no("nested function inside a lambda's frozen scope");
            }
            // was this local already there when the block started?
            let pos = ctx.scopes.iter().enumerate().find_map(|(si, sc)| sc.iter().position(|x| x.slot == l.slot && x.name == l.name).map(|p| (si, p)));
            let early = match pos {
                Some((si, p)) => si < n.scope_idx || (si == n.scope_idx && p < n.hoist_len),
                None => false,
            };
            later |= !early;
            caps.push(Local { name: name.clone(), slot: 0, mutable: false, outer: true, meta: l.meta.clone(), frozen: false, free: l.free });
            now.push(Cap { name: name.clone(), src: CapSrc::Local(l.slot) });
            at_hoist.push(Cap { name, src: if early { CapSrc::Local(l.slot) } else { CapSrc::Unset } });
        }
        if later && n.used_before {
            return no("nested function used before its definition captures a later local");
        }
        self.out.closure_sites[n.hoist_site as usize].caps = at_hoist;
        // only when the name still means this function (not shadowed since)
        if ctx.find_local(&d.name.name).map(|l| l.slot) == Some(n.slot) {
            let rc = self.it.rc_fn(d);
            self.out.closure_sites.push(ClosureSite { chunk: n.chunk as u32, name: d.name.name.clone(), kind: CKind::Def(rc), caps: now, target: n.slot });
            self.emit(ctx, Op::SetCaptures(self.out.closure_sites.len() as u32 - 1), d.span);
        }
        self.heads[n.chunk].ncaps = caps.len();
        self.todo.push(Todo { chunk: n.chunk, unit: ctx.unit, body: Body::Def(d), recv: None, caps });
        Ok(())
    }

    #[inline(never)]
    fn block(&mut self, ctx: &mut Ctx<'p>, stmts: &'p [Stmt]) -> CR<()> {
        let saved = ctx.next_slot;
        ctx.scopes.push(Vec::new());
        let r = self.stmts_hoisted(ctx, stmts);
        ctx.scopes.pop();
        let top = std::mem::replace(&mut ctx.next_slot, saved);
        r?;
        // only what this block declared itself: inner blocks emptied theirs, and the loops cover what a jump skips
        if let Some(last) = stmts.last() {
            self.clear(ctx, saved, top, last.span);
        }
        Ok(())
    }

    /// Empties slots `from..to`, if there are any.
    fn clear(&mut self, ctx: &mut Ctx<'p>, from: usize, to: usize, span: Span) {
        // a variable that only ever holds numbers or booleans has nothing to let go of
        let mut i = from;
        while i < to {
            if ctx.is_number(i) {
                i += 1;
                continue;
            }
            let start = i;
            while i < to && !ctx.is_number(i) {
                i += 1;
            }
            self.emit(ctx, Op::Clear { from: start as u16, n: (i - start) as u16 }, span);
        }
    }

    #[inline(never)]
    fn stmt(&mut self, ctx: &mut Ctx<'p>, st: &'p Stmt) -> CR<()> {
        match &st.kind {
            StmtKind::Bind { mutable, name, ty, value } => {
                self.expr(ctx, value)?;
                if let Some(t) = ty {
                    self.check_type(ctx.unit, Some(ctx), t)?;
                    self.out.coerce_sites.push(CoerceSite { ty: t.clone(), what: format!("المتغير «{}»", name.name), span: value.span, slot: 0, idx: 0, nparams: 0 });
                    self.emit(ctx, Op::Coerce(self.out.coerce_sites.len() as u32 - 1), st.span);
                }
                if ctx.at_root() {
                    let Some(g) = self.units[ctx.unit].globals.get(&name.name) else { return no("internal: global not declared") };
                    let idx = g.idx;
                    self.emit(ctx, Op::StoreGlobal(idx), st.span);
                } else {
                    let slot = self.declare(ctx, &name.name, *mutable)?;
                    self.emit(ctx, Op::StoreLocal(slot), st.span);
                }
            }
            StmtKind::Assign { target, op, value } => self.assign(ctx, st, target, *op, value)?,
            StmtKind::Expr(e) => {
                self.expr(ctx, e)?;
                self.emit(ctx, Op::Pop, st.span);
            }
            StmtKind::If { branches, else_block } => {
                let mut ends = Vec::new();
                let n = branches.len();
                for (i, (c, b)) in branches.iter().enumerate() {
                    self.expr(ctx, c)?;
                    let jf = self.emit(ctx, Op::JumpIfFalse(0), c.span);
                    self.block(ctx, b)?;
                    if i + 1 < n || else_block.is_some() {
                        ends.push(self.emit(ctx, Op::Jump(0), st.span));
                    }
                    let h = self.here(ctx);
                    self.patch(ctx, jf, h);
                }
                if let Some(b) = else_block {
                    self.block(ctx, b)?;
                }
                let h = self.here(ctx);
                for j in ends {
                    self.patch(ctx, j, h);
                }
            }
            StmtKind::While { cond, body, .. } => {
                let top = self.here(ctx);
                self.expr(ctx, cond)?;
                let jf = self.emit(ctx, Op::JumpIfFalse(0), cond.span);
                let saved = ctx.next_slot;
                let outer = std::mem::replace(&mut ctx.max_slots, saved);
                ctx.loops.push(LoopCtx { top, breaks: Vec::new(), keep: saved });
                let r = self.block(ctx, body);
                let lp = ctx.loops.pop().expect("loop");
                let high = std::mem::replace(&mut ctx.max_slots, outer);
                ctx.max_slots = outer.max(high);
                r?;
                self.emit(ctx, Op::Jump(top), st.span);
                let h = self.here(ctx);
                self.patch(ctx, jf, h);
                let left = !lp.breaks.is_empty();
                for b in lp.breaks {
                    self.patch(ctx, b, h);
                }
                if left {
                    self.clear(ctx, saved, high, st.span);
                }
            }
            StmtKind::For { var, iter, body, .. } => self.for_loop(ctx, var, iter, body, st.span)?,
            StmtKind::Break => {
                if ctx.loops.is_empty() {
                    self.fail(ctx, Fail::BreakOutside { span: st.span, kw: w!(kw.break) }, st.span);
                } else {
                    let j = self.emit(ctx, Op::Jump(0), st.span);
                    ctx.loops.last_mut().expect("loop").breaks.push(j);
                }
            }
            StmtKind::Continue => {
                if ctx.loops.is_empty() {
                    self.fail(ctx, Fail::BreakOutside { span: st.span, kw: w!(kw.continue) }, st.span);
                } else {
                    let lp = ctx.loops.last().expect("loop");
                    let (top, keep) = (lp.top, lp.keep);
                    self.clear(ctx, keep, ctx.next_slot, st.span);
                    self.emit(ctx, Op::Jump(top), st.span);
                }
            }
            StmtKind::Return(e) => {
                if ctx.is_main {
                    self.fail(ctx, Fail::ReturnOutside { span: st.span }, st.span);
                } else {
                    match (e, ctx.ret_jumps.is_some()) {
                        (Some(e), false) => {
                            self.expr(ctx, e)?;
                            self.emit(ctx, Op::Ret, st.span);
                        }
                        (None, false) => {
                            self.emit(ctx, Op::RetUnit, st.span);
                        }
                        (e, true) => {
                            match e {
                                Some(e) => self.expr(ctx, e)?,
                                None => self.konst(ctx, Value::Unit, st.span),
                            }
                            let j = self.emit(ctx, Op::Jump(0), st.span);
                            if let Some(v) = ctx.ret_jumps.as_mut() {
                                v.push(j);
                            }
                        }
                    }
                }
            }
            StmtKind::Fn(d) => {
                if !ctx.at_root() {
                    self.nested_fn(ctx, d)?;
                }
            }
            StmtKind::Type(_) | StmtKind::Enum(_) => {
                if !ctx.at_root() {
                    return no("type or enum defined inside a function or block");
                }
            }
            StmtKind::Match { scrutinee, arms } => self.match_stmt(ctx, st, scrutinee, arms)?,
            StmtKind::Use { path } => self.use_stmt(ctx, path, st.span)?,
            StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
        Ok(())
    }

    #[inline(never)]
    /// `س = س + ...` on a plain variable that may change: one instruction that adds in place (and joins text onto the
    /// variable's own buffer, which makes a loop of joins linear). The right-hand side must not mention the variable, so
    /// nothing it runs can change it between the read and the write.
    fn add_assign(&mut self, ctx: &mut Ctx<'p>, st: &'p Stmt, target: &'p Expr, value: &'p Expr) -> CR<bool> {
        let (ExprKind::Name(id), ExprKind::Binary { op: BinOp::Add, left, right }) = (&target.kind, &value.kind) else { return Ok(false) };
        if !matches!(&left.kind, ExprKind::Name(l) if l.name == id.name) || expr_mentions(right, &id.name) {
            return Ok(false);
        }
        let spans = [value.span, left.span, right.span];
        match self.resolve(ctx, &id.name)? {
            Some(Res::Local(l)) if l.mutable && !l.outer && !l.frozen && l.meta.is_none() => {
                self.expr(ctx, right)?;
                let site = self.out.bin_sites.len() as u32;
                self.out.bin_sites.push(spans);
                self.emit(ctx, Op::AddLocal { slot: l.slot, site }, st.span);
                Ok(true)
            }
            Some(Res::Global { g, alt: None, name }) if ctx.is_main && g.mutable && g.func.is_none() && g.meta.is_none() => {
                if (self.uses_pylib || self.late_pylib) && self.lib_member(&name) {
                    return Ok(false);
                }
                // the read of the variable comes first: when the right-hand side can fail or print, check it before
                let pure = match &right.kind {
                    ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
                    ExprKind::Str(parts) => parts.iter().all(|p| matches!(p, StrPart::Text(_))),
                    ExprKind::Name(r) => matches!(self.resolve(ctx, &r.name)?, Some(Res::Local(x)) if !x.frozen && x.meta.is_none()),
                    _ => false,
                };
                if !pure {
                    self.emit(ctx, Op::CheckGlobal(g.idx), left.span);
                }
                self.expr(ctx, right)?;
                self.out.add_sites.push((g.idx, spans));
                self.emit(ctx, Op::AddGlobal(self.out.add_sites.len() as u32 - 1), st.span);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    #[inline(never)]
    fn assign(&mut self, ctx: &mut Ctx<'p>, st: &'p Stmt, target: &'p Expr, op: AssignOp, value: &'p Expr) -> CR<()> {
        if op == AssignOp::Set && self.add_assign(ctx, st, target, value)? {
            return Ok(());
        }
        self.expr(ctx, value)?;
        let bop = match op {
            AssignOp::Set => None,
            AssignOp::Add => Some(BinOp::Add),
            AssignOp::Sub => Some(BinOp::Sub),
            AssignOp::Mul => Some(BinOp::Mul),
            AssignOp::Div => Some(BinOp::Div),
        };
        let spans = [st.span, target.span, value.span];
        match &target.kind {
            ExprKind::Name(id) => {
                let res = self.resolve(ctx, &id.name)?;
                if let Some(b) = bop {
                    // the old value is a plain lookup of the name, read after the right-hand side
                    match &res {
                        None => self.fail(ctx, Fail::Undefined { name: id.name.clone(), span: id.span, assign: true }, st.span),
                        Some(Res::Global { g, alt: None, .. }) if g.func.is_none() => {
                            self.emit(ctx, Op::AssignRead(g.idx), id.span);
                        }
                        Some(r) => self.load_res(ctx, r, id.span)?,
                    }
                    self.emit(ctx, Op::Swap, st.span);
                    self.bin_emit(ctx, b, spans);
                }
                match res {
                    Some(Res::Local(l)) => {
                        if l.outer {
                            self.fail(ctx, Fail::Outer { name: l.name, span: id.span }, st.span);
                        } else if l.mutable {
                            self.emit(ctx, Op::StoreLocal(l.slot), st.span);
                        } else {
                            let recv = ctx.recv.as_deref() == Some(l.name.as_str());
                            self.fail(ctx, Fail::Immut { name: l.name, span: id.span, method: None, mutate: false, recv }, st.span);
                        }
                    }
                    Some(Res::Global { g, name, .. }) => {
                        if !ctx.is_main {
                            self.fail(ctx, Fail::Outer { name, span: id.span }, st.span);
                        } else if g.mutable && g.func.is_none() {
                            self.emit(ctx, Op::AssignGlobal(g.idx), id.span);
                        } else {
                            self.fail(ctx, Fail::Immut { name, span: id.span, method: None, mutate: false, recv: false }, st.span);
                        }
                    }
                    None | Some(Res::Const(_)) => self.fail(ctx, Fail::Undefined { name: id.name.clone(), span: id.span, assign: true }, st.span),
                }
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } | ExprKind::Call { .. } if is_place_expr(target) => {
                let p = self.place(ctx, target, false, None, false, st.span)?;
                let read = match bop {
                    None => ReadRef::Undefined,
                    Some(_) => {
                        let Some(root) = Self::place_root_ident(target) else { return no("internal: place root") };
                        match self.resolve(ctx, &root.name)? {
                            None => ReadRef::Undefined,
                            Some(Res::Local(l)) => {
                                if l.frozen {
                                    return no("compound assignment through a frozen capture");
                                }
                                ReadRef::Local(l.slot)
                            }
                            Some(Res::Global { g, alt, .. }) => match (g.func, alt) {
                                (Some(_), _) => return no("compound assignment through a function name"),
                                (None, Some(v)) => {
                                    let c = self.const_idx(v);
                                    self.out.alts.push((g.idx, c));
                                    ReadRef::GlobalOr(self.out.alts.len() as u32 - 1)
                                }
                                (None, None) => ReadRef::Global(g.idx),
                            },
                            Some(Res::Const(v)) => ReadRef::Const(self.const_idx(v)),
                        }
                    }
                };
                self.out.assign_sites.push(AssignSite { place: p, op: bop.map(|b| (b, spans)), read });
                self.emit(ctx, Op::PlaceAssign(self.out.assign_sites.len() as u32 - 1), st.span);
            }
            _ => self.fail(ctx, Fail::Target { span: target.span }, st.span),
        }
        Ok(())
    }

    fn place_root_ident(e: &'p Expr) -> Option<&'p Ident> {
        match &e.kind {
            ExprKind::Name(id) => Some(id),
            ExprKind::Field { object, .. } | ExprKind::Index { object, .. } => Self::place_root_ident(object),
            ExprKind::Call { args, .. } if args.len() == 1 => Self::place_root_ident(&args[0].value),
            _ => None,
        }
    }

    /// The root of a place as `locate_root` of the tree interpreter sees it: the slot, or the error it gives.
    #[inline(never)]
    fn place_root(&mut self, ctx: &Ctx<'p>, root: &Ident, mutate: bool, method: Option<&str>) -> CR<Result<PlaceRef, u32>> {
        let method = method.map(|m| m.to_string());
        Ok(match self.resolve(ctx, &root.name)? {
            Some(Res::Local(l)) => {
                if l.outer {
                    Err(self.fail_idx(Fail::Outer { name: l.name, span: root.span }))
                } else if l.mutable {
                    Ok(PlaceRef::Local(l.slot))
                } else {
                    let recv = ctx.recv.as_deref() == Some(l.name.as_str());
                    Err(self.fail_idx(Fail::Immut { name: l.name, span: root.span, method, mutate, recv }))
                }
            }
            Some(Res::Global { g, name, .. }) => {
                if !ctx.is_main {
                    Err(self.fail_idx(Fail::Outer { name, span: root.span }))
                } else if g.mutable && g.func.is_none() {
                    Ok(PlaceRef::Global(g.idx))
                } else {
                    Err(self.fail_idx(Fail::Immut { name, span: root.span, method, mutate, recv: false }))
                }
            }
            None | Some(Res::Const(_)) => Err(self.fail_idx(Fail::Undefined { name: root.name.clone(), span: root.span, assign: true })),
        })
    }

    /// Compiles the index expressions of a place (onto the stack, or into hidden locals) and records the place.
    #[inline(never)]
    fn place(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, mutate: bool, method: Option<&str>, hidden: bool, span: Span) -> CR<u32> {
        let mut links: Vec<Link<'p>> = Vec::new();
        let mut cur = e;
        let root = loop {
            match &cur.kind {
                ExprKind::Field { object, name } => {
                    links.push(Link::Field(name));
                    cur = object;
                }
                ExprKind::Index { object, index } => {
                    links.push(Link::Index(index));
                    cur = object;
                }
                ExprKind::Call { callee, args } if args.len() == 1 && args[0].name.is_none() => match &callee.kind {
                    ExprKind::Name(f) => {
                        links.push(Link::Field(f));
                        cur = &args[0].value;
                    }
                    _ => return no("internal: place shape"),
                },
                ExprKind::Name(id) => break id,
                _ => return no("internal: place shape"),
            }
        };
        links.reverse();
        let nidx = links.iter().filter(|l| matches!(l, Link::Index(_))).count();
        let h = if hidden && nidx > 0 { Some(self.hidden(ctx, nidx)?) } else { None };
        let mut steps = Vec::with_capacity(links.len());
        let mut k = 0u16;
        for l in links {
            match l {
                Link::Field(n) => steps.push(StepT::Field(n.name.clone(), n.span)),
                Link::Index(ix) => {
                    self.expr(ctx, ix)?;
                    if let Some(h) = h {
                        self.emit(ctx, Op::StoreLocal(h + k), ix.span);
                    }
                    k += 1;
                    steps.push(StepT::Index(ix.span));
                }
            }
        }
        let write = self.place_root(ctx, root, mutate, method)?;
        self.out.place_sites.push(PlaceSite { write, steps, nidx: nidx as u16, hidden: h, span, root_name: root.name.clone(), root_span: root.span });
        Ok(self.out.place_sites.len() as u32 - 1)
    }

    #[inline(never)]
    fn match_stmt(&mut self, ctx: &mut Ctx<'p>, st: &'p Stmt, scrutinee: &'p Expr, arms: &'p [MatchArm]) -> CR<()> {
        let saved = ctx.next_slot;
        let outer = std::mem::replace(&mut ctx.max_slots, saved);
        let h = self.hidden(ctx, 1)?;
        self.expr(ctx, scrutinee)?;
        self.emit(ctx, Op::StoreLocal(h), st.span);
        let mut ends = Vec::new();
        for arm in arms {
            let mut names = Vec::new();
            self.pattern_binds(ctx, &arm.pattern, &mut names)?;
            let arm_saved = ctx.next_slot;
            ctx.scopes.push(Vec::new());
            let first = ctx.next_slot as u16;
            for n in &names {
                self.declare(ctx, n, false)?;
            }
            self.out.match_sites.push(MatchSite { pattern: arm.pattern.clone(), scrut: h, first, nbinds: names.len() as u16, next: 0 });
            let site = self.out.match_sites.len() - 1;
            self.emit(ctx, Op::MatchArm(site as u32), arm.span);
            let r = self.stmts_hoisted(ctx, &arm.body);
            ctx.scopes.pop();
            ctx.next_slot = arm_saved;
            r?;
            ends.push(self.emit(ctx, Op::Jump(0), arm.span));
            self.out.match_sites[site].next = self.here(ctx);
        }
        self.emit(ctx, Op::MatchFail(h), scrutinee.span.to(st.span));
        let end = self.here(ctx);
        for j in ends {
            self.patch(ctx, j, end);
        }
        let high = std::mem::replace(&mut ctx.max_slots, outer);
        ctx.max_slots = outer.max(high);
        self.clear(ctx, saved, high, st.span);
        ctx.next_slot = saved;
        Ok(())
    }

    /// The names a pattern binds, in the order `match_pattern` pushes them. A bare name is a variant or a new binding
    /// depending on the registry of variants, which is fixed for the run (enums live at the top of the main program).
    #[inline(never)]
    fn pattern_binds(&self, ctx: &Ctx<'p>, p: &Pattern, out: &mut Vec<String>) -> CR<()> {
        match p {
            Pattern::Name(id) => {
                if id.name == "_" {
                    return Ok(());
                }
                match self.it.variants.get(&id.name) {
                    Some(c) if !c.is_empty() => {
                        if self.it.find_variant(&id.name).is_none() {
                            return no("variant name of several enums in a pattern");
                        }
                    }
                    _ => out.push(id.name.clone()),
                }
            }
            Pattern::List(pats, _) => {
                for x in pats {
                    self.pattern_binds(ctx, x, out)?;
                }
            }
            Pattern::Ctor { path, args, .. } => {
                if path.len() >= 2 {
                    // `match_pattern` looks the enum up by name in the VM's frame: only where that is what the name means
                    match self.resolve(ctx, &path[0].name)? {
                        Some(Res::Const(Value::EnumType(info))) if ctx.unit == 0 && info.variants.iter().any(|v| v.name == path[1].name) => {}
                        _ => return no("qualified variant the compiler cannot resolve"),
                    }
                } else {
                    let known = path.first().map_or(false, |h| self.it.find_variant(&h.name).is_some());
                    if !known {
                        return no("unknown or ambiguous variant in a pattern");
                    }
                }
                for x in args {
                    self.pattern_binds(ctx, x, out)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    #[inline(never)]
    fn for_loop(&mut self, ctx: &mut Ctx<'p>, var: &'p Ident, iter: &'p Expr, body: &'p [Stmt], span: Span) -> CR<()> {
        let saved = ctx.next_slot;
        let range = match &iter.kind {
            ExprKind::Call { callee, args } if args.len() == 2 => match &callee.kind {
                ExprKind::Name(id) => crate::parser::range_direction(&id.name).map(|down| (&args[0].value, &args[1].value, down)),
                _ => None,
            },
            _ => None,
        };
        let (top, exit_at, setup);
        if let Some((a, b, down)) = range {
            let h = self.hidden(ctx, 3)?;
            // the counters of a range are numbers
            for i in 0..3 {
                ctx.set_number(h + i, true);
            }
            self.expr(ctx, a)?;
            self.emit(ctx, Op::RangeArg, a.span);
            self.emit(ctx, Op::StoreLocal(h), span);
            self.expr(ctx, b)?;
            self.emit(ctx, Op::RangeArg, b.span);
            self.emit(ctx, Op::StoreLocal(h + 1), span);
            setup = Some(self.emit(ctx, Op::RangeSetup { h, exit: 0, down }, span));
            top = self.here(ctx);
            exit_at = self.emit(ctx, Op::RangeNext { h, exit: 0 }, span);
        } else {
            let h = self.hidden(ctx, 2)?;
            self.expr(ctx, iter)?;
            self.emit(ctx, Op::IterInit(h), iter.span);
            setup = None;
            top = self.here(ctx);
            exit_at = self.emit(ctx, Op::IterNext { h, exit: 0 }, span);
        }
        ctx.scopes.push(Vec::new());
        let slot = self.declare(ctx, &var.name, true)?;
        self.emit(ctx, Op::StoreLocal(slot), span);
        let outer = std::mem::replace(&mut ctx.max_slots, ctx.next_slot);
        let round = ctx.next_slot;
        ctx.loops.push(LoopCtx { top, breaks: Vec::new(), keep: round });
        let r = self.stmts_hoisted(ctx, body);
        let lp = ctx.loops.pop().expect("loop");
        ctx.scopes.pop();
        let declared = ctx.next_slot;
        let high = std::mem::replace(&mut ctx.max_slots, outer);
        ctx.max_slots = outer.max(high);
        r?;
        // the loop variable is written anew by the next round; the rest of the round is dropped now
        self.clear(ctx, round, declared, span);
        self.emit(ctx, Op::Jump(top), span);
        let h = self.here(ctx);
        self.patch(ctx, exit_at, h);
        if let Some(s) = setup {
            self.patch(ctx, s, h);
        }
        let left = !lp.breaks.is_empty();
        for b in lp.breaks {
            self.patch(ctx, b, h);
        }
        // the iterator, the variable, and what a `توقف` left behind (a range's counters are numbers: nothing holds on)
        if range.is_none() {
            self.clear(ctx, saved, high, span);
        } else if left {
            self.clear(ctx, round, high, span);
        }
        ctx.next_slot = saved;
        Ok(())
    }

    // ------------------------------------------------------------ expressions

    fn expr(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr) -> CR<()> {
        match &e.kind {
            ExprKind::BigInt(b) => match crate::num::parse_int(b) {
                Some(v) => self.konst(ctx, v, e.span),
                None => return no("integer literal over the size limit"),
            },
            ExprKind::Int(i) => {
                if let Ok(s) = i32::try_from(*i) {
                    self.emit(ctx, Op::PushInt(s), e.span);
                } else {
                    self.konst(ctx, Value::Int(*i), e.span);
                }
            }
            ExprKind::Float(f) => self.konst(ctx, Value::Float(*f), e.span),
            ExprKind::Bool(b) => {
                self.emit(ctx, if *b { Op::PushTrue } else { Op::PushFalse }, e.span);
            }
            ExprKind::Str(parts) => self.string(ctx, parts, e.span)?,
            ExprKind::Name(id) => self.name_expr(ctx, id, e)?,
            ExprKind::List(items) => {
                for it in items {
                    self.expr(ctx, it)?;
                }
                self.emit(ctx, Op::MakeList(items.len() as u32), e.span);
            }
            ExprKind::Dict(pairs) => {
                for (k, v) in pairs {
                    self.expr(ctx, k)?;
                    self.emit(ctx, Op::KeyCheck, k.span);
                    self.expr(ctx, v)?;
                }
                self.emit(ctx, Op::MakeDict(pairs.len() as u32), e.span);
            }
            ExprKind::Unary { op, expr } => {
                self.expr(ctx, expr)?;
                match op {
                    UnaryOp::Neg => self.emit(ctx, Op::Neg, e.span),
                    UnaryOp::Not => self.emit(ctx, Op::Not, expr.span),
                };
            }
            ExprKind::Binary { op, left, right } => self.binary(ctx, *op, left, right, e.span)?,
            ExprKind::Call { callee, args } => self.call(ctx, e, callee, args)?,
            ExprKind::Field { object, name } if name.name == crate::parser::FN_VALUE => {
                // only a top-level function with parameters: a value that is called when read (no parameters) is not
                // modelled by the compiled reads of variables, so the tree interpreter runs such a program
                let ExprKind::Name(id) = &object.kind else { return no("function value") };
                match self.resolve(ctx, &id.name)? {
                    Some(Res::Global { g, .. }) if g.func.map_or(false, |c| !self.heads[c].params.is_empty() && !self.heads[c].inout) => {
                        self.emit(ctx, Op::FnValue(g.func.unwrap_or(0) as u32), e.span);
                    }
                    _ => return no("function without parameters taken as a value"),
                }
            }
            ExprKind::Field { object, name } => {
                self.saw_field = true;
                self.expr(ctx, object)?;
                self.out.field_sites.push(FieldSite { name: name.clone(), span: e.span });
                self.emit(ctx, Op::GetField(self.out.field_sites.len() as u32 - 1), e.span);
            }
            ExprKind::Index { object, index } => {
                self.expr(ctx, object)?;
                self.expr(ctx, index)?;
                self.out.index_sites.push([e.span, index.span]);
                self.emit(ctx, Op::Index(self.out.index_sites.len() as u32 - 1), e.span);
            }
            ExprKind::Try(inner) => {
                self.expr(ctx, inner)?;
                self.out.try_sites.push(TrySite { span: e.span, inner: inner.span, land: u32::MAX });
                let s = self.out.try_sites.len() as u32 - 1;
                if !ctx.is_main {
                    ctx.try_sites.push(s);
                }
                self.emit(ctx, Op::Try(s), e.span);
            }
            ExprKind::Lambda { params, body } => self.lambda(ctx, params, body, e.span)?,
            ExprKind::Cond { cond, then, other } => self.cond_value(ctx, cond, then, other, e.span)?,
        }
        Ok(())
    }

    /// `a إذا c وإلا b`: the same jumps as the `إذا` statement; each branch leaves one value.
    #[inline(never)]
    fn cond_value(&mut self, ctx: &mut Ctx<'p>, cond: &'p Expr, then: &'p Expr, other: &'p Expr, span: Span) -> CR<()> {
        self.expr(ctx, cond)?;
        let jf = self.emit(ctx, Op::JumpIfFalse(0), cond.span);
        self.expr(ctx, then)?;
        let over = self.emit(ctx, Op::Jump(0), span);
        let h = self.here(ctx);
        self.patch(ctx, jf, h);
        self.expr(ctx, other)?;
        let h = self.here(ctx);
        self.patch(ctx, over, h);
        Ok(())
    }

    #[inline(never)]
    fn lambda(&mut self, ctx: &mut Ctx<'p>, params: &'p [Ident], body: &'p Expr, span: Span) -> CR<()> {
        if params.is_empty() {
            return no("lambda without parameters");
        }
        let def = self.it.rc_lambda(params, body);
        let pm: Vec<ParamMeta> =
            params.iter().map(|p| ParamMeta { prep: None, name: p.name.clone(), lit: None, has_default: false, default_span: p.span, deferred: false }).collect();
        // captured by value: the locals in scope that the body mentions...
        let mut all: Vec<String> = def.free.iter().flat_map(|x| cands(x)).collect();
        crate::small_sort::sort_small(&mut all, |a, b| a.cmp(b));
        all.dedup();
        let (mut caps, mut srcs) = (Vec::new(), Vec::new());
        for name in all {
            let Some(l) = ctx.find_local(&name) else { continue };
            caps.push(Local { name: name.clone(), slot: 0, mutable: false, outer: true, meta: l.meta.clone(), frozen: l.frozen, free: l.free });
            srcs.push(Cap { name, src: CapSrc::Local(l.slot) });
        }
        // ...and the mutable globals it uses, frozen at this moment
        // (where the global is what the name means here: a captured local of that name is nearer)
        let locals = caps.len();
        for n in &def.free {
            for s in cands(n) {
                let g = self.units[ctx.unit].globals.get(&s).filter(|g| g.mutable && g.func.is_none()).map(|g| g.idx);
                if let Some(c) = caps[..locals].iter().find(|c| c.name == s) {
                    if c.frozen && g.is_some() {
                        return no("lambda that captures a frozen global and the global itself");
                    }
                    break;
                }
                if let Some(idx) = g {
                    if !caps.iter().any(|c| c.name == s) {
                        caps.push(Local { name: s.clone(), slot: 0, mutable: false, outer: true, meta: None, frozen: true, free: false });
                        srcs.push(Cap { name: s, src: CapSrc::GlobalIfSet(idx) });
                    }
                    break;
                }
                if self.match_one(ctx, &s).is_some() {
                    break;
                }
            }
        }
        self.heads.push(Head { name: String::new(), params: pm, has_recv: false, ncaps: caps.len(), typed: false, inout: false, unit: ctx.unit, def: None });
        self.bodies.push(None);
        let chunk = self.heads.len() - 1;
        self.out.closure_sites.push(ClosureSite { chunk: chunk as u32, name: String::new(), kind: CKind::Lambda(def), caps: srcs, target: 0 });
        self.emit(ctx, Op::MakeClosure(self.out.closure_sites.len() as u32 - 1), span);
        self.todo.push(Todo { chunk, unit: ctx.unit, body: Body::Lambda(body), recv: None, caps });
        Ok(())
    }

    #[inline(never)]
    fn string(&mut self, ctx: &mut Ctx<'p>, parts: &'p [StrPart], span: Span) -> CR<()> {
        if let [StrPart::Text(t)] = parts {
            self.konst(ctx, Value::str(t), span);
            return Ok(());
        }
        let mut site = StrSite { parts: Vec::new(), exprs: 0 };
        for p in parts {
            match p {
                StrPart::Text(t) => site.parts.push(Some(Rc::from(t.as_str()))),
                StrPart::Expr(x) => {
                    self.expr(ctx, x)?;
                    site.parts.push(None);
                    site.exprs += 1;
                }
            }
        }
        let i = self.out.str_sites.len() as u32;
        self.out.str_sites.push(site);
        self.emit(ctx, Op::BuildStr(i), span);
        Ok(())
    }

    #[inline(never)]
    fn bin_emit(&mut self, ctx: &mut Ctx<'p>, op: BinOp, spans: [Span; 3]) {
        let site = self.out.bin_sites.len() as u32;
        self.out.bin_sites.push(spans);
        let o = match op {
            BinOp::Add => Op::Add(site),
            BinOp::Sub => Op::Sub(site),
            BinOp::Mul => Op::Mul(site),
            BinOp::Div => Op::Div(site),
            BinOp::IntDiv => Op::IntDiv(site),
            BinOp::Mod => Op::Mod(site),
            BinOp::Pow => Op::Pow(site),
            BinOp::Eq => Op::Eq(site),
            BinOp::NotEq => Op::NotEq(site),
            BinOp::Lt => Op::Lt(site),
            BinOp::LtEq => Op::LtEq(site),
            BinOp::Gt => Op::Gt(site),
            BinOp::GtEq => Op::GtEq(site),
            BinOp::In => Op::In(site),
            BinOp::And | BinOp::Or => unreachable!(),
        };
        self.emit(ctx, o, spans[0]);
    }

    #[inline(never)]
    fn binary(&mut self, ctx: &mut Ctx<'p>, op: BinOp, l: &'p Expr, r: &'p Expr, span: Span) -> CR<()> {
        if matches!(op, BinOp::And | BinOp::Or) {
            self.expr(ctx, l)?;
            let j = self.emit(ctx, if op == BinOp::And { Op::AndJump(0) } else { Op::OrJump(0) }, l.span);
            self.expr(ctx, r)?;
            self.emit(ctx, Op::AssertBool, r.span);
            let h = self.here(ctx);
            self.patch(ctx, j, h);
            return Ok(());
        }
        self.expr(ctx, l)?;
        self.expr(ctx, r)?;
        self.bin_emit(ctx, op, [span, l.span, r.span]);
        Ok(())
    }

    // ------------------------------------------------------------ calls

    /// True when the value of this expression can never be a struct / variant / module,
    /// so the `f x` receiver-field check can be skipped.
    fn never_receiver(e: &Expr) -> bool {
        matches!(
            e.kind,
            ExprKind::Int(_)
                | ExprKind::BigInt(_)
                | ExprKind::Float(_)
                | ExprKind::Bool(_)
                | ExprKind::Str(_)
                | ExprKind::List(_)
                | ExprKind::Dict(_)
                | ExprKind::Lambda { .. }
                | ExprKind::Unary { .. }
                | ExprKind::Binary { .. }
        )
    }

    fn first_pos(args: &[Arg]) -> Option<usize> {
        args.iter().position(|a| a.name.is_none())
    }

    #[inline(never)]
    fn call_site(&mut self, callee: Value, chunk: usize, args: &[Arg], span: Span, callee_span: Span, callee_first: bool) -> u32 {
        self.out.call_sites.push(CallSite {
            callee,
            chunk: chunk as u32,
            names: args.iter().map(|a| a.name.as_ref().map(|n| n.name.clone())).collect(),
            arg_spans: args.iter().map(|a| a.value.span).collect(),
            span,
            callee_span,
            callee_first,
        });
        self.out.call_sites.len() as u32 - 1
    }

    #[inline(never)]
    fn args(&mut self, ctx: &mut Ctx<'p>, args: &'p [Arg]) -> CR<()> {
        let py = ctx.py_pending.take();
        for (i, a) in args.iter().enumerate() {
            match py {
                Some((site, ai)) if ai == i => {
                    let j = self.emit(ctx, Op::PyModArg { site, skip: 0 }, a.value.span);
                    self.expr(ctx, &a.value)?;
                    let h = self.here(ctx);
                    self.patch(ctx, j, h);
                }
                _ => self.expr(ctx, &a.value)?,
            }
        }
        if let Some((site, _)) = py {
            ctx.py_jump = Some(self.emit(ctx, Op::PyExplicit { site, end: 0 }, Span::new(crate::span::FileId(0), 0, 0)));
        }
        Ok(())
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn py_site(&mut self, head: &Ident, m: String, m_span: Span, ai: usize, head_known: Known, m_free: Known, args: &[Arg], span: Span) -> usize {
        self.out.py_sites.push(PySite {
            module: None,
            native: false,
            head: head.clone(),
            m,
            m_span,
            ai: ai as u16,
            head_known,
            m_free,
            names: args.iter().map(|a| a.name.as_ref().map(|n| n.name.clone())).collect(),
            arg_spans: args.iter().map(|a| a.value.span).collect(),
            span,
        });
        self.out.py_sites.len() - 1
    }

    /// `f ... من M` where M is a name of a library of the Arabic name layer: whether it is the explicit library form
    /// depends on what is imported when the call runs (`py_explicit`).
    fn py_explicit_site(&mut self, ctx: &Ctx<'p>, head: &Ident, args: &'p [Arg], e: &Expr) -> CR<Option<(u16, usize)>> {
        let Some(ai) = args.iter().position(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from))) else { return Ok(None) };
        let ExprKind::Name(m) = &args[ai].value.kind else { return Ok(None) };
        if !crate::pylib::registry().modules.iter().any(|x| x.has_name(&m.name)) {
            return Ok(None);
        }
        let head_known = match self.resolve(ctx, &head.name)? {
            None => Known::No,
            Some(Res::Global { g, alt, .. }) if g.func.is_none() => Known::Global(g.idx, alt.is_some()),
            Some(_) => Known::Yes,
        };
        let is_mod = |v: &Value| matches!(v, Value::Module(_));
        let m_free = match self.resolve(ctx, &m.name)? {
            None => Known::Yes,
            Some(Res::Const(v)) => if is_mod(&v) { Known::Yes } else { Known::No },
            Some(Res::Global { g, alt, .. }) => {
                if g.func.is_some() {
                    Known::No
                } else {
                    Known::Global(g.idx, alt.as_ref().map_or(true, is_mod))
                }
            }
            Some(Res::Local(l)) => {
                if l.frozen {
                    return no("library name that is a frozen capture");
                }
                Known::Local(l.slot)
            }
        };
        let s = self.py_site(head, m.name.clone(), args[ai].value.span, ai, head_known, m_free, args, e.span);
        if s >= u16::MAX as usize {
            return no("too many library calls");
        }
        Ok(Some((s as u16, ai)))
    }

    /// `f x ...`: a field or method of x's type wins over the function `f` (`dispatch_on_receiver`). `skip` is the
    /// argument that is not on the stack (the place of an in-out builtin).
    #[inline(never)]
    fn recv_begin(&mut self, ctx: &mut Ctx<'p>, e: &Expr, head: &Ident, args: &'p [Arg], skip: Option<usize>) -> CR<Option<RecvPending<'p>>> {
        let Some(fp) = Self::first_pos(args) else { return Ok(None) };
        if Some(fp) == skip || Self::never_receiver(&args[fp].value) {
            return Ok(None);
        }
        let on: Vec<usize> = (0..args.len()).filter(|i| Some(*i) != skip).collect();
        let pos = on.iter().position(|&i| i == fp).unwrap_or(0);
        let arg = &args[fp].value;
        let (mut mutp, mut inline, mut deferred) = (MutRecv::NotPlace(arg.span), None, None);
        if is_place_expr(arg) {
            if place_has_index(arg) {
                inline = Some(arg);
            } else {
                let p = self.place(ctx, arg, true, Some(&head.name), true, e.span)?;
                match self.out.place_sites[p as usize].write {
                    Err(f) => mutp = MutRecv::Fail(f),
                    Ok(_) => deferred = Some(p),
                }
            }
        }
        if deferred.is_some() || inline.is_some() {
            mutp = MutRecv::At(0);
        }
        self.out.recv_sites.push(RecvSite {
            head: head.name.clone(),
            from_top: (on.len() - 1 - pos) as u16,
            nargs: on.len() as u16,
            normal: 0,
            names: on.iter().map(|&i| args[i].name.as_ref().map(|n| n.name.clone())).collect(),
            arg_spans: on.iter().map(|&i| args[i].value.span).collect(),
            span: e.span,
            mutp,
        });
        let site = self.out.recv_sites.len() - 1;
        self.emit(ctx, Op::Recv(site as u32), e.span);
        let jskip = self.emit(ctx, Op::Jump(0), e.span);
        self.out.recv_sites[site].normal = self.here(ctx);
        Ok(Some(RecvPending { site, jskip, inline, deferred }))
    }

    #[inline(never)]
    fn recv_end(&mut self, ctx: &mut Ctx<'p>, p: Option<RecvPending<'p>>, e: &Expr, head: &Ident) -> CR<()> {
        let Some(p) = p else { return Ok(()) };
        if let Some(arg) = p.inline {
            // the place has index expressions: they are evaluated again for the write-back, here
            let over = self.emit(ctx, Op::Jump(0), e.span);
            let entry = self.here(ctx);
            let ps = self.place(ctx, arg, true, Some(&head.name), true, e.span)?;
            match self.out.place_sites[ps as usize].write {
                Err(f) => {
                    self.emit(ctx, Op::Fail(f), e.span);
                }
                Ok(_) => {
                    self.emit(ctx, Op::RecvMut(p.site as u32), e.span);
                    self.emit(ctx, Op::PlaceStore(ps), e.span);
                }
            }
            self.out.recv_sites[p.site].mutp = MutRecv::At(entry);
            let h = self.here(ctx);
            self.patch(ctx, over, h);
        }
        let skip = self.here(ctx);
        self.patch(ctx, p.jskip, skip);
        if let Some(ps) = p.deferred {
            ctx.deferred.push((p.site, ps, skip));
        }
        Ok(())
    }

    /// The place of the first plain argument of an in-out function (`place_for_mutation`): its index expressions go to
    /// hidden locals, the write-back follows the call.
    #[inline(never)]
    fn inout_place(&mut self, ctx: &mut Ctx<'p>, e: &Expr, args: &'p [Arg], fname: &str) -> CR<Option<u32>> {
        let Some(pi) = Self::first_pos(args) else { return Ok(None) };
        let arg = &args[pi].value;
        if !is_place_expr(arg) {
            self.fail(ctx, Fail::NotPlace { span: arg.span, fname: fname.to_string() }, e.span);
            return Ok(None);
        }
        let p = self.place(ctx, arg, true, Some(fname), true, e.span)?;
        if let Err(f) = self.out.place_sites[p as usize].write {
            self.emit(ctx, Op::Fail(f), e.span);
        }
        Ok(Some(p))
    }

    fn call(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, callee: &'p Expr, args: &'p [Arg]) -> CR<()> {
        if args.len() > 200 {
            return no("too many arguments");
        }
        let ExprKind::Name(head) = &callee.kind else {
            self.expr(ctx, callee)?;
            self.args(ctx, args)?;
            let s = self.call_site(Value::Unit, 0, args, e.span, callee.span, true);
            self.emit(ctx, Op::CallValue(s), e.span);
            return Ok(());
        };
        // the explicit library form is decided first, before any argument is evaluated
        let py = self.py_explicit_site(ctx, head, args, e)?;
        if py.is_none() && self.from_module(ctx, e, callee, head, args)? {
            return Ok(());
        }
        if let Some((s, _)) = py {
            self.emit(ctx, Op::PyCheck(s as u32), e.span);
            ctx.py_pending = py;
        }
        let r = self.call_named(ctx, e, callee, head, args);
        if ctx.py_pending.take().is_some() {
            return no("library form of an in-out builtin");
        }
        if py.is_some() {
            if let Some(j) = ctx.py_jump.take() {
                let h = self.here(ctx);
                self.patch(ctx, j, h);
            }
        }
        r
    }

    /// `س من وحدة` (`interp::expr::module_member`): true when it was compiled here.
    #[inline(never)]
    fn from_module(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, callee: &'p Expr, head: &Ident, args: &'p [Arg]) -> CR<bool> {
        let Some(i) = args.iter().position(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from))) else { return Ok(false) };
        let ExprKind::Name(m) = &args[i].value.kind else { return Ok(false) };
        if !matches!(self.resolve(ctx, &m.name)?, Some(Res::Global { g, .. }) if g.from_use) {
            return Ok(false);
        }
        let Some(info) = self.mods.iter().find(|(u, info)| *u == ctx.unit && info.name == m.name).map(|(_, i)| i.clone()) else {
            return Ok(false);
        };
        let Some((_, src, meta)) = info.members.iter().find(|(n, ..)| *n == head.name) else { return Ok(false) };
        if meta.as_ref().map_or(false, |m| m.inout) || matches!(src, MSrc::Const(Value::Builtin(b)) if stdlib::mutating_place(b.name).is_some()) {
            return no("in-out function named with its module");
        }
        let mut rest: Vec<Arg> = Vec::new();
        for (k, a) in args.iter().enumerate() {
            self.expr(ctx, &a.value)?;
            if k == i {
                // evaluated for its «not defined yet» error only
                self.emit(ctx, Op::Pop, e.span);
            } else {
                rest.push(a.clone());
            }
        }
        match src {
            MSrc::Const(v) => self.konst(ctx, v.clone(), e.span),
            MSrc::Global(g) => {
                self.emit(ctx, Op::LoadGlobal(*g), e.span);
            }
            MSrc::Fn(f) => {
                self.emit(ctx, Op::FnValue(*f), e.span);
            }
        }
        let s = self.call_site(Value::Unit, 0, &rest, e.span, callee.span, false);
        self.emit(ctx, Op::CallValue(s), e.span);
        Ok(true)
    }

    fn call_named(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, callee: &'p Expr, head: &'p Ident, args: &'p [Arg]) -> CR<()> {
        match self.resolve(ctx, &head.name)? {
            None => {
                self.args(ctx, args)?;
                let rv = self.recv_begin(ctx, e, head, args, None)?;
                if crate::pylib::registry().modules.iter().any(|m| m.member(&head.name).is_some()) {
                    // a member of a library, once that library is imported
                    let s = self.py_site(head, String::new(), head.span, 0, Known::No, Known::No, args, e.span);
                    self.emit(ctx, Op::PyBare(s as u32), e.span);
                } else {
                    self.fail(ctx, Fail::Undefined { name: head.name.clone(), span: head.span, assign: false }, e.span);
                }
                self.recv_end(ctx, rv, e, head)
            }
            Some(Res::Global { g, .. }) if g.func.is_some() => self.user_call(ctx, e, head, g.func.unwrap_or(0), args),
            Some(Res::Const(v)) => {
                if let Value::Builtin(b) = &v {
                    if let Some(prep) = stdlib::mutating_place(b.name) {
                        return self.mut_call(ctx, e, head, b, prep, args);
                    }
                }
                self.args(ctx, args)?;
                let rv = self.recv_begin(ctx, e, head, args, None)?;
                let s = self.call_site(v, 0, args, e.span, callee.span, false);
                self.emit(ctx, Op::CallConst(s), e.span);
                self.recv_end(ctx, rv, e, head)
            }
            Some(res) => {
                let free = match &res {
                    Res::Local(l) => l.free,
                    Res::Global { g, .. } => self.free_bound && g.from_use && g.meta.is_none() && head.name == stdlib::mem::FREE_NORM,
                    Res::Const(_) => false,
                };
                if free {
                    if let Some(b) = stdlib::mem::MEM_FNS.iter().find(|b| b.name == stdlib::mem::FREE) {
                        return self.mut_call(ctx, e, head, b, "", args);
                    }
                }
                // a variable that holds the callee (a lambda, a nested or imported function, a constructor...)
                if let Res::Global { g, alt: None, name } = &res {
                    if g.func.is_none() && (self.uses_pylib || self.late_pylib) && self.lib_member(name) {
                        return no("call of a top-level variable with the name of a library member");
                    }
                }
                let meta = res.meta();
                self.args(ctx, args)?;
                let rv = self.recv_begin(ctx, e, head, args, None)?;
                self.load_res(ctx, &res, head.span)?;
                let place = match &meta {
                    Some(m) if m.inout => {
                        // the callee sits above the arguments while the place's index expressions run
                        let fname = match &res {
                            Res::Local(l) => l.name.clone(),
                            Res::Global { name, .. } => name.clone(),
                            Res::Const(_) => head.name.clone(),
                        };
                        self.inout_place(ctx, e, args, &fname)?
                    }
                    _ => None,
                };
                let s = self.call_site(Value::Unit, 0, args, e.span, callee.span, false);
                self.emit(ctx, Op::CallValue(s), e.span);
                if let Some(p) = place {
                    self.emit(ctx, Op::PlaceStore(p), e.span);
                }
                self.recv_end(ctx, rv, e, head)
            }
        }
    }

    #[inline(never)]
    fn user_call(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, head: &Ident, chunk: usize, args: &'p [Arg]) -> CR<()> {
        // static argument -> parameter mapping; a call that does not fit is matched at run time (`CallSlow`), which
        // gives the tree interpreter's X008
        let mut map: Option<Vec<Src>> = None;
        if !self.heads[chunk].typed {
            let n = self.heads[chunk].params.len();
            let plain: Vec<usize> = (0..n).filter(|&i| self.heads[chunk].params[i].prep.is_none()).collect();
            let mut slots: Vec<Option<usize>> = vec![None; n];
            let mut next_plain = 0;
            let mut ok = true;
            for (k, a) in args.iter().enumerate() {
                match &a.name {
                    None => {
                        if next_plain >= plain.len() {
                            ok = false;
                            break;
                        }
                        slots[plain[next_plain]] = Some(k);
                        next_plain += 1;
                    }
                    Some(nm) => match (0..n).find(|&i| self.heads[chunk].params[i].prep.as_deref() == Some(nm.name.as_str()) && slots[i].is_none()) {
                        Some(i) => slots[i] = Some(k),
                        None => {
                            ok = false;
                            break;
                        }
                    },
                }
            }
            let mut m: Vec<Src> = Vec::new();
            if ok {
                for (i, s) in slots.iter().enumerate() {
                    match s {
                        Some(k) => m.push(Src::Given(*k as u16)),
                        None => {
                            if let Some(v) = self.heads[chunk].params[i].lit.clone() {
                                let ci = self.const_idx(v);
                                m.push(Src::Const(ci));
                            } else if self.heads[chunk].params[i].has_default {
                                let ci = self.unset_idx();
                                m.push(Src::Const(ci));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
            }
            if ok {
                map = Some(m);
            }
        }
        self.args(ctx, args)?;
        let rv = self.recv_begin(ctx, e, head, args, None)?;
        let place = if self.heads[chunk].inout {
            let fname = self.heads[chunk].name.clone();
            self.inout_place(ctx, e, args, &fname)?
        } else {
            None
        };
        match map {
            Some(map) => {
                // given arguments already in parameter order, followed only by defaults: no shuffle needed
                let mut seen_const = false;
                let mut prefix = true;
                for (i, s) in map.iter().enumerate() {
                    match s {
                        Src::Given(k) => {
                            if seen_const || *k as usize != i {
                                prefix = false;
                            }
                        }
                        Src::Const(_) => seen_const = true,
                    }
                }
                if prefix {
                    for s in &map {
                        if let Src::Const(ci) = s {
                            self.emit(ctx, Op::Const(*ci), e.span);
                        }
                    }
                } else {
                    let i = self.out.shuffles.len() as u32;
                    self.out.shuffles.push(Shuffle { given: args.len() as u16, map });
                    self.emit(ctx, Op::Shuffle(i), e.span);
                }
                self.emit(ctx, Op::Call(chunk as u32), e.span);
            }
            None => {
                let s = self.call_site(Value::Unit, chunk, args, e.span, e.span, false);
                self.emit(ctx, Op::CallSlow(s), e.span);
            }
        }
        if let Some(p) = place {
            self.emit(ctx, Op::PlaceStore(p), e.span);
        }
        self.recv_end(ctx, rv, e, head)
    }

    #[inline(never)]
    fn mut_call(&mut self, ctx: &mut Ctx<'p>, e: &'p Expr, head: &Ident, b: &'static BuiltinFn, prep: &str, args: &'p [Arg]) -> CR<()> {
        let pi = if prep.is_empty() {
            args.iter().position(|a| a.name.is_none())
        } else {
            args.iter().position(|a| a.name.as_ref().map(|n| n.name.as_str()) == Some(prep))
        };
        let Some(pi) = pi else { return no("in-out builtin without a place") };
        let pexpr = &args[pi].value;
        // experiment (exp/da3-assign): `ضع X في NAME` without `عند` is `NAME = X` unless NAME holds a container, decided at run time
        if b.name == w!(fn.put) && matches!(&pexpr.kind, ExprKind::Name(_)) && !args.iter().any(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.at))) {
            return no("put without a position on a plain name");
        }
        // 0 = a plain variable, 1 = a field / element place, 2 = not a place (X014); `حرّر` on anything else is X014
        let kind = match &pexpr.kind {
            ExprKind::Name(_) => 0,
            _ if stdlib::mem::free_needs_name(&head.name, args).is_some() => {
                self.fail(ctx, Fail::NotPlace { span: pexpr.span, fname: b.name.to_string() }, e.span);
                return Ok(());
            }
            _ if is_place_expr(pexpr) => 1,
            _ => 2,
        };
        for (i, a) in args.iter().enumerate() {
            if i != pi {
                self.expr(ctx, &a.value)?;
                continue;
            }
            match kind {
                0 => {
                    // the tree interpreter evaluates the place as a value first: an unknown name fails here
                    if let ExprKind::Name(root) = &pexpr.kind {
                        match self.resolve(ctx, &root.name)? {
                            None => self.fail(ctx, Fail::Undefined { name: root.name.clone(), span: root.span, assign: false }, e.span),
                            Some(r) => {
                                if matches!(r.meta(), Some(m) if m.zero) || matches!(&r, Res::Global { g, .. } if g.func.is_some()) {
                                    return no("in-out builtin on a function name");
                                }
                            }
                        }
                    }
                }
                1 => {
                    self.expr(ctx, pexpr)?;
                    self.emit(ctx, Op::Pop, pexpr.span);
                }
                _ => self.expr(ctx, pexpr)?,
            }
        }
        // receiver check on the first positional argument, unless that is the place itself
        let skip = if kind == 2 { None } else { Some(pi) };
        let rv = if Self::first_pos(args) == Some(pi) { None } else { self.recv_begin(ctx, e, head, args, skip)? };
        let names: Vec<Option<String>> = args.iter().enumerate().filter(|(i, _)| *i != pi).map(|(_, a)| a.name.as_ref().map(|n| n.name.clone())).collect();
        let root_span = Self::place_root_ident(pexpr).map_or(pexpr.span, |r| r.span);
        match kind {
            0 => {
                let ExprKind::Name(root) = &pexpr.kind else { unreachable!() };
                match self.place_root(ctx, root, true, Some(b.name))? {
                    Ok(place) => {
                        let append = b.name == w!(fn.append) && names.len() == 1 && names[0].is_none();
                        self.out.mut_sites.push(MutSite { builtin: b, place: MutKind::Var(place), names, span: e.span, root_span, append });
                        self.emit(ctx, Op::MutCall(self.out.mut_sites.len() as u32 - 1), e.span);
                    }
                    Err(f) => {
                        self.emit(ctx, Op::Fail(f), e.span);
                    }
                }
            }
            1 => {
                let p = self.place(ctx, pexpr, true, Some(b.name), false, e.span)?;
                self.out.mut_sites.push(MutSite { builtin: b, place: MutKind::Path(p), names, span: e.span, root_span, append: false });
                self.emit(ctx, Op::MutPlace(self.out.mut_sites.len() as u32 - 1), e.span);
            }
            // not a variable: X014, once the arguments have run
            _ => self.fail(ctx, Fail::NotPlace { span: pexpr.span, fname: temp_target(pexpr, b.name).to_string() }, e.span),
        }
        self.recv_end(ctx, rv, e, head)
    }
}
