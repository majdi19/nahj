//! Bytecode: compact 8-byte instructions plus the side tables they index into.
//!
//! The VM is a stack machine. Locals of the running function live at `stack[base + slot]`
//! (slots resolved at compile time: receiver, parameters, captures, then locals); temporaries sit above the locals.
//! Anything that needs a span for an error (binary operators, calls, conditions...)
//! finds it in `Chunk::spans[ip]` or in one of the site tables, so the instruction itself stays small.

use std::rc::Rc;

use crate::ast::{BinOp, FnDef, Ident, Pattern, TypeExpr};
use crate::span::Span;
use crate::value::{BuiltinFn, LambdaDef, Value};

#[derive(Clone, Copy, Debug)]
pub enum Op {
    // ---- constants and stack
    Const(u32),
    PushInt(i32),
    PushTrue,
    PushFalse,
    Pop,
    Swap,
    // ---- variables
    LoadLocal(u16),
    StoreLocal(u16),
    /// last use of the variable (`liveness`): its value is moved to the stack, not shared
    #[cfg(moves)]
    TakeLocal(u16),
    #[cfg(moves)]
    TakeGlobal(u32),
    /// `stack[dst] = stack[src].clone()` (loop variable from the hidden counter).
    CopyLocal { src: u16, dst: u16 },
    LoadGlobal(u32),
    /// definition (`ليكن` at the top level)
    StoreGlobal(u32),
    /// assignment: the variable must already be defined (X001 with `spans[ip]` otherwise)
    AssignGlobal(u32),
    /// the old value of a compound assignment (`س += 1`): X001 of an assignment when the variable is not defined
    AssignRead(u32),
    /// a top-level variable whose name also has a standard meaning (builtin, variant, type): the variable once it is
    /// defined, the standard value before. `Compiled::alts`
    LoadGlobalOr(u32),
    /// a mutable global frozen by a lambda: pushes the captured value and jumps to `skip`; falls through (to the code
    /// that reads the live global) when the global was not defined yet when the lambda was made
    LoadFrozen { slot: u16, skip: u32 },
    // ---- arithmetic / comparison; the operand indexes `Compiled::bin_sites` (spans for errors)
    Add(u32),
    Sub(u32),
    Mul(u32),
    Div(u32),
    IntDiv(u32),
    Mod(u32),
    Pow(u32),
    Eq(u32),
    NotEq(u32),
    Lt(u32),
    LtEq(u32),
    Gt(u32),
    GtEq(u32),
    In(u32),
    /// `س = س + ...` on a local: adds in place (numbers) or joins onto the variable's own text; anything else is the
    /// general `+` with the spans of `Compiled::bin_sites`
    AddLocal { slot: u16, site: u32 },
    /// the same on a top-level variable: `Compiled::add_sites`
    AddGlobal(u32),
    /// X001 (with `spans[ip]`) when the top-level variable is not defined yet: the read of `س` in `س = س + ...`, which
    /// comes before the right-hand side
    CheckGlobal(u32),
    /// span of the whole unary expression is `spans[ip]`
    Neg,
    /// span of the operand is `spans[ip]`
    Not,
    // ---- control flow (absolute instruction indexes)
    Jump(u32),
    /// pops a boolean (X018 with `spans[ip]` otherwise) and jumps when it is false
    JumpIfFalse(u32),
    /// `و`: checks the left operand is boolean; false keeps it and jumps, true pops it
    AndJump(u32),
    /// `أو`: true keeps it and jumps, false pops it
    OrJump(u32),
    /// the right operand of `و`/`أو` must be boolean
    AssertBool,
    // ---- loops
    /// range endpoint must be an integer (X002 with `spans[ip]`)
    RangeArg,
    /// slots h, h+1 = start, end; sets h+2 = step; jumps to `exit` for an empty `كرر` loop
    RangeSetup { h: u16, exit: u32, down: bool },
    /// pushes the next value of the range in slots h.. or jumps to `exit`
    RangeNext { h: u16, exit: u32 },
    /// empties `n` slots from `from`: what a block declared dies with it (a slot that kept a list made every later change copy it)
    Clear { from: u16, n: u16 },
    /// `Clear` of one slot, then `Jump(to)`
    ClearJump { slot: u16, to: u32 },
    /// pops the iterable, stores a list in slot h and the position 0 in slot h+1 (X002 with `spans[ip]`)
    IterInit(u16),
    IterNext { h: u16, exit: u32 },
    // ---- calls
    /// user function (chunk index); its arguments are already on the stack in parameter order
    Call(u32),
    /// user function known at compile time, arguments matched at run time (typed parameters, or a call that does not
    /// fit the parameters and must give the interpreter's X008): `Compiled::call_sites`
    CallSlow(u32),
    /// `Call` of a function whose results are kept (`memo.rs`)
    #[cfg(memo)]
    CallMemo(u32),
    /// `Ret` of such a function
    #[cfg(memo)]
    RetMemo,
    /// callee is a value (a variable holding a function, a lambda, an imported function...): `Compiled::call_sites`
    CallValue(u32),
    /// non-user callee (builtin, constructor, constant): `Compiled::call_sites`
    CallConst(u32),
    /// mutating builtin (`أضف`, `رتّب`, ...) on a plain variable: `Compiled::mut_sites`
    MutCall(u32),
    /// mutating builtin on a field / element place (`أضف س إلى علامات الطالب`)
    MutPlace(u32),
    /// reorders / completes the arguments of a user call: `Compiled::shuffles`
    Shuffle(u32),
    /// `f x` where x may be a struct/variant/module with a field or method called f: `Compiled::recv_sites`.
    /// No hit: jumps to `normal`. A field: replaces the arguments by its value and falls through (to a jump over the
    /// normal call). A method: calls it and returns to the same place. A `عدّل` method: jumps to the write-back block.
    Recv(u32),
    /// calls the `عدّل` method found by `Recv` (the place of the receiver was checked): `Compiled::recv_sites`
    RecvMut(u32),
    Ret,
    RetUnit,
    /// `Ret` of an in-out function: also hands the final value of the receiver / first parameter to the caller
    RetInout,
    Halt,
    // ---- functions as values
    /// `Compiled::closure_sites`
    MakeClosure(u32),
    /// re-captures the locals for a nested function (at the start of its block and when its definition is reached)
    SetCaptures(u32),
    /// a top-level function used as a value (chunk index)
    FnValue(u32),
    // ---- parameters (prologue of a function)
    /// parameter not given: runs the default expression that follows; given: jumps to `skip`
    ParamDefault { slot: u16, skip: u32 },
    /// X008 when a parameter without a default was not given: `Compiled::req_sites`
    ParamRequired(u32),
    /// typed parameter: `Compiled::coerce_sites`
    ParamCoerce(u32),
    /// end of a prologue with typed parameters: drops the argument spans of this call
    ParamsDone(u16),
    // ---- data
    MakeList(u32),
    /// dictionary key must be hashable (X002 with `spans[ip]`)
    KeyCheck,
    /// n key/value pairs from the stack
    MakeDict(u32),
    BuildStr(u32),
    /// `x.name`: `Compiled::field_sites`
    GetField(u32),
    /// `x[i]`: `Compiled::index_sites`
    Index(u32),
    /// typed `ليكن`: `Compiled::coerce_sites`
    Coerce(u32),
    /// declared return type: `Compiled::ret_sites`
    RetCoerce(u32),
    // ---- places
    /// assignment to a field / element, plain or compound: `Compiled::assign_sites`
    PlaceAssign(u32),
    /// writes the in-out result of the call that just returned back to its place: `Compiled::place_sites`
    PlaceStore(u32),
    // ---- حاول / حسب
    /// `Compiled::try_sites`
    Try(u32),
    /// tries one arm: binds its names or jumps to the next arm: `Compiled::match_sites`
    MatchArm(u32),
    /// no arm matched the value in this slot (X011 with `spans[ip]`)
    MatchFail(u16),
    // ---- modules
    /// runs the body of a Nahj module once: `Compiled::mod_sites`
    InitModule(u32),
    /// the module value (`اسم_الوحدة`)
    MakeModule(u32),
    // ---- libraries of the Arabic name layer written in Rust (`استخدم رياضيات`): `Compiled::py_sites`
    /// `استخدم` of such a library: registers it with the interpreter (`use_pylib`)
    PyUse(u32),
    /// before the arguments of `f ... من M`: the errors of the explicit form (X025)
    PyCheck(u32),
    /// the `من M` argument: not evaluated when the call is the explicit form (pushes a placeholder, jumps to `skip`)
    PyModArg { site: u16, skip: u32 },
    /// after the arguments: calls the library member and jumps to `end`, or falls through to the normal call
    PyExplicit { site: u16, end: u32 },
    /// a call of a name nothing defines: a member of an imported library, or X001
    PyBare(u32),
    /// a bare name nothing defines: a constant of an imported library, or X001
    PyName(u32),
    /// a top-level variable with the name of a library member: the variable once defined, else as `PyName`
    PyGlobal(u32),
    /// raises a statically known runtime error: `Compiled::fails`
    Fail(u32),
    // ---- contracts (`يشترط` / `يضمن`): pops the condition; `Compiled::contracts`
    /// X021 when false (X018 with `spans[ip]` when it is not a boolean)
    Require(u32),
    /// X022 when false
    Ensure(u32),
}

pub struct ParamMeta {
    pub prep: Option<String>,
    pub name: String,
    /// literal default, filled in by the caller
    pub lit: Option<Value>,
    /// default expression compiled into the prologue (`ParamDefault`)
    pub has_default: bool,
    pub default_span: Span,
    /// no default, but an earlier parameter is typed or has a computed default: the X008 is raised by the prologue,
    /// in parameter order, exactly where the tree interpreter raises it
    pub deferred: bool,
}

pub struct Chunk {
    /// the function's name as diagnostics show it (empty for a lambda)
    pub name: String,
    pub code: Vec<Op>,
    pub spans: Vec<Span>,
    /// values on the stack at entry: receiver + parameters + captures
    pub nparams: usize,
    pub nlocals: usize,
    /// names of all locals (for the "did you mean" list of an X001 raised inside this chunk)
    pub local_names: Vec<String>,
    pub params: Vec<ParamMeta>,
    pub has_recv: bool,
    /// the prologue coerces parameters: the caller pushes the argument spans (`VmState::arg_spans`)
    pub typed: bool,
    /// `عدّل`: returns with `RetInout`
    pub inout: bool,
    /// all parameters plain and untyped: positional arguments of the right count are already in place
    pub simple: bool,
    pub unit: u32,
    pub def: Option<Rc<FnDef>>,
}

pub struct CallSite {
    pub callee: Value,
    /// `CallSlow`: the chunk
    pub chunk: u32,
    pub names: Vec<Option<String>>,
    pub arg_spans: Vec<Span>,
    pub span: Span,
    pub callee_span: Span,
    /// `CallValue`: the callee was evaluated before the arguments (it sits under them)
    pub callee_first: bool,
}

#[derive(Clone, Copy)]
pub enum PlaceRef {
    Local(u16),
    Global(u32),
}

pub enum MutKind {
    Var(PlaceRef),
    /// `Compiled::place_sites`
    Path(u32),
}

pub struct MutSite {
    pub builtin: &'static BuiltinFn,
    pub place: MutKind,
    /// names of the other (evaluated) arguments, in order
    pub names: Vec<Option<String>>,
    pub span: Span,
    pub root_span: Span,
    /// `أضف x إلى ق` with a single plain argument: pushes straight onto the list
    pub append: bool,
}

pub enum Src {
    Given(u16),
    Const(u32),
}

pub struct Shuffle {
    pub given: u16,
    pub map: Vec<Src>,
}

pub enum MutRecv {
    /// the receiver expression is not a place: X014
    NotPlace(Span),
    /// the place cannot be changed: `Compiled::fails`
    Fail(u32),
    /// instruction of the write-back block (`RecvMut`, `PlaceStore`)
    At(u32),
}

pub struct RecvSite {
    pub head: String,
    /// distance of the receiver argument from the top of the stack (0 = top)
    pub from_top: u16,
    pub nargs: u16,
    /// instruction of the normal call (no field / method found)
    pub normal: u32,
    /// names and spans of the arguments on the stack, in order
    pub names: Vec<Option<String>>,
    pub arg_spans: Vec<Span>,
    pub span: Span,
    pub mutp: MutRecv,
}

pub struct StrSite {
    /// `Some(text)` = literal, `None` = take the next value from the stack
    pub parts: Vec<Option<Rc<str>>>,
    pub exprs: u16,
}

/// One `يشترط` / `يضمن` clause of a function.
pub struct ContractSite {
    pub fname: String,
    pub clause: Span,
    /// (name, local slot) of the values the error shows: the parameters, then the result for a postcondition.
    pub vals: Vec<(String, u16)>,
}

pub enum StepT {
    Field(String, Span),
    Index(Span),
}

/// An assignable place: a root variable and a path of fields / elements (the index values come from the stack, or
/// from hidden locals when a call sits between their evaluation and the write).
pub struct PlaceSite {
    /// the root slot, or the error the tree interpreter gives for this root (`Compiled::fails`)
    pub write: Result<PlaceRef, u32>,
    pub steps: Vec<StepT>,
    pub nidx: u16,
    pub hidden: Option<u16>,
    pub span: Span,
    pub root_name: String,
    pub root_span: Span,
}

#[derive(Clone, Copy)]
pub enum ReadRef {
    Local(u16),
    Global(u32),
    /// `Compiled::alts`
    GlobalOr(u32),
    Const(u32),
    Undefined,
}

pub struct AssignSite {
    pub place: u32,
    /// compound assignment: the operator and its three spans; the old value is read through `read`
    pub op: Option<(BinOp, [Span; 3])>,
    pub read: ReadRef,
}

pub enum CKind {
    Def(Rc<FnDef>),
    Lambda(Rc<LambdaDef>),
}

#[derive(Clone, Copy)]
pub enum CapSrc {
    Local(u16),
    /// a mutable global, frozen when it is defined and not a function
    GlobalIfSet(u32),
    /// not visible yet (a nested function captured at the start of its block)
    Unset,
}

pub struct Cap {
    pub name: String,
    pub src: CapSrc,
}

pub struct ClosureSite {
    pub chunk: u32,
    pub name: String,
    pub kind: CKind,
    pub caps: Vec<Cap>,
    /// `SetCaptures`: the local that holds the closure
    pub target: u16,
}

pub struct CoerceSite {
    pub ty: TypeExpr,
    pub what: String,
    pub span: Span,
    /// `ParamCoerce`: the parameter's slot, its position and the number of parameters
    pub slot: u16,
    pub idx: u16,
    pub nparams: u16,
}

pub struct RetSite {
    pub ty: TypeExpr,
    pub fname: String,
}

pub struct ReqSite {
    pub slot: u16,
    pub pidx: u16,
}

pub struct FieldSite {
    pub name: Ident,
    pub span: Span,
}

pub struct TrySite {
    pub span: Span,
    pub inner: Span,
    /// where a failure returns from the function; `u32::MAX` outside functions (X012)
    pub land: u32,
}

pub struct MatchSite {
    pub pattern: Pattern,
    pub scrut: u16,
    pub first: u16,
    pub nbinds: u16,
    pub next: u32,
}

pub enum MemberSrc {
    Global(u32),
    Fn(u32),
    Const(u32),
}

pub struct ModSite {
    pub name: String,
    pub chunk: u32,
    pub members: Vec<(String, MemberSrc)>,
}

/// What a name lookup of the tree interpreter gives at the moment a call runs.
#[derive(Clone, Copy)]
pub enum Known {
    Yes,
    No,
    /// a top-level variable: defined yet? (`alt`: what the answer is while it is not)
    Global(u32, bool),
    Local(u16),
}

pub struct PySite {
    pub module: Option<&'static crate::pylib::PyModule>,
    pub native: bool,
    pub head: Ident,
    pub m: String,
    pub m_span: Span,
    pub ai: u16,
    /// the head names something
    pub head_known: Known,
    /// the library name names nothing, or a module
    pub m_free: Known,
    pub names: Vec<Option<String>>,
    pub arg_spans: Vec<Span>,
    pub span: Span,
}

pub enum Fail {
    /// a variable that may not change: X007, or X014 for an in-out use / the receiver of a plain method
    Immut { name: String, span: Span, method: Option<String>, mutate: bool, recv: bool },
    /// assignment from inside a function to a name defined outside
    Outer { name: String, span: Span },
    BreakOutside { span: Span, kw: &'static str },
    ReturnOutside { span: Span },
    /// a name that resolves to nothing (X001), raised when execution reaches it
    Undefined { name: String, span: Span, assign: bool },
    /// not an assignable target (X007)
    Target { span: Span },
    /// in-out argument that is not a place (X014)
    NotPlace { span: Span, fname: String },
}

/// The names one file (the main program or a module) defines at its top level, for the suggestions of X001.
#[derive(Default)]
pub struct UnitMeta {
    pub globals: Vec<u32>,
    pub fn_names: Vec<String>,
    pub const_names: Vec<String>,
}

#[derive(Default)]
pub struct Compiled {
    pub chunks: Vec<Chunk>,
    /// by chunk: a function whose results `vm/memo.rs` keeps (empty unless `--تذكر`)
    #[cfg(memo)]
    pub memo: Vec<bool>,
    pub consts: Vec<Value>,
    pub bin_sites: Vec<[Span; 3]>,
    pub call_sites: Vec<CallSite>,
    pub mut_sites: Vec<MutSite>,
    pub shuffles: Vec<Shuffle>,
    pub recv_sites: Vec<RecvSite>,
    pub str_sites: Vec<StrSite>,
    pub fails: Vec<Fail>,
    pub contracts: Vec<ContractSite>,
    pub global_names: Vec<String>,
    pub global_mut: Vec<bool>,
    pub units: Vec<UnitMeta>,
    /// (global, constant) of `LoadGlobalOr`
    pub alts: Vec<(u32, u32)>,
    pub place_sites: Vec<PlaceSite>,
    pub assign_sites: Vec<AssignSite>,
    pub closure_sites: Vec<ClosureSite>,
    pub coerce_sites: Vec<CoerceSite>,
    pub ret_sites: Vec<RetSite>,
    pub req_sites: Vec<ReqSite>,
    pub field_sites: Vec<FieldSite>,
    pub index_sites: Vec<[Span; 2]>,
    pub try_sites: Vec<TrySite>,
    pub match_sites: Vec<MatchSite>,
    pub mod_sites: Vec<ModSite>,
    pub py_sites: Vec<PySite>,
    /// (global, spans of the `+`) of `AddGlobal`
    pub add_sites: Vec<(u32, [Span; 3])>,
}

pub fn bin_op(op: &Op) -> Option<BinOp> {
    Some(match op {
        Op::Add(_) => BinOp::Add,
        Op::Sub(_) => BinOp::Sub,
        Op::Mul(_) => BinOp::Mul,
        Op::Div(_) => BinOp::Div,
        Op::IntDiv(_) => BinOp::IntDiv,
        Op::Mod(_) => BinOp::Mod,
        Op::Pow(_) => BinOp::Pow,
        Op::Eq(_) => BinOp::Eq,
        Op::NotEq(_) => BinOp::NotEq,
        Op::Lt(_) => BinOp::Lt,
        Op::LtEq(_) => BinOp::LtEq,
        Op::Gt(_) => BinOp::Gt,
        Op::GtEq(_) => BinOp::GtEq,
        Op::In(_) => BinOp::In,
        _ => return None,
    })
}

/// The instruction stays 8 bytes: the loop reads one per step.
const _: () = assert!(std::mem::size_of::<Op>() == 8);
