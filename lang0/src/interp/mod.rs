//! Tree-walking interpreter. OWNER: interpreter lane.
//! Contract: see ARCHITECTURE.md (value semantics, Result/؟, runtime errors X###).

#[cfg(not(target_arch = "wasm32"))]
pub mod big_stack;
mod errors;
mod expr;
mod fixes;
mod modules;
pub(crate) mod place;
mod pyname;
mod session;
mod types;

pub use session::{exec_session, Outcome, SessionState};

pub use errors::{big_position_diag, overflow_diag, small_int_diag};
pub(crate) use errors::{edit_distance, short};
pub use expr::{norm_index, CallArg};
pub(crate) use expr::{find_method, is_place_expr, missing_label, takes_no_params, temp_target};
pub(crate) use modules::find_entry;
pub use pyname::UsedPy;
pub(crate) use expr::field_pos;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use unicode_segmentation::UnicodeSegmentation;

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::lexer::normalize_ident;
use crate::span::{FileId, SourceMap, Span};
use crate::stdlib::{self, NameMap};
use crate::value::*;
use crate::Io;

/// Maximum nesting of function calls (X015).
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_DEPTH: usize = 2000;
/// wasm runs on the host engine's native stack (~1 MB in V8), not on the linear-memory stack,
/// so the depth guard must trip before the engine's own RangeError (measured: ~600-1000 frames).
#[cfg(target_arch = "wasm32")]
pub const MAX_DEPTH: usize = 400;
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const STACK_SIZES: [usize; 3] = [256 << 20, 64 << 20, 16 << 20];

/// Non-local exits: a runtime error, or an early `return` (explicit or from `؟`).
pub enum Ctl {
    Err(Box<Diagnostic>),
    Ret(Value),
}

impl From<Diagnostic> for Ctl {
    fn from(d: Diagnostic) -> Ctl {
        Ctl::Err(Box::new(d))
    }
}

pub type R<T> = Result<T, Ctl>;

#[derive(Clone)]
pub struct Var {
    pub name: String,
    pub value: Value,
    pub mutable: bool,
}

pub struct Frame {
    pub vars: Vec<Var>,
    pub marks: Vec<usize>,
    pub captures: Rc<Vec<Var>>,
    pub globals: Globals,
    /// true inside function calls; false for the main program and module bodies.
    pub is_fn: bool,
    /// number of enclosing loops inside this frame (for X019).
    pub loops: u32,
    /// name of the implicit receiver inside a method (`الطالب`).
    pub recv: Option<String>,
}

impl Frame {
    fn new(globals: Globals, is_fn: bool, captures: Rc<Vec<Var>>) -> Frame {
        Frame { vars: Vec::new(), marks: Vec::new(), captures, globals, is_fn, loops: 0, recv: None }
    }
}

enum Flow {
    Normal,
    Break,
    Continue,
}

pub struct Interp<'a> {
    pub io: &'a mut Io<'static>,
    pub sm: &'a mut SourceMap,
    pub frames: Vec<Frame>,
    pub builtins: NameMap<&'static BuiltinFn>,
    pub native_modules: crate::smap::SMap<Value>,
    /// Python libraries imported through the Arabic name layer (`استخدم رياضيات`).
    pub py_used: Vec<UsedPy>,
    pub variants: crate::smap::SMap<Vec<(Rc<EnumInfo>, usize)>>,
    /// The methods of `إما` types, by the type's name.
    pub enum_methods: crate::smap::SMap<Rc<TypeInfo>>,
    pub result_info: Rc<EnumInfo>,
    pub option_info: Rc<EnumInfo>,
    pub error_info: Rc<TypeInfo>,
    fn_cache: HashMap<usize, Rc<FnDef>>,
    /// Fingerprints of the last text answers of `اسأل`, for the message when one is compared with a number (`remember_answer`).
    answers: Vec<u64>,
    lambda_cache: HashMap<usize, Rc<LambdaDef>>,
    /// Big integer literals already built, by the address of their digits.
    big_lits: HashMap<usize, Value>,
    pub modules: crate::smap::SMap<Value>,
    /// what each file's `استخدم` lines brought in, to refuse one name from two modules
    #[cfg(feature = "packs")]
    pub(crate) imported: crate::packs::Imports,
    pub loading: Vec<PathBuf>,
    pub programs: Vec<Rc<Program>>,
    pub main_dir: PathBuf,
    pub rng: u64,
    stack_base: usize,
    stack_limit: usize,
    /// State of the bytecode VM while it runs the program (here so that a builtin can call a compiled closure: see
    /// `vm::vm::call_closure`).
    pub vm: Option<Box<crate::vm::vm::VmState>>,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct SendPtr<T>(*mut T);
impl<T> Clone for SendPtr<T> {
    fn clone(&self) -> Self {
        SendPtr(self.0)
    }
}
impl<T> Copy for SendPtr<T> {}
unsafe impl<T> Send for SendPtr<T> {}
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl<T> SendPtr<T> {
    fn get(self) -> *mut T {
        self.0
    }
}

/// Run a parsed program. The interpreter runs on its own big-stack thread (joined before returning).
/// Uses the bytecode VM (unless the tree interpreter is selected), with fallback to the tree walker.
pub fn run_program(prog: &Program, sm: &mut SourceMap, file: FileId, io: &mut Io) -> Result<(), Diagnostic> {
    run_program_mode(prog, sm, file, io, crate::vm::enabled()).0
}

/// Like `run_program`, but the engine is chosen by the caller. The flag in the result tells whether
/// the program really ran on the VM (false = tree interpreter, possibly after a VM fallback).
#[cfg(target_arch = "wasm32")]
pub fn run_program_mode(prog: &Program, sm: &mut SourceMap, file: FileId, io: &mut Io, use_vm: bool) -> (Result<(), Diagnostic>, bool) {
    // No threads on wasm: run on the current stack (size set by the linker arg in .cargo/config.toml).
    let io: &mut Io<'static> = unsafe { &mut *(io as *mut Io<'_> as *mut Io<'static>) };
    let mut it = Interp::new(sm, io, file, WASM_STACK_SIZE);
    it.run_main_mode(prog, file, use_vm)
}

#[cfg(target_arch = "wasm32")]
pub const WASM_STACK_SIZE: usize = 16 * 1024 * 1024;

#[cfg(not(target_arch = "wasm32"))]
pub fn run_program_mode(prog: &Program, sm: &mut SourceMap, file: FileId, io: &mut Io, use_vm: bool) -> (Result<(), Diagnostic>, bool) {
    let sm_p = SendPtr(sm as *mut SourceMap);
    let io_p = SendPtr(io as *mut Io<'_> as *mut Io<'static>);
    #[cfg(live)]
    let live = crate::live::settings();
    let work = move |size: usize| {
        #[cfg(live)]
        crate::live::carry(live);
        // SAFETY: the pointers outlive the worker's use of them (see `big_stack::run`) and are only used from it.
        let sm: &mut SourceMap = unsafe { &mut *sm_p.get() };
        let io: &mut Io<'static> = unsafe { &mut *io_p.get() };
        let mut it = Interp::new(sm, io, file, size);
        let r = it.run_main_mode(prog, file, use_vm);
        // a game that hid the cursor gives it back, also when it stopped with an error
        crate::stdlib::terminal::restore(it.io.out);
        r
    };
    if let Some(r) = big_stack::run("lang0-interp", &work) {
        return r;
    }
    (
        Err(Diagnostic::error("X000", Span::new(file, 0, 0), "حدث عطل داخل «نهج» نفسه، وهذا ليس خطأ في برنامجك.")
            .with_help("أبلغ عن المشكلة وأرسل معها برنامجك.")),
        false,
    )
}

fn fingerprint(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl<'a> Interp<'a> {
    pub(crate) fn new(sm: &'a mut SourceMap, io: &'a mut Io<'static>, _file: FileId, stack_size: usize) -> Interp<'a> {
        let probe = 0u8;
        let base = &probe as *const u8 as usize;
        let result_info = make_result_info();
        let option_info = make_option_info();
        let mut variants: crate::smap::SMap<Vec<(Rc<EnumInfo>, usize)>> = crate::smap::SMap::new();
        for info in [&result_info, &option_info] {
            for (i, v) in info.variants.iter().enumerate() {
                variants.get_or_default(&v.name).push((info.clone(), i));
            }
        }
        Interp {
            io,
            sm,
            frames: Vec::new(),
            builtins: stdlib::register_globals(),
            native_modules: stdlib::native_modules(),
            py_used: Vec::new(),
            variants,
            enum_methods: Default::default(),
            result_info,
            option_info,
            error_info: make_error_info(),
            fn_cache: HashMap::new(),
            answers: vec![],
            lambda_cache: HashMap::new(),
            big_lits: HashMap::new(),
            modules: crate::smap::SMap::new(),
            #[cfg(feature = "packs")]
            imported: Default::default(),
            loading: Vec::new(),
            programs: Vec::new(),
            main_dir: PathBuf::from("."),
            rng: 0,
            stack_base: base,
            stack_limit: stack_size / 4 * 3,
            vm: None,
        }
    }

    /// Remembers that this text came from `اسأل`. Only a fingerprint is kept (no text, so no memory is held), of the last 64.
    pub fn remember_answer(&mut self, answer: &str) {
        let f = fingerprint(answer);
        if !self.answers.contains(&f) {
            if self.answers.len() == 64 {
                self.answers.remove(0);
            }
            self.answers.push(f);
        }
    }

    pub(super) fn is_answer(&self, text: &str) -> bool {
        self.answers.contains(&fingerprint(text))
    }

    /// Tries the bytecode VM first when asked to; anything it cannot compile runs on the tree walker.
    fn run_main_mode(&mut self, prog: &Program, file: FileId, use_vm: bool) -> (Result<(), Diagnostic>, bool) {
        let (r, native) = self.run_main_engine(prog, file, use_vm);
        (r.map_err(|d| self.sharpen(d)), native)
    }

    fn run_main_engine(&mut self, prog: &Program, file: FileId, use_vm: bool) -> (Result<(), Diagnostic>, bool) {
        if use_vm {
            if let Some(compiled) = self.compile_for_vm(prog, file, false) {
                return (crate::vm::vm::run(self, compiled, false), true);
            }
        } else {
            crate::vm::record_engine(3);
        }
        let r = self.run_main(prog, file);
        stdlib::mem::note_end();
        (r, false)
    }

    /// Compiles the program for the VM, with the main frame already pushed; `None` (and no frame) when the VM cannot run it.
    /// `session`: the program's names must outlive the run (`vm::run(.., true)`).
    pub(crate) fn compile_for_vm(&mut self, prog: &Program, file: FileId, session: bool) -> Option<crate::vm::op::Compiled> {
        self.frames.push(Frame::new(new_globals(), false, Rc::new(Vec::new())));
        let r = match crate::vm::compiler::compile(self, prog, session) {
            // a module's functions need the module's own globals after the run, which only the tree interpreter builds
            Ok(c) if session && !c.mod_sites.is_empty() => Err(crate::vm::compiler::Unsupported("a Nahj module in a session".into())),
            r => r,
        };
        match r {
            Ok(compiled) => {
                crate::vm::record_fallback(None);
                crate::vm::record_engine(1);
                self.set_main_dir(file);
                Some(compiled)
            }
            Err(why) => {
                if std::env::var_os("LANG0_VM_TRACE").is_some() {
                    eprintln!("[vm] fallback to the tree interpreter: {}", why.0);
                }
                crate::vm::record_fallback(Some(why.0));
                crate::vm::record_engine(2);
                self.frames.clear();
                None
            }
        }
    }

    fn set_main_dir(&mut self, file: FileId) {
        let name = self.sm.get(file).name.clone();
        let p = std::path::Path::new(&name);
        self.main_dir = match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
    }

    fn run_main(&mut self, prog: &Program, file: FileId) -> Result<(), Diagnostic> {
        let name = self.sm.get(file).name.clone();
        let p = std::path::Path::new(&name);
        self.main_dir = match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        self.frames.push(Frame::new(new_globals(), false, Rc::new(Vec::new())));
        match self.exec_body(&prog.stmts) {
            Ok(_) => Ok(()),
            Err(Ctl::Err(d)) => Err(*d),
            Err(Ctl::Ret(_)) => Ok(()),
        }
    }

    // ------------------------------------------------------------ scopes and bindings

    pub fn frame(&self) -> &Frame {
        self.frames.last().expect("frame")
    }

    pub fn frame_mut(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("frame")
    }

    pub fn push_scope(&mut self) {
        let f = self.frame_mut();
        let n = f.vars.len();
        f.marks.push(n);
    }

    pub fn pop_scope(&mut self) {
        let f = self.frame_mut();
        if let Some(m) = f.marks.pop() {
            f.vars.truncate(m);
        }
    }

    pub fn bind(&mut self, name: &str, value: Value, mutable: bool) {
        let f = self.frame_mut();
        if !f.is_fn && f.marks.is_empty() {
            f.globals.borrow_mut().insert(name.to_string(), Binding { value, mutable });
        } else {
            f.vars.push(Var { name: name.to_string(), value, mutable });
        }
    }

    pub fn snapshot(&self) -> Rc<Vec<Var>> {
        let f = self.frame();
        if f.vars.is_empty() {
            return f.captures.clone();
        }
        let mut v: Vec<Var> = f.captures.as_ref().clone();
        v.extend(f.vars.iter().cloned());
        Rc::new(v)
    }

    /// Looks a name up. The reference rule: exact name, then without a leading `ال`,
    /// then with `ال` added. For each spelling: locals, captures, module globals,
    /// enum variants, standard library.
    pub fn lookup(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.lookup_exact(name) {
            return Some(v);
        }
        for alt in al_alternatives(name) {
            if let Some(v) = self.lookup_exact(&alt) {
                return Some(v);
            }
        }
        crate::parser::late_builtin(name).and_then(|f| self.builtins.get(f)).map(Value::Builtin)
    }

    pub fn lookup_exact(&self, name: &str) -> Option<Value> {
        let f = self.frame();
        if let Some(v) = f.vars.iter().rev().find(|v| v.name == name) {
            return Some(v.value.clone());
        }
        if let Some(v) = f.captures.iter().rev().find(|v| v.name == name) {
            return Some(v.value.clone());
        }
        if let Some(b) = f.globals.borrow().get(name) {
            return Some(b.value.clone());
        }
        self.lookup_std(name)
    }

    /// The meaning of a name that no user definition gives: enum variants, the error type, the standard library.
    pub(crate) fn lookup_std(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.lookup_variant(name) {
            return Some(v);
        }
        if name == ERROR_TYPE {
            return Some(Value::TypeCtor(self.error_info.clone()));
        }
        self.builtins.get(name).map(Value::Builtin).or_else(|| self.native_modules.get(name).cloned())
    }

    /// True if `name` is not shadowed by a user definition (so it means the standard library one).
    pub fn is_builtin_name(&self, name: &str) -> bool {
        let f = self.frame();
        if f.vars.iter().any(|v| v.name == name) || f.captures.iter().any(|v| v.name == name) {
            return false;
        }
        if f.globals.borrow().contains_key(name) {
            return false;
        }
        self.builtins.get(name).is_some()
    }

    /// Resolves a bare variant name (`دائرة`, `لا_شيء`). User enums win over built-in ones.
    pub fn find_variant(&self, name: &str) -> Option<(Rc<EnumInfo>, usize)> {
        let c = self.variants.get(name)?;
        let user: Vec<_> = c.iter().filter(|(e, _)| !e.builtin).collect();
        let pick = if user.is_empty() { c.iter().collect::<Vec<_>>() } else { user };
        if pick.len() == 1 {
            Some((pick[0].0.clone(), pick[0].1))
        } else {
            None
        }
    }

    pub fn variant_ambiguous(&self, name: &str) -> bool {
        match self.variants.get(name) {
            Some(c) => {
                let user = c.iter().filter(|(e, _)| !e.builtin).count();
                user > 1 || (user == 0 && c.len() > 1)
            }
            None => false,
        }
    }

    fn lookup_variant(&self, name: &str) -> Option<Value> {
        let (info, idx) = self.find_variant(name)?;
        Some(variant_value(&info, idx))
    }

    pub fn next_random(&mut self) -> u64 {
        if self.rng == 0 {
            let seed = std::env::var("LANG0_SEED")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or_else(|| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        return crate::wasm::seed();
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos() as u64)
                        .unwrap_or(0x9E37_79B9_7F4A_7C15)
                });
            self.rng = seed ^ 0x9E37_79B9_7F4A_7C15;
            if self.rng == 0 {
                self.rng = 0x2545_F491_4F6C_DD1D;
            }
        }
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn check_stack(&self, span: Span) -> R<()> {
        let probe = 0u8;
        let here = &probe as *const u8 as usize;
        if self.frames.len() >= MAX_DEPTH || self.stack_base.saturating_sub(here) > self.stack_limit {
            return Err(self.x015(span).into());
        }
        stdlib::mem::reserve(0, span)
    }

    // ------------------------------------------------------------ definitions

    pub fn rc_fn(&mut self, def: &FnDef) -> Rc<FnDef> {
        let key = def as *const FnDef as usize;
        self.fn_cache.entry(key).or_insert_with(|| Rc::new(def.clone())).clone()
    }

    pub fn rc_lambda(&mut self, params: &[Ident], body: &Expr) -> Rc<LambdaDef> {
        let key = body as *const Expr as usize;
        self.lambda_cache
            .entry(key)
            .or_insert_with(|| {
                let mut free = Vec::new();
                collect_names(body, &mut free);
                free.retain(|n| !params.iter().any(|p| &p.name == n));
                crate::small_sort::sort_small(&mut free, |a, b| a.cmp(b));
                free.dedup();
                Rc::new(LambdaDef { params: params.to_vec(), body: body.clone(), free })
            })
            .clone()
    }

    fn define_type(&mut self, def: &TypeDef) {
        let globals = self.frame().globals.clone();
        let mut methods = HashMap::new();
        for m in &def.methods {
            let closure = Rc::new(Closure {
                name: m.def.name.name.clone(),
                recv: Some(m.recv.clone()),
                kind: ClosureKind::Def(self.rc_fn(&m.def)),
                captures: RefCell::new(Rc::new(Vec::new())),
                globals: globals.clone(),
                vm_chunk: 0,
            });
            methods.insert(m.def.name.name.clone(), MethodInfo { mutating: m.mutating || m.def.mutating, closure });
        }
        let info = Rc::new(TypeInfo {
            name: def.name.name.clone(),
            fields: def.fields.iter().map(field_info).collect(),
            methods,
            globals,
            missing: missing_method(def),
        });
        if def.of_enum {
            self.enum_methods.insert(def.name.name.clone(), info);
            return;
        }
        self.bind(&def.name.name, Value::TypeCtor(info), false);
    }

    pub(crate) fn define_enum(&mut self, def: &EnumDef) {
        let info = Rc::new(EnumInfo {
            name: def.name.name.clone(),
            variants: def
                .variants
                .iter()
                .map(|v| VariantInfo { name: v.name.name.clone(), fields: v.fields.iter().map(field_info).collect() })
                .collect(),
            builtin: false,
        });
        for entries in self.variants.values_mut() {
            entries.retain(|(e, _)| e.name != info.name || e.builtin);
        }
        for (i, v) in info.variants.iter().enumerate() {
            self.variants.get_or_default(&v.name).push((info.clone(), i));
        }
        self.bind(&def.name.name, Value::EnumType(info), false);
    }

    /// Hoists the declarations of a block: types, enums, then functions (mutual recursion works).
    fn hoist(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match &s.kind {
                StmtKind::Type(t) => self.define_type(t),
                StmtKind::Enum(e) => self.define_enum(e),
                _ => {}
            }
        }
        let mut closures: Vec<Rc<Closure>> = Vec::new();
        for s in stmts {
            if let StmtKind::Fn(d) = &s.kind {
                let c = self.make_fn_closure(d);
                self.bind(&d.name.name, Value::Func(c.clone()), false);
                closures.push(c);
            }
        }
        if !closures.is_empty() && !self.at_root() {
            let snap = self.snapshot();
            for c in closures {
                *c.captures.borrow_mut() = snap.clone();
            }
        }
    }

    fn make_fn_closure(&mut self, d: &FnDef) -> Rc<Closure> {
        Rc::new(Closure {
            name: d.name.name.clone(),
            recv: None,
            kind: ClosureKind::Def(self.rc_fn(d)),
            captures: RefCell::new(Rc::new(Vec::new())),
            globals: self.frame().globals.clone(),
            vm_chunk: 0,
        })
    }

    fn at_root(&self) -> bool {
        let f = self.frame();
        !f.is_fn && f.marks.is_empty()
    }

    // ------------------------------------------------------------ statements

    fn has_decl(stmts: &[Stmt]) -> bool {
        stmts.iter().any(|s| matches!(s.kind, StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_)))
    }

    /// Runs statements in the *current* scope (hoisting declarations first).
    pub(crate) fn exec_body(&mut self, stmts: &[Stmt]) -> R<()> {
        match self.exec_flow(stmts)? {
            Flow::Normal => Ok(()),
            // break/continue are validated against the loop depth, so they never escape a body
            _ => Ok(()),
        }
    }

    fn exec_flow(&mut self, stmts: &[Stmt]) -> R<Flow> {
        if Self::has_decl(stmts) {
            self.hoist(stmts);
        }
        for s in stmts {
            match self.exec_stmt(s)? {
                Flow::Normal => {}
                f => return Ok(f),
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_scoped(&mut self, stmts: &[Stmt]) -> R<Flow> {
        self.push_scope();
        let r = self.exec_flow(stmts);
        self.pop_scope();
        r
    }

    fn exec_stmt(&mut self, st: &Stmt) -> R<Flow> {
        match &st.kind {
            StmtKind::Bind { mutable, name, ty, value } => {
                let mut v = self.eval(value)?;
                if let Some(t) = ty {
                    v = self.coerce(v, t, &format!("المتغير «{}»", name.name), value.span)?;
                }
                self.bind(&name.name, v, *mutable);
            }
            StmtKind::Assign { target, op, value } => self.exec_assign(target, *op, value, st.span)?,
            StmtKind::Expr(e) => {
                self.eval(e)?;
            }
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    if self.eval_cond(c)? {
                        return self.exec_scoped(b);
                    }
                }
                if let Some(b) = else_block {
                    return self.exec_scoped(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.frame_mut().loops += 1;
                let r = self.run_while(cond, body);
                self.frame_mut().loops -= 1;
                r?;
            }
            StmtKind::For { var, iter, body, .. } => {
                self.frame_mut().loops += 1;
                let r = self.run_for(var, iter, body);
                self.frame_mut().loops -= 1;
                r?;
            }
            StmtKind::Break => {
                if self.frame().loops == 0 {
                    return Err(self.x019_loop(st.span, w!(kw.break)).into());
                }
                return Ok(Flow::Break);
            }
            StmtKind::Continue => {
                if self.frame().loops == 0 {
                    return Err(self.x019_loop(st.span, w!(kw.continue)).into());
                }
                return Ok(Flow::Continue);
            }
            StmtKind::Return(e) => {
                if !self.frame().is_fn {
                    return Err(self.x019_return(st.span).into());
                }
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => Value::Unit,
                };
                return Err(Ctl::Ret(v));
            }
            StmtKind::Fn(d) => self.refresh_fn(d),
            StmtKind::Type(_) | StmtKind::Enum(_) | StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => {}
            StmtKind::Match { scrutinee, arms } => return self.exec_match(scrutinee, arms, st.span),
            StmtKind::Use { path } => self.exec_use(path, st.span)?,
        }
        Ok(Flow::Normal)
    }

    /// When a nested `دالة` statement is reached, re-capture the locals defined before it.
    fn refresh_fn(&mut self, d: &FnDef) {
        if self.at_root() {
            return;
        }
        let snap = self.snapshot();
        let f = self.frame();
        let want = self.fn_cache.get(&(d as *const FnDef as usize)).cloned();
        let Some(want) = want else { return };
        let found = f.vars.iter().rev().find(|v| v.name == d.name.name).and_then(|v| match &v.value {
            Value::Func(c) => Some(c.clone()),
            _ => None,
        });
        if let Some(c) = found {
            if let ClosureKind::Def(def) = &c.kind {
                if Rc::ptr_eq(def, &want) {
                    *c.captures.borrow_mut() = snap;
                }
            }
        }
    }

    pub fn eval_cond(&mut self, e: &Expr) -> R<bool> {
        let v = self.eval(e)?;
        match v.truth() {
            Some(b) => Ok(b),
            None => Err(self.x018(e.span, &v).into()),
        }
    }

    fn run_while(&mut self, cond: &Expr, body: &[Stmt]) -> R<()> {
        while self.eval_cond(cond)? {
            // the safe point of the memory limit, like the other loops
            stdlib::mem::reserve(0, cond.span)?;
            match self.exec_scoped(body)? {
                Flow::Break => break,
                _ => {}
            }
        }
        Ok(())
    }

    /// `(start, end, down)` of a range loop. The start is evaluated before the end, each exactly once; a bound that is not an
    /// `i64` is an error even when the loop would be empty.
    fn try_range(&mut self, iter: &Expr) -> R<Option<(i64, i64, bool)>> {
        let ExprKind::Call { callee, args } = &iter.kind else { return Ok(None) };
        let ExprKind::Name(id) = &callee.kind else { return Ok(None) };
        let Some(down) = crate::parser::range_direction(&id.name) else { return Ok(None) };
        if args.len() != 2 {
            return Ok(None);
        }
        let mut nums = Vec::new();
        for a in args {
            match self.eval(&a.value)? {
                Value::Int(i) => nums.push(i),
                v @ Value::Big(_) => return Err(small_int_diag(a.value.span, "حد الحلقة", &v).into()),
                other => return Err(self.x002_range(a.value.span, &other).into()),
            }
        }
        Ok(Some((nums[0], nums[1], down)))
    }

    fn run_for(&mut self, var: &Ident, iter: &Expr, body: &[Stmt]) -> R<()> {
        if let Some((start, end, down)) = self.try_range(iter)? {
            // `من أ إلى ب` is empty when a > b; `من أ نزولا إلى ب` is empty when a < b
            if (!down && start > end) || (down && start < end) {
                return Ok(());
            }
            let step: i64 = if down { -1 } else { 1 };
            let mut i = start;
            loop {
                stdlib::mem::reserve(0, var.span)?;
                self.push_scope();
                self.bind(&var.name, Value::Int(i), true);
                let r = self.exec_flow(body);
                self.pop_scope();
                if let Flow::Break = r? {
                    break;
                }
                if i == end {
                    break;
                }
                i += step;
            }
            return Ok(());
        }
        let it = self.eval(iter)?;
        let items: Vec<Value> = match &it {
            Value::List(l) => {
                let l = l.clone();
                drop(it);
                for i in 0..l.len() {
                    let v = l[i].clone();
                    if let Flow::Break = self.loop_iteration(var, v, body)? {
                        break;
                    }
                }
                return Ok(());
            }
            Value::Str(s) => s.graphemes(true).map(Value::str).collect(),
            Value::Dict(d) => d.keys().map(|k| k.to_value()).collect(),
            Value::Buf(_) => stdlib::mem::elements(&it, iter.span)?,
            other => return Err(self.x002_iterate(iter.span, other).into()),
        };
        for v in items {
            if let Flow::Break = self.loop_iteration(var, v, body)? {
                break;
            }
        }
        Ok(())
    }

    fn loop_iteration(&mut self, var: &Ident, v: Value, body: &[Stmt]) -> R<Flow> {
        stdlib::mem::reserve(0, var.span)?;
        self.push_scope();
        self.bind(&var.name, v, true);
        let r = self.exec_flow(body);
        self.pop_scope();
        r
    }

    fn exec_match(&mut self, scrutinee: &Expr, arms: &[MatchArm], span: Span) -> R<Flow> {
        let v = self.eval(scrutinee)?;
        for arm in arms {
            let mut binds: Vec<(String, Value)> = Vec::new();
            if self.match_pattern(&arm.pattern, &v, &mut binds)? {
                self.push_scope();
                for (n, val) in binds {
                    self.bind(&n, val, false);
                }
                let r = self.exec_flow(&arm.body);
                self.pop_scope();
                return r;
            }
        }
        Err(self.x011(scrutinee.span.to(span), &v).into())
    }
}

pub fn variant_value(info: &Rc<EnumInfo>, idx: usize) -> Value {
    if info.variants[idx].fields.is_empty() {
        Value::Enum(Rc::new(EnumVal { info: info.clone(), idx, payload: Vec::new() }))
    } else {
        Value::EnumCtor(info.clone(), idx)
    }
}

/// Collects the names an expression refers to (over-approximation: includes names bound inside).
pub fn collect_names(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {}
        ExprKind::Str(parts) => {
            for p in parts {
                if let StrPart::Expr(x) = p {
                    collect_names(x, out);
                }
            }
        }
        ExprKind::Name(id) => out.push(id.name.clone()),
        ExprKind::List(items) => items.iter().for_each(|x| collect_names(x, out)),
        ExprKind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
            collect_names(k, out);
            collect_names(v, out);
        }),
        ExprKind::Unary { expr, .. } => collect_names(expr, out),
        ExprKind::Binary { left, right, .. } => {
            collect_names(left, out);
            collect_names(right, out);
        }
        ExprKind::Call { callee, args } => {
            collect_names(callee, out);
            args.iter().for_each(|a| collect_names(&a.value, out));
        }
        ExprKind::Field { object, .. } => collect_names(object, out),
        ExprKind::Index { object, index } => {
            collect_names(object, out);
            collect_names(index, out);
        }
        ExprKind::Try(x) => collect_names(x, out),
        ExprKind::Lambda { body, .. } => collect_names(body, out),
        ExprKind::Cond { cond, then, other } => {
            collect_names(cond, out);
            collect_names(then, out);
            collect_names(other, out);
        }
    }
}

/// True when the expression mentions `name` (in either spelling, with or without `ال`), however deep. No allocation:
/// the joining fast path asks this on every run of `ن = ن + ...`.
pub fn expr_mentions(e: &Expr, name: &str) -> bool {
    let same = |n: &str| n == name || n.strip_prefix("ال") == Some(name) || name.strip_prefix("ال") == Some(n);
    let f = |x: &Expr| expr_mentions(x, name);
    match &e.kind {
        ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => false,
        ExprKind::Str(parts) => parts.iter().any(|p| matches!(p, StrPart::Expr(x) if f(x))),
        ExprKind::Name(id) => same(&id.name),
        ExprKind::List(items) => items.iter().any(f),
        ExprKind::Dict(pairs) => pairs.iter().any(|(k, v)| f(k) || f(v)),
        ExprKind::Unary { expr, .. } => f(expr),
        ExprKind::Binary { left, right, .. } => f(left) || f(right),
        ExprKind::Call { callee, args } => f(callee) || args.iter().any(|a| f(&a.value)),
        ExprKind::Field { object, .. } => f(object),
        ExprKind::Index { object, index } => f(object) || f(index),
        ExprKind::Try(x) => f(x),
        ExprKind::Lambda { body, .. } => f(body),
        ExprKind::Cond { cond, then, other } => f(cond) || f(then) || f(other),
    }
}

/// `الطالب` -> `طالب` and `طالب` -> `الطالب` (the reference rule for names).
pub fn al_alternatives(name: &str) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(rest) = name.strip_prefix("ال") {
        if !rest.is_empty() {
            v.push(rest.to_string());
        }
    } else {
        v.push(format!("ال{name}"));
    }
    v
}

pub fn field_info(f: &Field) -> FieldInfo {
    FieldInfo { name: f.name.name.clone(), ty: f.ty.clone(), default: f.default.clone() }
}

// at the end of the file: the line numbers above are part of the web module (panic places), which must not change
#[cfg(all(feature = "contract-tests", not(target_arch = "wasm32")))]
impl Interp<'_> {
    /// The main frame, with nothing in it (`ctest` loads the definitions of a program into it).
    pub(crate) fn enter_main(&mut self) {
        self.frames.push(Frame::new(new_globals(), false, Rc::new(Vec::new())));
    }
}

pub(crate) fn missing_method(def: &TypeDef) -> Option<String> {
    def.methods.iter().find(|m| m.def.body.is_empty()).map(|m| m.def.name.name.clone())
}
